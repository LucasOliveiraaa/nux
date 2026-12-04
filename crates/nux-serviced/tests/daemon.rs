//! The daemon, run for real on a private socket, driven like `nux svc`
//! drives it.

use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use nux_serviced_proto::{Client, Exit, Request, Response, ServiceState, ServiceStatus};
use nuxserviced::Paths;

struct Daemon {
    dir: PathBuf,
    paths: Paths,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Daemon {
    /// A daemon with the service files `services` (name, TOML).
    fn start(name: &str, services: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir()
            .join(format!("nux-serviced-tests-{}", std::process::id()))
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        let paths = Paths {
            config_dir: dir.join("config"),
            workspace: dir.join("workspace"),
            socket: dir.join("sock"),
        };
        std::fs::create_dir_all(paths.services_dir()).unwrap();
        let mut daemon = Self {
            dir,
            paths: paths.clone(),
            thread: None,
        };
        for (name, toml) in services {
            daemon.define(name, toml);
        }
        daemon.thread = Some(std::thread::spawn(move || nuxserviced::run(paths)));
        daemon.wait("the socket", || {
            Client::connect(&daemon.paths.socket).is_ok()
        });
        daemon
    }

    /// Writes a service file; `dir` defaults to the test directory.
    fn define(&self, name: &str, toml: &str) {
        let toml = if toml.contains("dir =") {
            toml.to_string()
        } else {
            format!("dir = {:?}\n{toml}", self.dir.display().to_string())
        };
        std::fs::write(self.paths.services_dir().join(format!("{name}.toml")), toml).unwrap();
    }

    fn request(&self, request: Request) -> Response {
        Client::connect(&self.paths.socket)
            .unwrap()
            .request(&request)
            .unwrap()
    }

    fn status(&self, name: &str) -> ServiceStatus {
        match self.request(Request::Status { name: name.into() }) {
            Response::Service { service } => service,
            other => panic!("unexpected {other:?}"),
        }
    }

    fn logs(&self, name: &str) -> Vec<String> {
        let mut client = Client::connect(&self.paths.socket).unwrap();
        client
            .send(&Request::Logs {
                name: name.into(),
                lines: 1000,
                follow: false,
            })
            .unwrap();
        let mut lines = Vec::new();
        loop {
            match client.receive().unwrap() {
                Some(Response::Log { line }) => lines.push(line),
                Some(Response::LogEnd) => return lines,
                other => panic!("unexpected {other:?}"),
            }
        }
    }

    fn wait(&self, what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timed out waiting for {what}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn wait_state(&self, name: &str, state: ServiceState) -> ServiceStatus {
        let mut last = None;
        self.wait(&format!("`{name}` to be {state:?}"), || {
            let status = self.status(name);
            let done = status.state == state;
            last = Some(status);
            done
        });
        last.unwrap()
    }

    fn shutdown(mut self) -> Response {
        let response = self.request(Request::Shutdown);
        self.thread.take().unwrap().join().unwrap().unwrap();
        response
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            if let Ok(mut client) = Client::connect(&self.paths.socket) {
                let _ = client.request(&Request::Shutdown);
            }
            let _ = thread.join();
        }
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn has_line(lines: &[String], suffix: &str) -> bool {
    lines.iter().any(|l| l.ends_with(suffix))
}

const FOREVER: &str = "while true; do sleep 0.05; done";

#[test]
fn requirements_start_first_and_dependents_stop_first() {
    let daemon = Daemon::start(
        "order",
        &[
            ("db", &format!("exec = \"echo db up; {FOREVER}\"")),
            (
                "web",
                &format!(
                    "exec = \"echo web up; {FOREVER}\"\nrequires = [\"db\"]\ndescription = \"Site\""
                ),
            ),
            ("other", &format!("exec = \"{FOREVER}\"")),
        ],
    );

    assert_eq!(
        daemon.request(Request::Start {
            names: names(&["web"])
        }),
        Response::Started {
            started: names(&["db", "web"]),
            problems: vec![]
        }
    );
    let web = daemon.status("web");
    assert_eq!(
        (web.state, web.description.as_deref()),
        (ServiceState::Running, Some("Site"))
    );
    assert!(web.pid.is_some());
    let Response::Services { services, errors } = daemon.request(Request::List) else {
        panic!()
    };
    assert!(errors.is_empty());
    let states: Vec<_> = services
        .iter()
        .map(|s| (s.name.as_str(), s.state))
        .collect();
    assert_eq!(
        states,
        [
            ("db", ServiceState::Running),
            ("other", ServiceState::Stopped),
            ("web", ServiceState::Running)
        ]
    );
    // Starting what runs already starts nothing.
    assert_eq!(
        daemon.request(Request::Start {
            names: names(&["db"])
        }),
        Response::Started {
            started: vec![],
            problems: vec![]
        }
    );

    assert_eq!(
        daemon.request(Request::Stop {
            names: names(&["db"])
        }),
        Response::Stopped {
            stopped: names(&["web", "db"])
        }
    );
    assert_eq!(daemon.status("web").state, ServiceState::Stopped);
    let logs = daemon.logs("web");
    assert!(has_line(&logs, "out| web up"), "{logs:?}");
    assert!(
        logs.iter().any(|l| l.contains("nux| started `sh -c")),
        "{logs:?}"
    );
    assert!(has_line(&logs, "nux| stopping (SIGTERM)"), "{logs:?}");
}

#[test]
fn restarting_keeps_running_dependents() {
    let daemon = Daemon::start(
        "restart",
        &[
            ("db", &format!("exec = \"{FOREVER}\"")),
            ("web", &format!("exec = \"{FOREVER}\"\nrequires = [\"db\"]")),
        ],
    );
    daemon.request(Request::Start {
        names: names(&["web"]),
    });
    let old = daemon.status("db").pid;
    assert_eq!(
        daemon.request(Request::Restart {
            names: names(&["db"])
        }),
        Response::Restarted {
            stopped: names(&["web", "db"]),
            started: names(&["db", "web"]),
            problems: vec![]
        }
    );
    assert_ne!(daemon.status("db").pid, old);
    assert_eq!(daemon.status("web").state, ServiceState::Running);
}

#[test]
fn failing_services_restart_then_give_up() {
    let daemon = Daemon::start(
        "failing",
        &[(
            "flaky",
            "exec = \"echo boom >&2; exit 3\"\nrestart_delay = 0.05\nmax_restarts = 2",
        )],
    );
    let Response::Started { started, problems } = daemon.request(Request::Start {
        names: names(&["flaky"]),
    }) else {
        panic!()
    };
    assert_eq!(started, ["flaky"]);
    assert_eq!(
        problems,
        ["`flaky` exited with code 3 right after starting; see `nux svc logs flaky`"]
    );
    let status = daemon.wait_state("flaky", ServiceState::Failed);
    assert_eq!(status.restarts, 2);
    assert_eq!(status.last_exit, Some(Exit::Code(3)));
    assert_eq!(
        status.error.as_deref(),
        Some("exited with code 3; gave up after 2 restarts in a row")
    );
    let logs = daemon.logs("flaky");
    assert_eq!(
        logs.iter().filter(|l| l.ends_with("err| boom")).count(),
        3,
        "{logs:?}"
    );
    assert!(has_line(&logs, "nux| restarting in 0.1s"), "{logs:?}");
}

#[test]
fn services_that_succeed_are_not_restarted_on_failure_policy() {
    let daemon = Daemon::start(
        "oneshot",
        &[("job", "exec = \"echo done\"\nrestart = \"on-failure\"")],
    );
    daemon.request(Request::Start {
        names: names(&["job"]),
    });
    let status = daemon.wait_state("job", ServiceState::Stopped);
    assert_eq!(
        (status.restarts, status.last_exit),
        (0, Some(Exit::Code(0)))
    );
}

#[test]
fn stubborn_services_are_killed() {
    let daemon = Daemon::start(
        "stubborn",
        &[(
            "stubborn",
            &format!("exec = \"trap '' TERM; echo ready; {FOREVER}\"\nstop_timeout = 0.3"),
        )],
    );
    daemon.request(Request::Start {
        names: names(&["stubborn"]),
    });
    daemon.wait("the trap", || {
        has_line(&daemon.logs("stubborn"), "out| ready")
    });
    let start = Instant::now();
    assert_eq!(
        daemon.request(Request::Stop {
            names: names(&["stubborn"])
        }),
        Response::Stopped {
            stopped: names(&["stubborn"])
        }
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    let status = daemon.status("stubborn");
    assert_eq!(status.state, ServiceState::Stopped);
    assert_eq!(status.last_exit, Some(Exit::Signal(9)));
    assert!(has_line(
        &daemon.logs("stubborn"),
        "nux| did not stop within 0.3s; killing it (SIGKILL)"
    ));
}

#[test]
fn problems_are_reported() {
    let daemon = Daemon::start(
        "problems",
        &[
            ("missing", "exec = [\"/nonexistent/program\"]"),
            (
                "needs",
                &format!("exec = \"{FOREVER}\"\nrequires = [\"missing\"]"),
            ),
            (
                "orphan",
                &format!("exec = \"{FOREVER}\"\nrequires = [\"ghost\"]"),
            ),
            (
                "nodir",
                &format!("exec = \"{FOREVER}\"\ndir = \"/nonexistent/dir\""),
            ),
            ("broken", "exec = 42"),
        ],
    );
    assert_eq!(
        daemon.request(Request::Start {
            names: names(&["nope"])
        }),
        Response::Error {
            message: "no service named `nope`".into()
        }
    );
    let Response::Started { started, problems } = daemon.request(Request::Start {
        names: names(&["needs"]),
    }) else {
        panic!()
    };
    assert!(started.is_empty());
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems[0].starts_with("cannot start `missing`: cannot run `/nonexistent/program`: "));
    assert_eq!(
        problems[1],
        "`needs` was not started: it requires `missing`"
    );
    assert_eq!(daemon.status("missing").state, ServiceState::Failed);

    assert_eq!(
        daemon.request(Request::Start {
            names: names(&["orphan"])
        }),
        Response::Started {
            started: vec![],
            problems: vec!["`orphan` requires `ghost`, which is not defined".into()]
        }
    );
    assert_eq!(
        daemon.request(Request::Start {
            names: names(&["nodir"])
        }),
        Response::Started {
            started: vec![],
            problems: vec![
                "cannot start `nodir`: directory `/nonexistent/dir` does not exist".into()
            ]
        }
    );
    let Response::Services { errors, .. } = daemon.request(Request::List) else {
        panic!()
    };
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("broken.toml"), "{errors:?}");
}

#[test]
fn reload_adds_changes_and_removes() {
    let daemon = Daemon::start("reload", &[("a", &format!("exec = \"{FOREVER}\""))]);
    daemon.request(Request::Start {
        names: names(&["a"]),
    });

    daemon.define("a", &format!("exec = \"echo v2; {FOREVER}\""));
    daemon.define("b", &format!("exec = \"{FOREVER}\""));
    daemon.define("c", &format!("exec = \"{FOREVER}\"\nautostart = true"));
    let Response::Reloaded(report) = daemon.request(Request::Reload) else {
        panic!()
    };
    assert_eq!(report.added, ["b", "c"]);
    assert_eq!(report.changed, ["a"]);
    assert_eq!(report.started, ["c"]);
    assert!(report.removed.is_empty() && report.errors.is_empty());
    // `a` runs the old definition until restarted.
    assert!(daemon.status("a").outdated);
    daemon.request(Request::Restart {
        names: names(&["a"]),
    });
    let a = daemon.status("a");
    assert!(!a.outdated);
    assert_eq!(a.command, format!("sh -c 'echo v2; {FOREVER}'"));

    // Removed while running: kept until stopped.
    std::fs::remove_file(daemon.paths.services_dir().join("a.toml")).unwrap();
    std::fs::remove_file(daemon.paths.services_dir().join("b.toml")).unwrap();
    let Response::Reloaded(report) = daemon.request(Request::Reload) else {
        panic!()
    };
    assert_eq!(report.removed, ["a", "b"]);
    assert!(daemon.status("a").removed);
    assert!(matches!(
        daemon.request(Request::Status { name: "b".into() }),
        Response::Error { .. }
    ));
    assert!(matches!(
        daemon.request(Request::Start { names: names(&["a"]) }),
        Response::Error { message } if message == "`a` is no longer defined; it cannot start again"
    ));
    daemon.request(Request::Stop {
        names: names(&["a"]),
    });
    assert!(matches!(
        daemon.request(Request::Status { name: "a".into() }),
        Response::Error { .. }
    ));
    // Its logs stay readable.
    assert!(!daemon.logs("a").is_empty());
}

#[test]
fn autostart_services_start_with_the_daemon_and_stop_with_it() {
    let daemon = Daemon::start(
        "lifecycle",
        &[
            ("base", &format!("exec = \"{FOREVER}\"")),
            (
                "app",
                &format!("exec = \"{FOREVER}\"\nrequires = [\"base\"]\nautostart = true"),
            ),
        ],
    );
    daemon.wait_state("app", ServiceState::Running);
    assert_eq!(daemon.status("base").state, ServiceState::Running);
    let Response::Pong { protocol, .. } = daemon.request(Request::Ping) else {
        panic!()
    };
    assert_eq!(protocol, nux_serviced_proto::PROTOCOL_VERSION);
    let Response::Info(info) = daemon.request(Request::Info) else {
        panic!()
    };
    assert_eq!(info.services_dir, daemon.paths.services_dir());

    let socket = daemon.paths.socket.clone();
    assert_eq!(
        daemon.shutdown(),
        Response::ShuttingDown {
            stopped: names(&["app", "base"])
        }
    );
    assert!(!socket.exists());
}

#[test]
fn a_second_daemon_refuses_to_start() {
    let daemon = Daemon::start("twice", &[]);
    let error = nuxserviced::run(daemon.paths.clone()).unwrap_err();
    assert!(
        error.starts_with("nux-serviced is already running"),
        "{error}"
    );
}

#[test]
fn logs_can_be_followed() {
    let daemon = Daemon::start(
        "follow",
        &[(
            "ticker",
            "exec = \"while true; do echo tick; sleep 0.05; done\"",
        )],
    );
    daemon.request(Request::Start {
        names: names(&["ticker"]),
    });
    let mut client = Client::connect(&daemon.paths.socket).unwrap();
    client
        .send(&Request::Logs {
            name: "ticker".into(),
            lines: 0,
            follow: true,
        })
        .unwrap();
    for _ in 0..3 {
        match client.receive().unwrap() {
            Some(Response::Log { line }) => assert!(line.ends_with("out| tick"), "{line}"),
            other => panic!("unexpected {other:?}"),
        }
    }
}
