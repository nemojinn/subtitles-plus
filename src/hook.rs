//! Finds the game in memory and listens in on the packets it sends to the
//! audio decoder, and on the videos it opens.
//!
//! The game calls `XApuEnqueueCommand` through one pointer in its import
//! table. Once Vodka has filled that pointer in, we put our own function there;
//! it looks at the command, never changes it, and always passes it on. The same
//! goes for three functions of Bink, which plays the videos.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_READWRITE, VirtualProtect, VirtualQuery,
};

use crate::ears::Ears;
use crate::game::{ENQUEUE_SLOT, Game, SIZE, STAMP, VIDEO_SLOTS};
use crate::log::log;
use crate::mem;
use crate::screens::Screens;

const RESET: u32 = 5;
const PROCESS: u32 = 3;
const DEACTIVATE: u32 = 2;
const ACTIVATE: u32 = 1;

/// The start of every command, without padding, as the game writes it.
#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Command {
    kind: u32,
    stream: u32,
    sequence: u32,
    options: u32,
    context: u64,
}

/// "Decode this packet."
#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Process {
    command: Command,
    pitch: [f32; 2],
    first_frame: u32,
    frame_count: u32,
    input_length: u32,
    input: *const u8,
}

const _: () = assert!(std::mem::offset_of!(Process, input_length) == 0x28);
const _: () = assert!(std::mem::offset_of!(Process, input) == 0x2c);

type Enqueue = unsafe extern "system" fn(usize, *const Command, *mut u32) -> i32;

static REAL: AtomicUsize = AtomicUsize::new(0);
static EARS: OnceLock<&'static Ears> = OnceLock::new();

unsafe extern "system" fn enqueue(connection: usize, command: *const Command, total: *mut u32) -> i32 {
    if !command.is_null()
        && let Some(ears) = EARS.get()
    {
        // A bug of ours must never reach the game's audio thread.
        let _ = std::panic::catch_unwind(|| {
            // SAFETY: every command starts like this, and the game keeps it
            // and its packet alive until the call returns.
            unsafe {
                let c = command.read_unaligned();
                match c.kind {
                    PROCESS => {
                        let p = command.cast::<Process>().read_unaligned();
                        let (input, length) = (p.input, p.input_length as usize);
                        if !input.is_null() && (1..=0x1_0000).contains(&length) {
                            ears.packet(connection, c.stream, std::slice::from_raw_parts(input, length));
                        }
                    }
                    ACTIVATE | DEACTIVATE | RESET => ears.reset(connection, c.stream),
                    _ => {}
                }
            }
        });
    }
    // SAFETY: the function that was in the slot, called as the game would.
    unsafe { std::mem::transmute::<usize, Enqueue>(REAL.load(Ordering::Acquire))(connection, command, total) }
}

/// Tequila Native `opus::decode` RVA and request layout (`crates/tequila-sound/src/opus.rs`).
const OPUS_DECODE_RVA: usize = 0x4F2_0AD0;
const OPUS_HEAD: usize = 2;

#[repr(C)]
struct OpusRequest {
    packet: *const u8,
    bytes: u64,
    _10: u32,
    stream: i32,
}

type OpusDecodeFn = unsafe extern "system" fn(*const OpusRequest);
static REAL_OPUS_DECODE: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn opus_decode_hook(request: *const OpusRequest) {
    if !request.is_null()
        && let Some(ears) = EARS.get()
    {
        let _ = std::panic::catch_unwind(|| unsafe {
            let r = &*request;
            let len = r.bytes as usize;
            if !r.packet.is_null() && r.stream >= 0 && len > OPUS_HEAD && len <= 0x1_0000 {
                let payload = std::slice::from_raw_parts(r.packet.add(OPUS_HEAD), len - OPUS_HEAD);
                ears.packet(1, r.stream as u32, payload);
            }
        });
    }
    let real = REAL_OPUS_DECODE.load(Ordering::Acquire);
    if real != 0 {
        unsafe { std::mem::transmute::<usize, OpusDecodeFn>(real)(request) };
    }
}

