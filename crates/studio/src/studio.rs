use bonebox_engine::{Connection, Engine};

use crate::player::Player;
use crate::{Command, Refused, Socket, Status};

type StartPlayer = fn(&Settings) -> Result<Box<dyn Player>, String>;

/// The app without its window.
pub struct Studio {
    settings: Settings,
    start_player: StartPlayer,
    player: Option<Box<dyn Player>>,
    problem: Option<String>,
}

struct Settings {
    gain: f32,
    volume: f32,
    input: Socket,
}

impl Default for Studio {
    fn default() -> Self {
        Self::new(|settings| {
            let engine =
                Engine::start(settings.input.into(), settings.gain / 10.0, settings.volume / 10.0);
            match engine {
                Ok(engine) => Ok(Box::new(engine)),
                Err(error) => Err(error.to_string()),
            }
        })
    }
}

impl Studio {
    fn new(start_player: StartPlayer) -> Self {
        Self {
            // Quiet, because the first note may go straight into headphones.
            settings: Settings { gain: 5.0, volume: 3.0, input: Socket::One },
            start_player,
            player: None,
            problem: None,
        }
    }

    /// Does what the command says.
    ///
    /// # Errors
    ///
    /// Refuses a value that is out of range, and `Start` if the devices can't
    /// be used. Nothing changes then.
    pub fn execute(&mut self, command: Command) -> Result<(), Refused> {
        match command {
            Command::Start => return self.start(),
            Command::Stop => {
                self.player = None;
                self.problem = None;
            }
            Command::SetGain { value } => {
                self.settings.gain = in_range("Gain", value)?;
                self.tell_player(|player| player.set_gain(value));
            }
            Command::SetVolume { value } => {
                self.settings.volume = in_range("Volume", value)?;
                self.tell_player(|player| player.set_volume(value));
            }
            Command::SetInput { input } => {
                self.settings.input = input;
                self.tell_player(|player| player.set_input(input));
            }
        }
        Ok(())
    }

    /// Tells what the app is doing. This also notices when a device is gone.
    pub fn status(&mut self) -> Status {
        self.stop_if_disconnected();
        Status {
            gain: self.settings.gain,
            volume: self.settings.volume,
            input: self.settings.input,
            playing: self.player.as_ref().map(|player| player.playing()),
            problem: self.problem.clone(),
        }
    }

    fn start(&mut self) -> Result<(), Refused> {
        self.stop_if_disconnected();
        if self.player.is_some() {
            return Ok(());
        }
        match (self.start_player)(&self.settings) {
            Ok(player) => {
                self.player = Some(player);
                self.problem = None;
                Ok(())
            }
            Err(problem) => {
                self.problem = Some(problem.clone());
                Err(Refused(problem))
            }
        }
    }

    fn stop_if_disconnected(&mut self) {
        let problem = match self.player.as_ref().map(|player| player.connection()) {
            None | Some(Connection::Working) => return,
            Some(Connection::DeviceGone) => {
                "An audio device was unplugged. Plug it in and press Play."
            }
            // Going on by itself could be painfully loud in new headphones.
            Some(Connection::OutputChanged) => {
                "The sound output changed. Check the volume and press Play."
            }
        };
        self.player = None;
        self.problem = Some(problem.to_owned());
    }

    fn tell_player(&self, tell: impl Fn(&dyn Player)) {
        if let Some(player) = &self.player {
            tell(&**player);
        }
    }
}

fn in_range(name: &str, value: f32) -> Result<f32, Refused> {
    if (0.0..=10.0).contains(&value) {
        Ok(value)
    } else {
        Err(Refused(format!("{name} goes from 0 to 10, but got {value}.")))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::Playing;

    thread_local! {
        static CONNECTION: Cell<Connection> = const { Cell::new(Connection::Working) };
        static GAIN: Cell<f32> = const { Cell::new(0.0) };
    }

    struct FakePlayer;

    impl Player for FakePlayer {
        fn set_gain(&self, value: f32) {
            GAIN.set(value);
        }
        fn set_volume(&self, _value: f32) {}
        fn set_input(&self, _input: Socket) {}
        fn connection(&self) -> Connection {
            CONNECTION.get()
        }
        fn playing(&self) -> Playing {
            Playing {
                interface: "Interface".to_owned(),
                output: "Speakers".to_owned(),
                input_levels: [0.0; 2],
                output_level: 0.0,
                delay: None,
            }
        }
    }

    fn studio() -> Studio {
        CONNECTION.set(Connection::Working);
        Studio::new(|settings| {
            GAIN.set(settings.gain);
            Ok(Box::new(FakePlayer))
        })
    }

    #[test]
    fn plays_after_start_until_stop() {
        // arrange
        let mut studio = studio();

        // act
        studio.execute(Command::Start).unwrap();
        let started = studio.status();
        studio.execute(Command::Stop).unwrap();
        let stopped = studio.status();

        // assert
        assert!(started.playing.is_some());
        assert!(stopped.playing.is_none());
    }

    #[test]
    fn a_setting_made_before_start_is_used() {
        // arrange
        let mut studio = studio();

        // act
        studio.execute(Command::SetGain { value: 8.0 }).unwrap();
        studio.execute(Command::Start).unwrap();

        // assert
        assert_eq!(GAIN.get(), 8.0);
    }

    #[test]
    fn a_setting_made_while_playing_is_heard() {
        // arrange
        let mut studio = studio();
        studio.execute(Command::Start).unwrap();

        // act
        studio.execute(Command::SetGain { value: 2.0 }).unwrap();

        // assert
        assert_eq!(GAIN.get(), 2.0);
        assert_eq!(studio.status().gain, 2.0);
    }

    #[test]
    fn refuses_a_value_out_of_range_and_keeps_the_old_one() {
        // arrange
        let mut studio = studio();

        // act
        let too_much = studio.execute(Command::SetVolume { value: 11.0 });
        let no_number = studio.execute(Command::SetVolume { value: f32::NAN });

        // assert
        assert_eq!(too_much, Err(Refused("Volume goes from 0 to 10, but got 11.".to_owned())));
        assert!(no_number.is_err());
        assert_eq!(studio.status().volume, 3.0);
    }

    #[test]
    fn a_failed_start_says_why() {
        // arrange
        let mut studio = Studio::new(|_| Err("No audio interface found.".to_owned()));

        // act
        let result = studio.execute(Command::Start);

        // assert
        assert_eq!(result, Err(Refused("No audio interface found.".to_owned())));
        assert_eq!(studio.status().problem.as_deref(), Some("No audio interface found."));
    }

    #[test]
    fn stops_when_the_connection_is_lost() {
        for lost in [Connection::DeviceGone, Connection::OutputChanged] {
            // arrange
            let mut studio = studio();
            studio.execute(Command::Start).unwrap();

            // act
            CONNECTION.set(lost);
            let status = studio.status();

            // assert
            assert!(status.playing.is_none(), "{lost:?}");
            assert!(status.problem.is_some(), "{lost:?}");
        }
    }

    #[test]
    fn commands_are_read_from_json() {
        // arrange
        let read = serde_json::from_str::<Command>;

        // act
        let input = read(r#"{"command": "set_input", "input": "two"}"#);
        let unknown = read(r#"{"command": "explode"}"#);

        // assert
        assert_eq!(input.unwrap(), Command::SetInput { input: Socket::Two });
        assert!(unknown.is_err());
    }
}
