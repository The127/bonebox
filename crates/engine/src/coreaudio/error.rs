use std::fmt;

/// Why the guitar can't be played right now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineError {
    /// No USB audio interface with an input is connected.
    NoInterface,
    /// The current output is a Bluetooth device, with this name.
    BluetoothOutput(String),
    /// The devices use a sample format that the engine doesn't read.
    UnsupportedFormat,
    /// macOS refused a step, with its status code.
    System {
        /// What the engine was doing.
        step: &'static str,
        /// The code from Core Audio.
        status: i32,
    },
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoInterface => write!(f, "No audio interface found. Plug it in with USB."),
            Self::BluetoothOutput(name) => write!(
                f,
                "{name} is connected with Bluetooth, which is too slow to play live. \
                 Choose the Mac's speakers or wired headphones as the sound output."
            ),
            Self::UnsupportedFormat => {
                write!(f, "The audio devices use a sample format that isn't supported.")
            }
            Self::System { step, status } => {
                write!(f, "macOS couldn't {step} (Core Audio error {status}).")
            }
        }
    }
}

impl std::error::Error for EngineError {}

pub(super) fn check(step: &'static str, status: i32) -> Result<(), EngineError> {
    if status == 0 { Ok(()) } else { Err(EngineError::System { step, status }) }
}
