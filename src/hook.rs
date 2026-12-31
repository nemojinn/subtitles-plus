//! Finds the game in memory and listens in on the packets it sends to the
//! audio decoder, and on the videos it opens.
//!
//! The game calls `XApuEnqueueCommand` through one pointer in its import
//! table. Once Vodka has filled that pointer in, we put our own function there;
//! it looks at the command, never changes it, and always passes it on. The same
//! goes for three functions of Bink, which plays the videos.
//!
//! Tequila's native version has no use for `XApuEnqueueCommand`: it puts jumps
//! to a decoder of its own where the game's functions for Opus begin. There we
//! make those jumps lead to us first.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_FREE, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ,
    PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_READWRITE, VirtualAlloc, VirtualProtect, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use crate::cost::{SOUND, VIDEOS};
use crate::ears::Ears;
use crate::game::{ENQUEUE_SLOT, Game, NATIVE_CONNECTED, NATIVE_OPUS, SIZE, STAMP, VIDEO_SLOTS};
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
/// The function that was in the slot when we first came by. If whoever changed
/// the slot later passes calls on to us, `REAL` would lead in a circle.
static FIRST: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}
static EARS: OnceLock<&'static Ears> = OnceLock::new();

unsafe extern "system" fn enqueue(connection: usize, command: *const Command, total: *mut u32) -> i32 {
    let call = |to: &AtomicUsize| {
        // SAFETY: the function that was in the slot, called as the game would.
        unsafe { std::mem::transmute::<usize, Enqueue>(to.load(Ordering::Acquire))(connection, command, total) }
    };
    if INSIDE.replace(true) {
        return call(&FIRST);
    }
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
                            let packet = std::slice::from_raw_parts(input, length);
                            SOUND.measure(|| ears.packet(connection, c.stream, packet));
                        }
                    }
                    ACTIVATE | DEACTIVATE | RESET => ears.reset(connection, c.stream),
                    _ => {}
                }
            }
        });
    }
    let result = call(&REAL);
    INSIDE.set(false);
    result
}

/// What the native version's decoder is asked for: a packet with two bytes in
/// front of it, which count.
#[repr(C)]
#[derive(Clone, Copy)]
struct Request {
    packet: *const u8,
    length: u64,
    _10: u32,
    stream: i32,
}
const HEAD: usize = 2;
/// Where the game's object for a stream has its number; negative for none.
const OBJECT_STREAM: usize = 0x5b58;
/// Stands for the connection, of which the native version has none.
const NATIVE: usize = 0;

type BeginStream = unsafe extern "system" fn(usize, u32, u32, u32) -> u8;
type OnStream = unsafe extern "system" fn(usize);
type Decode = unsafe extern "system" fn(*const Request);

/// The functions that the jumps at `NATIVE_OPUS` led to.
static REAL_OPUS: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

/// The stream of this object goes on to another sound.
fn over(object: usize) {
    let _ = std::panic::catch_unwind(|| {
        let stream = mem::read::<i32>(object + OBJECT_STREAM).and_then(|s| u32::try_from(s).ok());
        if let (Some(ears), Some(stream)) = (EARS.get(), stream) {
            ears.reset(NATIVE, stream);
        }
    });
}

unsafe extern "system" fn begin_stream(object: usize, format: u32, channels: u32, rate: u32) -> u8 {
    // SAFETY: the function that the jump led to, called as the game would.
    let begun = unsafe {
        let real = std::mem::transmute::<usize, BeginStream>(REAL_OPUS[0].load(Ordering::Acquire));
        real(object, format, channels, rate)
    };
    // Only now it has its number.
    over(object);
    begun
}

unsafe extern "system" fn reset_stream(object: usize) {
    over(object);
    // SAFETY: as above.
    unsafe { std::mem::transmute::<usize, OnStream>(REAL_OPUS[1].load(Ordering::Acquire))(object) }
}

unsafe extern "system" fn end_stream(object: usize) {
    over(object);
    // SAFETY: as above.
    unsafe { std::mem::transmute::<usize, OnStream>(REAL_OPUS[2].load(Ordering::Acquire))(object) }
}

unsafe extern "system" fn decode(request: *const Request) {
    if !request.is_null()
        && let Some(ears) = EARS.get()
    {
        let _ = std::panic::catch_unwind(|| {
            // SAFETY: the game keeps the request and its packet alive until
            // the call returns.
            unsafe {
                let r = request.read_unaligned();
                let length = (r.length as usize).saturating_sub(HEAD);
                if let Ok(stream) = u32::try_from(r.stream)
                    && !r.packet.is_null()
                    && (1..=0x1_0000).contains(&length)
                {
                    let packet = std::slice::from_raw_parts(r.packet.add(HEAD), length);
                    SOUND.measure(|| ears.packet(NATIVE, stream, packet));
                }
            }
        });
    }
    // SAFETY: as above.
    unsafe { std::mem::transmute::<usize, Decode>(REAL_OPUS[3].load(Ordering::Acquire))(request) }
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
    let _ = std::panic::catch_unwind(|| VIDEOS.measure(|| screens().closed(video)));
    // SAFETY: as above.
    unsafe { std::mem::transmute::<usize, CloseVideo>(REAL_VIDEO[1].load(Ordering::Acquire))(video) }
}

