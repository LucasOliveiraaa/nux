//! `nux svc`: control `nux-serviced`, the service manager.
//!
//! Commands that start services start the daemon first if it is not
//! running. The others work without it: `list`, `status` and `logs` then
//! read the definitions and log files directly.

use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::time::{Duration, Instant};

use nux_log::{Style, Term};
use nux_serviced_proto::{
    Client, Origin, PROTOCOL_VERSION, ReloadReport, Request, Response, ServiceState, ServiceStatus,
};
use nuxserviced::Paths;

/// What `nux svc` was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SvcCommand {
    List,
    Status {
        name: String,
    },
    Start {
        names: Vec<String>,
    },
    Stop {
        names: Vec<String>,
    },
    Restart {
        names: Vec<String>,
    },
    Logs {
        name: String,
        lines: usize,
        follow: bool,
    },
    Reload,
    Daemon {
        foreground: bool,
    },
    Shutdown,
}

/// How long to wait for a daemon just started to listen.
const DAEMON_START: Duration = Duration::from_secs(5);

/// Runs `command`; `Ok(false)` when some services had problems, which are
/// already reported.
pub fn run(
    command: &SvcCommand,
    paths: &Paths,
    out: &mut impl Write,
    term: Term,
) -> Result<bool, String> {
    let w = |e: std::io::Error| format!("cannot write output: {e}");
    match command {
        SvcCommand::List => list(paths, out, term),
        SvcCommand::Status { name } => status(paths, name, out, term),
        SvcCommand::Start { names } => {
            let mut client = connect_or_start(paths, out)?;
            match client.request(&Request::Start {
                names: names.clone(),
            }) {
                Ok(Response::Started { started, problems }) => {
                    if started.is_empty() && problems.is_empty() {
                        writeln!(out, "Already running: {}.", names.join(", ")).map_err(w)?;
                    } else if !started.is_empty() {
                        let started = paint_all(term, Style::Success, &started);
                        writeln!(out, "Started {started}.").map_err(w)?;
                    }
                    report_problems(&problems)
                }
                other => Err(unexpected(other)),
            }
        }
        SvcCommand::Stop { names } => {
            let Some(mut client) = connect(paths)? else {
                writeln!(out, "nux-serviced is not running, so no service is.").map_err(w)?;
                return Ok(true);
            };
            match client.request(&Request::Stop {
                names: names.clone(),
            }) {
                Ok(Response::Stopped { stopped }) if stopped.is_empty() => {
                    writeln!(out, "Not running: {}.", names.join(", ")).map_err(w)?;
                    Ok(true)
                }
                Ok(Response::Stopped { stopped }) => {
                    writeln!(out, "Stopped {}.", stopped.join(", ")).map_err(w)?;
                    Ok(true)
                }
                other => Err(unexpected(other)),
            }
        }
        SvcCommand::Restart { names } => {
            let mut client = connect_or_start(paths, out)?;
            match client.request(&Request::Restart {
                names: names.clone(),
            }) {
                Ok(Response::Restarted {
                    stopped,
                    started,
                    problems,
                }) => {
                    if !stopped.is_empty() {
                        writeln!(out, "Stopped {}.", stopped.join(", ")).map_err(w)?;
                    }
                    if !started.is_empty() {
                        let started = paint_all(term, Style::Success, &started);
                        writeln!(out, "Started {started}.").map_err(w)?;
                    }
                    report_problems(&problems)
                }
                other => Err(unexpected(other)),
            }
        }
        SvcCommand::Logs {
            name,
            lines,
            follow,
        } => logs(paths, name, *lines, *follow, out),
        SvcCommand::Reload => {
            let Some(mut client) = connect(paths)? else {
                writeln!(
                    out,
                    "nux-serviced is not running; it reads the definitions when it starts."
                )
                .map_err(w)?;
                return Ok(true);
            };
            match client.request(&Request::Reload) {
                Ok(Response::Reloaded(report)) => {
                    write_reload(out, term, &report, true).map_err(w)?;
                    Ok(true)
                }
                other => Err(unexpected(other)),
            }
        }
        SvcCommand::Daemon { foreground: true } => nuxserviced::run(paths.clone()).map(|()| true),
        SvcCommand::Daemon { foreground: false } => {
            if let Some(mut client) = connect(paths)? {
                let Ok(Response::Info(info)) = client.request(&Request::Info) else {
                    return Err("nux-serviced did not describe itself".into());
                };
                writeln!(
                    out,
                    "nux-serviced {} is already running (pid {}, up for {}).\n  Socket:   {}\n  Services: {}",
                    info.version,
                    info.pid,
                    nux_log::duration(Duration::from_secs(info.uptime_secs)),
                    info.socket.display(),
                    info.services_dir.display(),
                )
                .map_err(w)?;
                return Ok(true);
            }
            connect_or_start(paths, out)?;
            Ok(true)
        }
        SvcCommand::Shutdown => {
            let Some(mut client) = connect(paths)? else {
                writeln!(out, "nux-serviced is not running.").map_err(w)?;
                return Ok(true);
            };
            match client.request(&Request::Shutdown) {
                Ok(Response::ShuttingDown { stopped }) => {
                    if !stopped.is_empty() {
                        writeln!(out, "Stopped {}.", stopped.join(", ")).map_err(w)?;
                    }
                    writeln!(out, "nux-serviced exited.").map_err(w)?;
                    Ok(true)
                }
                other => Err(unexpected(other)),
            }
        }
    }
}

