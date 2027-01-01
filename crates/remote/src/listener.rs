use std::fs::{self, DirBuilder, Permissions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use bonebox_studio::{
    Change, Command, MeasuredSection, Measurement, Overview, Refused, SectionLoudness, Studio,
};
use serde::Serialize;

use crate::{Edited, Reply, Request, SharedStudio};

/// A program that connects has to say what it wants within this time.
const PATIENCE: Duration = Duration::from_secs(5);
/// An edit with hundreds of changes is much smaller.
const LONGEST_REQUEST: u64 = 1 << 20;
const PAUSE_AFTER_ERROR: Duration = Duration::from_millis(100);

/// Answers programs until it's dropped.
#[derive(Debug)]
pub struct Listener {
    socket: PathBuf,
    is_open: Arc<AtomicBool>,
}

impl Listener {
    /// Starts to answer at `socket`.
    ///
    /// # Errors
    ///
    /// Fails if another app listens there already, or if the socket can't be made.
    pub fn start(socket: &Path, studio: SharedStudio) -> io::Result<Self> {
        if let Some(folder) = socket.parent() {
            // Only you can look inside, so nobody else can connect.
            DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        }
        remove_old(socket)?;
        let listener = UnixListener::bind(socket)?;
        fs::set_permissions(socket, Permissions::from_mode(0o600))?;
        let is_open = Arc::new(AtomicBool::new(true));
        let started = Self { socket: socket.to_owned(), is_open: Arc::clone(&is_open) };
        thread::Builder::new()
            .name("ai tools".to_owned())
            .spawn(move || accept(&listener, &is_open, &studio))?;
        Ok(started)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.is_open.store(false, Ordering::SeqCst);
        // This wakes the thread up, which then sees that it's over.
        let _ = UnixStream::connect(&self.socket);
        let _ = fs::remove_file(&self.socket);
    }
}

/// After a crash the socket is still there, but nobody answers.
fn remove_old(socket: &Path) -> io::Result<()> {
    let Ok(found) = fs::symlink_metadata(socket) else { return Ok(()) };
    if !found.file_type().is_socket() || UnixStream::connect(socket).is_ok() {
        return Err(io::Error::new(io::ErrorKind::AddrInUse, "another Bonebox is open"));
    }
    fs::remove_file(socket)
}

fn accept(listener: &UnixListener, is_open: &Arc<AtomicBool>, studio: &SharedStudio) {
    for stream in listener.incoming() {
        if !is_open.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else {
            thread::sleep(PAUSE_AFTER_ERROR);
            continue;
        };
        let (is_open, studio) = (Arc::clone(is_open), Arc::clone(studio));
        // A program that says nothing must not block the others.
        let _ = thread::Builder::new().spawn(move || {
            // If the program is gone, nobody is left to tell.
            let _ = answer(&stream, &is_open, &studio);
        });
    }
}

fn answer(mut stream: &UnixStream, is_open: &AtomicBool, studio: &SharedStudio) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut line = String::new();
    BufReader::new(stream.take(LONGEST_REQUEST)).read_line(&mut line)?;
    let reply = match serde_json::from_str::<Request>(&line) {
        Ok(Request::MeasureLoudness { bar, bars }) => {
            let prepare = |studio: &mut Studio| studio.measurement(bar, bars);
            measure(is_open, studio, prepare, Measurement::run)
        }
        Ok(Request::MeasureSections) => {
            measure(is_open, studio, Studio::section_measurements, measure_sections)
        }
        Ok(request) => with_studio(is_open, studio, |studio| reply_to(request, studio)),
        Err(error) => refused(format!("Bonebox doesn't understand this: {error}")),
    };
    let mut line = serde_json::to_vec(&reply)?;
    line.push(b'\n');
    stream.write_all(&line)
}

fn with_studio(
    is_open: &AtomicBool,
    studio: &SharedStudio,
    reply: impl FnOnce(&mut Studio) -> Reply,
) -> Reply {
    let mut studio = studio.lock().unwrap_or_else(PoisonError::into_inner);
    match studio.as_mut().filter(|_| is_open.load(Ordering::SeqCst)) {
        Some(studio) => reply(studio),
        None => refused("Bonebox doesn't allow AI tools any more."),
    }
}

/// The window needs the studio 30 times a second, so it's only locked for the preparation.
fn measure<Prepared, Measured: Serialize>(
    is_open: &AtomicBool,
    studio: &SharedStudio,
    prepare: impl FnOnce(&mut Studio) -> Result<Prepared, Refused>,
    run: impl FnOnce(Prepared) -> Result<Measured, Refused>,
) -> Reply {
    // Several at once would take too much from the sound of the app.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let mut prepared = None;
    let refusal = with_studio(is_open, studio, |studio| match prepare(studio) {
        Ok(ready) => {
            prepared = Some(ready);
            done(&())
        }
        Err(reason) => refused(reason.to_string()),
    });
    match prepared.map(run) {
        Some(Ok(loudness)) => done(&loudness),
        Some(Err(reason)) => refused(reason.to_string()),
        None => refusal,
    }
}

