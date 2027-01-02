//! The songs on the radio: their names when they begin, and the words from a
//! file that the player has put into the lyrics folder. The mod comes with none.
//!
//! The game says which song a station plays, by a number that `songs.txt` has
//! the name for. Where in the song it is, we have to find out: the description
//! of a track is a page of numbers, and one that goes up by a second per second
//! and stays below the length of the song is its clock.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::clips::plain;
use crate::director::{Radio, Track};
use crate::settings::Settings;

/// Every song's description has this for its first name.
const A_SONG: u32 = 0x2be4_2a81;
/// It has to have been playing for this long: one song fades into the next, and
/// the game has that in its list before there's anything to hear.
const HEARD: Duration = Duration::from_millis(4000);
/// Nobody on the station has said anything for this long: the DJ often goes on
/// over the next song, or a jingle does.
const SAID: Duration = Duration::from_millis(2500);
/// A radio that stands around may be this far away, as a share of from how far
/// its subtitles show. Farther away, a song is just a murmur.
const CLEAR: f32 = 0.6;
/// From then on it has this long to find room.
const FIND_ROOM: Duration = Duration::from_secs(20);
/// The same song isn't announced again until it has been gone for this long:
/// the radio is off for a moment whenever somebody gets out of a car.
const AGAIN: Duration = Duration::from_secs(180);
/// The game may leave a track out of its list for a moment.
const GONE: Duration = Duration::from_millis(1500);
/// If the station has been on for this long when a song turns up, it has just
/// begun.
const TUNED: Duration = Duration::from_millis(1500);
/// How far apart the looks for the clock are, by how much it may be off, and
/// after how many tries we give up.
const APART: Duration = Duration::from_millis(1500);
const OFF_MS: f64 = 120.0;
const TRIES: u32 = 4;
/// A line of a song stays this long if none comes after it.
const LONGEST_MS: u32 = 8000;
/// The numbers of our lines: the name, and then the words.
const NAME: u32 = 0;

pub struct Names {
    names: HashMap<u32, (String, String)>,
    /// Where the player's own files are.
    folder: PathBuf,
}

impl Names {
    pub fn read(text: &str, folder: &Path) -> Self {
        let song = |line: &str| {
            let mut parts = line.split('\t');
            let number = u32::from_str_radix(parts.next()?.trim(), 16).ok()?;
            Some((number, (plain(parts.next()?), plain(parts.next()?))))
        };
        let names = text.lines().filter(|line| !line.starts_with('#')).filter_map(song).collect();
        Self { names, folder: folder.to_owned() }
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// How many files the player has put there.
    pub fn files(&self) -> usize {
        self.lrc().count()
    }

    fn lrc(&self) -> impl Iterator<Item = PathBuf> {
        let files = std::fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|file| file.path());
        files.filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("lrc")))
    }

    /// The file for a song: "Artist - Name.lrc" or "Name.lrc", or with its
    /// number. Only letters and digits count, big or small.
    fn file(&self, number: u32) -> Option<PathBuf> {
        let fit = |f: PathBuf| Some((self.fits(number, f.file_stem()?.to_str()?)?, f));
        self.lrc().filter_map(fit).min().map(|(_, file)| file)
    }

    /// How well a file's name fits a song, 0 for best.
    fn fits(&self, number: u32, file: &str) -> Option<u8> {
        if file.trim().eq_ignore_ascii_case(&format!("{number:08x}")) {
            return Some(0);
        }
        let (name, artist) = self.names.get(&number)?;
        let (name, artist) = (letters(name), letters(artist));
        // The first of them is enough, or the ones that sing along.
        let artist_fits = |a: &str| !a.is_empty() && (artist.contains(a) || a.contains(&artist));
        let split = file.match_indices(" - ").any(|(at, dash)| {
            let (a, b) = (letters(&file[..at]), letters(&file[at + dash.len()..]));
            b == name && artist_fits(&a) || a == name && artist_fits(&b)
        });
        match split {
            true => Some(1),
            false => (!name.is_empty() && letters(file) == name).then_some(2),
        }
    }
}

fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The lines of an .lrc file and the ms that each begins at. One without words
/// is a pause.
pub fn lyrics(text: &str) -> Vec<(u32, String)> {
    let time = |tag: &str| {
        let (minutes, seconds) = tag.split_once(':')?;
        let minutes: f64 = minutes.trim().parse::<u32>().ok()?.into();
        let seconds: f64 = seconds.trim().replace(':', ".").parse().ok()?;
        (0.0..1000.0).contains(&seconds).then_some((minutes * 60.0 + seconds) * 1000.0)
    };
    let mut sooner = 0.0;
    let mut lines = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let (mut rest, mut times) = (line.trim(), Vec::new());
        while let Some((tag, more)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            match (time(tag), tag.split_once(':')) {
                (Some(ms), _) => times.push(ms),
                // Above zero is for words that should come sooner.
                (None, Some((key, value))) if key.trim().eq_ignore_ascii_case("offset") => {
                    sooner = value.trim().trim_start_matches('+').parse().unwrap_or(0.0);
                }
                _ => {}
            }
            rest = more.trim_start();
        }
        // Some have a time for every word, too.
        let mut words = String::new();
        for (i, part) in rest.split('<').enumerate() {
            match part.split_once('>').filter(|(tag, _)| i > 0 && time(tag).is_some()) {
                Some((_, after)) => words += after,
                None if i > 0 => words = words + "<" + part,
                None => words += part,
            }
        }
        lines.extend(times.into_iter().map(|ms| (ms, plain(&words))));
    }
    let mut lines: Vec<_> = lines.into_iter().map(|(ms, words)| ((ms - sooner).max(0.0) as u32, words)).collect();
    lines.sort_by_key(|line| line.0);
    lines
}

/// A file as text. Old ones aren't always UTF-8.
fn text_of(file: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(file)?;
    Ok(String::from_utf8(bytes).unwrap_or_else(|e| e.as_bytes().iter().map(|&b| char::from(b)).collect()))
}

/// How a number says where in a song it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Ms,
    Samples,
    Seconds,
    MsFloat,
    SecondsDouble,
}

impl Unit {
    const ALL: [Self; 5] = [Self::Ms, Self::Samples, Self::Seconds, Self::MsFloat, Self::SecondsDouble];

    /// The number at this place of a description, in ms.
    fn ms(self, words: &[u32], at: usize) -> Option<f64> {
        let word = *words.get(at)?;
        let ms = match self {
            Self::Ms => word.into(),
            Self::Samples => f64::from(word) / 48.0,
            Self::Seconds => f64::from(f32::from_bits(word)) * 1000.0,
            Self::MsFloat => f32::from_bits(word).into(),
            Self::SecondsDouble => f64::from_bits(u64::from(*words.get(at + 1)?) << 32 | u64::from(word)) * 1000.0,
        };
        ms.is_finite().then_some(ms)
    }
}

/// Finds the number in a track's description that says where the song is.
#[derive(Default)]
struct Clock {
    found: Option<(usize, Unit)>,
    /// The last look, of which song, and what is left of the ones it may be.
    look: Option<(u32, Instant, Vec<u32>)>,
    maybe: Option<Vec<(usize, Unit)>>,
    tries: u32,
    /// The log knows that we haven't found it.
    said: bool,
}

