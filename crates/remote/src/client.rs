use std::fmt;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use crate::{Reply, Request};

const PATIENCE: Duration = Duration::from_secs(30);
/// Older Macs need a while for a long song with many amps.
const PATIENCE_TO_MEASURE: Duration = Duration::from_secs(600);

/// Why there is no answer.
#[derive(Debug)]
pub enum AskError {
    /// The app isn't open, or nobody allowed other programs to use it.
    NotListening,
    /// The connection broke, so the request may have been done or not.
    Broken(io::Error),
}

impl fmt::Display for AskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotListening => f.write_str(
                "Bonebox isn't open, or AI tools aren't allowed. Ask the person to open Bonebox \
                 and to choose \"Allow AI Tools\" in its Bonebox menu.",
            ),
            Self::Broken(error) => write!(
                f,
                "The connection to Bonebox broke ({error}). Look at the song before you try \
                 again, because the edit may have worked."
            ),
        }
    }
}

impl std::error::Error for AskError {}

/// Sends a request to the app and waits for the answer.
///
/// # Errors
///
/// Fails if nobody listens at `socket` or if the connection breaks.
pub fn ask(socket: &Path, request: &Request) -> Result<Reply, AskError> {
    let stream = UnixStream::connect(socket).map_err(|_| AskError::NotListening)?;
    exchange(&stream, request).map_err(AskError::Broken)
}

fn exchange(mut stream: &UnixStream, request: &Request) -> io::Result<Reply> {
    let measures = matches!(request, Request::MeasureLoudness { .. } | Request::MeasureSections);
    stream.set_read_timeout(Some(if measures { PATIENCE_TO_MEASURE } else { PATIENCE }))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut line = serde_json::to_vec(request)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    Ok(serde_json::from_str(&answer)?)
}