fn measure_sections(
    sections: Vec<(MeasuredSection, Measurement)>,
) -> Result<Vec<SectionLoudness>, Refused> {
    let measured = sections.into_iter().map(|(section, measurement)| {
        Ok(SectionLoudness { section, loudness: measurement.run()? })
    });
    measured.collect()
}

fn reply_to(request: Request, studio: &mut Studio) -> Reply {
    match request {
        Request::GetSong => done(&studio.overview()),
        Request::GetLyrics { track } => match studio.lyrics(track) {
            Ok(lyrics) => done(&lyrics),
            Err(reason) => refused(reason.to_string()),
        },
        Request::MeasureLoudness { .. } | Request::MeasureSections => {
            refused("This is measured without the studio.")
        }
        Request::GetNotes { track, bar, bars } => match studio.notes_in(track, bar, bars) {
            Ok(notes) => done(&notes),
            Err(reason) => refused(reason.to_string()),
        },
        Request::TakeSnapshot { name } => match studio.take_named_snapshot(&name) {
            Ok(name) => done(&format!("Saved as \"{name}\".")),
            Err(reason) => refused(reason.to_string()),
        },
        Request::RenameSong { from, to } => match studio.rename_song_for_ai(&from, &to) {
            Ok(name) => done(&format!("The song is called \"{name}\" now.")),
            Err(reason) => refused(reason.to_string()),
        },
        Request::EditSong { changes } => {
            let before = studio.overview();
            let with_new_notes: Vec<u32> =
                changes.iter().flat_map(Change::tracks_with_new_notes).collect();
            match studio.execute(Command::EditSong { changes }) {
                Ok(()) => done(&edited(&before, studio.overview(), &with_new_notes)),
                Err(reason) => refused(reason.to_string()),
            }
        }
    }
}

fn edited(before: &Overview, now: Overview, with_new_notes: &[u32]) -> Edited {
    let changed = now
        .tracks
        .into_iter()
        .filter(|track| with_new_notes.contains(&track.id) || !before.tracks.contains(track));
    let section_markers =
        (now.section_markers != before.section_markers).then_some(now.section_markers);
    Edited { tempo: now.tempo, section_markers, changed_tracks: changed.collect() }
}

fn done(result: &impl Serialize) -> Reply {
    match serde_json::to_value(result) {
        Ok(result) => Reply::Done { result },
        Err(error) => refused(error.to_string()),
    }
}