/// If Tequila Native replaced `addr` with `jmp rel32` -> `jmp [rip+0]; <u64 target>`,
/// redirects the 8-byte target pointer in the relay stub to `ours`.
unsafe fn hook_tequila_relay(addr: usize, ours: usize, keep: &AtomicUsize) -> bool {
    unsafe {
        let code = std::slice::from_raw_parts(addr as *const u8, 5);
        if code[0] != 0xE9 {
            return false;
        }
        let rel = i32::from_le_bytes([code[1], code[2], code[3], code[4]]);
        let stub = (addr + 5).wrapping_add_signed(rel as isize);
        let stub_bytes = std::slice::from_raw_parts(stub as *const u8, 14);
        if stub_bytes[..6] != [0xFF, 0x25, 0x00, 0x00, 0x00, 0x00] {
            return false;
        }
        let real = usize::from_le_bytes(stub_bytes[6..14].try_into().unwrap());
        keep.store(real, Ordering::Release);
        let mut old = 0u32;
        if VirtualProtect((stub + 6) as *const _, 8, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return false;
        }
        std::ptr::write_unaligned((stub + 6) as *mut usize, ours);
        VirtualProtect((stub + 6) as *const _, 8, old, &mut old);
        true
    }
}

/// The video comes from memory, so what should say its name is its first byte.
const FROM_MEMORY: u32 = 0x0400_0000;

type OpenVideo = unsafe extern "system" fn(usize, usize, u32) -> usize;
type CloseVideo = unsafe extern "system" fn(usize);
type SetVolume = unsafe extern "system" fn(usize, u32, i32);

/// The functions that were in `VIDEO_SLOTS`.
static REAL_VIDEO: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
static SCREENS: OnceLock<Mutex<Screens>> = OnceLock::new();

pub fn screens() -> MutexGuard<'static, Screens> {
    SCREENS.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner())
}

unsafe extern "system" fn open_video(name: usize, options: usize, flags: u32) -> usize {
    // The game puts the path together for this call only, so it's read first.
    // What it passes points at that path a little further on.
    let path = std::panic::catch_unwind(|| {
        let path = (flags & FROM_MEMORY == 0).then(|| mem::read::<u64>(name + 0x10)).flatten();
        path.and_then(|p| mem::text(p as usize))
    });
    let path = path.ok().flatten().unwrap_or_default();
    // SAFETY: the function that was in the slot, called as the game would.
    let video =
        unsafe { std::mem::transmute::<usize, OpenVideo>(REAL_VIDEO[0].load(Ordering::Acquire))(name, options, flags) };
    if video != 0 {
        let _ = std::panic::catch_unwind(|| {
            // Bink's notes on it begin with width, height and frames.
            let mut size = [0u32; 3];
            let shape = mem::copy(video, &mut size).then_some([size[2], size[0], size[1]]);
            screens().opened(video, path, shape);
        });
    }
    video
}

unsafe extern "system" fn close_video(video: usize) {
    // Before it's gone: the worker reads the video's memory under this lock.
    let _ = std::panic::catch_unwind(|| screens().closed(video));
    // SAFETY: as above.
    unsafe { std::mem::transmute::<usize, CloseVideo>(REAL_VIDEO[1].load(Ordering::Acquire))(video) }
}

unsafe extern "system" fn set_volume(video: usize, track: u32, level: i32) {
    let _ = std::panic::catch_unwind(|| screens().level(video, track, level));
    // SAFETY: as above.
    unsafe { std::mem::transmute::<usize, SetVolume>(REAL_VIDEO[2].load(Ordering::Acquire))(video, track, level) }
}

