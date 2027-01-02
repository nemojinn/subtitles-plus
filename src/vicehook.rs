//! The way into the game's own subtitle box: ViceHook's functions, which VISE
//! brings along. They are looked up while running, so the mod still loads (and
//! falls back to its own window) on a setup without VISE.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::core::w;

use crate::card::{self, Card};
use crate::cost::FRAMES;
use crate::game::Game;
use crate::stage::{Screen, Stage};

#[derive(Clone, Copy)]
struct Api {
    subtitle: unsafe extern "C" fn(*const c_char, c_int) -> u32,
    clear: unsafe extern "C" fn(u32) -> c_int,
    wait: unsafe extern "C" fn(u32),
    /// Puts a note in the corner of the screen for a few seconds.
    note: Option<unsafe extern "C" fn(*const c_char)>,
    /// To show a picture of ours.
    pictures: Option<Pictures>,
    /// To ask one of the game's natives: which one, and its answer.
    native: Option<(unsafe extern "C" fn(u64), unsafe extern "C" fn() -> *const u64)>,
}

#[derive(Clone, Copy)]
struct Pictures {
    /// Takes the pixels, width and height, and gives it a number above 0.
    make: unsafe extern "C" fn(*const u32, c_int, c_int) -> c_int,
    /// Shows it for a frame: left, top, width, height and opacity.
    draw: unsafe extern "C" fn(c_int, f32, f32, f32, f32, f32),
    forget: unsafe extern "C" fn(c_int),
}

/// LOCALIZATION::GET_CURRENT_LANGUAGE, by its name in VISE's list for 1.0.2.1.
const GET_CURRENT_LANGUAGE: u64 = 0x397c_a033_246e_825a;
/// How many frames go by before we ask again.
const ASK: u32 = 60;
/// What the game last said about its language, or this if it hasn't yet.
static LANGUAGE: AtomicU64 = AtomicU64::new(NOTHING);
const NOTHING: u64 = u64::MAX;

pub fn language() -> Option<u32> {
    u32::try_from(LANGUAGE.load(Ordering::Relaxed)).ok()
}

/// Notes that our script has yet to put up.
static NOTES: Mutex<Vec<CString>> = Mutex::new(Vec::new());

/// Has VISE put these up in the corner of the screen. False if it can't.
pub fn note(lines: &[String]) -> bool {
    let can = SCRIPT.get().is_some_and(|(api, _)| api.note.is_some());
    if can {
        let mut notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
        notes.extend(lines.iter().filter_map(|line| CString::new(line.as_str()).ok()));
    }
    can
}

/// A card that is up or about to be.
struct Shown {
    card: Card,
    /// What a note says if the card can't be shown.
    text: String,
    texture: Option<c_int>,
    /// How long it has been up, and until when that counts.
    age: Duration,
    seen: Option<Instant>,
    up: Duration,
}

static CARD: Mutex<Option<Shown>> = Mutex::new(None);
/// The textures of cards that are gone.
static OLD: Mutex<Vec<c_int>> = Mutex::new(Vec::new());
/// The game is paused, and so is the card.
static PAUSED: AtomicBool = AtomicBool::new(false);

/// Whether there can be cards.
pub fn has_cards() -> bool {
    SCRIPT.get().is_some_and(|(api, _)| api.pictures.is_some())
}

/// Shows a card for so long, in place of the last one.
pub fn show(card: Card, text: String, up: Duration) {
    let mut shown = CARD.lock().unwrap_or_else(|e| e.into_inner());
    let last = shown.replace(Shown { card, text, texture: None, age: Duration::ZERO, seen: None, up });
    OLD.lock().unwrap_or_else(|e| e.into_inner()).extend(last.and_then(|last| last.texture));
}

pub fn pause(paused: bool) {
    PAUSED.store(paused, Ordering::Relaxed);
}

/// A frame of the card, on the game's thread.
fn turn_card(pictures: Pictures, now: Instant) {
    if let Ok(mut old) = OLD.try_lock() {
        // SAFETY: called from our registered script, with numbers it gave us.
        old.drain(..).for_each(|texture| unsafe { (pictures.forget)(texture) });
    }
    let Ok(mut card) = CARD.try_lock() else {
        return;
    };
    let Some(shown) = card.as_mut() else {
        return;
    };
    if PAUSED.load(Ordering::Relaxed) {
        shown.seen = None;
        return;
    }
    shown.age += shown.seen.replace(now).map_or(Duration::ZERO, |seen| now.saturating_duration_since(seen));
    let Card { width, height, ref pixels, .. } = shown.card;
    // SAFETY: as above; the pixels are as many as the sizes say, and are copied.
    let texture = *shown.texture.get_or_insert_with(|| unsafe { (pictures.make)(pixels.as_ptr(), width, height) });
    let place = card::place(&shown.card, shown.age, shown.up);
    match place.filter(|_| texture > 0) {
        // SAFETY: as above.
        Some([x, y, w, h, opacity]) => unsafe { (pictures.draw)(texture, x, y, w, h, opacity) },
        None => {
            if texture > 0 {
                // SAFETY: as above.
                unsafe { (pictures.forget)(texture) };
            } else {
                note(std::slice::from_ref(&shown.text));
            }
            *card = None;
        }
    }
}

