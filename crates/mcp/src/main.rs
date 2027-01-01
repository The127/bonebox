//! The helper that Claude Code and other AI tools start. It speaks the Model Context
//! Protocol on its standard input and output, and passes every request on to the open app.
//!
//! It also runs while the app is closed, because most AI tools don't start it again.

use std::path::PathBuf;
use std::time::SystemTime;

use bonebox_remote::{Reply, Request, ask, socket};
use bonebox_studio::Change;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::transport::stdio;
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

/// Tests connect to an app of their own.
const SOCKET_VARIABLE: &str = "BONEBOX_SOCKET";

/// An AI tool keeps the list of tools from when it started the helper.
const UPDATED: &str = "Bonebox was updated, but this connection is from before the update, so \
    new tools are missing. Tell the person to connect Bonebox again. In Claude Code, that's \
    /mcp.";

struct Helper {
    socket: PathBuf,
    program: Program,
}

/// The file that this helper was started from. An update replaces it.
struct Program {
    path: Option<PathBuf>,
    written: Option<SystemTime>,
}

impl Program {
    fn running() -> Self {
        let path = std::env::current_exe().ok();
        let written = path.as_ref().and_then(written_at);
        Self { path, written }
    }

    /// While an update is going on, the file can be missing for a moment.
    fn was_updated(&self) -> bool {
        let now = self.path.as_ref().and_then(written_at);
        now.is_some() && now != self.written
    }
}

fn written_at(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|file| file.modified()).ok()
}

