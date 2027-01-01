#![expect(unsafe_code, reason = "Swift calls these functions through C")]
//! Lets the Swift window talk to the studio.
//!
//! Commands go in as JSON and the status comes out as JSON, so a new command
//! needs no change here. `app/Sources/CBonebox/bonebox.h` declares the same
//! functions for Swift.

use std::ffi::{CStr, CString, c_char};
use std::ptr;
use std::sync::{Arc, MutexGuard, PoisonError};

use bonebox_remote::{Listener, SharedStudio, socket};
use bonebox_studio::{Command, Studio};

/// The studio for the window, which shares it with AI tools if somebody allowed them.
pub struct App {
    studio: SharedStudio,
    listener: Option<Listener>,
}

impl App {
    fn studio(&self) -> MutexGuard<'_, Option<Studio>> {
        self.studio.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Asks the studio for something as JSON.
    fn ask<T: serde::Serialize>(&self, question: impl FnOnce(&mut Studio) -> T) -> *mut c_char {
        let answer = self.studio().as_mut().map(question);
        text(serde_json::to_string(&answer).unwrap_or_default())
    }
}

/// Opens the song in the folder `library` that was changed last. If that fails,
/// it returns null and puts the reason into `problem`, which goes back with
/// `bonebox_free_text`. Give the studio back with `bonebox_free`.
///
/// # Safety
///
/// `library` is a C string and `problem` can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_open(
    library: *const c_char,
    problem: *mut *mut c_char,
) -> *mut App {
    // SAFETY: The caller promises it.
    let library = unsafe { CStr::from_ptr(library) }.to_string_lossy().into_owned();
    match Studio::open(library.into()) {
        Ok(studio) => {
            let studio = Arc::new(Some(studio).into());
            Box::into_raw(Box::new(App { studio, listener: None }))
        }
        Err(refused) => {
            // SAFETY: The caller promises it.
            unsafe { problem.write(text(refused.to_string())) };
            ptr::null_mut()
        }
    }
}

/// Ends a recording, saves the song and frees the studio.
///
/// # Safety
///
/// `app` comes from `bonebox_open` and isn't used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_free(app: *mut App) {
    if !app.is_null() {
        // SAFETY: The caller gives back what `bonebox_open` made.
        let mut app = unsafe { Box::from_raw(app) };
        app.listener = None;
        // An AI tool that is still connected shares the studio, so the recording has to be
        // ended here. This waits for an edit that is being made.
        let studio = app.studio().take();
        drop(studio);
    }
}

/// Lets AI tools work on the song, or stops them. Returns null when it worked, or else the
/// reason why not, which goes back with `bonebox_free_text`.
///
/// # Safety
///
/// `app` comes from `bonebox_open`, and no other thread uses it at the same time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_allow_ai_tools(app: *mut App, allow: bool) -> *mut c_char {
    // SAFETY: The caller promises it.
    let app = unsafe { &mut *app };
    app.listener = None;
    if allow {
        match Listener::start(&socket(), Arc::clone(&app.studio)) {
            Ok(listener) => app.listener = Some(listener),
            Err(error) => return text(format!("AI tools can't connect: {error}.")),
        }
    }
    ptr::null_mut()
}

/// Runs a command. Returns null when it was done, or else the reason why not,
/// which goes back with `bonebox_free_text`.
///
/// # Safety
///
/// `app` comes from `bonebox_open`, `command` is a C string, and no other
/// thread uses the studio at the same time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_execute(app: *mut App, command: *const c_char) -> *mut c_char {
    // SAFETY: The caller promises both.
    let (app, command) = unsafe { (&*app, CStr::from_ptr(command)) };
    let result = serde_json::from_slice::<Command>(command.to_bytes())
        .map_err(|error| format!("Unknown command: {error}"))
        .and_then(|command| match app.studio().as_mut() {
            Some(studio) => studio.execute(command).map_err(|refused| refused.to_string()),
            None => Err("The song is closed.".to_owned()),
        });
    match result {
        Ok(()) => ptr::null_mut(),
        Err(reason) => text(reason),
    }
}

/// Returns the status as JSON. It goes back with `bonebox_free_text`.
///
/// # Safety
///
/// `app` comes from `bonebox_open`, and no other thread uses it at the same
/// time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_status(app: *const App) -> *mut c_char {
    // SAFETY: The caller promises it.
    unsafe { &*app }.ask(Studio::status)
}

/// Returns what is in the song as JSON. It goes back with `bonebox_free_text`.
///
/// # Safety
///
/// `app` comes from `bonebox_open`, and no other thread uses it at the same
/// time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_song(app: *const App) -> *mut c_char {
    // SAFETY: The caller promises it.
    unsafe { &*app }.ask(|studio| studio.song())
}

/// Returns what there is to play as JSON. It goes back with `bonebox_free_text`.
///
/// # Safety
///
/// `app` comes from `bonebox_open`, and no other thread uses it at the same
/// time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_notes(app: *const App) -> *mut c_char {
    // SAFETY: The caller promises it.
    unsafe { &*app }.ask(|studio| studio.notes())
}

/// Frees a text that one of the other functions returned.
///
/// # Safety
///
/// `text` comes from one of these functions and isn't used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_free_text(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: The caller gives back what `text` made.
        drop(unsafe { CString::from_raw(text) });
    }
}

fn text(content: String) -> *mut c_char {
    // JSON escapes zero bytes, and our own messages have none.
    CString::new(content).unwrap_or_default().into_raw()
}