impl Clock {
    /// Where the song is, in ms, if we know. `began` is when it did, if we know
    /// that.
    fn read(&mut self, now: Instant, track: &Track, began: Option<Instant>, notes: &mut Vec<String>) -> Option<u32> {
        let ends = track.seconds * 1000.0 + 1000.0;
        let inside = |ms: f64| (0.0..=ends).contains(&ms);
        if let Some((at, unit)) = self.found {
            return unit.ms(&track.words, at).filter(|&ms| inside(ms)).map(|ms| ms as u32);
        }
        let number = track.names[1];
        if self.tries >= TRIES && self.look.as_ref().is_some_and(|look| look.0 == number) {
            return None;
        }
        let Some((_, then, before)) = self.look.as_ref().filter(|look| look.0 == number) else {
            (self.look, self.maybe, self.tries) = (Some((number, now, track.words.clone())), None, 0);
            return None;
        };
        let passed = now.saturating_duration_since(*then);
        if passed < APART {
            return None;
        }
        let ticks = |&(at, unit): &(usize, Unit)| {
            let (Some(a), Some(b)) = (unit.ms(before, at), unit.ms(&track.words, at)) else {
                return false;
            };
            inside(a) && inside(b) && (b - a - passed.as_secs_f64() * 1000.0).abs() < OFF_MS
        };
        let every = || (0..track.words.len()).flat_map(|at| Unit::ALL.map(|unit| (at, unit)));
        let sure = self.maybe.is_some();
        let mut left: Vec<_> = match self.maybe.take() {
            Some(maybe) => maybe.into_iter().filter(ticks).collect(),
            None => every().filter(ticks).collect(),
        };
        self.look = Some((number, now, track.words.clone()));
        if left.is_empty() {
            self.tries += 1;
            if self.tries == TRIES && !std::mem::replace(&mut self.said, true) {
                notes.push("The game doesn't seem to say how far along a song is".into());
            }
            return None;
        }
        if !sure {
            self.maybe = Some(left);
            return None;
        }
        let at_ms = |&(at, unit): &(usize, Unit)| unit.ms(&track.words, at).unwrap_or(0.0);
        if let Some(began) = began {
            let ms = now.saturating_duration_since(began).as_secs_f64() * 1000.0;
            left.sort_by(|a, b| (at_ms(a) - ms).abs().total_cmp(&(at_ms(b) - ms).abs()));
        }
        let all: Vec<_> = left.iter().map(|f| format!("{:#x} {:?} {:.0}", f.0 * 4, f.1, at_ms(f))).collect();
        let since = began.map_or("we don't know since when".into(), |b| {
            format!("it began {} ms ago", now.saturating_duration_since(b).as_millis())
        });
        notes.push(format!("The game says how far along a song is, in ms: {} ({since})", all.join(", ")));
        self.found = Some(left[0]);
        Some(at_ms(&left[0]) as u32)
    }

    /// The song stood still.
    fn pause(&mut self) {
        (self.look, self.maybe) = (None, None);
    }
}

/// A song that the station plays.
struct Song {
    number: u32,
    /// When we first and last saw it in the game's list.
    first: Instant,
    last: Instant,
    /// It began then, too. If not, somebody tuned in later.
    whole: bool,
    /// Until when its name is up. `None` before that.
    named: Option<Instant>,
    /// Its name doesn't come up, or no more.
    quiet: bool,
    /// Where it was, in ms, and when that was.
    at: Option<(u32, Instant)>,
    words: Vec<(u32, String)>,
}

/// A line to have on screen.
#[derive(Debug, PartialEq)]
pub struct Line {
    pub number: u32,
    pub text: String,
    /// It's the name of the song and who it's by, not the words.
    pub name: Option<(String, String)>,
    pub since: Instant,
    pub until: Instant,
}

#[derive(Default)]
pub struct Follower {
    songs: Vec<Song>,
    /// The station, and since when it's on.
    station: Option<(u32, Instant)>,
    /// Since when it is near enough to hear what song it plays.
    clear: Option<Instant>,
    /// When somebody last talked on the station.
    talk: Option<Instant>,
    /// The last songs whose names we have shown, and when they last played.
    told: Vec<(u32, Instant)>,
    paused: Option<Instant>,
    clock: Clock,
    /// Each song gets numbers of its own for its lines.
    count: u32,
    /// Lines for the log.
    pub notes: Vec<String>,
}

impl Follower {
    /// Time stands still while the game is paused.
    pub fn wait(&mut self, now: Instant) {
        self.paused.get_or_insert(now);
        self.clock.pause();
    }

