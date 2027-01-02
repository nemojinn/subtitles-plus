//! What the game knows, read from its memory. Every address below belongs to
//! build 1.0.2.1 and is an offset from the start of the game's image.
//!
//! Where they come from: the radio manager's fields were found by radio-subs'
//! author, who watched them change while tuning; the subtitle queue, station
//! names, tracks and colors were read off the functions that use them
//! (addresses in the comments, for whoever ports this to the next build).

use crate::clips::ID;
use crate::director::{Nearby, Radio, Track};
use crate::mem::{address, copy, pointer, read, text};
use crate::screens::{Place, Reading, Source, Wish, without_label};
use crate::street::{Air, Clock, How, Line, Own, People, Person, Talker, between, plain};

pub const STAMP: u32 = 0x6af7_83d4;
pub const SIZE: u32 = 0x0b06_d000;
/// Import slot of `xapu.dll!XApuEnqueueCommand`.
pub const ENQUEUE_SLOT: usize = 0x0679_4158;
/// Tequila's native version decodes Opus itself. It has put functions of its
/// own in the place of these: a stream begun, begun anew and ended, and its next
/// packet. (Tequila v0.8.1, native/crates/tequila-sound/src/program.rs.)
pub const NATIVE_OPUS: [usize; 4] = [0x04ee_9920, 0x0004_8390, 0x04f2_0900, 0x04f2_0ad0];
/// Not zero once its sound has begun, which is after all of that is in place.
pub const NATIVE_CONNECTED: usize = 0x09ae_8960;
/// And those of `BinkOpenWithOptions`, `BinkClose` and `BinkSetVolume`.
pub const VIDEO_SLOTS: [usize; 3] = [0x0679_4210, 0x0679_41c0, 0x0679_4248];

const RADIO: usize = 0x0ab5_cdf8;
/// 0x140ad8590 fills these in every frame. The tuned station is only there for
/// the driver (0x140643e10 gives up for anyone else); the vehicle always is.
const RADIO_TUNED: usize = 0xf60;
const RADIO_VEHICLE: usize = 0xf90;
const RADIO_PAUSED: usize = 0xff9;
const RADIO_ON: usize = 0x1000;
/// 0x142460193: the station's settings; its name hash is what the game's
/// GET_PLAYER_RADIO_STATION_NAME returns.
const STATION_INFO: usize = 0x360;
const INFO_NAME: usize = 0x8;
/// 0x145103080 walks this list to find the track that is playing.
const STATION_TRACK_COUNT: usize = 0x14;
const STATION_TRACKS: usize = 0x18;
const TRACK_STATE: usize = 0x54;
const TRACK_LIVE: usize = 0x60; // third byte
const TRACK_CATEGORY: usize = 0x90;
/// Two descriptions of the track, each with its hash (0x1424601d1).
const TRACK_INFO: [usize; 2] = [0x2f0, 0x2f8];
/// 0x144fc4550: length in seconds.
const TRACK_SECONDS: usize = 0x350;
const TRACK_SIZE: usize = 0x360;

/// 0x142433b00: a station keeps a list of all the radios that have it on, those
/// of cars and those that stand around. 0x142432340 turns them on and off. The
/// manager has room for 256 stations, and how many there are (0x145335960).
const STATIONS: usize = 0x40;
const STATION_COUNT: usize = 0x840;
const STATION_RADIO_COUNT: usize = 0x354;
const STATION_RADIOS: usize = 0x358;
/// Of a radio: which sort it is, how loud, whether it's on, and from here on
/// where, which depends on the sort (slot 0x40 of its functions). That's the
/// thing it is part of, or else a place in meters, or where to find that.
const RADIO_KIND: usize = 0x388;
const RADIO_LOUD: usize = 0x39c;
const RADIO_PLAYS: usize = 0x3d7;
const RADIO_OWNER: usize = 0x3e8;
const RADIO_PLACE: usize = 0x3f0;
/// In cars (0x1416bcfe0), in things like a boombox (0x1414e4a00), and those
/// whose place is kept elsewhere (0x1402248b0). The rest have a place.
const IN_A_CAR: u32 = 2;
const IN_A_THING: u32 = 3;
const PLACE_ELSEWHERE: u32 = 6;

/// From a vehicle to its radio, the way 0x144fd45c0 goes. First 0x144ec34b0:
/// the vehicle's number leads to its row in a table, and the row to its parts.
const ENTITY_NUMBER: usize = 0x9c;
const VEHICLE_KIND: u32 = 2 << 17;
const ROWS: usize = 0x0abb_dff0;
const ROW_WORDS: usize = 0x0abb_dfe4;
const VEHICLES: usize = 0x0abb_e000;
const VEHICLE_PARTS: usize = 0x28;
/// Every kind of vehicle has this function in its table; it returns the place
/// of the list of extras.
const EXTRAS_SLOT: usize = 0x160;
const EXTRAS_FUNCTION: usize = 0x04e6_da50;
const EXTRAS: usize = 0x1b0;
/// The same in people.
const PERSON_EXTRAS_FUNCTION: usize = 0x0504_c120;
const PERSON_EXTRAS: usize = 0x130;
/// 0x144dd9c90: finds an extra by its hash and takes it from a pool.
const EXTRA_RADIO: u32 = 0x6e24_e5b7;
const EXTRA_POOL: usize = 0x0758_fc30;
/// The radio inside that extra, and what is tuned on it (0x144c07ee0).
const VEHICLE_RADIO: usize = 0x70;
const VEHICLE_RADIO_STATION: usize = 0x1c0;

/// Menu open, paused by the player, by a menu, by the system. Only logged: the
/// radio's own flag is the one that has been watched in the game.
const PAUSES: [usize; 4] = [0x0984_8c01, 0x0abb_e2e0, 0x0abb_e2e1, 0x0744_6278];
const PLAYER: usize = 0x0ab5_6e38;

/// 0x1427f76f0, AddSubtitle: places for three lines, each with its text and its
/// handle.
const SUBTITLES: usize = 0x0ab8_3dc8;
const SUBTITLE_PLACES: [usize; 3] = [0x30, 0x48, 0x60];
const SUBTITLE_HANDLE: usize = 0xc;
/// The function that the game takes one of its lines down with: it gets that
/// place and the line's number. All it does is put the wish in a queue made for
/// several threads. This is how it begins.
const TAKE_DOWN: usize = 0x027f_7d40;
const TAKE_DOWN_CODE: [u8; 16] =
    [0x44, 0x8b, 0x02, 0x45, 0x85, 0xc0, 0x0f, 0x84, 0x9b, 0x00, 0x00, 0x00, 0x8b, 0x81, 0xc8, 0x00];

/// 0x14035f150: the options screen's values. 0x145917cd0 reads the fields.
const OPTIONS: usize = 0x0aad_3ce0;
const OPTIONS_VTABLE: usize = 0x0619_4cc0;
const OPTIONS_VALUES: usize = 0x848;

/// Bink's own notes on an open video: its size and length in frames, the frame
/// it is at, and frames per second as a fraction.
const VIDEO_FRAME: usize = 0x10;

