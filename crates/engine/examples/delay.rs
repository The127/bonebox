//! Runs the engine without a sound for a few seconds and prints the delay and
//! the input levels.

use std::thread::sleep;
use std::time::Duration;

use bonebox_engine::{Engine, EngineError, Input};

fn main() -> Result<(), EngineError> {
    let engine = Engine::start(Input::One, 0.5, 0.0)?;
    println!("{} -> {}", engine.interface_name(), engine.output_name());
    for _ in 0..4 {
        sleep(Duration::from_millis(500));
        println!("{:?} {:?}", engine.delay(), engine.deck().take_levels());
    }
    Ok(())
}