#[derive(Debug, Deserialize, JsonSchema)]
struct EditSong {
    /// The changes, made in this order.
    changes: Vec<Change>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct GetNotes {
    /// The id of the track.
    track: u32,
    /// The first bar. The first bar of the song is 1.
    bar: u32,
    /// How many bars. A section at a time is a good size.
    bars: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct MeasureLoudness {
    /// The first bar. The first bar of the song is 1.
    bar: u32,
    /// How many bars, from 1 to 32. Measure a section, like the chorus.
    bars: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct TakeSnapshot {
    /// What the song is like now, for the person, like "Before the new bass line".
    name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct GetLyrics {
    /// The id of the voice track.
    track: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct RenameSong {
    /// The name that `get_song` showed.
    from: String,
    /// The new name.
    to: String,
}

#[tool_router]
impl Helper {
    #[tool(
        description = "Shows the song that is open in Bonebox: tempo, section markers, and every track \
            with its volume, amp, effects and their knobs, clips with takes, and drum patterns. \
            `active_track` is the track that the person works on, so that's what \"this track\" \
            means. Bars count from 1, and volume, gain and knobs go from 0 to 10. Call it before \
            an edit, and again if the person may have changed something.",
        annotations(title = "Look at the song", read_only_hint = true, open_world_hint = false)
    )]
    async fn get_song(&self) -> CallToolResult {
        self.pass_on(Request::GetSong).await
    }

    #[tool(
        description = "Shows the MIDI notes of one track for some bars. Call it before you write \
            or replace notes, also for the other tracks, so that new notes fit their key, chords \
            and rhythm. `version` is what `write_notes` needs as `from`, for exactly the same \
            bars. `open_strings` are the pitches of a guitar, bass or violin, and nothing below \
            the lowest one can be played on it. A track with recordings can have no notes, \
            because the app doesn't know what was played.",
        annotations(title = "Look at the notes", read_only_hint = true, open_world_hint = false)
    )]
    async fn get_notes(
        &self,
        Parameters(GetNotes { track, bar, bars }): Parameters<GetNotes>,
    ) -> CallToolResult {
        self.pass_on(Request::GetNotes { track, bar, bars }).await
    }

    #[tool(
        description = "Shows the lyrics of a voice track, line by line with the beat where each line \
            starts. Headings like \"[Chorus]\" are lines too. Call it before you write or time \
            lyrics. `version` is what `write_lyrics` needs as `from`. A line without a `beat` is \
            shown where `guesses` says, which comes from the section with the name of its \
            heading. Keep the words as the person wrote them, unless they ask for something \
            else.",
        annotations(title = "Read the lyrics", read_only_hint = true, open_world_hint = false)
    )]
    async fn get_lyrics(
        &self,
        Parameters(GetLyrics { track }): Parameters<GetLyrics>,
    ) -> CallToolResult {
        self.pass_on(Request::GetLyrics { track }).await
    }

    #[tool(
        description = "Measures how loud each track and the whole song are in some bars, with \
            all effects and volumes. Use it when somebody asks about the balance, or to check an \
            edit, because you can't hear the song. `lufs` is how loud people hear it, and 3 more \
            is clearly louder. `peak_db` above 0 means that it distorts. Both are null if it's \
            silent. Numbers don't say if it sounds good, so the person decides. It can take a \
            while, plays nothing, and doesn't work while they record.",
        annotations(
            title = "Measure the loudness",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn measure_loudness(
        &self,
        Parameters(MeasureLoudness { bar, bars }): Parameters<MeasureLoudness>,
    ) -> CallToolResult {
        self.pass_on(Request::MeasureLoudness { bar, bars }).await
    }

    #[tool(
        description = "Measures every section of the song in one call, with the same numbers as \
            `measure_loudness`. Use it for the balance of a whole song, or to see how much \
            louder the chorus is than the verse. It measures 32 bars of a section at most, and \
            it takes longer than a single section.",
        annotations(
            title = "Measure every section",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn measure_sections(&self) -> CallToolResult {
        self.pass_on(Request::MeasureSections).await
    }

    #[tool(
        description = "Saves the open song as a snapshot that the person can go back to in \
            Bonebox, also after they closed it. Take one before a big change, like new parts for \
            a whole song. Small edits don't need one, because undo takes them back.",
        annotations(
            title = "Take a snapshot",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn take_snapshot(
        &self,
        Parameters(TakeSnapshot { name }): Parameters<TakeSnapshot>,
    ) -> CallToolResult {
        self.pass_on(Request::TakeSnapshot { name }).await
    }

    #[tool(
        description = "Gives the open song another name, which is also the name of its folder. \
            Only do this if the person wants it, because undo doesn't take it back. The name gets \
            a number if another song has it already. The answer has the name that it got.",
        annotations(
            title = "Rename the song",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn rename_song(
        &self,
        Parameters(RenameSong { from, to }): Parameters<RenameSong>,
    ) -> CallToolResult {
        self.pass_on(Request::RenameSong { from, to }).await
    }

    #[tool(
        description = "Changes the song that is open in Bonebox, while the person works on it \
            too. All changes of one call are one step to undo, so put what belongs together into \
            one call. If one change isn't possible, none is made and the answer says why. `from` \
            is the value that get_song showed. If the person changed it since then, the edit is \
            refused and their value stays. Don't just try again with the new value, because they \
            may want it that way. One call can turn up volume or gain by at most 2, so let the \
            person listen in between. Nothing can be edited while they record. The answer has the \
            tracks that changed, with the ids of new effects and patterns.",
        annotations(
            title = "Edit the song",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn edit_song(
        &self,
        Parameters(EditSong { changes }): Parameters<EditSong>,
    ) -> CallToolResult {
        self.pass_on(Request::EditSong { changes }).await
    }

    async fn pass_on(&self, request: Request) -> CallToolResult {
        let socket = self.socket.clone();
        let answer = tokio::task::spawn_blocking(move || ask(&socket, &request)).await;
        let mut result = match answer {
            Ok(Ok(Reply::Done { result })) => {
                CallToolResult::success(vec![ContentBlock::text(result.to_string())])
            }
            Ok(Ok(Reply::Refused { reason })) => failed(reason),
            Ok(Err(error)) => failed(error.to_string()),
            Err(error) => failed(error.to_string()),
        };
        if self.program.was_updated() {
            result.content.push(ContentBlock::text(UPDATED));
        }
        result
    }
}

#[expect(clippy::unused_async_trait_impl, reason = "the macro writes these functions")]
#[tool_handler(
    name = "bonebox",
    instructions = "Bonebox is a multitrack recorder for guitar, bass, voice, drums and MIDI. Use \
        these tools when somebody asks about the song that they have open, or wants to change its \
        sound: volume, distortion, amps, effects like reverb, delay, chorus or compressor, drum \
        patterns, takes, section markers, lyrics, tempo, or wants \
        new tracks or MIDI notes, like a bass line, a second voice or another key. They work on the song at the same time and hear \
        every edit at once. You can't hear it, so make small changes, say what you did and ask \
        how it sounds. You can't play, record or open songs. If they don't like an edit, they can \
        undo it in Bonebox."
)]
impl ServerHandler for Helper {}

fn failed(reason: String) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(reason)])
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let socket = std::env::var_os(SOCKET_VARIABLE).map_or_else(socket, PathBuf::from);
    let program = Program::running();
    tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
        Helper { socket, program }.serve(stdio()).await?.waiting().await?;
        Ok(())
    })
}
