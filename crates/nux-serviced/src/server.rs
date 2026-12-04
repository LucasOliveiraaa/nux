//! The socket: one task per connection, one request at a time.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use nux_serviced_proto::{PROTOCOL_VERSION, Request, Response};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::broadcast::error::RecvError;

use crate::logs;
use crate::manager::Manager;

/// Serves clients until the daemon is asked to exit.
pub async fn serve(manager: Arc<Manager>, listener: UnixListener) {
    let mut exit = manager.exit_signal();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    let manager = Arc::clone(&manager);
                    tokio::spawn(async move {
                        let (reader, writer) = stream.into_split();
                        // A client hanging up is not the daemon's problem.
                        let _ = connection(&manager, BufReader::new(reader), writer).await;
                    });
                }
                Err(e) => {
                    eprintln!("nux-serviced: cannot accept a connection: {e}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
            () = exited(&mut exit) => return,
        }
    }
}

/// Resolves once the daemon is asked to exit.
pub(crate) async fn exited(exit: &mut tokio::sync::watch::Receiver<bool>) {
    let _ = exit.wait_for(|exit| *exit).await;
}

async fn connection(
    manager: &Arc<Manager>,
    mut reader: BufReader<OwnedReadHalf>,
    mut writer: OwnedWriteHalf,
) -> io::Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let request = match serde_json::from_str::<Request>(&line) {
            Ok(request) => request,
            Err(e) => {
                let message = format!("invalid request: {e}");
                send(&mut writer, &Response::Error { message }).await?;
                continue;
            }
        };
        match request {
            Request::Logs {
                name,
                lines,
                follow,
            } => {
                send_logs(manager, &name, lines, follow, &mut reader, &mut writer).await?;
                if follow {
                    return Ok(());
                }
            }
            Request::Shutdown => {
                let stopped = manager.shutdown().await;
                let sent = send(&mut writer, &Response::ShuttingDown { stopped }).await;
                manager.request_exit();
                return sent;
            }
            request => {
                let response = handle(manager, request).await;
                send(&mut writer, &response).await?;
            }
        }
    }
}

async fn handle(manager: &Arc<Manager>, request: Request) -> Response {
    let error = |message| Response::Error { message };
    match request {
        Request::Ping => Response::Pong {
            version: env!("CARGO_PKG_VERSION").to_string(),
            protocol: PROTOCOL_VERSION,
        },
        Request::Info => Response::Info(manager.info()),
        Request::List => {
            let (services, errors) = manager.list();
            Response::Services { services, errors }
        }
        Request::Status { name } => match manager.status(&name) {
            Ok(service) => Response::Service { service },
            Err(message) => error(message),
        },
        Request::Start { names } => match manager.start(&names).await {
            Ok((started, problems)) => Response::Started { started, problems },
            Err(message) => error(message),
        },
        Request::Stop { names } => match manager.stop(&names).await {
            Ok(stopped) => Response::Stopped { stopped },
            Err(message) => error(message),
        },
        Request::Restart { names } => match manager.restart(&names).await {
            Ok((stopped, started, problems)) => Response::Restarted {
                stopped,
                started,
                problems,
            },
            Err(message) => error(message),
        },
        Request::Reload => Response::Reloaded(manager.reload().await),
        Request::Logs { .. } | Request::Shutdown => unreachable!("handled by `connection`"),
    }
}

/// The last `lines` lines of the log of `name`; with `follow`, new lines
/// until the client hangs up or the service is gone.
async fn send_logs(
    manager: &Arc<Manager>,
    name: &str,
    lines: usize,
    follow: bool,
    reader: &mut BufReader<OwnedReadHalf>,
    writer: &mut OwnedWriteHalf,
) -> io::Result<()> {
    // Subscribed before reading the file, so that no line falls in between.
    let (path, live) = match manager.log_source(name) {
        Ok(source) => source,
        Err(message) => return send(writer, &Response::Error { message }).await,
    };
    for line in logs::tail(&path, lines) {
        send(writer, &Response::Log { line }).await?;
    }
    let (true, Some(mut live)) = (follow, live) else {
        return send(writer, &Response::LogEnd).await;
    };
    let mut ignored = String::new();
    loop {
        tokio::select! {
            line = live.recv() => match line {
                Ok(line) => send(writer, &Response::Log { line }).await?,
                Err(RecvError::Lagged(skipped)) => {
                    let line = format!("[{skipped} lines skipped]");
                    send(writer, &Response::Log { line }).await?;
                }
                Err(RecvError::Closed) => return send(writer, &Response::LogEnd).await,
            },
            read = reader.read_line(&mut ignored) => match read {
                Ok(0) | Err(_) => return Ok(()),
                Ok(_) => ignored.clear(),
            },
        }
    }
}

async fn send(writer: &mut OwnedWriteHalf, response: &Response) -> io::Result<()> {
    let mut line = serde_json::to_vec(response).map_err(io::Error::other)?;
    line.push(b'\n');
    writer.write_all(&line).await?;
    writer.flush().await
}