/// Tells a running daemon that environments changed, after a sync. Says
/// what changed, if anything; never fails.
pub fn notify_sync(out: &mut impl Write, term: Term) {
    let socket = nux_serviced_proto::socket_path();
    let Ok(mut client) = Client::connect(&socket) else {
        return;
    };
    if let Ok(Response::Reloaded(report)) = client.request(&Request::Reload) {
        let changed = !report.added.is_empty()
            || !report.changed.is_empty()
            || !report.removed.is_empty()
            || !report.started.is_empty();
        if changed {
            let _ = writeln!(out, "\nServices:");
            let _ = write_reload(out, term, &report, false);
        }
    }
}

/// The running daemon; `None` when there is none.
fn connect(paths: &Paths) -> Result<Option<Client>, String> {
    match Client::connect(&paths.socket) {
        Ok(mut client) => {
            check_protocol(&mut client)?;
            Ok(Some(client))
        }
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(format!(
            "cannot reach nux-serviced at `{}`: {e}",
            paths.socket.display()
        )),
    }
}

fn check_protocol(client: &mut Client) -> Result<(), String> {
    match client.request(&Request::Ping) {
        Ok(Response::Pong { protocol, .. }) if protocol == PROTOCOL_VERSION => Ok(()),
        Ok(Response::Pong { version, .. }) => Err(format!(
            "the running nux-serviced is version {version}, which this nux cannot talk to; \
             stop it with `nux svc shutdown` (from that version) and try again"
        )),
        other => Err(unexpected(other)),
    }
}