/// 0x145446590 goes through the videos that play in the world. Each has its
/// player, which has Bink's handle, and up to 32 things that show it: what it
/// is, a kind of sound, a sound, how far away (squared) and how loud.
const MOVIES: usize = 0x0916_5b98;
const MOVIE_COUNT: usize = 0x0918_7418;
const MOVIE_SIZE: usize = 0x940;
const MOVIE_PLAYER: usize = 0x8;
const PLAYER_VIDEO: usize = 0x50;
const MOVIE_SCREENS: usize = 0x10;
const MOVIE_FRONT: usize = 0x500;
/// 0x143a17450 shows the game's own lines for them, once they're all loaded.
const MOVIE_TEXT_STATE: usize = 0x528;
const MOVIE_TEXT: usize = 0x530;
const TEXT_LOADED: u32 = 3;
const EVENT_LINE: u32 = 0x1e;
/// It asks for each of them when its time has come, with this as the kind and
/// the first thing that shows the video as the source.
const KIND_VIDEO: u32 = 0xb5ee_7624;

/// 0x145447390: from a handle to a thing in the world, by way of its pool.
const POOLS: usize = 0x0abb_e7c0;
/// 0x144dc3790: x, y and z, and which square of 32 by 32 meters x and y are in.
const POSITION: usize = 0x70;

/// 0x145009180: whoever can talk has a part for that, all of one kind and in a
/// pool of their own.
const TALKERS: usize = 0x099f_b640;
const TALKER_VTABLE: usize = 0x065a_a730;
const TALKER_WORDS: usize = 0x108 / 8;
/// In that part: the sounds of the voice, and how many there are; whose it is;
/// and the name of the last line (0x145e8ff40).
const TALKER_SOUNDS: usize = 0x78 / 8;
const TALKER_SOUND_COUNT: usize = 0x80 / 8;
const TALKER_OWNER: usize = 0xa8 / 8;
const TALKER_LAST: usize = 0xf8 / 8; // upper half
/// 0x14142d960: the sounds of all voices come from one pool. Each has its place
/// in the world, in meters (0x140f27b20); its voice, and that has an owner; the
/// line it plays (0x144c07e40); how loud (0x140f27740 goes by spoken, shouted,
/// megaphone, front end) and how far it is: 0x140e12630 loads its file and
/// 0x140e129c0 has it ready, 0x142a935e0 makes it play and notes the time, and
/// 0x1409a11b0 ends it. It has a line all that while.
const SOUNDS: usize = 0x07bc_85c8;
const SOUND_WORDS: usize = 0x29c / 4;
const SOUND_VOICE: usize = 0x1a8 / 4;
const SOUND_LINE: usize = 0x1c8 / 4;
const SOUND_LOUD: usize = 0x1fc / 4;
const SOUND_STATE: usize = 0x214 / 4;
const SOUND_READY: std::ops::RangeInclusive<u32> = 2..=4;
const SOUND_PLAYS: u32 = 5;
const SOUND_BEGAN: usize = 0x248 / 4;
const VOICE_OWNER: usize = 0x40;
/// How the world around changes a sound. The game's own subtitles go by it, too
/// (0x1414196a0 and 0x144c9edb0). 0x145213c60 finds it for a sound of a voice:
/// it is there, or it's that of a thing, or of the voice's own parts.
const SOUND_AROUND: usize = 0x1b0 / 4;
const SOUND_THING: usize = 0x1a4 / 4;
const VOICE_PARTS: usize = 0x30;
/// 0x144dd30d0: from a person to their parts. 0x144dd9c10 looks for this one,
/// and has what we want there.
const PERSON_PARTS: usize = 0x60;
const EXTRA_AROUND: u32 = 0x02d8_98a9;
const AROUND: usize = 0x68;
/// There's an open way for the sound: where it comes in, and how many meters it
/// has behind it by then.
const AROUND_WAY: usize = 0x320; // 1
const AROUND_PLACE: usize = 0x8;
const AROUND_BEHIND: usize = 0x2b0;
/// How much of it gets lost in walls, from 0 to 1.
const AROUND_LOST: usize = 0xb40;
/// How loud a line is by itself, for the log. 0x1405ce800 keeps it there, in
/// lines of this kind.
const LINE_VTABLE: usize = 0x0631_f0d0;
const LINE_GAIN: usize = 0xa94;
/// Most walls let something through. But nothing counts as farther away than
/// this many times.
const THROUGH: f32 = 0.05;
/// Voices that belong to nobody and that the game doesn't tell us more about
/// come out of houses, phones and the like. They sound this much farther away.
const FROM_NOBODY: f32 = 3.0;
/// The hash of the line's name with the take, and then the one without. The
/// first we only know from looking: it was right for all of the police's lines
/// in a log of 1.5.
const LINE_NAMES: usize = 0xa38;
/// Which clock that time is by. Each group of sounds has its own, in ms.
const LINE_GROUP: usize = 0xa84;
const GROUP_CLOCKS: usize = 0x0aa3_1a7c;
const GROUP_CLOCK_SIZE: usize = 0x20;
/// 0x1408dd7e0 shows the game's own subtitle for what a sound says. The sound
/// brings the hash of its label and what kind it is, or zeros if there is none.
/// Once that has been looked up there's a list of texts, empty if it was
/// missing. Each comes up when it's due, but only while the sound has SHOWS set
/// and never with KEPT.
const SOUND_TEXTS: usize = 0xb0 / 4;
const SOUND_TEXT_COUNT: usize = 0xb8 / 4; // lower half
/// What goes in front of each (0x142a91770), like the language it's in.
const SOUND_FRONTS: usize = 0xc0 / 4;
const SOUND_FRONT_COUNT: usize = 0xc8 / 4; // lower half
const SOUND_LABEL: usize = 0xdc / 4;
const SOUND_KIND: usize = 0xf8 / 4;
const SOUND_TEXT_STATE: usize = 0x114 / 4;
const SHOWS: u32 = 1;
const LOOKED_UP: u32 = 0x10;
const KEPT: u32 = 0x200;
/// Of each text (0x142a90df0): when it's due in ms, whether the game has asked
/// for it by now (last byte), and the number it got then.
const TEXT_WORDS: usize = 0x20 / 4;
const TEXT_NUMBER: usize = 0x10 / 4;
const TEXT_DUE: usize = 0x14 / 4;
const TEXT_ASKED: usize = 0x1c / 4;
/// Asking isn't enough. 0x142aac040 goes through all that has been asked for
/// and leaves out what's too quiet, or what there's no room for. The numbers of
/// the texts that are on screen are in five lists, by how much they matter. Of
/// each there's how many fit and how many there are, and then where they are.
const TEXTS_UP: usize = 0x0ab7_eca0;
const TEXTS_UP_LISTS: std::ops::Range<usize> = 1..11;
/// And in the same place, a table of all that has been asked for and isn't over
/// (0x145211fd0). It comes in groups of 16 entries, with a byte for each in
/// front of them, which is 0x80 if there's none. Here is how many groups there
/// are, and then where.
const TEXT_GROUPS: usize = 0x58;
const TEXT_TABLE: usize = 0x60;
const GROUP_WORDS: usize = GROUP_ENTRIES + 16 * ENTRY_WORDS;
const GROUP_ENTRIES: usize = 0x10 / 4;
/// An entry has its number first. 0x142a91b50 fills in the rest: the text, its
/// kind, the thing it comes from and for how many ms, and then there's when it
/// was asked for.
const ENTRY_WORDS: usize = 0x70 / 4;
const ENTRY_TEXT: usize = 0x20 / 4;
const ENTRY_KIND: usize = 0x38 / 4;
const ENTRY_SOURCE: usize = 0x3c / 4;
/// The number that the line has in the box, once it's there.
const ENTRY_HANDLE: usize = 0x48 / 4;
const ENTRY_MS: usize = 0x58 / 4;
const ENTRY_ASKED: usize = 0x64 / 4;
/// 0x14035f1b0: a text has to wait for so many ms before it comes up. That's one
/// of three numbers, and then a byte says which. The time is by this clock.
const TEXT_WAITS: usize = 0x0ab4_5d40;
const TEXT_CLOCK: usize = 0x0abb_ef40;
/// 0x142437ec0 puts what an officer says on the police radio, and 0x141a205c0
/// what headquarters and helicopters say. Either gives the sound a tag, one for
/// the player's ears and another for the radios around. 0x14142dcf0 keeps up to
/// four tags per sound, and how many there are.
const SOUND_TAGS: usize = 0x288 / 4;
const SOUND_TAG_COUNT: usize = 0x298 / 4;
const TAG_EARS: u32 = 0xb643_5a42;
const TAG_AROUND: u32 = 0xee81_a1a1;
/// 0x1410a9b10: calls about the player go to their ears, once they have the
/// scanner on their phone, which is this byte. All others, and before that all
/// of them, go to the radios around.
const SCANNER: usize = 0x0a9f_bdd1;
/// 0x140365c60: what is on the police radio now or comes next. Where they are,
/// how many, and of each what it's about, for whom, and the way it's played.
const CALLS: usize = 0x0a9f_bd70;
const CALL_TOPIC: usize = 0xb8;
const CALL_EARS: usize = 0xc0;
const CALL_WAY: usize = 0xb4;
/// 0x140b99f80: the radios around. There's a pool for those of officers and one
/// for those of vehicles, each with its kind. The ones close enough to be heard
/// have a sound, or the player's own a second one.
const POLICE_RADIOS: [(usize, usize); 2] = [(0x099f_b0a0, 0x065a_a3d0), (0x09e2_f3f0, 0x0662_dc70)];
const POLICE_RADIO_WORDS: usize = 0xa8 / 8;
const POLICE_RADIO_OWNER: usize = 0x70 / 8;
const POLICE_RADIO_SOUNDS: [usize; 2] = [0x78 / 8, 0x80 / 8];
/// 0x144da31b0: from a handle to something that still plays.
const PLAYING: usize = 0x0ab7_3aa0;
const PLAYING_GROUP: usize = 0x8ad0;
const PLAYING_HANDLES: [usize; 2] = [0x6208, 0x7608];
/// 0x144e59150: from a person to what the game knows about their looks. The
/// natives IS_PED_MALE and _IS_PED_A_COP read one bit each.
const PERSON_KIND: u32 = 3 << 17;
const PERSON_ROWS: usize = 0x0abb_eed8;
const PERSON_ROW_WORDS: usize = 0x0abb_eecc;
const PERSONS: usize = 0x0abb_eee8;
const PERSON_MALE: usize = 0x2b; // 8
const PERSON_OFFICER: usize = 0x3c; // 1
/// 0x144f68b80: from a person to what the law has on them. 0x14053c100 reads the
/// stars there.
const PERSON_LAW: usize = 0x4a;
const LAW: usize = 0x4a0;
const LAW_STARS: usize = 0x5f2c;
/// 0x1409af9a0: in there, too, is what somebody is wanted for, with a mark in the
/// lowest bits. 0x1410a9b90 reads from it who it was.
const LAW_CASE: usize = 0x8;
const CASE_WHO: usize = 0x9c;

