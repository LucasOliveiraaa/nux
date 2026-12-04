//! A blocking client, for command-line tools.

use std::io::{self, BufReader};
use std::os::unix::net::UnixStream;
use std::path::Path;

use crate::{Request, Response, read_message, write_message};

pub struct Client {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
}

impl Client {
    /// Connects to the daemon listening on `socket`.
    pub fn connect(socket: &Path) -> io::Result<Self> {
        let writer = UnixStream::connect(socket)?;
        let reader = BufReader::new(writer.try_clone()?);
        Ok(Self { reader, writer })
    }

    /// Sends `request` and reads the first response.
    pub fn request(&mut self, request: &Request) -> io::Result<Response> {
        self.send(request)?;
        self.receive()?.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "nux-serviced closed the connection without answering",
            )
        })
    }

    /// Sends `request` without waiting for an answer.
    pub fn send(&mut self, request: &Request) -> io::Result<()> {
        write_message(&mut self.writer, request)
    }

    /// The next response; `None` once the daemon closed the connection.
    pub fn receive(&mut self) -> io::Result<Option<Response>> {
        read_message(&mut self.reader)
    }
}
