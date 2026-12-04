//! The services and their processes.
//!
//! Operations that start or stop services (start, stop, restart, reload,
//! shutdown, automatic restarts) take turns: each holds `ops` while it
//! runs, so they never interleave. The state itself sits behind a plain
//! mutex, held only briefly and never across an `await`.

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use nux_serviced_proto::{
    DaemonInfo, Exit, PROTOCOL_VERSION, ReloadReport, RestartPolicy, ServiceState, ServiceStatus,
};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::sync::{broadcast, watch};

use crate::config::{self, Definition, Loaded, Paths, STABLE_RUN};
use crate::graph::{self, Graph, Node};
use crate::logs::LogSink;

/// How long a service must keep running for `start` to report success.
const GRACE: Duration = Duration::from_millis(250);
/// After SIGKILL, how long to wait for the process to be gone.
const KILL_WAIT: Duration = Duration::from_secs(5);

pub struct Manager {
    paths: Paths,
    state: Mutex<State>,
    ops: tokio::sync::Mutex<()>,
    started: Instant,
    shutdown: watch::Sender<bool>,
}

#[derive(Default)]
struct State {
    services: BTreeMap<String, Entry>,
    /// From the last load.
    errors: Vec<String>,
}

struct Entry {
    /// The definition the process runs (or will run).
    def: Definition,
    /// A newer definition, for the next start.
    next: Option<Definition>,
    /// No longer defined: removed once it stops.
    removed: bool,
    state: ServiceState,
    since: Instant,
    pid: Option<u32>,
    run_started: Option<Instant>,
    restarts: u32,
    /// Automatic restarts in a row, for `max_restarts`.
    failures: u32,
    last_exit: Option<Exit>,
    error: Option<String>,
    /// Whether the service should be running: set by starts, cleared by
    /// stops and by giving up.
    wanted: bool,
    /// Identifies the current process (or pending restart); events about
    /// older ones are ignored.
    generation: u64,
    state_tx: watch::Sender<ServiceState>,
    logs: Arc<LogSink>,
}

impl Entry {
    fn new(def: Definition, paths: &Paths) -> Self {
        let logs = Arc::new(LogSink::new(paths.log_file(&def.name)));
        Self {
            def,
            next: None,
            removed: false,
            state: ServiceState::Stopped,
            since: Instant::now(),
            pid: None,
            run_started: None,
            restarts: 0,
            failures: 0,
            last_exit: None,
            error: None,
            wanted: false,
            generation: 0,
            state_tx: watch::channel(ServiceState::Stopped).0,
            logs,
        }
    }

    fn set_state(&mut self, state: ServiceState) {
        self.state = state;
        self.since = Instant::now();
        self.state_tx.send_replace(state);
    }

    /// Fails with `message`, which is also logged.
    fn fail(&mut self, message: String) {
        self.logs.event(&message);
        self.error = Some(message);
        self.wanted = false;
        self.set_state(ServiceState::Failed);
    }

    fn status(&self) -> ServiceStatus {
        let def = &self.def;
        ServiceStatus {
            name: def.name.clone(),
            description: def.description.clone(),
            origin: def.origin.clone(),
            state: self.state,
            pid: self.pid,
            since_secs: Some(self.since.elapsed().as_secs()),
            restarts: self.restarts,
            last_exit: self.last_exit,
            error: self.error.clone(),
            command: def.command(),
            dir: def.dir.clone(),
            requires: def.requires.clone(),
            after: def.after.clone(),
            autostart: def.autostart,
            restart: def.restart,
            outdated: self.next.is_some(),
            removed: self.removed,
        }
    }
}

impl State {
    /// The dependency graph; `removed` services only order stops.
    fn graph(&self, with_removed: bool) -> Graph {
        self.services
            .iter()
            .filter(|(_, e)| with_removed || !e.removed)
            .map(|(name, e)| {
                let node = Node {
                    requires: e.def.requires.clone(),
                    after: e.def.after.clone(),
                };
                (name.clone(), node)
            })
            .collect()
    }

    /// After `name` stopped: forget it if it was removed, or switch to its
    /// newer definition.
    fn stopped(&mut self, name: &str) {
        let Some(entry) = self.services.get_mut(name) else {
            return;
        };
        if entry.removed {
            self.services.remove(name);
        } else if let Some(next) = entry.next.take() {
            entry.def = next;
        }
    }
}