/// 0x141b713d0, the text tag parser: colors by the hash of their name.
const COLORS: usize = 0x09e2_4db8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Subtitles are set to On (Yes in some languages).
    pub subtitles: bool,
    pub speaker_names: bool,
    /// 1 small, 2 medium, 3 large.
    pub size: i32,
    /// 0 none, 1 transparent, 2 solid.
    pub background: i32,
}

#[derive(Clone, Copy)]
pub struct Game {
    pub base: usize,
}

/// Eight bytes out of a list of four each.
fn wide(words: &[u32], at: usize) -> u64 {
    u64::from(words[at]) | u64::from(words[at + 1]) << 32
}

impl Game {
    fn at(&self, offset: usize) -> usize {
        self.base + offset
    }

    /// There is a player in a world, whether or not a menu is open.
    pub fn playing(&self) -> bool {
        pointer(self.at(PLAYER)).is_some()
    }

    /// The radio stands still because of the pause menu.
    pub fn paused(&self) -> bool {
        pointer(self.at(RADIO)).is_some_and(|r| read::<u8>(r + RADIO_PAUSED) == Some(1))
    }

    pub fn pause_flags(&self) -> [u8; 4] {
        PAUSES.map(|p| read(self.at(p)).unwrap_or(0))
    }

    /// The station object on the player's radio: their own as the driver, or
    /// that of the taxi, RydeMe or friend's car they ride in.
    fn station(&self) -> Option<usize> {
        let manager = pointer(self.at(RADIO))?;
        pointer(manager + RADIO_TUNED)
            .or_else(|| pointer(self.vehicle_radio(pointer(manager + RADIO_VEHICLE)?)? + VEHICLE_RADIO_STATION))
    }

    fn vehicle_radio(&self, vehicle: usize) -> Option<usize> {
        Some(self.extra(self.parts(vehicle)?, EXTRA_RADIO)? + VEHICLE_RADIO)
    }

    /// The parts of a person or a vehicle that have to do with sound.
    fn parts(&self, thing: usize) -> Option<usize> {
        let number = read::<u32>(thing + ENTITY_NUMBER)?;
        let (rows, words, table, parts) = match number & 0x3e_0000 {
            VEHICLE_KIND => (ROWS, ROW_WORDS, VEHICLES, VEHICLE_PARTS),
            PERSON_KIND => (PERSON_ROWS, PERSON_ROW_WORDS, PERSONS, PERSON_PARTS),
            _ => return None,
        };
        let word = (number & 0x1_ffff).wrapping_mul(read(self.at(words))?).wrapping_add(9) as usize;
        let row = read::<u16>(pointer(self.at(rows))? + word * 2).filter(|&row| row != u16::MAX)?;
        let table = pointer(self.at(table))?;
        let row = usize::from(row).checked_mul(read::<u64>(table + 0x98)? as usize)?;
        pointer(pointer(table + 0x90)?.checked_add(row)? + parts)
    }

    /// One of their extras, by the hash of what it is.
    fn extra(&self, parts: usize, what: u32) -> Option<usize> {
        let function = read::<u64>(pointer(parts)? + EXTRAS_SLOT)? as usize;
        let extras = match function.checked_sub(self.base)? {
            EXTRAS_FUNCTION => parts + EXTRAS,
            PERSON_EXTRAS_FUNCTION => parts + PERSON_EXTRAS,
            _ => return None,
        };
        if read::<u8>(extras + 0x46)? & 8 == 0 {
            return None;
        }
        // Pairs of a hash and a place in the pool.
        let mut pairs = vec![0u32; usize::from(read::<u16>(extras + 0x20)?).min(1024) * 2];
        if !copy(pointer(extras + 0x18)?, &mut pairs) {
            return None;
        }
        let place = pairs.as_chunks::<2>().0.iter().find(|pair| pair[0] == what)?[1] as usize & 0xffff;
        let pool = pointer(self.at(EXTRA_POOL))?;
        let state = read::<u32>(pointer(pool + 0x28)? + place * 4)?;
        if read::<u32>(pool + 0x30)? & !state != 0 {
            return None;
        }
        pointer(pointer(pool)? + place * read::<u32>(pool + 8)? as usize)
    }

