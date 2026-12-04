//! The messages.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Is the daemon alive? Answered by [`Response::Pong`].
    Ping,
    /// About the daemon itself: [`Response::Info`].
    Info,
    /// Every service: [`Response::Services`].
    List,
    /// One service: [`Response::Service`].
    Status { name: String },
    /// Starts services, after the services they require.
    Start { names: Vec<String> },
    /// Stops services, after the running services that require them.
    Stop { names: Vec<String> },
    /// Stops, then starts services, with the dependents that were running.
    Restart { names: Vec<String> },
    /// The last `lines` log lines of a service; with `follow`, new lines
    /// keep coming until the client hangs up.
    Logs {
        name: String,
        lines: usize,
        follow: bool,
    },
    /// Reads service definitions again.
    Reload,
    /// Stops every service, then the daemon.
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Pong {
        version: String,
        protocol: u32,
    },
    Info(DaemonInfo),
    Services {
        services: Vec<ServiceStatus>,
        /// Definitions that could not be loaded, and why.
        errors: Vec<String>,
    },
    Service {
        service: ServiceStatus,
    },
    /// What a start started, in order, dependencies included. `problems`
    /// lists services that exited right after starting.
    Started {
        started: Vec<String>,
        problems: Vec<String>,
    },
    /// What a stop stopped, in order, dependents included.
    Stopped {
        stopped: Vec<String>,
    },
    Restarted {
        stopped: Vec<String>,
        started: Vec<String>,
        problems: Vec<String>,
    },
    Log {
        line: String,
    },
    LogEnd,
    Reloaded(ReloadReport),
    /// Answers [`Request::Shutdown`] once every service is stopped.
    ShuttingDown {
        stopped: Vec<String>,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DaemonInfo {
    pub version: String,
    pub protocol: u32,
    pub pid: u32,
    pub uptime_secs: u64,
    pub socket: PathBuf,
    /// Where hand-written service files are read from.
    pub services_dir: PathBuf,
    /// The Nux workspace, whose environments declare services too.
    pub workspace: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReloadReport {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// Changed definitions; running services keep the old one until they
    /// are restarted.
    pub changed: Vec<String>,
    /// Newly added services started because of `autostart`.
    pub started: Vec<String>,
    /// Definitions that could not be loaded, and other problems.
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceState {
    Stopped,
    Running,
    /// Asked to stop; waiting for the process to exit.
    Stopping,
    /// Exited; restarting after the restart delay.
    Waiting,
    /// Exited unsuccessfully and will not restart by itself.
    Failed,
}

impl ServiceState {
    pub fn as_str(self) -> &'static str {
        match self {
            ServiceState::Stopped => "stopped",
            ServiceState::Running => "running",
            ServiceState::Stopping => "stopping",
            ServiceState::Waiting => "restarting",
            ServiceState::Failed => "failed",
        }
    }

    /// Whether a process is, or is about to be, running.
    pub fn is_active(self) -> bool {
        matches!(
            self,
            ServiceState::Running | ServiceState::Stopping | ServiceState::Waiting
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RestartPolicy {
    Never,
    #[default]
    OnFailure,
    Always,
}

impl RestartPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            RestartPolicy::Never => "never",
            RestartPolicy::OnFailure => "on-failure",
            RestartPolicy::Always => "always",
        }
    }
}

/// Where a service is defined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// A service file.
    File { path: PathBuf },
    /// A `service(...)` in the recipe of a package an environment uses.
    Package {
        package: String,
        version: String,
        environment: String,
    },
}

/// How a process ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exit {
    Code(i32),
    Signal(i32),
}

impl std::fmt::Display for Exit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Exit::Code(code) => write!(f, "exited with code {code}"),
            Exit::Signal(signal) => write!(f, "killed by signal {signal}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub name: String,
    pub description: Option<String>,
    pub origin: Origin,
    pub state: ServiceState,
    pub pid: Option<u32>,
    /// Seconds since the state last changed.
    pub since_secs: Option<u64>,
    /// Automatic restarts since the daemon started.
    pub restarts: u32,
    pub last_exit: Option<Exit>,
    /// Why the service failed or could not start, if it did.
    pub error: Option<String>,
    /// The command line, for display.
    pub command: String,
    pub dir: PathBuf,
    pub requires: Vec<String>,
    pub after: Vec<String>,
    pub autostart: bool,
    pub restart: RestartPolicy,
    /// The definition changed while running: a restart applies it.
    pub outdated: bool,
    /// The definition is gone; the service is removed once it stops.
    pub removed: bool,
}