    /// What to show now, if there's `room` for so many lines of the words; the
    /// name has a place of its own, if there's any. `fresh` says whether the
    /// tracks have just been read.
    pub fn step(
        &mut self,
        settings: &Settings,
        now: Instant,
        names: &Names,
        radio: &Radio,
        fresh: bool,
        room: Option<usize>,
    ) -> Vec<Line> {
        if let Some(since) = self.paused.take() {
            let gone = now.saturating_duration_since(since);
            self.clear = self.clear.map(|t| t + gone);
            self.talk = self.talk.map(|t| t + gone);
            for song in &mut self.songs {
                (song.first, song.last) = (song.first + gone, song.last + gone);
                song.named = song.named.map(|t| t + gone);
                song.at = song.at.map(|(ms, t)| (ms, t + gone));
            }
        }
        let station = radio.station.filter(|_| radio.on && (settings.song_names || settings.lyrics));
        if self.station.map(|s| s.0) != station {
            self.station = station.map(|station| (station, now));
            self.songs.clear();
            (self.clear, self.talk) = (None, None);
            self.clock.pause();
        }
        let near = radio.away.is_none_or(|meters| meters <= settings.radio_distance as f32 * CLEAR);
        self.clear = near.then(|| self.clear.unwrap_or(now));
        let Some((_, tuned)) = self.station else {
            return Vec::new();
        };
        if radio.talk {
            self.talk = Some(now);
        }
        if fresh {
            for track in radio.tracks.iter().filter(|t| t.names[0] == A_SONG || names.names.contains_key(&t.names[1])) {
                self.see(now, now.saturating_duration_since(tuned) >= TUNED, names, track);
            }
        }
        self.songs.retain(|song| now.saturating_duration_since(song.last) < GONE);
        // While one goes over to the next, the new one counts.
        let Some(song) = self.songs.last_mut() else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        if let Some(told) = self.told.iter_mut().find(|t| t.0 == song.number) {
            told.1 = now;
        }
        // When the player has heard enough of it, and nothing else any more.
        let heard = self.clear.map(|clear| clear.max(song.first) + HEARD);
        let heard = heard.map(|heard| self.talk.map_or(heard, |talk| heard.max(talk + SAID)));
        let clear = song.named.is_some() || heard.is_some_and(|heard| now >= heard);
        if settings.song_names && !song.quiet && clear && room.is_some() {
            let title = Duration::from_secs(settings.song_seconds as u64);
            let until = *song.named.get_or_insert(now + title);
            if let Some((name, artist)) = names.names.get(&song.number).filter(|_| now < until) {
                if !self.told.iter().any(|t| t.0 == song.number) {
                    self.told.push((song.number, now));
                }
                let text = format!("\"{name}\" - {artist}");
                let name = Some((name.clone(), artist.clone()));
                lines.push(Line {
                    number: self.count << 12 | NAME,
                    text,
                    name,
                    since: until.checked_sub(title).unwrap_or(now),
                    until,
                });
            } else {
                song.quiet = true;
            }
        }
        song.quiet |=
            song.named.is_none() && heard.is_some_and(|heard| now.saturating_duration_since(heard) > FIND_ROOM);
        let at = song.at.map(|(ms, then)| ms + now.saturating_duration_since(then).as_millis() as u32);
        let at = at.or_else(|| song.whole.then(|| now.saturating_duration_since(song.first).as_millis() as u32));
        if let Some(at) = at.filter(|_| settings.lyrics && room.is_some_and(|room| room > 0)) {
            let at = at.saturating_add_signed(-settings.delay_ms);
            let next = song.words.partition_point(|line| line.0 <= at);
            if let Some((start, text)) = next.checked_sub(1).map(|i| &song.words[i]).filter(|line| !line.1.is_empty()) {
                let end = song.words.get(next).map_or(u32::MAX, |line| line.0).min(start + LONGEST_MS);
                if at < end {
                    let ms = |ms: u32| Duration::from_millis(ms.into());
                    let since = now.checked_sub(ms(at - start)).unwrap_or(now);
                    let number = self.count << 12 | next as u32 & 0xFFF;
                    lines.push(Line { number, text: text.clone(), name: None, since, until: now + ms(end - at) });
                }
            }
        }
        lines
    }