    /// How far away something in this place sounds to the player: walls make it
    /// more, and so does the way around them.
    fn sounds_away(around: usize, place: [f32; 3], player: [f32; 3]) -> Option<f32> {
        let lost = read::<f32>(around + AROUND_LOST).filter(|lost| (0.0..=1.0).contains(lost))?;
        let (from, behind) = if read::<u8>(around + AROUND_WAY)? & 1 != 0 {
            let mut way = [0u32; 3];
            let behind = read::<f32>(around + AROUND_BEHIND).filter(|m| (0.0..1000.0).contains(m))?;
            (copy(around + AROUND_PLACE, &mut way).then(|| way.map(f32::from_bits))?, behind)
        } else {
            (place, 0.0)
        };
        // That can't be shorter than straight through the wall.
        let meters = (between(from, player)? + behind).max(between(place, player)?);
        Some(meters / (1.0 - lost).max(THROUGH))
    }

    /// What is around a person or a vehicle.
    fn around(&self, parts: usize) -> Option<usize> {
        pointer(self.extra(parts, EXTRA_AROUND)? + AROUND)
    }

    /// ... and around a sound of a voice.
    fn around_sound(&self, words: &[u32; SOUND_WORDS]) -> Option<usize> {
        let thing = || self.around(self.parts(self.thing(words[SOUND_THING])?)?);
        let voice = || self.around(pointer(address(wide(words, SOUND_VOICE))? + VOICE_PARTS)?);
        address(wide(words, SOUND_AROUND)).or_else(thing).or_else(voice)
    }

    /// How loud a line is by itself, from 0 to 1.
    fn gain(&self, words: &[u32; SOUND_WORDS]) -> Option<f32> {
        let line = address(wide(words, SOUND_LINE))?;
        let known = read::<u64>(line)? == self.at(LINE_VTABLE) as u64;
        read::<f32>(line + LINE_GAIN).filter(|gain| known && (0.0..=1.0).contains(gain))
    }

    pub fn radio(&self) -> Radio {
        let Some(manager) = pointer(self.at(RADIO)) else {
            return Radio::default();
        };
        let on = read::<u8>(manager + RADIO_ON).unwrap_or(0) != 0;
        let driving = pointer(manager + RADIO_TUNED).is_some();
        let vehicle = pointer(manager + RADIO_VEHICLE).is_some();
        let riding = !driving && vehicle;
        // 0x140643db0: without a vehicle, the one they have with them is the only
        // one that can be tuned.
        let portable = on && driving && !vehicle;
        // Zero is a station we can't read. Podcasts still work then, since no
        // other car plays them.
        let name = self.station().and_then(Self::station_name);
        let station = name.or((driving || riding && on).then_some(0));
        Radio { on, station, riding, portable, ..Radio::default() }
    }

    fn station_name(station: usize) -> Option<u32> {
        read(pointer(station + STATION_INFO)? + INFO_NAME)
    }

    /// The radios that stand around in the world, and none of those in cars.
    pub fn radios_around(&self) -> Vec<Nearby> {
        let all = || {
            let player = Self::position(pointer(self.at(PLAYER))?)?;
            let manager = pointer(self.at(RADIO))?;
            let mut found = Vec::new();
            for station in Self::pointers(Some(manager + STATIONS), manager + STATION_COUNT)? {
                let radios = Self::pointers(pointer(station + STATION_RADIOS), station + STATION_RADIO_COUNT);
                let Some(name) = Self::station_name(station) else {
                    continue;
                };
                found.extend(
                    radios.into_iter().flatten().filter_map(|radio| Self::nearby(radio, station, name, player)),
                );
            }
            Some(found)
        };
        all().unwrap_or_default()
    }

    /// The pointers in a list, and where it says how many they are.
    fn pointers(at: Option<usize>, count: usize) -> Option<Vec<usize>> {
        let mut all = vec![0u64; read::<u32>(count)?.min(256) as usize];
        (!all.is_empty() && copy(at?, &mut all)).then(|| all.into_iter().filter_map(address).collect())
    }

    fn nearby(id: usize, station: usize, name: u32, player: [f32; 3]) -> Option<Nearby> {
        let kind = read::<u32>(id + RADIO_KIND).filter(|&kind| kind != IN_A_CAR)?;
        let raw = |at: usize| read(at).zip(read(at + 4)).zip(read(at + 8)).map(|((x, y), z)| [x, y, z]);
        let place = match kind {
            IN_A_THING => pointer(id + RADIO_OWNER).and_then(Self::position).or_else(|| raw(id + RADIO_PLACE)),
            PLACE_ELSEWHERE => pointer(id + RADIO_PLACE).and_then(raw),
            _ => raw(id + RADIO_PLACE),
        };
        let place = place.filter(|&place| place != [0.0; 3])?;
        Some(Nearby {
            id,
            kind,
            station,
            name,
            on: read::<u8>(id + RADIO_PLAYS)? != 0,
            loud: read(id + RADIO_LOUD)?,
            meters: between(place, player)?,
        })
    }

    /// What the tuned station is playing. More than one while it crosses over
    /// from one track to the next.
    pub fn tracks(&self) -> Vec<Track> {
        self.station().map_or(Vec::new(), Self::tracks_of)
    }

    pub fn tracks_of(station: usize) -> Vec<Track> {
        let list = || {
            let count = read::<u32>(station + STATION_TRACK_COUNT)?.min(16) as usize;
            let mut tracks = Vec::new();
            for i in 0..count {
                let Some(track) = pointer(pointer(station + STATION_TRACKS)? + i * 8) else {
                    continue;
                };
                let mut words = vec![0u32; TRACK_SIZE / 4];
                if !copy(track, &mut words) {
                    continue;
                }
                let live = words[TRACK_LIVE / 4] >> 16 & 0xff == 1;
                if !matches!((words[TRACK_STATE / 4], live), (4 | 5, _) | (2 | 3, true)) {
                    continue;
                }
                let at = TRACK_SECONDS / 4;
                let seconds = f64::from_bits(wide(&words, at));
                let category = words[TRACK_CATEGORY / 4];
                let mut names = [0; 2];
                for (name, info) in names.iter_mut().zip(TRACK_INFO) {
                    let mut more = [0u32; 16];
                    if pointer(track + info).is_some_and(|p| copy(p, &mut more)) {
                        *name = more[INFO_NAME / 4];
                        words.extend(more);
                    }
                }
                tracks.push(Track { seconds: if seconds.is_finite() { seconds } else { 0.0 }, category, names, words });
            }
            Some(tracks)
        };
        list().unwrap_or_default()
    }

