//! `nux-serviced`: a service manager in user space.
//!
//! It runs the services defined in service files and in the recipes of
//! installed packages (see [`config`]), starts them in dependency order
//! (see [`graph`]), restarts them when they fail, keeps their logs, and
//! answers clients such as `nux svc` on a Unix socket (see
//! [`nux_serviced_proto`]).

use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::Path;

use tokio::net::UnixListener;
use tokio::signal::unix::{SignalKind, signal};

pub mod config;
pub mod graph;
mod logs;
mod manager;
mod server;

pub use config::Paths;
pub use logs::tail as read_log;

/// Runs the daemon until it is shut down, by a client or by SIGTERM or
/// SIGINT; SIGHUP reloads the definitions. Errors are messages.
pub fn run(paths: Paths) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start: {e}"))?;
    runtime.block_on(daemon(paths))
}

async fn daemon(paths: Paths) -> Result<(), String> {
    let listener = bind(&paths.socket)?;
    let socket = paths.socket.clone();
    let manager = manager::Manager::new(paths);
    let report = manager.boot().await;
    for error in &report.errors {
        eprintln!("nux-serviced: {error}");
    }
    eprintln!(
        "nux-serviced {}: {} services, listening on {}",
        env!("CARGO_PKG_VERSION"),
        report.added.len(),
        socket.display()
    );

    let signals = |kind| signal(kind).map_err(|e| format!("cannot handle signals: {e}"));
    let (mut terminate, mut interrupt, mut hangup) = (
        signals(SignalKind::terminate())?,
        signals(SignalKind::interrupt())?,
        signals(SignalKind::hangup())?,
    );
    let server = tokio::spawn(server::serve(manager.clone(), listener));
    let mut exit = manager.exit_signal();
    loop {
        tokio::select! {
            _ = terminate.recv() => break,
            _ = interrupt.recv() => break,
            _ = hangup.recv() => {
                let report = manager.reload().await;
                for error in &report.errors {
                    eprintln!("nux-serviced: {error}");
                }
            }
            () = server::exited(&mut exit) => {
                server.abort();
                remove_socket(&socket);
                return Ok(());
            }
        }
    }
    eprintln!("nux-serviced: stopping every service");
    manager.shutdown().await;
    server.abort();
    remove_socket(&socket);
    Ok(())
}

/// Listens on `path`, replacing a socket left by a daemon that died.
fn bind(path: &Path) -> Result<UnixListener, String> {
    if let Some(dir) = path.parent()
        && !dir.exists()
    {
        std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)))
            .map_err(|e| format!("cannot create `{}`: {e}", dir.display()))?;
    }
    if let Ok(metadata) = std::fs::symlink_metadata(path) {
        if !metadata.file_type().is_socket() {
            return Err(format!("`{}` exists and is not a socket", path.display()));
        }
        if std::os::unix::net::UnixStream::connect(path).is_ok() {
            return Err(format!(
                "nux-serviced is already running (socket `{}`)",
                path.display()
            ));
        }
        std::fs::remove_file(path)
            .map_err(|e| format!("cannot remove the stale socket `{}`: {e}", path.display()))?;
    }
    let listener = UnixListener::bind(path)
        .map_err(|e| format!("cannot listen on `{}`: {e}", path.display()))?;
    // Only this user may control the daemon.
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("cannot protect `{}`: {e}", path.display()))?;
    Ok(listener)
}

fn remove_socket(path: &Path) {
    let _ = std::fs::remove_file(path);
}