unsafe extern "system" fn set_volume(video: usize, track: u32, level: i32) {
    let _ = std::panic::catch_unwind(|| VIDEOS.measure(|| screens().level(video, track, level)));
    // SAFETY: as above.
    unsafe { std::mem::transmute::<usize, SetVolume>(REAL_VIDEO[2].load(Ordering::Acquire))(video, track, level) }
}

fn region(at: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: asks about an address of our own process.
    let n = unsafe { VirtualQuery(at as *const _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
    (n != 0).then_some(info)
}

/// A program image: its build stamp and size, and whether it's the game as a
/// native version has it: Tequila's, Vodka Continued's and others'. That is a
/// copy with two sections more, so it's larger, though for a while it may say
/// that it isn't. How much larger differs, and it could name them otherwise.
struct Image {
    stamp: u32,
    size: u32,
    native: bool,
}

fn image(at: usize) -> Option<Image> {
    if mem::read::<u16>(at)? != u16::from_le_bytes(*b"MZ") {
        return None;
    }
    let pe = at + mem::read::<u32>(at + 0x3c).filter(|&o| o < 0x1000)? as usize;
    if mem::read::<u32>(pe)? != u32::from_le_bytes(*b"PE\0\0") {
        return None;
    }
    let (count, optional) = (mem::read::<u16>(pe + 6)?, mem::read::<u16>(pe + 20)?);
    let table = pe + 24 + usize::from(optional);
    let mut names = (0..usize::from(count.min(96))).map(|i| mem::read::<u64>(table + i * 40));
    let (stamp, size) = (mem::read(pe + 8)?, mem::read(pe + 80)?);
    let named = names.any(|name| name == Some(u64::from_le_bytes(*b".pcdata\0")));
    Some(Image { stamp, size, native: named || stamp == STAMP && size > SIZE })
}

/// How the game's sound gets to the decoder.
enum Way {
    /// Through its import slot, and this is in there.
    Slot(usize),
    /// Through the native version's jumps.
    Jumps,
}

/// Where the jump that a function begins with leads to, if it does.
fn jump(at: usize) -> Option<(u64, usize)> {
    let code = mem::read::<u64>(at)?;
    let [first, a, b, c, d, ..] = code.to_le_bytes();
    let to = (at + 5).wrapping_add_signed(i32::from_le_bytes([a, b, c, d]) as isize);
    (first == 0xe9).then_some((code, to))
}

/// Room for our own jumps, close enough to `at` for a short one.
fn room(at: usize) -> Option<usize> {
    const REACH: usize = 0x7000_0000;
    const GRAIN: usize = 0x1_0000;
    let mut next = at.saturating_sub(REACH).max(GRAIN);
    while next < at + REACH {
        let info = region(next)?;
        let end = info.BaseAddress as usize + info.RegionSize;
        let start = next.next_multiple_of(GRAIN);
        if info.State == MEM_FREE && start + 0x1000 <= end {
            // SAFETY: new memory at an address where there is none.
            let page = unsafe { VirtualAlloc(start as *const _, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) };
            if !page.is_null() {
                return Some(page as usize);
            }
        }
        next = end.max(next + GRAIN);
    }
    None
}

/// Makes the native version's jumps lead to our functions, which pass every
/// call on to where they led before.
fn listen_natively(game: Game) -> bool {
    let ours = [
        begin_stream as *const () as usize,
        reset_stream as *const () as usize,
        end_stream as *const () as usize,
        decode as *const () as usize,
    ];
    let Some(page) = room(game.base + NATIVE_OPUS[0]) else {
        return false;
    };
    let mut old = 0;
    // SAFETY: a page of our own, large enough for four jumps to an address.
    unsafe {
        for (i, to) in ours.into_iter().enumerate() {
            let at = (page + i * 16) as *mut u8;
            at.copy_from_nonoverlapping([0xff, 0x25, 0, 0, 0, 0].as_ptr(), 6);
            at.add(6).cast::<usize>().write_unaligned(to);
        }
        if VirtualProtect(page as *const _, 0x1000, PAGE_EXECUTE_READ, &mut old) == 0 {
            return false;
        }
        FlushInstructionCache(GetCurrentProcess(), page as *const _, 0x1000);
    }
    (0..4).all(|i| {
        let at = game.base + NATIVE_OPUS[i];
        // SAFETY: these eight bytes are the start of a function: a jump, and
        // after it nothing that ever runs. They lie in one piece, so whoever
        // comes by sees either the old jump or the new one.
        unsafe {
            if VirtualProtect(at as *const _, 8, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                return false;
            }
            let code = AtomicU64::from_ptr(at as *mut u64);
            let done = loop {
                let Some((was, real)) = jump(at) else {
                    break false;
                };
                REAL_OPUS[i].store(real, Ordering::Release);
                let Ok(far) = i32::try_from((page + i * 16) as i64 - (at + 5) as i64) else {
                    break false;
                };
                let mut new = was.to_le_bytes();
                new[1..5].copy_from_slice(&far.to_le_bytes());
                // If another mod was quicker, it's the one to pass calls to.
                if code.compare_exchange(was, u64::from_le_bytes(new), Ordering::AcqRel, Ordering::Acquire).is_ok() {
                    break true;
                }
            };
            VirtualProtect(at as *const _, 8, old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), at as *const _, 8);
            done
        }
    })
}

/// What there is while the game isn't ready, for the log.
#[derive(Default)]
struct Seen {
    /// Stamp and size of a large program that isn't the game as we know it.
    other: Option<(u32, u32)>,
    /// The native version's game, with its sound still to come.
    native: bool,
}

/// The game's image once it's ready for us, and how its sound goes.
/// Vodka also keeps a plain copy of the file in memory; its slot isn't.
fn find(seen: &mut Seen) -> Option<(Game, Way)> {
    let mut at = 0x1_0000;
    while at < 0x7fff_ffff_0000 {
        let info = region(at)?;
        let base = info.BaseAddress as usize;
        at = base + info.RegionSize.max(0x1000);
        if info.State != MEM_COMMIT {
            continue;
        }
        let native = match image(base) {
            Some(Image { stamp: STAMP, native: true, .. }) => true,
            Some(Image { stamp: STAMP, size: SIZE, .. }) => false,
            Some(Image { stamp, size, .. }) => {
                if size > 0x0400_0000 {
                    seen.other = Some((stamp, size));
                }
                continue;
            }
            None => continue,
        };
        let game = Game { base };
        if !native {
            if let Some(target) = imported(game, ENQUEUE_SLOT) {
                return Some((game, Way::Slot(target)));
            }
        // Tequila doesn't start if it finds a change of ours where it is about
        // to make its own, so those have to be in use already.
        } else if mem::read::<u64>(base + NATIVE_CONNECTED).is_some_and(|c| c != 0)
            && NATIVE_OPUS.iter().all(|at| jump(base + at).is_some())
        {
            return Some((game, Way::Jumps));
        } else {
            seen.native = true;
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
    let mut seen = Seen::default();
    let mut told = false;
    let (game, way) = loop {
        if let Some(found) = find(&mut seen) {
            break found;
        }
        if started.elapsed() > Duration::from_secs(30) && !std::mem::replace(&mut told, true) {
            match seen.other {
                _ if seen.native => {
                    log!("The game is here, in a native version. Waiting for its sound to begin")
                }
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
    let listens = match way {
        Way::Slot(real) => {
            FIRST.store(real, Ordering::Release);
            swap(game.base + ENQUEUE_SLOT, enqueue as *const () as usize, &REAL, real)
        }
        Way::Jumps => {
            log!("This is a native version, which decodes the sound itself");
            listen_natively(game)
        }
    };
    if listens {
        Some(game)
    } else {
        log!("Windows won't let us listen in on the audio. The mod stops here");
        None
    }
}

/// For when somebody has been playing for a while and not one packet came by.
/// Some versions of the game fill the slot again later, and others decode the
/// sound themselves without looking like a native version from the outside.
/// Listens there instead, and says for the log what it found.
pub fn listen_elsewhere(game: Game) -> String {
    let ours = enqueue as *const () as usize;
    let slot = mem::read::<u64>(game.base + ENQUEUE_SLOT).unwrap_or(0) as usize;
    let jumps = NATIVE_OPUS.map(|at| jump(game.base + at).map(|(_, to)| to));
    let already = jumps[3].is_some() && REAL_OPUS[3].load(Ordering::Acquire) != 0;
    if !already && jumps.iter().all(Option::is_some) {
        let done = listen_natively(game);
        return format!(
            "No sound came by so far. This version decodes it itself, so we listen there now{}",
            if done { "" } else { ", but Windows won't let us" }
        );
    }
    if slot != ours
        && !already
        && let Some(real) = imported(game, ENQUEUE_SLOT)
    {
        let done = swap(game.base + ENQUEUE_SLOT, ours, &REAL, real);
        return format!(
            "No sound came by so far. The game sends it somewhere else by now, so we listen there{}",
            if done { "" } else { ", but Windows won't let us" }
        );
    }
    // What somebody has to know who wants to find out where it goes.
    let code = NATIVE_OPUS.map(|at| mem::read::<u64>(game.base + at).map_or(0, u64::swap_bytes));
    format!(
        "No sound came by so far, so there are no subtitles for radio, street and police radio. Slot {}, functions {code:016x?}",
        if slot == ours { "ours".into() } else { format!("{slot:#x}") }
    )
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