    /// Handles of the lines in the game's subtitle box; 0 is a free place.
    pub fn subtitle_handles(&self) -> Option<[u32; 3]> {
        let queue = pointer(self.at(SUBTITLES))?;
        // All three at once: this runs in every frame that has a line of ours.
        let first = SUBTITLE_PLACES[0];
        let mut words = [0u32; (SUBTITLE_PLACES[2] - SUBTITLE_PLACES[0]) / 4 + 1];
        copy(queue + first + SUBTITLE_HANDLE, &mut words).then(|| SUBTITLE_PLACES.map(|p| words[(p - first) / 4]))
    }

    /// Whether the function for that is where we know it.
    pub fn can_take_down(&self) -> bool {
        let mut code = [0u8; 16];
        copy(self.at(TAKE_DOWN), &mut code) && code == TAKE_DOWN_CODE
    }

    /// Takes a line down, one of the game's own as well.
    pub fn take_down(&self, mut handle: u32) {
        let Some(queue) = pointer(self.at(SUBTITLES)).filter(|_| handle != 0 && self.can_take_down()) else {
            return;
        };
        // SAFETY: that is the function, going by its code, and the place it
        // works on. A number that isn't in the box anymore is simply not found.
        unsafe {
            let take_down: extern "C" fn(usize, *mut u32) = std::mem::transmute(self.at(TAKE_DOWN));
            take_down(queue, &mut handle);
        }
    }

    /// What the line with this handle says, marks and all.
    pub fn subtitle(&self, handle: u32) -> Option<String> {
        let queue = pointer(self.at(SUBTITLES)).filter(|_| handle != 0)?;
        let there = |place: &usize| read(queue + place + SUBTITLE_HANDLE) == Some(handle);
        let place = SUBTITLE_PLACES.into_iter().find(there)?;
        let line = text(read::<u64>(queue + place)? as usize)?;
        // The game may have taken it down while we were reading.
        there(&place).then_some(line)
    }

    pub fn options(&self) -> Option<Options> {
        let owner = pointer(pointer(self.at(OPTIONS))? + 8)?;
        if read::<u64>(owner)? != self.at(OPTIONS_VTABLE) as u64 {
            return None;
        }
        let values = owner + OPTIONS_VALUES;
        Some(Options {
            subtitles: read::<i32>(values + 0x360)? == 2,
            speaker_names: read::<u8>(values + 0x370)? != 0,
            size: read(values + 0x2f8)?,
            background: read(values + 0x364)?,
        })
    }

    /// The one of the world's videos that Bink knows by this handle.
    fn movie(&self, bink: usize) -> Option<usize> {
        let count = read::<u32>(self.at(MOVIE_COUNT))?.min(64) as usize;
        let mut all = (0..count).map(|i| self.at(MOVIES) + i * MOVIE_SIZE);
        all.find(|m| pointer(m + MOVIE_PLAYER).is_some_and(|p| read::<u64>(p + PLAYER_VIDEO) == Some(bink as u64)))
    }

    /// A thing in the world, if it's still there.
    fn thing(&self, handle: u32) -> Option<usize> {
        let (place, pool) = ((handle & 0x1_ffff) as usize, (handle >> 17 & 0x1f) as usize);
        if place == 0x1_ffff {
            return None;
        }
        let pool = pointer(self.at(POOLS) + pool * 8)?;
        let (state, there) = (read::<u32>(pointer(pool + 0x28)? + place * 4)?, read::<u32>(pool + 0x30)?);
        if state >> 17 & 0x3ff != handle >> 22 || state & there != there {
            return None;
        }
        Some(pointer(pool)? + place * read::<u32>(pool + 8)? as usize)
    }

    /// How far apart two things are, in meters.
    fn apart(a: usize, b: usize) -> Option<f32> {
        between(Self::position(a)?, Self::position(b)?)
    }

    /// The places in a pool that are taken.
    fn taken(pool: usize) -> Option<Vec<usize>> {
        let (size, there) = (read::<u32>(pool + 0xc)?, read::<u32>(pool + 0x30)?);
        let mut states = vec![0u32; size.min(1 << 14) as usize];
        let taken = |(place, state): (usize, &u32)| (state & there == there).then_some(place);
        copy(pointer(pool + 0x28)?, &mut states).then(|| states.iter().enumerate().filter_map(taken).collect())
    }

    /// What has this place in a pool, if it's of the right kind.
    fn part<const WORDS: usize>(&self, pool: usize, place: usize, kind: usize) -> Option<[u64; WORDS]> {
        let mut part = [0u64; WORDS];
        let at = pointer(pool)?.checked_add(place.checked_mul(read::<u32>(pool + 8)? as usize)?)?;
        (copy(at, &mut part) && part[0] == self.at(kind) as u64).then_some(part)
    }

    /// What a list of pointers has in it. A list is where they are, and in the
    /// lower half of the next word how many.
    fn list([at, count]: [u64; 2]) -> Vec<usize> {
        let mut all = vec![0u64; usize::from(count as u16).min(64)];
        let there = !all.is_empty() && copy(at as usize, &mut all);
        all.iter().filter(|_| there).map(|&p| p as usize).collect()
    }

    /// Every sound of a voice.
    fn voices(&self) -> Option<Vec<usize>> {
        let pool = pointer(self.at(SOUNDS))?;
        let (first, size) = (pointer(pool)?, read::<u32>(pool + 8)? as usize);
        Some(Self::taken(pool)?.into_iter().map(|place| first + place * size).collect())
    }

    /// What a sound of a voice is like now, and the hashes of its line's name.
    fn sound(at: usize) -> Option<([u32; SOUND_WORDS], [u32; 2])> {
        let (mut words, mut names) = ([0; SOUND_WORDS], [0; 2]);
        let line = copy(at, &mut words).then(|| address(wide(&words, SOUND_LINE)))??;
        // What headquarters and helicopters say has a take, but no name.
        let known =
            copy(line + LINE_NAMES, &mut names) && (names[1] != 0 || names[0] != 0 && Self::air(&words).is_some());
        known.then_some((words, names))
    }

    fn is_live(state: u32) -> bool {
        state == SOUND_PLAYS || SOUND_READY.contains(&state)
    }

    fn tags(words: &[u32; SOUND_WORDS]) -> &[u32] {
        &words[SOUND_TAGS..][..words[SOUND_TAG_COUNT].min(4) as usize]
    }

    /// Where a sound of a voice comes out, if it's on the police radio.
    fn air(words: &[u32; SOUND_WORDS]) -> Option<Air> {
        Self::tags(words).iter().find_map(|&tag| match tag {
            TAG_EARS => Some(Air::Ears),
            TAG_AROUND => Some(Air::Around),
            _ => None,
        })
    }

    /// For how long a sound has been playing, in ms.
    fn played(&self, words: &[u32; SOUND_WORDS]) -> Option<u32> {
        let group = read::<u32>(address(wide(words, SOUND_LINE))? + LINE_GROUP).filter(|&group| group < 16)?;
        let clock = read::<u32>(self.at(GROUP_CLOCKS) + group as usize * GROUP_CLOCK_SIZE)?;
        clock.checked_sub(words[SOUND_BEGAN])
    }

    /// The line of a sound of a voice.
    fn line(sound: usize) -> Option<Line> {
        let (words, [take, name]) = Self::sound(sound)?;
        let how = match words[SOUND_LOUD] {
            1 => How::Shouted,
            2 => How::Megaphone,
            3 => How::InEars,
            _ => How::Spoken,
        };
        let live = Self::is_live(words[SOUND_STATE]);
        Some(Line { name, take, live, how, air: Self::air(&words), sound })
    }