fn region(at: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: asks about an address of our own process.
    let n = unsafe { VirtualQuery(at as *const _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
    (n != 0).then_some(info)
}

/// Build stamp and image size, if a program image starts at `at`.
fn image(at: usize) -> Option<(u32, u32)> {
    if mem::read::<u16>(at)? != u16::from_le_bytes(*b"MZ") {
        return None;
    }
    let pe = at + mem::read::<u32>(at + 0x3c).filter(|&o| o < 0x1000)? as usize;
    if mem::read::<u32>(pe)? != u32::from_le_bytes(*b"PE\0\0") {
        return None;
    }
    Some((mem::read(pe + 8)?, mem::read(pe + 80)?))
}

/// The game's image whose import slot is filled in, and what is in the slot.
/// Vodka also keeps a plain copy of the file in memory; its slot isn't.
fn find(other_build: &mut Option<(u32, u32)>) -> Option<(Game, usize)> {
    let mut at = 0x1_0000;
    while at < 0x7fff_ffff_0000 {
        let info = region(at)?;
        let base = info.BaseAddress as usize;
        at = base + info.RegionSize.max(0x1000);
        if info.State != MEM_COMMIT {
            continue;
        }
        match image(base) {
            Some((STAMP, size)) if size >= SIZE && size <= SIZE + 0x0010_0000 => {}
            Some(other) => {
                if other.1 > 0x0400_0000 {
                    *other_build = Some(other);
                }
                continue;
            }
            None => continue,
        }
        let game = Game { base };
        if let Some(target) = imported(game, ENQUEUE_SLOT) {
            return Some((game, target));
        }
    }
    None
}

/// The function in an import slot, once it's filled in.
fn imported(game: Game, slot: usize) -> Option<usize> {
    let code = PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
    let target = mem::read::<u64>(game.base + slot)? as usize;
    let inside = game.base..game.base + SIZE as usize;
    (target != 0 && !inside.contains(&target))
        .then(|| region(target))
        .flatten()
        .is_some_and(|r| r.State == MEM_COMMIT && r.Protect & code != 0)
        .then_some(target)
}

/// Waits for the game to start and begins listening.
pub fn install(ears: &'static Ears) -> Option<Game> {
    let started = Instant::now();
    let mut other_build = None;
    let mut told = false;
    let (game, real) = loop {
        if let Some(found) = find(&mut other_build) {
            break found;
        }
        if started.elapsed() > Duration::from_secs(30) && !std::mem::replace(&mut told, true) {
            match other_build {
                Some((stamp, size)) => log!(
                    "Still waiting for GTA VI 1.0.2.1. There is a program of another build here ({stamp:#010x}, {size:#x}); if that is the game, this version of the mod doesn't know it"
                ),
                None => log!("Still waiting for the game to start"),
            }
        }
        std::thread::sleep(Duration::from_millis(if started.elapsed().as_secs() < 120 { 100 } else { 1000 }));
    };
    log!("Found the game at {:#x}", game.base);
    let _ = EARS.set(ears);
    let got_xapu = swap(game.base + ENQUEUE_SLOT, enqueue as *const () as usize, &REAL, real);
    let got_tequila = unsafe {
        hook_tequila_relay(game.base + OPUS_DECODE_RVA, opus_decode_hook as *const () as usize, &REAL_OPUS_DECODE)
    };
    if got_tequila {
        log!("Hooked Tequila Native Opus decoder");
    }
    if got_xapu || got_tequila {
        Some(game)
    } else {
        log!("Windows won't let us listen in on the audio. The mod stops here");
        None
    }
}

/// Begins to follow the videos; false as long as the game has no Bink yet.
pub fn watch_videos(game: Game) -> bool {
    let Some(real) = VIDEO_SLOTS.iter().map(|&slot| imported(game, slot)).collect::<Option<Vec<_>>>() else {
        return false;
    };
    let ours = [open_video as *const () as usize, close_video as *const () as usize, set_volume as *const () as usize];
    for i in 0..3 {
        if !swap(game.base + VIDEO_SLOTS[i], ours[i], &REAL_VIDEO[i], real[i]) {
            log!("Windows won't let us follow the game's videos, so TV and phone get no subtitles");
            break;
        }
    }
    true
}

/// Puts our function in the slot; whatever was there, by now kept in `keep`,
/// gets the calls from us.
fn swap(slot: usize, ours: usize, keep: &AtomicUsize, mut real: usize) -> bool {
    let mut old = 0;
    // Import tables hold no code, so nothing runs from this page meanwhile.
    // SAFETY: one aligned pointer in the game's import table, only ever
    // replaced in one go and if it holds what we pass calls on to.
    unsafe {
        if VirtualProtect(slot as *const _, 8, PAGE_READWRITE, &mut old) == 0 {
            return false;
        }
        let slot_value = AtomicUsize::from_ptr(slot as *mut usize);
        loop {
            keep.store(real, Ordering::Release);
            match slot_value.compare_exchange(real, ours, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => break,
                // Another mod was quicker: then it is the one to pass calls to.
                Err(other) => real = other,
            }
        }
        VirtualProtect(slot as *const _, 8, old, &mut old);
    }
    true
}
