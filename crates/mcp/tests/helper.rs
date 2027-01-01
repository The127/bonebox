#![expect(clippy::unwrap_used, reason = "a test stops at the first problem")]
//! Starts the real helper and talks to it like an AI tool does.

use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use bonebox_remote::Listener;
use bonebox_studio::Studio;
use serde_json::{Value, json};

const PROGRAM: &str = env!("CARGO_BIN_EXE_bonebox-mcp");

struct Helper {
    process: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    last_id: u64,
}

impl Helper {
    fn start(socket: &Path) -> Self {
        Self::start_program(Path::new(PROGRAM), socket)
    }

    fn start_program(program: &Path, socket: &Path) -> Self {
        let mut process = Command::new(program)
            .env("BONEBOX_SOCKET", socket)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = process.stdin.take();
        let output = BufReader::new(process.stdout.take().unwrap());
        Self { process, input, output, last_id: 0 }
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input.as_mut().unwrap(), "{message}").unwrap();
    }

    fn ask(&mut self, method: &str, mut params: Value, is_modern: bool) -> Value {
        if is_modern {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
                "io.modelcontextprotocol/clientCapabilities": {}
            });
        }
        self.last_id += 1;
        let id = self.last_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(answer["id"], id, "{answer}");
        assert!(answer.get("error").is_none(), "{answer}");
        answer["result"].clone()
    }

    fn shake_hands(&mut self) -> Value {
        let params = json!({
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "test", "version": "1"}
        });
        let result = self.ask("initialize", params, false);
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        result
    }

    /// Returns the text of the answer, and whether it's an error.
    fn call(&mut self, tool: &str, arguments: &Value) -> (String, bool) {
        let params = json!({"name": tool, "arguments": arguments});
        let result = self.ask("tools/call", params, true);
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        (text, result["isError"] == true)
    }

    fn song(&mut self) -> Value {
        serde_json::from_str(&self.call("get_song", &json!({})).0).unwrap()
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

struct App {
    folder: tempfile::TempDir,
    _listener: Listener,
}

impl App {
    fn open() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let studio = Studio::open(folder.path().join("songs")).unwrap();
        let studio = Arc::new(Mutex::new(Some(studio)));
        let listener = Listener::start(&folder.path().join("ai.sock"), studio).unwrap();
        Self { folder, _listener: listener }
    }

    fn helper(&self) -> Helper {
        Helper::start(&self.folder.path().join("ai.sock"))
    }
}

#[test]
fn an_ai_adds_an_effect_and_turns_its_knob() {
    // arrange
    let app = App::open();
    let mut helper = app.helper();
    let track = helper.song()["active_track"].clone();

    // act
    let add = json!({"change": "add_effect", "track": track, "kind": "reverb"});
    let (added, _) = helper.call("edit_song", &json!({"changes": [add]}));
    let added: Value = serde_json::from_str(&added).unwrap();
    let reverb = &added["changed_tracks"][0]["effects"][1];
    let (effect, from) = (reverb["id"].clone(), reverb["knobs"]["mix"].clone());
    let turn = json!({
        "change": "set_knob", "track": track, "effect": effect, "knob": "mix",
        "from": from, "to": 6
    });
    let (answer, is_error) = helper.call("edit_song", &json!({"changes": [turn]}));

    // assert
    assert!(!is_error, "{answer}");
    assert_eq!(helper.song()["tracks"][0]["effects"][1]["knobs"]["mix"], 6.0);
}

#[test]
fn an_ai_adds_a_track_and_replaces_its_notes() {
    // arrange
    let app = App::open();
    let mut helper = app.helper();
    let add = json!({
        "change": "add_track", "instrument": "bass", "name": "Low end",
        "notes": [{"beat": 0, "length": 1, "pitch": 28}]
    });
    let (added, _) = helper.call("edit_song", &json!({"changes": [add]}));
    let added: Value = serde_json::from_str(&added).unwrap();
    let track = added["changed_tracks"][0]["id"].clone();
    let bars = json!({"track": track, "bar": 1, "bars": 1});
    let seen: Value = serde_json::from_str(&helper.call("get_notes", &bars).0).unwrap();

    // act
    let write = json!({
        "change": "write_notes", "track": track, "bar": 1, "bars": 1, "from": seen["version"],
        "notes": [{"beat": 2, "length": 0.5, "pitch": 33, "strength": 0.9}]
    });
    let (answer, is_error) = helper.call("edit_song", &json!({"changes": [write]}));

    // assert
    assert!(!is_error, "{answer}");
    let now: Value = serde_json::from_str(&helper.call("get_notes", &bars).0).unwrap();
    assert_eq!(seen["notes"][0]["pitch"], 28);
    assert_eq!(now["notes"], json!([{"beat": 2.0, "length": 0.5, "pitch": 33, "strength": 0.9}]));
}

#[test]
fn an_ai_renames_the_song() {
    // arrange
    let app = App::open();
    let mut helper = app.helper();

    // act
    let names = json!({"from": "Song 1", "to": "Bone Choir"});
    let (answer, is_error) = helper.call("rename_song", &names);

    // assert
    assert!(!is_error, "{answer}");
    assert_eq!(helper.song()["song"], "Bone Choir");
}