    /// The sound of a line, if it still plays that one.
    fn sound_of(line: &Line) -> Option<[u32; SOUND_WORDS]> {
        Self::sound(line.sound).filter(|&(_, [_, name])| name == line.name).map(|(words, _)| words)
    }

    /// A list of the game's that starts with a text each. That's a pointer and
    /// more, or up to 15 letters in place. The last byte says which, and how
    /// many: 0x80 for none.
    fn some_texts<const WORDS: usize>(at: u64, count: u32) -> Option<Vec<[u32; WORDS]>> {
        let mut texts = vec![0u32; (count & 0xffff).min(16) as usize * WORDS];
        if !texts.is_empty() && !copy(at as usize, &mut texts) {
            return None;
        }
        let mut texts = texts.as_chunks::<WORDS>().0.to_vec();
        texts.retain(|t| wide(t, 0) != 0 && t[3] >> 24 != 0x80);
        Some(texts)
    }

    /// The letters of one of those.
    fn letters(found: &[u32]) -> Option<String> {
        if found[3] >> 31 == 0 {
            return text(wide(found, 0) as usize);
        }
        let bytes = found.iter().flat_map(|word| word.to_le_bytes());
        String::from_utf8(bytes.take((found[3] >> 24 & 0x7f) as usize).collect()).ok()
    }

    /// The game's own texts for what a sound says.
    fn texts(words: &[u32; SOUND_WORDS]) -> Option<Vec<[u32; TEXT_WORDS]>> {
        Self::some_texts(wide(words, SOUND_TEXTS), words[SOUND_TEXT_COUNT])
    }

    /// The numbers of those that are on screen; `None` if the lists don't look
    /// the way we know them.
    fn texts_up(&self) -> Option<Vec<u32>> {
        let mut lists = [0u64; TEXTS_UP_LISTS.end];
        if !copy(pointer(self.at(TEXTS_UP))?, &mut lists) {
            return None;
        }
        let mut up = Vec::new();
        for &[size, at] in lists[TEXTS_UP_LISTS].as_chunks::<2>().0 {
            let (fit, count) = (size as u32, (size >> 32) as u32);
            let mut some = vec![0u32; count.min(256) as usize];
            if count > fit || !some.is_empty() && !copy(at as usize, &mut some) {
                return None;
            }
            up.append(&mut some);
        }
        Some(up)
    }

    /// All that the game would like to have on screen now, in the same way.
    fn texts_asked_for(&self) -> Option<Vec<[u32; ENTRY_WORDS]>> {
        let all = pointer(self.at(TEXTS_UP))?;
        let groups = read::<u32>(all + TEXT_GROUPS).filter(|&groups| groups <= 64)? as usize;
        let mut table = vec![0u32; groups * GROUP_WORDS];
        if groups > 0 && !copy(pointer(all + TEXT_TABLE)?, &mut table) {
            return None;
        }
        let there = |group: &[u32], i: usize| group[i / 4] >> (i % 4 * 8) & 0x80 == 0;
        let entries = table.as_chunks::<GROUP_WORDS>().0.iter().flat_map(|group| {
            let entries = group[GROUP_ENTRIES..].as_chunks::<ENTRY_WORDS>().0.iter().enumerate();
            entries.filter(|&(i, _)| there(group, i)).map(|(_, entry)| *entry)
        });
        Some(entries.collect())
    }

    /// Where in the box these of its texts are, as far as they are there.
    pub fn handles_of(&self, numbers: &[u32]) -> Vec<u32> {
        if numbers.is_empty() {
            return Vec::new();
        }
        let asked = self.texts_asked_for().unwrap_or_default();
        let ours = asked.iter().filter(|entry| numbers.contains(&entry[0]) && entry[ENTRY_HANDLE] != 0);
        ours.map(|entry| entry[ENTRY_HANDLE]).collect()
    }

    /// How long the game makes a text wait before it comes up, in ms.
    pub fn texts_wait(&self) -> u32 {
        let which = read::<u8>(self.at(TEXT_WAITS) + 12).filter(|&which| which < 3);
        let ms = which.and_then(|which| read::<f32>(self.at(TEXT_WAITS) + usize::from(which) * 4));
        ms.filter(|ms| (0.0..1000.0).contains(ms)).unwrap_or(0.0) as u32
    }

    /// Whether what this handle stands for still plays.
    fn plays(&self, handle: u64) -> bool {
        let (id, place, group) = (handle as u32, (handle >> 32) as usize & 0x7ff, (handle >> 48) as usize & 0x1f);
        let handles = (group & 0xf) * PLAYING_GROUP + PLAYING_HANDLES[group >> 4] + place * 4;
        id != 0
            && place != 0x7ff
            && group & 0xf != 0xf
            && pointer(self.at(PLAYING)).is_some_and(|all| read(all + handles) == Some(id))
    }

    /// How far away the nearest of these police radios is that can be heard.
    fn nearest_radio(&self, (pool, kind): (usize, usize)) -> Option<f32> {
        let (player, pool) = (pointer(self.at(PLAYER))?, pointer(self.at(pool))?);
        let radios = Self::taken(pool)?.into_iter().filter_map(|place| self.part(pool, place, kind));
        let on = radios.filter(|r: &[u64; POLICE_RADIO_WORDS]| POLICE_RADIO_SOUNDS.iter().any(|&s| self.plays(r[s])));
        let meters = on.filter_map(|r| Self::apart(r[POLICE_RADIO_OWNER] as usize, player));
        Some(meters.fold(f32::INFINITY, f32::min))
    }

    /// One kind of what the game keeps about a person: its place in their list,
    /// and in the list of all kinds.
    fn row(&self, number: u32, place: usize, kind: usize) -> Option<usize> {
        let word = (number & 0x1_ffff).wrapping_mul(read(self.at(PERSON_ROW_WORDS))?) as usize + place;
        let row = read::<u16>(pointer(self.at(PERSON_ROWS))? + word * 2).filter(|&row| row != u16::MAX)?;
        let table = pointer(self.at(PERSONS))?;
        pointer(table + kind)?.checked_add(usize::from(row).checked_mul(read::<u64>(table + kind + 8)? as usize)?)
    }

    /// The player's number, and what the law has on them.
    fn law(&self) -> Option<(u32, usize)> {
        let number = read::<u32>(pointer(self.at(PLAYER))? + ENTITY_NUMBER)?;
        Some((number, (number & 0x3e_0000 == PERSON_KIND).then(|| self.row(number, PERSON_LAW, LAW))??))
    }

    /// Whether there's a case against the player.
    fn case(&self) -> Option<bool> {
        let (number, law) = self.law()?;
        match read::<u64>(law + LAW_CASE)? & !15 {
            0 => Some(false),
            case => read::<u32>(address(case)? + CASE_WHO).map(|who| who == number),
        }
    }

    /// The player's stars.
    fn stars(&self) -> Option<i32> {
        let (_, law) = self.law()?;
        read::<i32>(law + LAW_STARS).filter(|stars| (0..=6).contains(stars))
    }

    /// Whether the player has the scanner.
    fn scanner(&self) -> Option<bool> {
        read::<u8>(self.at(SCANNER)).filter(|&has| has < 2).map(|has| has == 1)
    }