    /// A song is in the game's list.
    fn see(&mut self, now: Instant, just_began: bool, names: &Names, track: &Track) {
        let number = track.names[1];
        let there = self.songs.iter().position(|song| song.number == number);
        let i = there.unwrap_or_else(|| {
            self.told.retain(|t| now.saturating_duration_since(t.1) < AGAIN);
            self.count += 1;
            let named =
                names.names.get(&number).map_or("a song we have no name for".into(), |(n, a)| format!("{n}, {a}"));
            let file = names.file(number);
            let (words, from) = match file.as_ref().map(|f| (text_of(f), f.file_name().unwrap_or_default())) {
                None => (Vec::new(), String::new()),
                Some((Ok(text), name)) => {
                    let words = lyrics(&text);
                    let count = format!(", with {} lines from {}", words.len(), name.to_string_lossy());
                    (words, count)
                }
                Some((Err(e), name)) => (Vec::new(), format!(", but {} can't be read: {e}", name.to_string_lossy())),
            };
            self.notes.push(format!("Song {number:08x}: {named}{from}"));
            self.songs.push(Song {
                number,
                first: now,
                last: now,
                whole: just_began,
                named: None,
                quiet: self.told.iter().any(|t| t.0 == number),
                at: None,
                words,
            });
            self.songs.len() - 1
        });
        let newest = i + 1 == self.songs.len();
        let song = &mut self.songs[i];
        song.last = now;
        if newest {
            let began = song.whole.then_some(song.first);
            if let Some(ms) = self.clock.read(now, track, began, &mut self.notes) {
                // Small steps are how often the game counts, not the song.
                let ours = song.at.map(|(ms, then)| ms + now.saturating_duration_since(then).as_millis() as u32);
                if ours.is_none_or(|ours| ours.abs_diff(ms) > 150) {
                    song.at = Some((ms, now));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUZUKI: u32 = 0x1e40_d7d1;

    fn names(folder: &str) -> Names {
        let dir = std::env::temp_dir().join(format!("subtitles-plus-songs-{}-{folder}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Names::read("# x\n1e40d7d1\tFirst Song\tAnn & Bob ft. Cy\n00000002\tSecond\tDee\n", &dir)
    }

    fn track(number: u32, words: Vec<u32>) -> Track {
        Track { seconds: 100.0, category: 1, names: [A_SONG, number], words }
    }

    struct Car {
        names: Names,
        follower: Follower,
        settings: Settings,
        radio: Radio,
        now: Instant,
        start: Instant,
        /// The game has its clock here, and the song had come this far.
        clock: Option<(usize, u32)>,
        room: Option<usize>,
    }

    impl Car {
        fn new(folder: &str) -> Self {
            Self {
                names: names(folder),
                follower: Follower::default(),
                settings: Settings::default(),
                radio: Radio { on: true, station: Some(1), ..Radio::default() },
                now: Instant::now(),
                start: Instant::now(),
                clock: None,
                room: Some(2),
            }
        }
        fn plays(&mut self, number: u32) {
            self.start = self.now;
            self.radio.tracks = vec![track(number, vec![0; 40])];
        }
        fn after(&mut self, ms: u64) -> Vec<String> {
            let mut lines = Vec::new();
            for _ in 0..ms / 50 {
                self.now += Duration::from_millis(50);
                if let Some((at, before)) = self.clock {
                    let ms = before + self.now.duration_since(self.start).as_millis() as u32;
                    // The game's own time and a counter go up, too.
                    for track in &mut self.radio.tracks {
                        (track.words[at], track.words[3], track.words[4]) = (ms, ms + 9_000_000, ms * 2);
                    }
                }
                let (now, room) = (self.now, self.room);
                lines = self.follower.step(&self.settings, now, &self.names, &self.radio, true, room);
            }
            lines.into_iter().map(|line| line.text).collect()
        }
    }

    #[test]
    fn the_shipped_list_is_whole() {
        let names = Names::read(&String::from_utf8(crate::shipped("songs.txt")).unwrap(), Path::new("none"));
        assert_eq!(names.len(), 800);
        assert!(names.names.values().all(|(name, artist)| !name.is_empty() && !artist.is_empty()));
        assert!(names.names.values().all(|(name, artist)| name.len() + artist.len() < 200));
    }

    #[test]
    fn reads_lyrics() {
        let text = "\u{feff}[ti:X]\n[offset:+500]\n[00:01.50]One\n[00:10.00][00:03]Two <b>\n[00:04.000]\n\
                    [00:05.00]<00:05.00>By <00:05.50>word\nno time\n[01:00:50]Late";
        let expect =
            [(1000, "One"), (2500, "Two <b>"), (3500, ""), (4500, "By word"), (9500, "Two <b>"), (60000, "Late")];
        assert_eq!(lyrics(text), expect.map(|(ms, words)| (ms, words.to_string())));
    }

    #[test]
    fn finds_the_file_by_its_name() {
        let names = names("files");
        for (file, fits) in [
            ("1E40D7D1", Some(0)),
            ("Ann & Bob - First Song", Some(1)),
            ("first song - ann", Some(1)),
            ("First Song", Some(2)),
            ("Someone - First Song", None),
            ("Ann - Second", None),
        ] {
            assert_eq!(names.fits(SUZUKI, file), fits, "{file}");
        }
    }

    #[test]
    fn says_the_name_once() {
        let mut car = Car::new("name");
        car.plays(SUZUKI);
        let name = ["\"First Song\" - Ann & Bob ft. Cy"];
        // Nobody hears it yet.
        assert!(car.after(3900).is_empty());
        assert_eq!(car.after(4900), name);
        assert!(car.after(300).is_empty());
        // Out of the car and back in.
        car.radio.on = false;
        car.after(5000);
        car.radio.on = true;
        assert!(car.after(100).is_empty());
        // The next one begins while this one ends, and there's no room at first.
        car.radio.tracks.push(track(2, vec![0; 40]));
        car.room = None;
        assert!(car.after(5000).is_empty());
        car.room = Some(0);
        assert_eq!(car.after(100), ["\"Second\" - Dee"]);
        car.radio.on = false;
        car.after(200_000);
        car.radio.on = true;
        car.radio.tracks.truncate(1);
        assert_eq!(car.after(4200), name);
        car.settings.song_names = false;
        assert!(car.after(100).is_empty());
        // One without a name.
        car.settings.song_names = true;
        car.plays(77);
        assert!(car.after(8000).is_empty());
    }

    #[test]
    fn waits_for_the_dj() {
        let mut car = Car::new("dj");
        car.plays(SUZUKI);
        let name = ["\"First Song\" - Ann & Bob ft. Cy"];
        // About the last song, a pause, and then about this one.
        car.radio.talk = true;
        assert!(car.after(9000).is_empty());
        car.radio.talk = false;
        assert!(car.after(2000).is_empty());
        car.radio.talk = true;
        assert!(car.after(30_000).is_empty());
        car.radio.talk = false;
        assert!(car.after(2400).is_empty());
        assert_eq!(car.after(200), name);
        // It stays up if the DJ has more to say.
        car.radio.talk = true;
        assert_eq!(car.after(3000), name);
        assert!(car.after(2000).is_empty());
    }

    #[test]
    fn a_murmur_has_no_name() {
        let mut car = Car::new("murmur");
        car.plays(SUZUKI);
        // In the next room, and on and off at the edge of what counts.
        for _ in 0..5 {
            car.radio.away = Some(7.9);
            assert!(car.after(8000).is_empty());
            car.radio.on = false;
            car.after(1000);
            car.radio.on = true;
        }
        car.radio.away = Some(3.0);
        assert!(car.after(3500).is_empty());
        assert_eq!(car.after(1000), ["\"First Song\" - Ann & Bob ft. Cy"]);
        // It stays up for somebody who walks away.
        car.radio.away = Some(7.0);
        assert_eq!(car.after(1000).len(), 1);
    }

    #[test]
    fn sings_along() {
        let mut car = Car::new("sing");
        let file = car.names.folder.join("Ann - First Song.LRC");
        std::fs::write(file, "[00:05.00]One\n[00:07.00]Two\n[00:20.00]Three\n").unwrap();
        car.settings.song_names = false;
        // The station was on when it began, and the game has no clock.
        car.after(2000);
        car.plays(SUZUKI);
        assert!(car.after(4900).is_empty());
        assert_eq!(car.after(200), ["One"]);
        assert_eq!(car.after(2000), ["Two"]);
        assert!(car.after(8000).is_empty());
        // The menu.
        car.follower.wait(car.now);
        car.now += Duration::from_secs(60);
        assert_eq!(car.after(5000), ["Three"]);
        // Somebody tunes in later, so there's no way to know.
        car.follower = Follower::default();
        car.plays(SUZUKI);
        assert!(car.after(8000).is_empty());
        // Unless the game has one.
        car.follower = Follower::default();
        car.clock = Some((17, 3000));
        car.plays(SUZUKI);
        assert_eq!(car.after(3600), ["One"]);
        assert_eq!(car.after(1000), ["Two"]);
        let note = car.follower.notes.last().unwrap();
        assert!(note.contains(": 0x44 Ms 6"), "{note}");
        // From now on we know where to look.
        car.follower.station = None;
        car.clock = Some((17, 21_000));
        car.plays(SUZUKI);
        assert_eq!(car.after(100), ["Three"]);
        let _ = std::fs::remove_dir_all(&car.names.folder);
    }
}
