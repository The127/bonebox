#![expect(unsafe_code, reason = "Swift calls these functions through C")]
//! Lets the Swift window talk to the studio.
//!
//! Commands go in as JSON and the status comes out as JSON, so a new command
//! needs no change here. `app/Sources/CBonebox/bonebox.h` declares the same
//! functions for Swift.

use std::ffi::{CStr, CString, c_char};
use std::ptr;

use bonebox_studio::{Command, Studio};

/// Makes a studio. Give it back with `bonebox_free`.
#[unsafe(no_mangle)]
pub extern "C" fn bonebox_new() -> *mut Studio {
    Box::into_raw(Box::new(Studio::default()))
}

/// Stops the sound and frees the studio.
///
/// # Safety
///
/// `studio` comes from `bonebox_new` and isn't used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_free(studio: *mut Studio) {
    if !studio.is_null() {
        // SAFETY: The caller gives back what `bonebox_new` made.
        drop(unsafe { Box::from_raw(studio) });
    }
}

/// Runs a command. Returns null when it was done, or else the reason why not,
/// which goes back with `bonebox_free_text`.
///
/// # Safety
///
/// `studio` comes from `bonebox_new`, `command` is a C string, and no other
/// thread uses the studio at the same time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_execute(
    studio: *mut Studio,
    command: *const c_char,
) -> *mut c_char {
    // SAFETY: The caller promises both.
    let (studio, command) = unsafe { (&mut *studio, CStr::from_ptr(command)) };
    let result = serde_json::from_slice::<Command>(command.to_bytes())
        .map_err(|error| format!("Unknown command: {error}"))
        .and_then(|command| studio.execute(command).map_err(|refused| refused.to_string()));
    match result {
        Ok(()) => ptr::null_mut(),
        Err(reason) => text(reason),
    }
}

/// Returns the status as JSON. It goes back with `bonebox_free_text`.
///
/// # Safety
///
/// `studio` comes from `bonebox_new`, and no other thread uses it at the same
/// time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bonebox_status(studio: *mut Studio) -> *mut c_char {
    // SAFETY: The caller promises it.
    let status = unsafe { &mut *studio }.status();
    text(serde_json::to_string(&status).unwrap_or_default())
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