    /// Whether somebody is a man, and whether they are with the police.
    fn looks(&self, person: usize) -> Option<(bool, bool)> {
        let number = read::<u32>(person + ENTITY_NUMBER)?;
        if number & 0x3e_0000 != PERSON_KIND {
            return None;
        }
        let looks = self.row(number, 0x12, 0x120)?;
        Some((read::<u8>(looks + PERSON_MALE)? & 8 != 0, read::<u8>(looks + PERSON_OFFICER)? & 1 != 0))
    }

    fn position(thing: usize) -> Option<[f32; 3]> {
        let mut at = [0u32; 4];
        if !copy(thing + POSITION, &mut at) {
            return None;
        }
        let square = |i: u32| f32::from((at[3] >> i) as i16) * 32.0;
        let [x, y, z] = [at[0], at[1], at[2]].map(f32::from_bits);
        Some([x + square(0), y + square(16), z])
    }

    /// Where the nearest thing is that shows this video.
    fn place(&self, movie: usize) -> Option<Place> {
        if read::<u8>(movie + MOVIE_FRONT)? != 0 {
            return Some(Place::Front);
        }
        let mut screens = [0u32; 32 * 5];
        if !copy(movie + MOVIE_SCREENS, &mut screens) {
            return None;
        }
        let player = pointer(self.at(PLAYER)).and_then(Self::position);
        let away = |[handle, _, _, squared, loud]: [u32; 5]| {
            let there = Self::position(self.thing(handle)?)?;
            let ours = player.map(|p| p.iter().zip(there).map(|(a, b)| (a - b).powi(2)).sum());
            let meters = ours.unwrap_or(f32::from_bits(squared)).sqrt();
            meters.is_finite().then_some((meters, f32::from_bits(loud)))
        };
        let nearest = screens.as_chunks().0.iter().filter_map(|&s| away(s)).min_by(|a, b| a.0.total_cmp(&b.0));
        Some(nearest.map_or(Place::Nowhere, |(meters, decibels)| Place::World { meters, decibels }))
    }

    /// The colors text can have: name hash and four bytes as stored.
    pub fn colors(&self) -> Vec<(u32, [u8; 4])> {
        let table = || {
            let colors = pointer(self.at(COLORS))?;
            let entries = pointer(colors + 0x28)?;
            let count = usize::from(read::<u16>(colors + 0x30)?).min(8192);
            // Each color comes in four versions; this says which is in use.
            let version = (read::<u32>(colors + 0x50)? & 3) as usize;
            let mut words = vec![0u32; count * 5];
            copy(entries, &mut words)
                .then(|| words.as_chunks::<5>().0.iter().map(|e| (e[0], e[1 + version].to_le_bytes())).collect())
        };
        table().unwrap_or_default()
    }
}

impl Source for Game {
    fn reading(&self, bink: usize) -> Option<Reading> {
        let mut clock = [0u32; 3];
        if !copy(bink + VIDEO_FRAME, &mut clock) || clock[1] == 0 {
            return None;
        }
        let [frame, rate, per] = clock.map(u64::from);
        // They count from one.
        let ms = (frame.saturating_sub(1) * per * 1000 / rate).min(u32::MAX.into()) as u32;
        let place = self.movie(bink).map_or(Some(Place::Front), |movie| self.place(movie))?;
        Some(Reading { ms, place })
    }

    fn lines(&self, bink: usize) -> Option<Vec<(u32, u32)>> {
        let Some(movie) = self.movie(bink) else {
            return Some(Vec::new());
        };
        if read::<u32>(movie + MOVIE_TEXT_STATE)? != TEXT_LOADED {
            return None;
        }
        let text = pointer(movie + MOVIE_TEXT)?;
        let (events, count) = (pointer(text + 0x20)?, usize::from(read::<u16>(text + 0x28)?));
        let line = |i: usize| {
            let event = pointer(events + i * 8)?;
            let (at, kind) = (read::<u32>(event)?, read::<u32>(event + 4)?);
            let seconds = read::<u32>(pointer(event + 0x10).filter(|_| kind == EVENT_LINE)? + 8)?;
            let [at, seconds] = [at, seconds].map(f32::from_bits);
            Some(((at * 1000.0) as u32, ((at + seconds) * 1000.0) as u32))
        };
        Some((0..count.min(4096)).filter_map(line).collect())
    }

    fn wishes(&self, bink: usize) -> Option<Vec<Wish>> {
        let Some(movie) = self.movie(bink) else {
            return Some(Vec::new());
        };
        let mut screens = [0u32; 32 * 5];
        if !copy(movie + MOVIE_SCREENS, &mut screens) {
            return None;
        }
        let (asked, up) = (self.texts_asked_for()?, self.texts_up()?);
        let (now, waits) = (read::<u32>(self.at(TEXT_CLOCK))?, self.texts_wait());
        let wish = |entry: &[u32; ENTRY_WORDS]| {
            let since = now.checked_sub(entry[ENTRY_ASKED])?;
            let (text, foreign) = without_label(&plain(&Self::letters(&entry[ENTRY_TEXT..])?));
            Some(Wish {
                number: entry[0],
                text: Some(text).filter(|text| !text.is_empty())?,
                foreign,
                ours: false,
                up: up.contains(&entry[0]),
                ms: since.saturating_sub(waits),
                left_ms: entry[ENTRY_MS].saturating_sub(since),
                asked_ms: since,
            })
        };
        // The first screen, or another one by now. That can be none.
        let ours = |source| {
            let nothing = source & 0x1_ffff == 0x1_ffff;
            source == screens[0] || !nothing && screens.as_chunks::<5>().0.iter().any(|screen| screen[0] == source)
        };
        let from_here = |entry: &&[u32; ENTRY_WORDS]| entry[ENTRY_KIND] == KIND_VIDEO && ours(entry[ENTRY_SOURCE]);
        Some(asked.iter().filter(from_here).filter_map(wish).collect())
    }
}

impl People for Game {
    fn talkers(&self) -> Option<Vec<Talker>> {
        let pool = pointer(self.at(TALKERS))?;
        let mut all = Vec::new();
        for place in Self::taken(pool)? {
            let Some(part) = self.part::<TALKER_WORDS>(pool, place, TALKER_VTABLE) else {
                continue;
            };
            let sounds = Self::list([part[TALKER_SOUNDS], part[TALKER_SOUND_COUNT]]);
            let mut lines: Vec<_> = sounds.into_iter().filter_map(Self::line).collect();
            let last = (part[TALKER_LAST] >> 32) as u32;
            let last = Line { name: last, take: 0, live: false, how: How::Spoken, air: None, sound: 0 };
            lines.extend((last.name != 0).then_some(last));
            if !lines.is_empty() && part[TALKER_OWNER] != 0 {
                all.push(Talker { place: place as u32, owner: part[TALKER_OWNER] as usize, lines });
            }
        }
        Some(all)
    }

    fn person(&self, place: u32, owner: usize) -> Option<Person> {
        // Their place may have gone to somebody else.
        let part = self.part::<TALKER_WORDS>(pointer(self.at(TALKERS))?, place as usize, TALKER_VTABLE)?;
        if part[TALKER_OWNER] as usize != owner {
            return None;
        }
        let player = pointer(self.at(PLAYER))?;
        let looks = self.looks(owner);
        let (at, ours) = (Self::position(owner)?, Self::position(player)?);
        let around = self.parts(owner).and_then(|parts| self.around(parts));
        Some(Person {
            meters: between(at, ours)?,
            sounds: around.and_then(|around| Self::sounds_away(around, at, ours)),
            at: Some(at),
            player: owner == player,
            man: looks.map(|l| l.0),
            officer: looks.is_some_and(|l| l.1),
        })
    }