#[test]
fn an_ai_measures_every_section_at_once() {
    // arrange
    let app = App::open();
    let mut helper = app.helper();
    let drums = json!({"change": "add_track", "instrument": "drums"});
    let marker = json!({"change": "add_section_marker", "bar": 3, "name": "Chorus"});
    helper.call("edit_song", &json!({"changes": [drums, marker]}));

    // act
    let (answer, is_error) = helper.call("measure_sections", &json!({}));

    // assert
    assert!(!is_error, "{answer}");
    let sections: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!((&sections[0]["bar"], &sections[1]["name"]), (&json!(1), &json!("Chorus")));
    assert!(sections[1]["song"]["lufs"].as_f64().unwrap() < 0.0, "{answer}");
}

#[test]
fn an_ai_writes_and_times_the_lyrics() {
    // arrange
    let app = App::open();
    let mut helper = app.helper();
    let add = json!({"change": "add_track", "instrument": "voice"});
    let (added, _) = helper.call("edit_song", &json!({"changes": [add]}));
    let added: Value = serde_json::from_str(&added).unwrap();
    let voice = json!({"track": added["changed_tracks"][0]["id"]});
    let seen: Value = serde_json::from_str(&helper.call("get_lyrics", &voice).0).unwrap();

    // act
    let lines = json!([{"text": "[Chorus]"}, {"text": "leave the light on", "beat": 16.5}]);
    let write = json!({
        "change": "write_lyrics", "track": voice["track"], "from": seen["version"], "lines": lines
    });
    let (answer, is_error) = helper.call("edit_song", &json!({"changes": [write]}));

    // assert
    assert!(!is_error, "{answer}");
    let now: Value = serde_json::from_str(&helper.call("get_lyrics", &voice).0).unwrap();
    assert_eq!(now["lines"], lines);
}

#[test]
fn a_refused_edit_is_an_error_that_the_ai_can_read() {
    // arrange
    let app = App::open();
    let mut helper = app.helper();

    // act
    let change = json!({"change": "set_tempo", "from": 77, "to": 90});
    let (answer, is_error) = helper.call("edit_song", &json!({"changes": [change]}));

    // assert
    assert!(is_error && answer.contains("The tempo is 120 now"), "{answer}");
}

#[test]
fn a_closed_app_is_an_error_and_the_helper_keeps_running() {
    // arrange
    let folder = tempfile::tempdir().unwrap();
    let mut helper = Helper::start(&folder.path().join("nobody.sock"));

    // act
    let first = helper.call("get_song", &json!({}));
    let second = helper.call("get_song", &json!({}));

    // assert
    assert!(first.1 && first.0.contains("Allow AI Tools"), "{first:?}");
    assert_eq!(first, second);
}

#[test]
fn an_older_ai_tool_can_connect_too() {
    // arrange
    let app = App::open();
    let mut helper = app.helper();

    // act
    let hello = helper.shake_hands();
    let tools = helper.ask("tools/list", json!({}), false);

    // assert
    assert!(hello["instructions"].as_str().unwrap().contains("multitrack recorder"));
    assert_eq!(tools["tools"].as_array().unwrap().len(), 8);
}

#[test]
fn claude_code_shows_every_description_in_full() {
    // arrange
    let app = App::open();
    let mut helper = app.helper();

    // act
    let hello = helper.ask("server/discover", json!({}), true);
    let tools = helper.ask("tools/list", json!({}), true);

    // assert
    let most = 4096;
    assert!(hello["instructions"].as_str().unwrap().len() < most);
    for tool in tools["tools"].as_array().unwrap() {
        assert!(tool["description"].as_str().unwrap().len() < most, "{tool}");
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
    }
}

#[test]
fn a_helper_from_before_an_update_says_so_in_every_answer() {
    // arrange
    let app = App::open();
    let program = app.folder.path().join("bonebox-mcp");
    std::fs::copy(PROGRAM, &program).unwrap();
    let mut helper = Helper::start_program(&program, &app.folder.path().join("ai.sock"));
    let get_song = json!({"name": "get_song", "arguments": {}});
    let before = helper.ask("tools/call", get_song.clone(), true);

    // act
    let update = app.folder.path().join("update");
    std::fs::copy(PROGRAM, &update).unwrap();
    let later = SystemTime::now() + Duration::from_secs(60);
    File::options().write(true).open(&update).unwrap().set_modified(later).unwrap();
    std::fs::rename(&update, &program).unwrap();
    let after = helper.ask("tools/call", get_song, true);

    // assert
    assert_eq!(before["content"].as_array().unwrap().len(), 1);
    assert_eq!(after["content"][0], before["content"][0], "the answer itself stays the same");
    assert!(after["content"][1]["text"].as_str().unwrap().contains("was updated"), "{after}");
}

#[test]
fn the_helper_ends_with_the_ai_tool() {
    // arrange
    let app = App::open();
    let mut helper = app.helper();
    helper.song();

    // act
    helper.input = None;
    let status = helper.process.wait().unwrap();

    // assert
    assert!(status.success());
}