/// The running daemon, started first if needed: `nux svc daemon
/// --foreground`, detached, logging to `services/daemon.log`.
fn connect_or_start(paths: &Paths, out: &mut impl Write) -> Result<Client, String> {
    if let Some(client) = connect(paths)? {
        return Ok(client);
    }
    let exe =
        std::env::current_exe().map_err(|e| format!("cannot find the nux executable: {e}"))?;
    let log_path = paths.logs_dir().join("daemon.log");
    std::fs::create_dir_all(paths.logs_dir())
        .map_err(|e| format!("cannot create `{}`: {e}", paths.logs_dir().display()))?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| format!("cannot open `{}`: {e}", log_path.display()))?;
    let log_err = log
        .try_clone()
        .map_err(|e| format!("cannot open `{}`: {e}", log_path.display()))?;
    let mut command = std::process::Command::new(exe);
    command
        .args(["svc", "daemon", "--foreground"])
        .env("NUX_HOME", &paths.workspace)
        .env("NUX_CONFIG_DIR", &paths.config_dir)
        .env("NUX_SERVICED_SOCKET", &paths.socket)
        .stdin(std::process::Stdio::null())
        .stdout(log)
        .stderr(log_err);
    // SAFETY: `setsid` is async-signal-safe. A session of its own detaches
    // the daemon from this terminal, so closing it does not stop services.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("cannot start nux-serviced: {e}"))?;

    let start = Instant::now();
    loop {
        if let Some(client) = connect(paths)? {
            writeln!(
                out,
                "Started nux-serviced (pid {}); its log is `{}`.",
                child.id(),
                log_path.display()
            )
            .map_err(|e| format!("cannot write output: {e}"))?;
            return Ok(client);
        }
        if let Ok(Some(status)) = child.try_wait() {
            let tail = nuxserviced::read_log(&log_path, 5).join("\n  ");
            return Err(format!(
                "nux-serviced stopped right away ({status}); the end of its log:\n  {tail}"
            ));
        }
        if start.elapsed() > DAEMON_START {
            return Err(format!(
                "nux-serviced did not start listening on `{}`; see `{}`",
                paths.socket.display(),
                log_path.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Every service, from the daemon or, without one, from the definitions.
fn services(paths: &Paths) -> Result<(Vec<ServiceStatus>, Vec<String>, bool), String> {
    if let Some(mut client) = connect(paths)? {
        return match client.request(&Request::List) {
            Ok(Response::Services { services, errors }) => Ok((services, errors, true)),
            other => Err(unexpected(other)),
        };
    }
    let loaded = nuxserviced::config::load(paths);
    let services = loaded
        .services
        .into_values()
        .map(|def| ServiceStatus {
            command: def.command(),
            name: def.name,
            description: def.description,
            origin: def.origin,
            state: ServiceState::Stopped,
            pid: None,
            since_secs: None,
            restarts: 0,
            last_exit: None,
            error: None,
            dir: def.dir,
            requires: def.requires,
            after: def.after,
            autostart: def.autostart,
            restart: def.restart,
            outdated: false,
            removed: false,
        })
        .collect();
    Ok((services, loaded.errors, false))
}

fn list(paths: &Paths, out: &mut impl Write, term: Term) -> Result<bool, String> {
    let w = |e: std::io::Error| format!("cannot write output: {e}");
    let (services, errors, running) = services(paths)?;
    for error in &errors {
        writeln!(out, "{} {error}", term.paint(Style::Warning, "warning:")).map_err(w)?;
    }
    if !errors.is_empty() {
        writeln!(out).map_err(w)?;
    }
    if services.is_empty() {
        writeln!(
            out,
            "No services are defined. Write service files in `{}`, or declare `service(...)` in a recipe.",
            paths.services_dir().display()
        )
        .map_err(w)?;
        return Ok(true);
    }
    if !running {
        writeln!(
            out,
            "{}\n",
            term.paint(
                Style::Dim,
                "nux-serviced is not running; `nux svc start <service>` starts it."
            )
        )
        .map_err(w)?;
    }
    let rows: Vec<[String; 4]> = services
        .iter()
        .map(|s| {
            let mut state = s.state.as_str().to_string();
            if s.outdated {
                state.push('*');
            }
            let since = match (s.state, s.since_secs) {
                (ServiceState::Running, Some(secs)) => nux_log::duration(Duration::from_secs(secs)),
                _ => "-".into(),
            };
            let pid = s.pid.map_or("-".into(), |p| p.to_string());
            [s.name.clone(), state, pid, since]
        })
        .collect();
    let headers = ["SERVICE", "STATE", "PID", "UPTIME"];
    let widths: Vec<usize> = (0..4)
        .map(|i| {
            rows.iter()
                .map(|r| r[i].chars().count())
                .chain([headers[i].len()])
                .max()
                .unwrap_or(0)
        })
        .collect();
    let mut header = String::new();
    for (i, h) in headers.iter().enumerate() {
        header.push_str(&nux_log::pad(h, widths[i] + 2));
    }
    writeln!(
        out,
        "{}",
        term.paint(Style::Emphasis, format!("{header}DESCRIPTION"))
    )
    .map_err(w)?;
    for (row, service) in rows.iter().zip(&services) {
        let style = state_style(service.state);
        let description = service
            .description
            .clone()
            .unwrap_or_else(|| origin(&service.origin));
        writeln!(
            out,
            "{}{}{}{}{}",
            nux_log::pad(&row[0], widths[0] + 2),
            term.paint(style, nux_log::pad(&row[1], widths[1] + 2)),
            nux_log::pad(&row[2], widths[2] + 2),
            nux_log::pad(&row[3], widths[3] + 2),
            description
        )
        .map_err(w)?;
    }
    if services.iter().any(|s| s.outdated) {
        writeln!(
            out,
            "\n* the definition changed; `nux svc restart <service>` applies it."
        )
        .map_err(w)?;
    }
    Ok(true)
}

fn status(paths: &Paths, name: &str, out: &mut impl Write, term: Term) -> Result<bool, String> {
    let w = |e: std::io::Error| format!("cannot write output: {e}");
    let (service, running) = match connect(paths)? {
        Some(mut client) => match client.request(&Request::Status { name: name.into() }) {
            Ok(Response::Service { service }) => (service, true),
            other => return Err(unexpected(other)),
        },
        None => {
            let (services, _, _) = services(paths)?;
            let service = services
                .into_iter()
                .find(|s| s.name == name)
                .ok_or_else(|| format!("no service named `{name}`"))?;
            (service, false)
        }
    };

    let title = match &service.description {
        Some(description) => format!("{} - {description}", service.name),
        None => service.name.clone(),
    };
    writeln!(out, "{}", term.paint(Style::Emphasis, title)).map_err(w)?;
    let mut state = term
        .paint(state_style(service.state), service.state.as_str())
        .to_string();
    if let Some(secs) = service.since_secs {
        state.push_str(&format!(
            " for {}",
            nux_log::duration(Duration::from_secs(secs))
        ));
    }
    if let Some(pid) = service.pid {
        state.push_str(&format!(" (pid {pid})"));
    }
    if !running {
        state.push_str(" (nux-serviced is not running)");
    }
    let list = |items: &[String]| {
        if items.is_empty() {
            "-".to_string()
        } else {
            items.join(", ")
        }
    };
    let mut rows = vec![
        ("State", state),
        ("Command", service.command.clone()),
        ("Directory", service.dir.display().to_string()),
        ("Defined", origin(&service.origin)),
        ("Requires", list(&service.requires)),
        ("After", list(&service.after)),
        (
            "Autostart",
            if service.autostart { "yes" } else { "no" }.to_string(),
        ),
        (
            "Restart",
            format!(
                "{} ({} so far)",
                service.restart.as_str(),
                count(service.restarts, "restart")
            ),
        ),
    ];
    if let Some(exit) = service.last_exit {
        rows.push(("Last exit", exit.to_string()));
    }
    if let Some(error) = &service.error {
        rows.push(("Error", term.paint(Style::Error, error).to_string()));
    }
    for (label, value) in rows {
        writeln!(out, "  {:<11}{value}", format!("{label}:")).map_err(w)?;
    }
    if service.outdated {
        writeln!(
            out,
            "\n{} the definition changed; `nux svc restart {name}` applies it.",
            term.paint(Style::Warning, "note:")
        )
        .map_err(w)?;
    }
    if service.removed {
        writeln!(
            out,
            "\n{} the service is no longer defined; it is forgotten once it stops.",
            term.paint(Style::Warning, "note:")
        )
        .map_err(w)?;
    }
    let lines = nuxserviced::read_log(&paths.log_file(name), 10);
    if !lines.is_empty() {
        writeln!(out, "\nRecent log lines:").map_err(w)?;
        for line in lines {
            writeln!(out, "  {line}").map_err(w)?;
        }
    }
    Ok(true)
}

fn logs(
    paths: &Paths,
    name: &str,
    lines: usize,
    follow: bool,
    out: &mut impl Write,
) -> Result<bool, String> {
    let w = |e: std::io::Error| format!("cannot write output: {e}");
    let Some(mut client) = connect(paths)? else {
        let path = paths.log_file(name);
        nuxserviced::config::check_name(name)?;
        if !path.is_file() {
            return Err(format!("`{name}` has no logs (no `{}`)", path.display()));
        }
        for line in nuxserviced::read_log(&path, lines) {
            writeln!(out, "{line}").map_err(w)?;
        }
        if follow {
            return Err("nux-serviced is not running, so nothing more will be logged".into());
        }
        return Ok(true);
    };
    client
        .send(&Request::Logs {
            name: name.into(),
            lines,
            follow,
        })
        .map_err(|e| format!("cannot talk to nux-serviced: {e}"))?;
    loop {
        match client.receive() {
            Ok(Some(Response::Log { line })) => {
                writeln!(out, "{line}").map_err(w)?;
                out.flush().map_err(w)?;
            }
            Ok(Some(Response::LogEnd)) | Ok(None) => return Ok(true),
            Ok(Some(Response::Error { message })) => return Err(message),
            Ok(Some(other)) => return Err(unexpected(Ok(other))),
            Err(e) => return Err(format!("cannot talk to nux-serviced: {e}")),
        }
    }
}

fn write_reload(
    out: &mut impl Write,
    term: Term,
    report: &ReloadReport,
    say_unchanged: bool,
) -> std::io::Result<()> {
    let sections = [
        ("Added", &report.added),
        ("Changed", &report.changed),
        ("Removed", &report.removed),
        ("Started", &report.started),
    ];
    let mut any = false;
    for (label, names) in sections {
        if !names.is_empty() {
            writeln!(out, "  {label}: {}", names.join(", "))?;
            any = true;
        }
    }
    if !report.changed.is_empty() {
        writeln!(
            out,
            "  Running services keep their old definition until `nux svc restart`."
        )?;
    }
    for error in &report.errors {
        writeln!(out, "{} {error}", term.paint(Style::Warning, "warning:"))?;
    }
    if !any && say_unchanged {
        writeln!(out, "No service changed.")?;
    }
    Ok(())
}

/// Prints `problems` as errors; `Ok(false)` if there were any.
fn report_problems(problems: &[String]) -> Result<bool, String> {
    let term = Term::stderr();
    for problem in problems {
        eprintln!("{} {problem}", term.paint(Style::Error, "error:"));
    }
    Ok(problems.is_empty())
}

fn unexpected(response: std::io::Result<Response>) -> String {
    match response {
        Ok(Response::Error { message }) => message,
        Ok(other) => format!("unexpected answer from nux-serviced: {other:?}"),
        Err(e) => format!("cannot talk to nux-serviced: {e}"),
    }
}

fn state_style(state: ServiceState) -> Style {
    match state {
        ServiceState::Running => Style::Success,
        ServiceState::Failed => Style::Error,
        ServiceState::Waiting | ServiceState::Stopping => Style::Warning,
        ServiceState::Stopped => Style::Dim,
    }
}

fn paint_all(term: Term, style: Style, names: &[String]) -> String {
    names
        .iter()
        .map(|n| term.paint(style, n).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn origin(origin: &Origin) -> String {
    match origin {
        Origin::File { path } => format!("in {}", tilde(path)),
        Origin::Package {
            package,
            version,
            environment,
        } => format!("by {package} {version} (environment {environment})"),
    }
}

/// `path` with the home directory as `~`.
fn tilde(path: &Path) -> String {
    match std::env::var_os("HOME").map(std::path::PathBuf::from) {
        Some(home) if path.starts_with(&home) && home.as_os_str().len() > 1 => {
            format!("~/{}", path.strip_prefix(&home).unwrap_or(path).display())
        }
        _ => path.display().to_string(),
    }
}

fn count(n: u32, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}