fn refused(reason: impl Into<String>) -> Reply {
    Reply::Refused { reason: reason.into() }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::{AskError, ask};

    struct App {
        folder: tempfile::TempDir,
        studio: SharedStudio,
        listener: Option<Listener>,
    }

    impl App {
        fn open() -> Self {
            let folder = tempfile::tempdir().unwrap();
            let studio = Studio::open(folder.path().join("songs")).unwrap();
            let studio = Arc::new(Mutex::new(Some(studio)));
            let mut app = Self { folder, studio, listener: None };
            app.listener = Some(app.listen().unwrap());
            app
        }

        fn socket(&self) -> PathBuf {
            self.folder.path().join("private/ai.sock")
        }

        fn listen(&self) -> io::Result<Listener> {
            Listener::start(&self.socket(), Arc::clone(&self.studio))
        }

        fn volume(&self) -> f64 {
            self.studio.lock().unwrap().as_ref().unwrap().overview().tracks[0].volume
        }

        fn edit_volume(&self, from: f32, to: f32) -> Reply {
            let track = self.studio.lock().unwrap().as_ref().unwrap().overview().tracks[0].id;
            let changes = vec![Change::SetVolume { track, from, to }];
            ask(&self.socket(), &Request::EditSong { changes }).unwrap()
        }
    }

    #[test]
    fn a_program_sees_the_open_song() {
        // arrange
        let app = App::open();

        // act
        let reply = ask(&app.socket(), &Request::GetSong).unwrap();

        // assert
        let Reply::Done { result } = reply else { panic!("{reply:?}") };
        assert_eq!(result["tracks"][0]["name"], "Guitar");
    }

    #[test]
    fn an_edit_answers_with_the_tracks_that_changed() {
        // arrange
        let app = App::open();

        // act
        let reply = app.edit_volume(5.0, 6.0);

        // assert
        let Reply::Done { result } = reply else { panic!("{reply:?}") };
        assert_eq!(result["changed_tracks"][0]["volume"], 6.0);
        assert_eq!(app.volume(), 6.0);
    }

    #[test]
    fn a_refused_edit_says_why() {
        // arrange
        let app = App::open();

        // act
        let reply = app.edit_volume(1.0, 2.0);

        // assert
        let Reply::Refused { reason } = reply else { panic!("{reply:?}") };
        assert!(reason.contains("is 5 now"), "{reason}");
    }

    #[test]
    fn two_programs_at_once_never_overwrite_each_other() {
        // arrange
        let app = App::open();

        // act
        let replies: Vec<Reply> = thread::scope(|scope| {
            let edits: Vec<_> = (0_u8..8)
                .map(|n| {
                    let app = &app;
                    scope.spawn(move || app.edit_volume(5.0, 6.0 + f32::from(n) / 10.0))
                })
                .collect();
            edits.into_iter().map(|edit| edit.join().unwrap()).collect()
        });

        // assert
        let done = replies.iter().filter(|reply| matches!(reply, Reply::Done { .. })).count();
        assert_eq!(done, 1, "{replies:?}");
    }

    #[test]
    fn only_you_can_open_the_socket() {
        // arrange
        let app = App::open();

        // act
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let (folder, socket) = (mode(app.socket().parent().unwrap()), mode(&app.socket()));

        // assert
        assert_eq!((folder, socket), (0o700, 0o600));
    }

    #[test]
    fn nobody_listens_after_it_was_switched_off() {
        // arrange
        let mut app = App::open();

        // act
        app.listener = None;
        let result = ask(&app.socket(), &Request::GetSong);

        // assert
        assert!(matches!(result, Err(AskError::NotListening)), "{result:?}");
        assert!(!app.socket().exists());
    }

    #[test]
    fn a_program_that_connected_before_the_switch_gets_nothing() {
        // arrange
        let mut app = App::open();
        let mut early = UnixStream::connect(app.socket()).unwrap();
        // The listener has accepted it once it has answered a later one.
        ask(&app.socket(), &Request::GetSong).unwrap();

        // act
        app.listener = None;
        early.write_all(b"{\"request\": \"get_song\"}\n").unwrap();
        let mut reply = String::new();
        BufReader::new(early).read_line(&mut reply).unwrap();

        // assert
        assert!(reply.contains("refused"), "{reply}");
    }

    #[test]
    fn a_socket_from_a_crash_is_replaced() {
        // arrange
        let mut app = App::open();
        app.listener = None;
        drop(UnixListener::bind(app.socket()).unwrap());

        // act
        app.listener = Some(app.listen().unwrap());

        // assert
        assert!(ask(&app.socket(), &Request::GetSong).is_ok());
    }

    #[test]
    fn a_second_app_leaves_the_first_one_alone() {
        // arrange
        let app = App::open();

        // act
        let second = app.listen();

        // assert
        assert!(second.is_err());
        assert!(ask(&app.socket(), &Request::GetSong).is_ok());
    }

    #[test]
    fn nonsense_is_refused() {
        // arrange
        let app = App::open();
        let mut stream = UnixStream::connect(app.socket()).unwrap();

        // act
        stream.write_all(b"GET / HTTP/1.1\n").unwrap();
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).unwrap();

        // assert
        assert!(reply.contains("refused"), "{reply}");
    }

    #[test]
    fn the_window_goes_on_while_an_ai_measures() {
        // arrange
        let app = App::open();
        let demo = Command::OpenDemoSong;
        app.studio.lock().unwrap().as_mut().unwrap().execute(demo).unwrap();
        let measure = Request::MeasureLoudness { bar: 13, bars: 4 };
        // The first time, the app has to play its notes once.
        ask(&app.socket(), &measure).unwrap();

        // act
        let started = Instant::now();
        let (reply, longest) = thread::scope(|scope| {
            let measuring = scope.spawn(|| ask(&app.socket(), &measure).unwrap());
            let mut longest = Duration::ZERO;
            while !measuring.is_finished() {
                let asked = Instant::now();
                let _ = app.studio.lock().unwrap().as_mut().unwrap().status();
                longest = longest.max(asked.elapsed());
                thread::sleep(Duration::from_millis(5));
            }
            (measuring.join().unwrap(), longest)
        });

        // assert
        let Reply::Done { result } = reply else { panic!("{reply:?}") };
        assert!(result["song"]["lufs"].as_f64().unwrap() < 0.0, "{result}");
        let total = started.elapsed();
        assert!(longest * 3 < total, "the window waited {longest:?} of {total:?}");
    }
}