    fn sounds(&self) -> Vec<Line> {
        self.voices().unwrap_or_default().into_iter().filter_map(Self::line).collect()
    }

    fn source(&self, line: &Line) -> Option<Person> {
        let (words, player) = (Self::sound_of(line)?, pointer(self.at(PLAYER))?);
        let owner = address(wide(&words, SOUND_VOICE)).and_then(|voice| pointer(voice + VOICE_OWNER));
        let looks = owner.and_then(|o| self.looks(o));
        // One without a place is as loud wherever the player goes.
        let place = [words[0], words[1], words[2]].map(f32::from_bits);
        let nowhere = place == [0.0; 3];
        let ours = Self::position(player)?;
        let meters = if nowhere { 0.0 } else { between(place, ours)? };
        let sounds = self.around_sound(&words).filter(|_| !nowhere);
        let sounds = sounds.and_then(|around| Self::sounds_away(around, place, ours));
        Some(Person {
            meters,
            sounds: sounds.or_else(|| (owner.is_none() && !nowhere).then_some(meters * FROM_NOBODY)),
            at: (!nowhere).then_some(place),
            player: owner == Some(player),
            man: looks.map(|l| l.0),
            officer: looks.is_some_and(|l| l.1),
        })
    }

    fn clock(&self, line: &Line) -> Clock {
        match Self::sound_of(line) {
            Some(words) if words[SOUND_STATE] == SOUND_PLAYS => Clock::Plays(self.played(&words)),
            Some(words) if SOUND_READY.contains(&words[SOUND_STATE]) => Clock::Ready,
            _ => Clock::Gone,
        }
    }

    fn own(&self, line: &Line) -> Own {
        let Some(words) = Self::sound_of(line) else {
            return Own::Unknown;
        };
        if words[SOUND_LABEL] == 0 || words[SOUND_KIND] == 0 {
            return Own::Nothing;
        }
        let state = words[SOUND_TEXT_STATE];
        let Some(texts) = Self::texts(&words).filter(|_| state & LOOKED_UP != 0) else {
            return Own::Unknown;
        };
        let asked: Vec<_> = texts.iter().filter(|t| t[TEXT_ASKED] >> 24 != 0).collect();
        let one_of_them = |up: Vec<u32>| asked.iter().any(|t| up.contains(&t[TEXT_NUMBER]));
        // When the last one it has asked for could be up.
        let due = |text: &[u32; TEXT_WORDS]| text[TEXT_DUE].saturating_add(self.texts_wait());
        match asked.last() {
            _ if texts.is_empty() => Own::Nothing,
            Some(_) if self.texts_up().is_some_and(one_of_them) => Own::Shown,
            _ if state & KEPT != 0 => Own::Kept,
            Some(last) if self.played(&words).is_some_and(|ms| ms < due(last)) => Own::Due(due(last)),
            Some(_) => Own::Dropped,
            None if state & SHOWS != 0 => Own::Due(due(&texts[0])),
            None => Own::LeftOut,
        }
    }

    fn own_text(&self, line: &Line) -> Vec<(u32, String)> {
        let Some(words) = Self::sound_of(line) else {
            return Vec::new();
        };
        let fronts = Self::some_texts::<4>(wide(&words, SOUND_FRONTS), words[SOUND_FRONT_COUNT]).unwrap_or_default();
        let front: String = fronts.iter().filter_map(|f| Self::letters(f)).collect();
        let texts = Self::texts(&words).unwrap_or_default();
        texts.iter().filter_map(|t| Some((t[TEXT_DUE], front.clone() + &Self::letters(t)?))).collect()
    }

    fn gain(&self, line: &Line) -> Option<f32> {
        Self::sound_of(line).and_then(|words| Game::gain(self, &words))
    }

    fn aboard(&self) -> bool {
        let radio = Game::radio(self);
        radio.riding && !radio.on
    }

    fn hunted(&self) -> Option<bool> {
        self.stars().map(|stars| stars > 0)
    }

    fn scanner(&self) -> Option<bool> {
        Game::scanner(self)
    }

    fn radio(&self) -> Option<f32> {
        POLICE_RADIOS.into_iter().filter_map(|radios| self.nearest_radio(radios)).reduce(f32::min)
    }

    fn study(&self, line: Option<&Line>) -> Option<String> {
        let player = pointer(self.at(PLAYER)).and_then(Self::position);
        let meters = |words: &[u32; SOUND_WORDS]| {
            let place = [words[0], words[1], words[2]].map(f32::from_bits);
            let meters = player.and_then(|p| between(place, p)).filter(|_| place != [0.0; 3]);
            meters.map_or("nowhere".into(), |m| format!("{m:.0} m away"))
        };
        let mut all = vec![match People::radio(self) {
            Some(meters) => format!("nearest radio {meters:.0} m"),
            None => "no list of radios".into(),
        }];
        all.push(format!("stars {:?}, case {:?}, scanner {:?}", self.stars(), self.case(), self.scanner()));
        let calls = Self::list([CALLS, CALLS + 8].map(|at| read(self.at(at)).unwrap_or(0)));
        let of = |call: usize| [CALL_TOPIC, CALL_EARS, CALL_WAY].map(|at| read::<u32>(call + at).unwrap_or(u32::MAX));
        let calls: Vec<_> = calls.into_iter().map(of).collect();
        all.push(format!("calls (about, for, way) {calls:?}"));
        if let Some(words) = line.and_then(Self::sound_of) {
            let texts = Self::texts(&words).unwrap_or_default();
            let texts: Vec<_> = texts.iter().map(|t| (t[TEXT_NUMBER], t[TEXT_DUE], t[TEXT_ASKED] >> 24)).collect();
            let (tags, state) = (Self::tags(&words), words[SOUND_TEXT_STATE]);
            let played = self.played(&words).map_or("we can't tell how long".into(), |ms| format!("{ms} ms"));
            all.push(format!("its sound has tags {tags:x?}, state {state:x}, has played {played}"));
            all.push(format!("texts (number, due, asked for) {texts:?} with {:?} up", self.texts_up()));
        }
        for sound in self.voices().unwrap_or_default() {
            let mut words = [0; SOUND_WORDS];
            let plays = copy(sound, &mut words) && Self::is_live(words[SOUND_STATE]);
            let Some(air) = Self::air(&words).filter(|_| plays) else {
                continue;
            };
            let voice = (wide(&words, SOUND_VOICE) as usize).wrapping_sub(self.base);
            let mut names = [0u32; 2];
            let _ = address(wide(&words, SOUND_LINE)).is_some_and(|line| copy(line + LINE_NAMES, &mut names));
            let [take, name] = names;
            let ours = if line.is_some_and(|l| l.sound == sound) { ", this one" } else { "" };
            let state = words[SOUND_STATE];
            all.push(format!(
                "on the radio: {air:?}, voice {voice:x}, line {name:x}, take {:x}, state {state}, {}{ours}",
                take & ID,
                meters(&words)
            ));
        }
        Some(all.join("; "))
    }
}
