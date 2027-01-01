//! Runs the engine without a sound for a few seconds and prints the delay and
//! the input levels. A sample rate behind it is the one of the song.

use std::thread::sleep;
use std::time::Duration;

use bonebox_engine::{Engine, EngineError};

fn main() -> Result<(), EngineError> {
    let engine = Engine::start(std::env::args().nth(1).and_then(|rate| rate.parse().ok()))?;
    println!(
        "{} -> {} at {} Hz",
        engine.interface_name().unwrap_or("no audio interface"),
        engine.output_name(),
        engine.deck().sample_rate()
    );
    for _ in 0..4 {
        sleep(Duration::from_millis(500));
        println!("{:?} {:?}", engine.delay(), engine.deck().take_levels());
    }
    Ok(())
}
