//! Subtitles Plus: subtitles for what GTA VI's radio, TVs, phone videos, people in
//! the street and police radio say.
//!
//! The game decodes its radio and its voices in small packets. `ears`
//! recognises them and knows which clip is playing and where. Videos are files
//! that the game opens by name; `screens` follows those. `director` checks that
//! it's the player's own radio and picks the lines. `street` does the same for
//! the people around and the police radio, once it has found out who says it and
//! how far away they are. `stage` puts all of it in the game's own subtitle box,
//! through ViceHook (`vicehook`), or in a window (`window`) if that isn't there.
//! `clips` and `talk` are the text, `language` puts another one in its place,
//! `songs` has the names of the songs, `card` shows them, and `game` is everything read from the
//! game's memory. `settings` is SubtitlesPlus.ini, `menu` the page that changes
//! it from inside the game, and `pause` the same page in the game's pause menu.

#![cfg_attr(not(windows), allow(dead_code))]

mod card;
mod clips;
mod cost;
mod director;
mod ears;
#[cfg(windows)]
mod game;
#[cfg(windows)]
mod hook;
mod language;
#[cfg(windows)]
mod log;
#[cfg(windows)]
mod mem;
mod menu;
mod paint;
mod pause;
mod screens;
mod settings;
mod songs;
mod stage;
mod street;
mod talk;
mod update;
#[cfg(windows)]
mod vicehook;
#[cfg(windows)]
mod window;
#[cfg(windows)]
mod worker;

#[cfg(windows)]
#[unsafe(no_mangle)]
extern "system" fn DllMain(
    module: windows_sys::Win32::Foundation::HMODULE,
    reason: u32,
    _: *mut core::ffi::c_void,
) -> i32 {
    if reason == windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH {
        // Nothing may happen in here but starting a thread, which Windows
        // holds back until every library has finished loading.
        let module = module as usize;
        let _ = std::thread::Builder::new().name("SubtitlesPlus".into()).spawn(move || worker::run(module as _));
    }
    1
}

/// A shipped file: from the project's own data folder, or from the release
/// that these sources came with.
#[cfg(test)]
fn shipped(name: &str) -> Vec<u8> {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let found = ["data", "../SubtitlesPlus"].iter().find_map(|dir| std::fs::read(here.join(dir).join(name)).ok());
    found.expect("the data files, in data or ../SubtitlesPlus")
}