static STAGE: Mutex<Stage> = Mutex::new(Stage::new());
static SCRIPT: OnceLock<(Api, Game)> = OnceLock::new();

pub fn stage() -> MutexGuard<'static, Stage> {
    STAGE.lock().unwrap_or_else(|e| e.into_inner())
}

struct Box3 {
    api: Api,
    game: Game,
}

impl Screen for Box3 {
    fn show(&mut self, line: &CStr, ms: i32) -> u32 {
        // SAFETY: called from our registered script, with a live string.
        unsafe { (self.api.subtitle)(line.as_ptr(), ms) }
    }
    fn clear(&mut self, handle: u32) {
        // SAFETY: as above; an expired handle is simply not found.
        unsafe { (self.api.clear)(handle) };
    }
    fn handles(&self) -> Option<[u32; 3]> {
        self.game.subtitle_handles()
    }
    fn handles_of(&self, texts: &[u32]) -> Vec<u32> {
        self.game.handles_of(texts)
    }
    fn take_down(&mut self, handle: u32) {
        self.game.take_down(handle);
    }
}

/// Runs on the game's thread for as long as the game does.
extern "C" fn script() {
    let Some(&(api, game)) = SCRIPT.get() else {
        return;
    };
    for frame in (0..ASK).cycle() {
        if frame == 0
            && let Some((begin, call)) = api.native
        {
            // SAFETY: called from our registered script. This native takes
            // nothing and says a number.
            let answer = unsafe {
                begin(GET_CURRENT_LANGUAGE);
                call().as_ref().map(|answer| u64::from(*answer as u32))
            };
            LANGUAGE.store(answer.unwrap_or(NOTHING), Ordering::Relaxed);
        }
        if let (Some(note), Ok(mut notes)) = (api.note, NOTES.try_lock()) {
            // SAFETY: as above, with a live string that VISE copies.
            notes.drain(..).for_each(|line| unsafe { note(line.as_ptr()) });
        }
        if let Some(pictures) = api.pictures {
            let _ = std::panic::catch_unwind(|| turn_card(pictures, Instant::now()));
        }
        let _ = std::panic::catch_unwind(|| {
            let mut stage = match STAGE.try_lock() {
                Ok(stage) => stage,
                Err(TryLockError::Poisoned(e)) => e.into_inner(),
                // The worker is in there; the next frame will do.
                Err(TryLockError::WouldBlock) => return,
            };
            FRAMES.measure(|| stage.turn(Instant::now(), &mut Box3 { api, game }));
        });
        // SAFETY: gives the rest of the frame back to the game.
        unsafe { (api.wait)(0) };
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hook {
    /// Not loaded, or not yet.
    Absent,
    /// There, but without the subtitle functions.
    TooOld,
    /// Our script is registered.
    Ready,
}

/// Registers the script if ViceHook is there.
pub fn start(module: HMODULE, game: Game) -> Hook {
    type Register = unsafe extern "C" fn(HMODULE, extern "C" fn());
    // SAFETY: names and signatures from ViceHook's published header.
    unsafe {
        let dll = GetModuleHandleW(w!("ViceHook.dll"));
        if dll.is_null() {
            return Hook::Absent;
        }
        let find = |name: &CStr| GetProcAddress(dll, name.as_ptr().cast()).map(|f| f as *const c_void);
        let (Some(subtitle), Some(clear), Some(wait), Some(register)) =
            (find(c"hudSubtitle"), find(c"hudSubtitleClear"), find(c"scriptWait"), find(c"scriptRegister"))
        else {
            return Hook::TooOld;
        };
        let api = Api {
            subtitle: std::mem::transmute::<*const c_void, unsafe extern "C" fn(*const c_char, c_int) -> u32>(subtitle),
            clear: std::mem::transmute::<*const c_void, unsafe extern "C" fn(u32) -> c_int>(clear),
            wait: std::mem::transmute::<*const c_void, unsafe extern "C" fn(u32)>(wait),
            note: find(c"showNotification")
                .map(|f| std::mem::transmute::<*const c_void, unsafe extern "C" fn(*const c_char)>(f)),
            pictures: find(c"createTextureFromPixels").zip(find(c"drawImage")).zip(find(c"releaseTexture")).map(
                |((make, draw), forget)| Pictures {
                    make: std::mem::transmute::<*const c_void, unsafe extern "C" fn(*const u32, c_int, c_int) -> c_int>(
                        make,
                    ),
                    draw: std::mem::transmute::<*const c_void, unsafe extern "C" fn(c_int, f32, f32, f32, f32, f32)>(
                        draw,
                    ),
                    forget: std::mem::transmute::<*const c_void, unsafe extern "C" fn(c_int)>(forget),
                },
            ),
            native: find(c"nativeInit").zip(find(c"nativeCall")).map(|(begin, call)| {
                (
                    std::mem::transmute::<*const c_void, unsafe extern "C" fn(u64)>(begin),
                    std::mem::transmute::<*const c_void, unsafe extern "C" fn() -> *const u64>(call),
                )
            }),
        };
        if SCRIPT.set((api, game)).is_ok() {
            std::mem::transmute::<*const c_void, Register>(register)(module, script);
        }
        Hook::Ready
    }
}