impl Manager {
    pub fn new(paths: Paths) -> Arc<Self> {
        Arc::new(Self {
            paths,
            state: Mutex::default(),
            ops: tokio::sync::Mutex::new(()),
            started: Instant::now(),
            shutdown: watch::channel(false).0,
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Becomes true once the daemon should exit: see [`Manager::request_exit`].
    pub fn exit_signal(&self) -> watch::Receiver<bool> {
        self.shutdown.subscribe()
    }

    /// Asks the daemon to exit, normally after [`Manager::shutdown`].
    pub fn request_exit(&self) {
        self.shutdown.send_replace(true);
    }

    pub fn info(&self) -> DaemonInfo {
        DaemonInfo {
            version: env!("CARGO_PKG_VERSION").to_string(),
            protocol: PROTOCOL_VERSION,
            pid: std::process::id(),
            uptime_secs: self.started.elapsed().as_secs(),
            socket: self.paths.socket.clone(),
            services_dir: self.paths.services_dir(),
            workspace: self.paths.workspace.clone(),
        }
    }

    pub fn list(&self) -> (Vec<ServiceStatus>, Vec<String>) {
        let state = self.lock();
        let services = state.services.values().map(Entry::status).collect();
        (services, state.errors.clone())
    }

    pub fn status(&self, name: &str) -> Result<ServiceStatus, String> {
        self.lock()
            .services
            .get(name)
            .map(Entry::status)
            .ok_or_else(|| no_service(name))
    }

    /// The log file of `name`, and its new lines while it is defined.
    pub fn log_source(
        &self,
        name: &str,
    ) -> Result<(PathBuf, Option<broadcast::Receiver<String>>), String> {
        let path = self.paths.log_file(name);
        match self.lock().services.get(name) {
            Some(entry) => Ok((path, Some(entry.logs.subscribe()))),
            // Logs of a removed service stay readable.
            None if config::check_name(name).is_ok() && path.is_file() => Ok((path, None)),
            None => Err(no_service(name)),
        }
    }

    /// Loads the definitions, then starts the `autostart` services in the
    /// background, so that clients are served meanwhile.
    pub async fn boot(self: &Arc<Self>) -> ReloadReport {
        let (report, autostart) = {
            let _turn = self.ops.lock().await;
            self.apply(config::load(&self.paths))
        };
        if !autostart.is_empty() {
            let manager = Arc::clone(self);
            tokio::spawn(async move {
                let _turn = manager.ops.lock().await;
                let (started, problems) = manager.start_locked(&autostart).await;
                if !started.is_empty() {
                    eprintln!("nux-serviced: started {}", started.join(", "));
                }
                for problem in problems {
                    eprintln!("nux-serviced: {problem}");
                }
            });
        }
        report
    }

    /// Reads the definitions again and starts new `autostart` services.
    pub async fn reload(self: &Arc<Self>) -> ReloadReport {
        let _turn = self.ops.lock().await;
        let (mut report, autostart) = self.apply(config::load(&self.paths));
        if !autostart.is_empty() {
            let (started, problems) = self.start_locked(&autostart).await;
            report.started = started;
            report.errors.extend(problems);
        }
        report
    }

    /// Replaces the definitions with `loaded`. Running services keep their
    /// definition until they stop. Returns the new `autostart` services.
    fn apply(&self, loaded: Loaded) -> (ReloadReport, Vec<String>) {
        let mut state = self.lock();
        let mut report = ReloadReport::default();
        let mut autostart = Vec::new();
        let names: BTreeSet<String> = loaded.services.keys().cloned().collect();
        for (name, def) in loaded.services {
            match state.services.get_mut(&name) {
                None => {
                    if def.autostart {
                        autostart.push(name.clone());
                    }
                    state
                        .services
                        .insert(name.clone(), Entry::new(def, &self.paths));
                    report.added.push(name);
                }
                Some(entry) => {
                    if entry.removed {
                        entry.removed = false;
                        report.added.push(name.clone());
                    }
                    let current = entry.next.as_ref().unwrap_or(&entry.def);
                    if *current == def {
                        continue;
                    }
                    if entry.state.is_active() {
                        // Running the old definition until restarted.
                        entry.next = (entry.def != def).then_some(def);
                    } else {
                        entry.def = def;
                        entry.next = None;
                    }
                    report.changed.push(name);
                }
            }
        }
        let gone: Vec<String> = state
            .services
            .keys()
            .filter(|name| !names.contains(*name))
            .cloned()
            .collect();
        for name in gone {
            let entry = state.services.get_mut(&name).expect("listed above");
            if entry.removed {
                continue;
            }
            if entry.state.is_active() {
                entry.removed = true;
            } else {
                state.services.remove(&name);
            }
            report.removed.push(name);
        }
        state.errors = loaded.errors.clone();
        report.errors = loaded.errors;
        (report, autostart)
    }

    /// Starts `names` and what they require.
    pub async fn start(
        self: &Arc<Self>,
        names: &[String],
    ) -> Result<(Vec<String>, Vec<String>), String> {
        let _turn = self.ops.lock().await;
        self.check_startable(names)?;
        Ok(self.start_locked(names).await)
    }

    /// Stops `names`, and first the running services that require them.
    pub async fn stop(self: &Arc<Self>, names: &[String]) -> Result<Vec<String>, String> {
        let _turn = self.ops.lock().await;
        self.stop_locked(names).await
    }

    /// Stops, then starts `names`, with the dependents that were running.
    pub async fn restart(
        self: &Arc<Self>,
        names: &[String],
    ) -> Result<(Vec<String>, Vec<String>, Vec<String>), String> {
        let _turn = self.ops.lock().await;
        self.check_startable(names)?;
        let dependents: Vec<String> = {
            let state = self.lock();
            graph::dependents(&state.graph(false), names)
                .into_iter()
                .filter(|n| !names.contains(n) && state.services[n].state.is_active())
                .collect()
        };
        let stopped = self.stop_locked(names).await?;
        let mut targets = names.to_vec();
        targets.extend(dependents);
        let (started, problems) = self.start_locked(&targets).await;
        Ok((stopped, started, problems))
    }

    /// Stops every service. Returns what was stopped.
    pub async fn shutdown(self: &Arc<Self>) -> Vec<String> {
        let _turn = self.ops.lock().await;
        let order = {
            let state = self.lock();
            let active: BTreeSet<String> = state
                .services
                .iter()
                .filter(|(_, e)| e.state.is_active())
                .map(|(name, _)| name.clone())
                .collect();
            graph::stop_order(&state.graph(true), &active)
        };
        let mut stopped = Vec::new();
        for name in order {
            if self.stop_one(&name).await {
                stopped.push(name);
            }
        }
        stopped
    }

    fn check_startable(&self, names: &[String]) -> Result<(), String> {
        if names.is_empty() {
            return Err("no service given".into());
        }
        let state = self.lock();
        for name in names {
            match state.services.get(name) {
                None => return Err(no_service(name)),
                Some(entry) if entry.removed => {
                    return Err(format!(
                        "`{name}` is no longer defined; it cannot start again"
                    ));
                }
                Some(_) => {}
            }
        }
        Ok(())
    }

    /// Starts `names` and their requirements in order, skipping what runs
    /// already. A service whose requirement could not start is not started.
    /// Returns what started, and the problems.
    async fn start_locked(self: &Arc<Self>, names: &[String]) -> (Vec<String>, Vec<String>) {
        let (order, graph) = {
            let state = self.lock();
            let graph = state.graph(false);
            match graph::start_order(&graph, names) {
                Ok(order) => (order, graph),
                Err(e) => return (Vec::new(), vec![e]),
            }
        };
        let mut started: Vec<(String, u32)> = Vec::new();
        let mut problems = Vec::new();
        let mut failed: BTreeSet<String> = BTreeSet::new();
        for (index, name) in order.iter().enumerate() {
            let node = &graph[name];
            if let Some(missing) = node.requires.iter().find(|r| failed.contains(*r)) {
                problems.push(format!("`{name}` was not started: it requires `{missing}`"));
                failed.insert(name.clone());
                continue;
            }
            let (ready_delay, generation) = {
                let mut state = self.lock();
                let entry = state.services.get_mut(name).expect("in the graph");
                if entry.state.is_active() {
                    continue;
                }
                if let Err(e) = self.spawn(name, entry) {
                    problems.push(format!("cannot start `{name}`: {e}"));
                    failed.insert(name.clone());
                    continue;
                }
                started.push((name.clone(), entry.restarts));
                (entry.def.ready_delay, entry.generation)
            };
            // Services that start later and need this one wait until it is ready.
            let needed_later = order[index + 1..].iter().any(|later| {
                let node = &graph[later];
                node.requires.contains(name) || node.after.contains(name)
            });
            if needed_later && !ready_delay.is_zero() {
                tokio::time::sleep(ready_delay).await;
                let state = self.lock();
                let entry = &state.services[name];
                if entry.generation != generation || entry.state != ServiceState::Running {
                    problems.push(exited_early(name, entry.last_exit));
                    failed.insert(name.clone());
                }
            }
        }
        if !started.is_empty() {
            tokio::time::sleep(GRACE).await;
            let state = self.lock();
            for (name, restarts) in &started {
                if failed.contains(name) {
                    continue;
                }
                let entry = &state.services[name];
                if entry.state != ServiceState::Running || entry.restarts != *restarts {
                    problems.push(exited_early(name, entry.last_exit));
                }
            }
        }
        (
            started.into_iter().map(|(name, _)| name).collect(),
            problems,
        )
    }

    /// Runs the process of `entry`, and watches it.
    fn spawn(self: &Arc<Self>, name: &str, entry: &mut Entry) -> Result<(), String> {
        if let Some(next) = entry.next.take() {
            entry.def = next;
        }
        let def = &entry.def;
        if !def.dir.is_dir() {
            let message = format!("directory `{}` does not exist", def.dir.display());
            entry.fail(message.clone());
            return Err(message);
        }
        let mut path = std::ffi::OsString::from(self.paths.workspace.join("bin"));
        if let Some(inherited) = std::env::var_os("PATH") {
            path.push(":");
            path.push(inherited);
        }
        let mut command = tokio::process::Command::new(&def.program);
        command
            .args(&def.args)
            .current_dir(&def.dir)
            .env("PATH", path)
            .env("NUX_SERVICE", name)
            .envs(def.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Its own process group, so stopping it reaches its children.
            .process_group(0)
            .kill_on_drop(false);
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => {
                let message = format!("cannot run `{}`: {e}", def.program);
                entry.fail(message.clone());
                return Err(message);
            }
        };
        let pid = child.id().unwrap_or_default();
        let started = format!("started `{}` (pid {pid})", def.command());
        entry.generation += 1;
        entry.wanted = true;
        entry.pid = Some(pid);
        entry.run_started = Some(Instant::now());
        entry.error = None;
        entry.set_state(ServiceState::Running);
        entry.logs.event(&started);

        let pumps = [
            child
                .stdout
                .take()
                .map(|out| pump(out, Arc::clone(&entry.logs), "out")),
            child
                .stderr
                .take()
                .map(|err| pump(err, Arc::clone(&entry.logs), "err")),
        ];
        let manager = Arc::clone(self);
        let (name, generation) = (name.to_string(), entry.generation);
        tokio::spawn(async move {
            let status = child.wait().await;
            // The last lines first, unless a leftover child keeps the pipes open.
            for pump in pumps.into_iter().flatten() {
                let _ = tokio::time::timeout(Duration::from_millis(200), pump).await;
            }
            let exit = match status {
                Ok(status) => match (status.code(), status.signal()) {
                    (Some(code), _) => Exit::Code(code),
                    (None, Some(signal)) => Exit::Signal(signal),
                    (None, None) => Exit::Code(-1),
                },
                Err(_) => Exit::Code(-1),
            };
            manager.exited(&name, generation, exit);
        });
        Ok(())
    }

    /// The process `generation` of `name` ended with `exit`.
    fn exited(self: &Arc<Self>, name: &str, generation: u64, exit: Exit) {
        let mut state = self.lock();
        let Some(entry) = state.services.get_mut(name) else {
            return;
        };
        if entry.generation != generation {
            return;
        }
        entry.pid = None;
        entry.last_exit = Some(exit);
        let ran = entry
            .run_started
            .take()
            .map(|t| t.elapsed())
            .unwrap_or_default();
        if ran >= STABLE_RUN {
            entry.failures = 0;
        }
        entry.logs.event(&exit.to_string());

        if !entry.wanted {
            entry.set_state(ServiceState::Stopped);
            state.stopped(name);
            return;
        }
        let failed = exit != Exit::Code(0);
        let again = match entry.def.restart {
            RestartPolicy::Never => false,
            RestartPolicy::OnFailure => failed,
            RestartPolicy::Always => true,
        };
        let max = entry.def.max_restarts;
        if again && (max == 0 || entry.failures < max) {
            entry.failures += 1;
            entry.restarts += 1;
            entry.set_state(ServiceState::Waiting);
            let delay = entry.def.restart_delay;
            entry
                .logs
                .event(&format!("restarting in {:.1}s", delay.as_secs_f64()));
            let manager = Arc::clone(self);
            let name = name.to_string();
            tokio::spawn(async move {
                tokio::time::sleep(delay).await;
                manager.restart_after_exit(&name, generation).await;
            });
        } else if again {
            let failures = entry.failures;
            entry.fail(format!(
                "{exit}; gave up after {failures} restarts in a row"
            ));
            state.stopped(name);
        } else if failed {
            entry.fail(exit.to_string());
            state.stopped(name);
        } else {
            entry.wanted = false;
            entry.set_state(ServiceState::Stopped);
            state.stopped(name);
        }
    }

    async fn restart_after_exit(self: &Arc<Self>, name: &str, generation: u64) {
        let _turn = self.ops.lock().await;
        let mut state = self.lock();
        let Some(entry) = state.services.get_mut(name) else {
            return;
        };
        // Stopped, or started again, meanwhile.
        if entry.generation != generation || entry.state != ServiceState::Waiting || !entry.wanted {
            return;
        }
        // On failure, `spawn` marks the service failed.
        let _ = self.spawn(name, entry);
    }

    async fn stop_locked(self: &Arc<Self>, names: &[String]) -> Result<Vec<String>, String> {
        if names.is_empty() {
            return Err("no service given".into());
        }
        let order = {
            let state = self.lock();
            if let Some(name) = names.iter().find(|n| !state.services.contains_key(*n)) {
                return Err(no_service(name));
            }
            let graph = state.graph(true);
            let set: BTreeSet<String> = graph::dependents(&graph, names)
                .into_iter()
                .filter(|n| names.contains(n) || state.services[n].state.is_active())
                .collect();
            graph::stop_order(&graph, &set)
        };
        let mut stopped = Vec::new();
        for name in order {
            if self.stop_one(&name).await {
                stopped.push(name);
            }
        }
        Ok(stopped)
    }

    /// Stops `name`: SIGTERM to its process group, then SIGKILL after its
    /// `stop_timeout`. Returns whether there was anything to stop.
    async fn stop_one(&self, name: &str) -> bool {
        let (mut rx, timeout, generation) = {
            let mut state = self.lock();
            let Some(entry) = state.services.get_mut(name) else {
                return false;
            };
            match entry.state {
                ServiceState::Stopped | ServiceState::Failed => {
                    entry.wanted = false;
                    return false;
                }
                ServiceState::Waiting => {
                    entry.wanted = false;
                    entry.generation += 1;
                    entry.set_state(ServiceState::Stopped);
                    entry.logs.event("restart cancelled");
                    state.stopped(name);
                    return true;
                }
                ServiceState::Running | ServiceState::Stopping => {
                    entry.wanted = false;
                    entry.set_state(ServiceState::Stopping);
                    if let Some(pid) = entry.pid {
                        entry.logs.event("stopping (SIGTERM)");
                        signal(pid, libc::SIGTERM);
                    }
                }
            }
            (
                entry.state_tx.subscribe(),
                entry.def.stop_timeout,
                entry.generation,
            )
        };
        let gone = |s: &ServiceState| *s != ServiceState::Stopping;
        if tokio::time::timeout(timeout, rx.wait_for(gone))
            .await
            .is_err()
        {
            {
                let state = self.lock();
                if let Some(entry) = state.services.get(name)
                    && entry.generation == generation
                    && entry.state == ServiceState::Stopping
                    && let Some(pid) = entry.pid
                {
                    entry.logs.event(&format!(
                        "did not stop within {:.1}s; killing it (SIGKILL)",
                        timeout.as_secs_f64()
                    ));
                    signal(pid, libc::SIGKILL);
                }
            }
            let _ = tokio::time::timeout(KILL_WAIT, rx.wait_for(gone)).await;
        }
        true
    }
}

/// Sends `signal` to the process group of `pid`, or to `pid` alone if it
/// left its group.
fn signal(pid: u32, signal: i32) {
    let Ok(pid) = i32::try_from(pid) else {
        return;
    };
    if pid <= 0 {
        return;
    }
    // SAFETY: plain system calls; a negative pid names the process group.
    unsafe {
        if libc::kill(-pid, signal) != 0 {
            libc::kill(pid, signal);
        }
    }
}

/// Copies the lines of `reader` into `logs`, whatever their encoding.
fn pump(
    reader: impl AsyncRead + Unpin + Send + 'static,
    logs: Arc<LogSink>,
    stream: &'static str,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut reader = BufReader::new(reader);
        let mut line = Vec::new();
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&line);
                    logs.output(stream, text.trim_end_matches(['\n', '\r']));
                }
            }
        }
    })
}

fn no_service(name: &str) -> String {
    format!("no service named `{name}`")
}

fn exited_early(name: &str, exit: Option<Exit>) -> String {
    let how = exit.map_or("stopped".to_string(), |e| e.to_string());
    format!("`{name}` {how} right after starting; see `nux svc logs {name}`")
}
