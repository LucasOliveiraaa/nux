//! The protocol between `nux-serviced` and its clients such as `nux svc`:
//! JSON messages, one per line, over a Unix socket.
//!
//! A client sends a [`Request`] and reads one [`Response`], except for
//! [`Request::Logs`], answered by [`Response::Log`] messages ending with
//! [`Response::LogEnd`] (or, when following, until the client hangs up).
//! A connection can carry any number of requests, one after the other.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

mod client;
mod proto;

pub use client::Client;
pub use proto::*;

/// Bumped whenever messages change incompatibly.
pub const PROTOCOL_VERSION: u32 = 1;

/// Where the daemon listens: `$NUX_SERVICED_SOCKET`, otherwise
/// `$XDG_RUNTIME_DIR/nux-serviced.sock`, otherwise
/// `/tmp/nux-serviced-<uid>/serviced.sock`.
pub fn socket_path() -> PathBuf {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
    if let Some(path) = var("NUX_SERVICED_SOCKET") {
        return PathBuf::from(path);
    }
    if let Some(dir) = var("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir).join("nux-serviced.sock");
    }
    // SAFETY: getuid cannot fail and has no preconditions.
    let uid = unsafe { libc::getuid() };
    std::env::temp_dir()
        .join(format!("nux-serviced-{uid}"))
        .join("serviced.sock")
}

/// Writes `message` as one line of JSON.
pub fn write_message<T: serde::Serialize>(out: &mut impl Write, message: &T) -> io::Result<()> {
    let mut line = serde_json::to_vec(message).map_err(io::Error::other)?;
    line.push(b'\n');
    out.write_all(&line)?;
    out.flush()
}

/// Reads one line of JSON; `None` at the end of the stream.
pub fn read_message<T: serde::de::DeserializeOwned>(
    input: &mut impl BufRead,
) -> io::Result<Option<T>> {
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    serde_json::from_str(&line)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_round_trip_as_lines() {
        let requests = [
            Request::Ping,
            Request::Start {
                names: vec!["a".into(), "b".into()],
            },
            Request::Logs {
                name: "a".into(),
                lines: 10,
                follow: true,
            },
        ];
        let mut buffer = Vec::new();
        for request in &requests {
            write_message(&mut buffer, request).unwrap();
        }
        assert_eq!(buffer.iter().filter(|b| **b == b'\n').count(), 3);
        let mut input = buffer.as_slice();
        for request in &requests {
            assert_eq!(
                read_message::<Request>(&mut input).unwrap().as_ref(),
                Some(request)
            );
        }
        assert_eq!(read_message::<Request>(&mut input).unwrap(), None);
    }

    #[test]
    fn requests_are_readable_json() {
        let text = serde_json::to_string(&Request::Stop {
            names: vec!["web".into()],
        })
        .unwrap();
        assert_eq!(text, r#"{"type":"stop","names":["web"]}"#);
    }
}
