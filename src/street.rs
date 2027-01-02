//! Who in the street and on the police radio the player hears, and what of it
//! to show.
//!
//! `ears` knows what somebody says, but not who or where. The game knows that:
//! everybody who can talk has a place in one of its lists, with the name of the
//! line they're saying. Those two together give a distance. And it has a tag
//! for what comes over the police radio, which carries much farther.
//!
//! The game has subtitles of its own for some of it. Those lines aren't for us,
//! but the others may stand next to one of the game's.

use std::time::{Duration, Instant};

use crate::clips::{ID, joaat_end, joaat_on};
use crate::ears::{Key, News};
use crate::settings::{NEAREST, Settings};
use crate::talk::{Talk, Voice};

/// If we can't ask the game about a line, it gets this long to put up its own.
/// What can only be on the police radio counts after that, too, even if we
/// haven't found out who says it.
const WAIT: Duration = Duration::from_millis(200);
/// It takes this long at most to find out whether it has one.
const PATIENCE: Duration = Duration::from_millis(500);
/// Once per frame it goes through all that it wants to have on screen. So what
/// it has left out for this long, it leaves out.
const SETTLED: Duration = Duration::from_millis(80);
/// Whatever is said is in the game's lists by then. Looking through them takes
/// a moment, so after a while we do that less often.
const SEARCH: Duration = Duration::from_millis(1000);
const KEEN: Duration = Duration::from_millis(250);
const AGAIN: Duration = Duration::from_millis(60);
/// The game gets some sounds ready long before it plays them, but not longer
/// than this.
const READY: Duration = Duration::from_millis(5000);
/// By its clock, a sound can't have begun much earlier than we heard of it.
const EARLIER: Duration = Duration::from_millis(150);
/// The log gets its closer look at the police after this long, and hears after
/// this long at most how late a line was.
const LOOK: Duration = Duration::from_millis(300);
/// If a line comes later than this, the log says what we waited for.
const IN_TIME_MS: u32 = 100;
/// A text stays this long after the last word, and this long in all.
const HOLD: Duration = Duration::from_millis(300);
const SHORTEST: Duration = Duration::from_millis(1200);
/// But nobody needs longer to read one, whatever noises come after it.
const TO_READ: Duration = Duration::from_millis(2500);
const PER_LETTER: Duration = Duration::from_millis(60);
/// While the sound goes on, it stays this much longer.
const SPEAKS_ON: Duration = Duration::from_millis(2000);
/// A text that comes in late, when there's room again, needs this much left.
const LATE: Duration = Duration::from_millis(600);
/// The first call about the player comes at most this long before or after the
/// police begin to look for them.
const FIRST_CALL: Duration = Duration::from_secs(15);
const TAIL: Duration = Duration::from_millis(1000);
/// Whoever is cut off before this hasn't said anything.
const LEAST: Duration = Duration::from_millis(300);
/// The same words from two places at once are one person and an echo.
const ECHO: Duration = Duration::from_millis(500);
/// The game may move a line to another stream while it plays. It goes on there
/// within this long.
const MOVES: Duration = Duration::from_millis(1500);
/// Once a line of somebody was up, what they and the people this close to them
/// say, in meters, is one conversation, until there's nothing for so long.
const TOGETHER: f32 = 4.0;
const SILENCE: Duration = Duration::from_secs(10);
/// It may be this many times as far away as other lines, unless the settings say
/// how far.
const TALKS_ON: f32 = 2.0;
/// Whoever talks next in a conversation begins within this long. Until then it keeps
/// one of the places free.
const ITS_TURN: Duration = Duration::from_millis(2500);
/// How much closer somebody has to be to take the place of one who is up, if the
/// nearest go first.
const CLOSER: f32 = 1.5;
/// Farther away than this, nobody can be heard: then it's the wrong person.
const EARSHOT: f32 = 300.0;
/// A line that is up stays until they're this much farther away than allowed,
/// unless the settings say from where it goes.
const LEEWAY: f32 = 1.25;
/// So many lines in a row that nobody seems to say: we can't read the list.
const LOST: u32 = 12;
/// Shouts carry, and what the police, Jason and Lucia say matters more. So they
/// may be this many times as far away.
const FARTHER: f32 = 2.0;
/// The same for announcements, if we can tell where they come from.
const ANNOUNCED: f32 = 2.0;
/// Plenty in one place, and enough to learn from in the log.
const MOST: usize = 64;
const NOTES: u32 = 600;
/// Nobody has ever been heard from farther away than this in person, so then an
/// officer has to be on the radio.
const FAR: f32 = 130.0;
/// So many lines of the police get a closer look in the log: from headquarters,
/// and from officers on the radio and in person.
const STUDIES: u32 = 25;
/// The highest number a take can have.
const TAKES: u32 = 199;

/// Somebody who can talk.
#[derive(Clone, Debug, PartialEq)]
pub struct Talker {
    /// Their place in the game's list, and the game's name for them.
    pub place: u32,
    pub owner: usize,
    pub lines: Vec<Line>,
}

/// Something that somebody says or has said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// The hash of its name, up to the number of the take, and with it.
    pub name: u32,
    pub take: u32,
    /// It is playing.
    pub live: bool,
    pub how: How,
    /// The game has it on the police radio.
    pub air: Option<Air>,
    /// Which of the game's sounds it is; 0 for one that's gone.
    pub sound: usize,
}

/// How the game plays it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Spoken,
    Shouted,
    Megaphone,
    /// Right in the player's ears, wherever it is said.
    InEars,
}

/// Where the police radio comes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    /// Right in the player's ears. That's what is about them, if they have the
    /// scanner.
    Ears,
    /// Only the radios of officers and their cars.
    Around,
}

/// Whether the game has a subtitle of its own for a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// It hasn't looked yet, or we can't tell.
    Unknown,
    Nothing,
    /// It's about to come up, this many ms after the line begins.
    Due(u32),
    Shown,
    /// It has one and leaves it out, for now at least.
    LeftOut,
    /// It has asked for it, but it isn't on screen, as far as we can tell: it's
    /// too far away, or there's no room. That may still change.
    Dropped,
    /// It has one that it doesn't show along with the sound. It may still come
    /// up some other way.
    Kept,
}

/// How far along the sound of a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// The sound isn't there, or plays something else by now.
    Gone,
    /// The game has it ready and hasn't begun to play it.
    Ready,
    /// The player has been hearing it for this many ms, if we can tell.
    Plays(Option<u32>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    pub meters: f32,
    /// How far away they sound, with what is in between; `None` if we can't tell.
    pub sounds: Option<f32>,
    pub at: Option<[f32; 3]>,
    /// The one the player plays.
    pub player: bool,
    pub man: Option<bool>,
    pub officer: bool,
}

/// What the game knows about the people around.
pub trait People {
    /// Everybody who says something or has said something; `None` if the game's
    /// list doesn't look the way we know it.
    fn talkers(&self) -> Option<Vec<Talker>>;
    fn person(&self, place: u32, owner: usize) -> Option<Person>;
    /// Every line there is a sound of, whoever says it. Not all of them are in
    /// that list.
    fn sounds(&self) -> Vec<Line>;
    /// Where the sound of a line comes from, as long as it's there.
    fn source(&self, line: &Line) -> Option<Person>;
    /// How loud it is by itself, from 0 to 1. For the log.
    fn gain(&self, line: &Line) -> Option<f32>;
    /// The player rides in something that has no radio, like a bus.
    fn aboard(&self) -> bool;
    fn clock(&self, line: &Line) -> Clock;
    fn own(&self, line: &Line) -> Own;
    /// What the game's own subtitle for a line says, piece by piece, each with
    /// the ms that it starts at.
    fn own_text(&self, line: &Line) -> Vec<(u32, String)>;
    /// How far away the nearest radio of an officer or a police car is. None may
    /// be near, which is infinitely far; `None` is if we can't tell.
    fn radio(&self) -> Option<f32>;
    /// Whether the police are after the player.
    fn hunted(&self) -> Option<bool>;
    /// Whether somebody has told the police about the player. That comes before
    /// the stars.
    fn reported(&self) -> bool;
    /// Whether the player has the scanner for the police radio on the phone.
    fn scanner(&self) -> Option<bool>;
    /// All there is to find out about something the police say, for the log:
    /// what we know about the radio is from the game's code, and this is to see
    /// if it holds. `line` is who we think says it.
    fn study(&self, line: Option<&Line>) -> Option<String>;
}

/// What else there is on screen.
#[derive(Clone, Debug, Default)]
pub struct Screen {
    /// The game's own lines, with the marks they have for colors. One that we
    /// can't read is empty.
    pub theirs: Vec<String>,
    /// How many lines there may be next to ours, together with the game's.
    pub room: usize,
    /// The player doesn't hear the world around, for the headphones.
    pub muffled: bool,
    /// Ours step aside for the game's.
    pub aside: bool,
}

/// A text to have on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// Who said it, counted since the start, and which piece of it this is.
    pub key: (u32, u32),
    pub name: &'static str,
    pub color: u8,
    /// Which of `settings::LINE_COLORS` it takes for the text to have that color, too.
    pub tint: Option<i32>,
    pub text: String,
    /// When its time came, and when that's over.
    pub since: Instant,
    pub until: Instant,
}

/// Where something comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Speaker {
    /// Their place in the game's list, and the game's name for them.
    Person(u32, usize),
    /// Somebody who isn't in that list. We only know their sound.
    Sound(usize),
}

/// Somebody who had a line up.
struct Party {
    who: Speaker,
    /// Which conversation they're in.
    talk: u32,
    at: Option<[f32; 3]>,
    /// They were near enough by themselves. Only then do the people around them
    /// count, or it would go on through a whole crowd.
    near: bool,
    until: Instant,
}

struct Speech {
    number: u32,
    stream: Key,
    /// Another stream with the same sound.
    twin: Option<Key>,
    clip: u32,
    voice: Voice,
    /// Piece by piece, each with the ms that it starts at.
    text: Vec<(u32, String)>,
    /// The words of each piece, and of all of it. If the text is the game's,
    /// that's in here next to ours.
    words: Vec<Vec<String>>,
    /// When the game began to get the sound ready. That's when we hear of it.
    first: Instant,
    /// When we did. It may have been going on for a while.
    noticed: Instant,
    /// When the player began to hear it, as far as we know.
    began: Instant,
    /// That's by the game's clock.
    timed: bool,
    /// The game hasn't begun to play it.
    ready: bool,
    /// When the sound is over, or was cut off.
    ends: Instant,
    cut: bool,
    /// Its stream ended early, but the game still plays it.
    lasts: bool,
    /// When to look for the speaker.
    search: Instant,
    speaker: Option<Speaker>,
    person: Option<Person>,
    /// The game's idea of this line.
    line: Option<Line>,
    /// How far away it sounds, as far as we know.
    meters: f32,
    gain: Option<f32>,
    /// The player is in something that could be where it comes from.
    aboard: bool,
    /// It's on the police radio, whether the game says so or not. If it comes
    /// out of those around, the nearest one is this far away.
    air: Option<Air>,
    radio: Option<f32>,
    /// That's about the player, and not about somebody else in the city.
    chase: Option<bool>,
    /// It's part of a conversation that was up, this one.
    talks_on: bool,
    talk: Option<u32>,
    /// The headphones keep it out.
    muffled: bool,
    /// It has been on screen, and since when it is.
    up: Option<Instant>,
    seen: bool,
    /// How many ms late it was when the game had it on screen for the first time,
    /// and what we waited for before that.
    late: Option<u32>,
    hurdle: &'static str,
    /// Nothing keeps it from the screen now, except others.
    free: bool,
    /// Whether the game shows it itself, and since when we think so.
    own: Own,
    own_since: Instant,
    /// The text is the game's.
    exact: bool,
    /// The game had some line of its own up meanwhile.
    held: bool,
    /// We know what comes of it, and it's in the log.
    noted: bool,
    studied: bool,
}

#[derive(Default)]
pub struct Street {
    speeches: Vec<Speech>,
    parties: Vec<Party>,
    /// How many conversations there were, and the one that the player follows, until
    /// it has had nothing up for a while.
    talks: u32,
    follows: Option<(u32, Instant)>,
    /// Since when the police have been after the player.
    hunted: Option<Instant>,
    count: u32,
    paused: Option<Instant>,
    /// Lines in a row whose speaker we didn't find.
    lost: u32,
    /// We found somebody once, so it works.
    found: bool,
    /// We can't tell who talks, so everybody counts.
    blind: bool,
    /// The game told us of a line that it has on screen, so we can believe it
    /// about those that it doesn't.
    sure: bool,
    /// How many are in the game's list, if we can read it.
    people: Option<usize>,
    /// How much is in the log of the street and of the police radio, and how
    /// many lines have had a closer look.
    noted: [u32; 2],
    studied: [u32; 3],
    /// Lines for the log.
    pub notes: Vec<String>,
}

/// Whether `id` is a take of the line with this name: the game's files call
/// them name_01, name_02 and so on.
fn is_take(name: u32, id: u32) -> bool {
    let take = |n: u32| {
        let digit = |of: u32| b'0' + (n / of % 10) as u8;
        let end = [b'_', digit(100), digit(10), digit(1)];
        let h = if n < 100 { joaat_on(joaat_on(name, b"_"), &end[2..]) } else { joaat_on(name, &end) };
        joaat_end(h) & ID == id
    };
    joaat_end(name) & ID == id || (1..=TAKES).any(take)
}

/// The nearest of those who say a line, out of the ones that can be heard. An
/// officer can be on the radio, and so as far away as they like. Two people can
/// say the same line, each in their own words: then the take tells who it is.
fn nearest(
    id: u32,
    officer: bool,
    all: impl Iterator<Item = (Speaker, Line, Person)>,
) -> Option<(Speaker, Line, Person)> {
    let anywhere = |l: &Line| l.how == How::InEars || l.air.is_some() || officer && l.live;
    let heard = all.filter(|(_, line, p)| p.meters < EARSHOT || anywhere(line));
    let away = |(_, line, p): &(Speaker, Line, Person)| (line.take & ID != id, p.meters);
    heard.min_by(|a, b| away(a).0.cmp(&away(b).0).then(away(a).1.total_cmp(&away(b).1)))
}

/// How far apart two places are, in meters.
pub fn between(a: [f32; 3], b: [f32; 3]) -> Option<f32> {
    let squared: f32 = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum();
    Some(squared.sqrt()).filter(|m| m.is_finite())
}

/// The words of a text: for telling whether two people heard the same.
fn words(text: &str) -> Vec<String> {
    let word = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    text.split_whitespace().map(word).filter(|w| !w.is_empty()).collect()
}

/// Whether two texts are most likely one line. Ours are often a machine's idea
/// of what somebody says, so not every word has to be the same.
fn alike(a: &[String], b: &[String]) -> bool {
    let mut left = b.to_vec();
    let mut found = |w: &&String| left.iter().position(|l| l == *w).map(|i| left.swap_remove(i)).is_some();
    let both = a.iter().filter(|w| found(w)).count();
    both > 0 && both * 4 >= a.len() + b.len() || both >= 4 && both * 2 >= a.len().min(b.len())
}

/// The words of each piece of a text, and of all of it.
fn words_of_ours(text: &[(u32, String)]) -> Vec<Vec<String>> {
    let mut words: Vec<_> = text.iter().map(|(_, t)| words(t)).collect();
    words.push(words.concat());
    words
}

/// One of the game's lines without its marks. Those are like ~s~, in between
/// two tildes.
pub fn bare(line: &str) -> String {
    line.split('~').step_by(2).collect()
}

/// The same in one piece, or nothing if there is no text in it.
pub fn plain(line: &str) -> String {
    let line = bare(&line.replace("~n~", " ")).split_whitespace().collect::<Vec<_>>().join(" ");
    if line.contains(char::is_alphanumeric) { line } else { String::new() }
}

/// The words of one of the game's lines, with and without the name in front of
/// it.
fn words_of_theirs(line: &str) -> [Vec<String>; 2] {
    let line = bare(line);
    [words(&line), words(line.split_once(": ").map_or("", |(_, text)| text))]
}

/// From how far away the rest of a conversation counts. Where a line that is up
/// goes, the next one doesn't come up.
fn talks_on(settings: &Settings) -> f32 {
    let near = settings.street_distance as f32;
    let far = match settings.conversation_distance {
        0 => near * TALKS_ON,
        meters => meters as f32,
    };
    let cutoff = if settings.street_cutoff == 0 { far } else { settings.street_cutoff as f32 };
    far.min(cutoff).max(near)
}

/// ... and an officer's or a police car's radio.
fn radio_reach(settings: &Settings) -> f32 {
    match settings.police_radio_distance {
        0 => settings.street_distance as f32,
        meters => meters as f32,
    }
}

impl Speech {
    /// The player begins to hear it then.
    fn begins(&mut self, at: Instant) {
        if !self.cut {
            self.ends = at + self.ends.saturating_duration_since(self.began);
        }
        self.began = at;
    }

    /// Goes by the game's clock for when the player hears it. We hear of a sound
    /// when the game gets it ready, which is a moment before that, or longer.
    fn follow(&mut self, now: Instant, clock: Clock) {
        match clock {
            Clock::Ready if now < self.first + READY => {
                self.ready = true;
                self.begins(now);
                return;
            }
            // The game thinks better of it before anybody has heard it.
            Clock::Gone if self.ready => (self.ends, self.cut) = (now, true),
            Clock::Plays(Some(ms)) => {
                let at = now.checked_sub(Duration::from_millis(ms.into()));
                if let Some(at) = at.filter(|&at| at + EARLIER >= self.first) {
                    self.begins(at);
                    self.timed = true;
                }
            }
            _ => {}
        }
        self.ready = false;
    }

    /// A stream can end long before the sound does: the game decodes ahead, or goes on
    /// in another one, which we can't recognise from the middle of a line. So as long
    /// as the game says that it plays, it isn't cut off.
    fn last(&mut self, now: Instant, all: Duration, clock: Clock) {
        match clock {
            Clock::Plays(_) if self.cut && now < self.began + all => {
                (self.ends, self.cut, self.lasts) = (self.began + all, false, true);
            }
            Clock::Gone if self.lasts && now < self.ends => {
                (self.ends, self.cut, self.lasts) = (now, true, false);
            }
            _ => {}
        }
    }

    /// Headphones keep out everything but the voices that the game puts into the
    /// player's ears, and those of the main characters.
    fn outside(&self) -> bool {
        let close = matches!(self.voice, Voice::Jason | Voice::Lucia) || self.person.is_some_and(|p| p.player);
        !close && self.air != Some(Air::Ears) && self.how() != How::InEars
    }

    /// It goes before everybody else.
    fn urgent(&self) -> bool {
        self.air.is_some() && self.chase == Some(true)
    }

    /// The piece of its text for this moment, with when it comes and goes.
    fn piece(&self, now: Instant, talk: &Talk) -> Option<(u32, &str, [Instant; 2])> {
        let at = now.saturating_duration_since(self.began).as_millis() as u32;
        let i = self.text.partition_point(|(start, _)| *start <= at).checked_sub(1)?;
        let (start, text) = &self.text[i];
        let start = self.began + Duration::from_millis((*start).into());
        let next = self.text.get(i + 1).map(|(t, _)| self.began + Duration::from_millis((*t).into()));
        // It takes as long to read one that comes a little late.
        let from = self.up.unwrap_or(now).clamp(start, start + LATE);
        let read = from + TO_READ + PER_LETTER * text.chars().count() as u32;
        let over = (self.ends + HOLD).max(from + SHORTEST).min(read + SPEAKS_ON);
        // Somebody who got cut short won't get to the next piece.
        let until = next.filter(|&next| next < self.ends).map_or(over, |next| over.min(next));
        let least = LEAST.min(Duration::from_millis(talk.ms(self.clip).into()));
        (now < until && self.ends >= start.max(self.began + least)).then_some((i as u32, text, [start, until]))
    }

    fn over(&self, now: Instant, talk: &Talk) -> bool {
        !self.ready && now >= self.ends + HOLD && self.piece(now, talk).is_none()
    }

    /// Those who are heard only by the player, or are the player, count
    /// whether we know where they are or not. The game gets announcements ready
    /// for every bus in the city, near or not.
    fn needs_speaker(&self) -> bool {
        match self.voice {
            Voice::Anyone | Voice::Officer => true,
            Voice::Announcement => !self.aboard,
            _ => false,
        }
    }

    /// Whether the settings ask for lines like this. An officer may be on the
    /// radio or not, as long as we don't know which one it is.
    fn wanted(&self, settings: &Settings) -> bool {
        let maybe = self.voice == Voice::Officer && self.speaker.is_none();
        let either = settings.police_chases || settings.police_chatter;
        match (self.air, self.chase) {
            (Some(_), Some(true)) => settings.police_chases,
            // It may turn out to be the first call about the player.
            (Some(_), Some(false)) => settings.police_chatter || settings.police_chases && self.voice.calls(),
            (Some(_), None) => either,
            (None, _) if self.voice == Voice::Announcement => settings.announcements,
            (None, _) => settings.street || maybe && either,
        }
    }

    /// What it goes under in the log.
    fn topic(&self) -> &'static str {
        match (self.air, self.chase) {
            (None, _) => "Street",
            (_, Some(true)) => "Police chase",
            (_, Some(false)) => "Police chatter",
            (_, None) => "Police radio",
        }
    }

    /// Whether there's no more to find out about where it comes from. What can
    /// only be on the radio counts without that, but we have to look for long
    /// enough first.
    fn known(&self, now: Instant) -> bool {
        let looking = self.voice.on_radio() && !self.voice.calls() && now < self.first + WAIT;
        self.speaker.is_some() || !self.needs_speaker() && !looking
    }

    /// Whether it's up to us to show it. If we could believe the game before
    /// about what it has on screen, `sure`, we do that.
    fn ours(&self, now: Instant, sure: bool) -> bool {
        let since = |t: Instant| now.saturating_duration_since(t);
        // As long as we can't tell, any line that the game has up may be this
        // one. Not so for the police radio: we have the exact words of that, so
        // we would know it.
        let maybe = self.held && self.air.is_none();
        match self.own {
            Own::Nothing => true,
            Own::Shown => false,
            Own::LeftOut => since(self.own_since) >= SETTLED,
            Own::Dropped if sure => since(self.own_since) >= SETTLED,
            Own::Dropped => since(self.own_since) >= WAIT && !maybe,
            Own::Due(ms) => since(self.began) >= Duration::from_millis(ms.into()) + WAIT,
            // The game has none for what nobody in the world says.
            Own::Unknown if self.voice.calls() => true,
            Own::Unknown if self.line.is_none_or(|l| l.sound == 0) => since(self.began) >= WAIT && !maybe,
            Own::Unknown | Own::Kept => since(self.began) >= PATIENCE && !maybe,
        }
    }

    /// Goes by the game's own text for this line. That's exact, and ours often a
    /// machine's idea of it.
    fn quote(&mut self, text: Vec<(u32, String)>) {
        let text: Vec<_> = text.iter().map(|(ms, t)| (*ms, plain(t))).filter(|(_, t)| !t.is_empty()).collect();
        if !text.is_empty() {
            self.words.extend(words_of_ours(&text));
            (self.text, self.exact) = (text, true);
        }
    }

    fn how(&self) -> How {
        self.line.map_or(How::Spoken, |l| l.how)
    }

    /// Nobody else is on the police radio.
    fn officer(&self) -> bool {
        self.voice == Voice::Officer || self.air.is_some() || self.person.is_some_and(|p| p.officer)
    }

    /// From how far away it still counts.
    fn reach(&self, settings: &Settings) -> f32 {
        let near = settings.street_distance as f32;
        match (self.how(), self.voice) {
            (How::Megaphone | How::InEars, _) | (_, Voice::Loudspeaker | Voice::Tower) => f32::INFINITY,
            (_, Voice::Announcement) => near * ANNOUNCED,
            (How::Shouted, _) | (_, Voice::Jason | Voice::Lucia) => near * FARTHER,
            _ if self.officer() => near * FARTHER,
            _ if self.talks_on => talks_on(settings),
            _ => near,
        }
    }

    /// How far away it is, for how far it carries. Up to 1 it counts.
    fn away(&self, settings: &Settings) -> f32 {
        let person = self.meters / self.reach(settings);
        match (self.air, self.radio) {
            (None, _) => person,
            (Some(Air::Around), Some(meters)) => {
                // However it was said, that's a small speaker. But whoever says
                // it can be near, too.
                let radio = meters / radio_reach(settings);
                if matches!(self.speaker, Some(Speaker::Person(..))) { radio.min(person) } else { radio }
            }
            (Some(_), _) => 0.0,
        }
    }

    /// Whether it's near enough for a line that is up to stay.
    fn stays(&self, settings: &Settings) -> bool {
        // `reach` is where it comes up. It can't go before that.
        let within = |meters: f32, reach: f32, cutoff: i32| {
            meters <= if cutoff == 0 { reach * LEEWAY } else { reach.max(cutoff as f32) }
        };
        let (near, reach) = (settings.street_distance as f32, self.reach(settings));
        let cutoff = if reach > near && !self.talks_on { settings.shout_cutoff } else { settings.street_cutoff };
        let person = within(self.meters, reach, cutoff);
        match (self.air, self.radio) {
            (None, _) => person,
            (Some(Air::Around), Some(meters)) => {
                within(meters, radio_reach(settings), settings.police_radio_cutoff)
                    || person && matches!(self.speaker, Some(Speaker::Person(..)))
            }
            (Some(_), _) => true,
        }
    }

    fn name(&self) -> &'static str {
        match self.voice {
            Voice::Dispatch => "Dispatch",
            Voice::Helicopter | Voice::Crew => "Helicopter",
            Voice::Loudspeaker => "Police",
            Voice::Tower => "Tower",
            Voice::Jason => "Jason",
            Voice::Lucia => "Lucia",
            Voice::Announcement => "Announcement",
            _ if self.officer() && self.air.is_none() && self.how() == How::Megaphone => "Police",
            _ if self.officer() => "Officer",
            _ => match self.person {
                Some(Person { player: true, man: Some(man), .. }) => ["Lucia", "Jason"][usize::from(man)],
                Some(Person { man: Some(man), .. }) => ["Woman", "Man"][usize::from(man)],
                // As the game calls them.
                _ => "Stranger",
            },
        }
    }

    /// The main characters and the police have a color of their own. The rest
    /// share the others, so that two people who talk to each other look apart.
    fn color(&self) -> u8 {
        if let Some(Person { player: true, man: Some(man), .. }) = self.person.filter(|_| self.voice == Voice::Anyone) {
            return u8::from(!man);
        }
        match (self.voice, self.speaker) {
            (Voice::Jason, _) => 0,
            (Voice::Lucia, _) => 1,
            (Voice::Anyone, Some(Speaker::Person(place, _))) if !self.officer() => 3 + (place % 3) as u8,
            (Voice::Anyone, _) if !self.officer() => 3,
            (Voice::Announcement, _) => 4,
            _ => 2,
        }
    }

    /// See `Said::tint`.
    fn tint(&self) -> Option<i32> {
        match self.color() {
            2 if self.voice != Voice::Tower => Some(1),
            0 | 1 => Some(2),
            _ => None,
        }
    }

    /// How late it was on screen, for the log.
    fn delay(&self) -> String {
        let Some(late) = self.late else {
            return String::new();
        };
        let ahead = self.began.saturating_duration_since(self.first).as_millis();
        let waited = Some(self.hurdle).filter(|h| !h.is_empty() && late > IN_TIME_MS);
        let waited = waited.map_or(String::new(), |hurdle| format!(", waited for {hurdle}"));
        match self.timed {
            true => format!(", up after {late} ms (heard {ahead} ms ahead{waited})"),
            false => format!(", up {late} ms after we heard it{waited}"),
        }
    }

    /// Who and where, for the log.
    fn whence(&self) -> String {
        let who = self.name();
        let from = match self.person {
            Some(p) if p.player => return "you".into(),
            Some(p) => {
                let how = match self.how() {
                    How::Spoken => "",
                    How::Shouted => " shouting",
                    How::Megaphone => " with a megaphone",
                    How::InEars => " in your ears,",
                };
                let sounds = p.sounds.filter(|sounds| sounds - p.meters >= 0.1);
                let sounds = sounds.map_or(String::new(), |m| format!(", sounds like {m:.1}"));
                let gain = self.gain.map_or(String::new(), |gain| format!(", gain {gain:.2}"));
                format!("{who}{how} {:.1} m away{sounds}{gain}", p.meters)
            }
            None => who.into(),
        };
        // How we know that it's on the radio.
        match (self.air, self.line.and_then(|l| l.air)) {
            (None, _) => from,
            (_, Some(Air::Ears)) => format!("{from}, on the radio in your ears"),
            (_, Some(Air::Around)) => match self.radio {
                Some(meters) if meters.is_infinite() => format!("{from}, on the radio, but there's none near"),
                Some(meters) => format!("{from}, on a radio {meters:.1} m away"),
                None => format!("{from}, on a radio, we can't tell which one"),
            },
            _ if self.speaker.is_none() => format!("{from}, we can't tell from where"),
            _ if self.voice.on_radio() => format!("{from}, though the game doesn't say that it's on the radio"),
            _ => format!("{from}, too far for anything but the radio"),
        }
    }
}

impl Street {
    /// How many lines we have heard so far.
    pub fn heard(&self) -> u32 {
        self.count
    }

    /// Nobody says anything.
    pub fn quiet(&self) -> bool {
        self.speeches.is_empty()
    }

    /// There is nothing to show and nobody to follow.
    pub fn clear(&mut self) {
        self.speeches.clear();
        self.parties.clear();
        self.follows = None;
        self.paused = None;
    }

    /// Time stands still while the game is paused.
    pub fn wait(&mut self, now: Instant) {
        self.paused.get_or_insert(now);
    }

    fn hear(&mut self, now: Instant, talk: &Talk, news: News) {
        for s in self.speeches.iter_mut().filter(|s| news.cuts && s.ends > news.at) {
            match s.twin {
                _ if s.twin == Some(news.stream) => s.twin = None,
                _ if s.stream != news.stream => {}
                Some(twin) => (s.stream, s.twin) = (twin, None),
                None => (s.ends, s.cut) = (news.at, true),
            }
        }
        let Some(clip) = news.begins else {
            return;
        };
        let apart = |s: &Speech| s.first.max(news.at).duration_since(s.first.min(news.at));
        let mut same = self.speeches.iter_mut().filter(|s| s.clip == clip);
        // It has to be from before the cut, or somebody says it once more.
        let goes_on = |s: &Speech| news.at < s.ends && apart(s) < MOVES;
        let echo = |s: &Speech| s.stream != news.stream && apart(s) < ECHO;
        if let Some(s) = same.find(|s| (s.cut || s.lasts) && goes_on(s) || !s.cut && echo(s)) {
            if s.cut || s.lasts {
                // It goes on, maybe after a moment without it.
                s.began = news.at + s.began.saturating_duration_since(s.first);
                s.ends = s.began + Duration::from_millis(talk.ms(clip).into());
                (s.first, s.stream, s.cut, s.lasts, s.timed) = (news.at, news.stream, false, false, false);
            } else {
                s.twin = Some(news.stream);
            }
            return;
        }
        if self.speeches.len() >= MOST {
            return;
        }
        self.count += 1;
        let (text, voice) = (talk.text(clip), talk.voice(clip));
        self.speeches.push(Speech {
            number: self.count,
            stream: news.stream,
            twin: None,
            clip,
            voice,
            words: words_of_ours(&text),
            text,
            first: news.at,
            noticed: now,
            began: news.at,
            timed: false,
            ready: false,
            ends: news.at + Duration::from_millis(talk.ms(clip).into()),
            cut: false,
            lasts: false,
            search: now,
            speaker: None,
            person: None,
            line: None,
            meters: 0.0,
            gain: None,
            aboard: false,
            air: voice.on_radio().then_some(Air::Ears),
            radio: None,
            chase: None,
            talks_on: false,
            talk: None,
            muffled: false,
            up: None,
            seen: false,
            late: None,
            hurdle: "",
            free: false,
            own: Own::Unknown,
            own_since: news.at,
            exact: false,
            held: false,
            noted: false,
            studied: false,
        });
    }

    /// Who says it: the nearest one whose line has this name. One who is
    /// talking goes before one who has said it some time ago.
    fn find(&mut self, now: Instant, talk: &Talk, game: &impl People) {
        let searching = |s: &Speech| {
            let late = now.saturating_duration_since(s.noticed) >= SEARCH;
            s.speaker.is_none() && !s.voice.calls() && now >= s.search && !late
        };
        if !self.speeches.iter().any(searching) {
            return;
        }
        let list = game.talkers();
        self.people = list.as_ref().map(Vec::len);
        let talkers = list.unwrap_or_default();
        for s in self.speeches.iter_mut().filter(|s| searching(s)) {
            s.search = if now < s.noticed + KEEN { now } else { now + AGAIN };
            let (id, officer) = (talk.id(s.clip), s.officer());
            let people = |live| {
                let line = move |t: &Talker| t.lines.iter().copied().find(|l| l.live == live && is_take(l.name, id));
                let who = |t: &Talker| Speaker::Person(t.place, t.owner);
                talkers.iter().filter_map(move |t| Some((who(t), line(t)?, game.person(t.place, t.owner)?)))
            };
            let others = || {
                let same = game.sounds().into_iter().filter(|l| l.live && is_take(l.name, id));
                same.filter_map(|l| Some((Speaker::Sound(l.sound), l, game.source(&l)?)))
            };
            let found = nearest(id, officer, people(true)).or_else(|| nearest(id, officer, others()));
            // The game may just be late to put the right one in its list.
            let silent = || nearest(id, officer, people(false)).filter(|_| now >= s.noticed + WAIT);
            if let Some((who, line, person)) = found.or_else(silent) {
                let unheard = person.meters > FAR && matches!(line.how, How::Spoken | How::Shouted);
                s.air = line.air.or(s.air).or((officer && unheard).then_some(Air::Ears));
                (s.speaker, s.line, s.person) = (Some(who), Some(line), Some(person));
                (self.found, self.lost) = (true, 0);
            }
        }
    }

    /// Finds out which calls of the police radio are about the player.
    fn sort(&mut self, now: Instant, talk: &Talk, game: &impl People) {
        self.hunted = (game.hunted() == Some(true) || game.reported()).then(|| self.hunted.unwrap_or(now));
        // The game sends the first call about the player to all the radios, like
        // any other, and only what follows right to them.
        if let Some(since) = self.hunted {
            let apart = |s: &Speech| s.first.max(since).saturating_duration_since(s.first.min(since));
            let first = |s: &&mut Speech| s.chase == Some(false) && s.voice.calls() && apart(s) <= FIRST_CALL;
            self.speeches.iter_mut().filter(first).for_each(|s| s.chase = Some(true));
        }
        let open = |s: &Speech| s.air.is_some() && s.chase.is_none();
        if !self.speeches.iter().any(open) {
            return;
        }
        // Headquarters and helicopters don't have the names of our files, but the
        // take is the same. And what they say is the only thing on the radio that
        // nobody here says.
        let sounds = if self.speeches.iter().any(|s| open(s) && s.voice.calls()) { game.sounds() } else { Vec::new() };
        let by_take = |id: u32| sounds.iter().filter(|l| l.live && l.take & ID == id).find_map(|l| l.air);
        let calls = || {
            let people: Vec<_> = game.talkers().unwrap_or_default().into_iter().flat_map(|t| t.lines).collect();
            let theirs = |l: &Line| people.iter().any(|p| p.sound == l.sound);
            let mut all = sounds.iter().filter(|l| l.live && !theirs(l)).filter_map(|l| l.air);
            let first = all.next();
            first.filter(|&air| all.all(|other| other == air))
        };
        let calls = self.speeches.iter().any(|s| open(s) && s.voice.calls()).then(calls).flatten();
        for s in self.speeches.iter_mut().filter(|s| open(s)) {
            let air = if s.voice.calls() { by_take(talk.id(s.clip)).or(calls) } else { s.line.and_then(|l| l.air) };
            s.chase = match air {
                Some(Air::Ears) => Some(true),
                Some(Air::Around) if game.scanner() == Some(true) => Some(false),
                // Then it's whatever the police are busy with.
                Some(Air::Around) => Some(game.hunted().unwrap_or(true)),
                None => (now >= s.first + WAIT).then(|| game.hunted().unwrap_or(true)),
            };
        }
    }

    fn note(&mut self, topic: &str, what: &str) {
        let noted = &mut self.noted[usize::from(topic != "Street")];
        *noted += 1;
        if *noted <= NOTES {
            self.notes.push(format!("{topic}, {what}"));
        }
        if *noted == NOTES {
            self.notes.push(format!("{topic}: the log leaves it out from here on, to stay short"));
        }
    }

    /// Has a closer look at what the police say, for the log.
    fn study(&mut self, now: Instant, talk: &Talk, game: &impl People) {
        for s in self.speeches.iter_mut().filter(|s| !s.studied && s.officer() && now >= s.first + LOOK) {
            s.studied = true;
            let studied = &mut self.studied[match s.air {
                _ if s.voice.calls() => 0,
                Some(_) => 1,
                None => 2,
            }];
            *studied += 1;
            if let Some(found) = game.study(s.line.as_ref()).filter(|_| *studied <= STUDIES) {
                let text = s.text.first().map_or("", |t| &t.1);
                let topic = s.topic();
                self.notes.push(format!("A closer look at \"{text}\", {topic}, take {:x}: {found}", talk.id(s.clip)));
            }
        }
    }

    /// The texts to have on screen now.
    pub fn step(
        &mut self,
        settings: &Settings,
        now: Instant,
        talk: &Talk,
        news: &[News],
        screen: &Screen,
        game: &impl People,
    ) -> Vec<Said> {
        if let Some(since) = self.paused.take() {
            let gone = now.saturating_duration_since(since);
            for s in &mut self.speeches {
                (s.first, s.began, s.ends) = (s.first + gone, s.began + gone, s.ends + gone);
                s.noticed += gone;
            }
            self.parties.iter_mut().for_each(|p| p.until += gone);
            self.follows = self.follows.map(|f| (f.0, f.1 + gone));
        }
        news.iter().for_each(|&n| self.hear(now, talk, n));
        self.find(now, talk, game);
        self.sort(now, talk, game);
        self.speeches.retain(|s| s.wanted(settings));
        let theirs: Vec<_> = screen.theirs.iter().flat_map(|line| words_of_theirs(line)).collect();
        for s in &mut self.speeches {
            if let Some(line) = s.line.filter(|_| !s.timed) {
                s.follow(now, game.clock(&line));
            }
            if let Some(line) = s.line.filter(|l| l.sound != 0 && (s.cut || s.lasts)) {
                s.last(now, Duration::from_millis(talk.ms(s.clip).into()), game.clock(&line));
            }
            if let Some(line) = s.line.filter(|_| !matches!(s.own, Own::Nothing | Own::Shown)) {
                // Once the sound is gone there's no more to learn.
                let own = game.own(&line);
                if own != Own::Unknown && own != s.own {
                    (s.own, s.own_since) = (own, now);
                }
                if !matches!(own, Own::Unknown | Own::Nothing) && !s.exact && !s.seen {
                    s.quote(game.own_text(&line));
                }
                if own == Own::Shown && !self.sure {
                    self.sure = true;
                    self.notes.push("The game's list of the subtitles it has up is where we expect it".into());
                }
            }
            if theirs.iter().any(|t| s.words.iter().any(|ours| alike(ours, t))) {
                s.own = Own::Shown;
            }
            s.held |= !theirs.is_empty();
            let person = match s.speaker {
                Some(Speaker::Person(place, owner)) => game.person(place, owner),
                Some(Speaker::Sound(_)) => s.line.and_then(|line| game.source(&line)),
                None => None,
            };
            s.person = person.or(s.person);
            s.meters = s.person.map_or(s.meters, |p| p.sounds.unwrap_or(p.meters));
            if s.gain.is_none() && !s.noted {
                s.gain = s.line.and_then(|line| game.gain(&line)).filter(|&gain| gain > 0.0);
            }
            if s.voice == Voice::Announcement && s.speaker.is_none() {
                s.aboard = now >= s.first + WAIT && game.aboard();
            }
            if s.air == Some(Air::Around) {
                s.radio = game.radio();
            }
        }
        self.study(now, talk, game);
        let room = screen.room.saturating_sub(screen.theirs.len());

        self.parties.retain(|p| now < p.until);

        // What keeps each of them off the screen.
        for s in &mut self.speeches {
            if !s.seen {
                let with = self.parties.iter().filter(|p| {
                    let close = || s.person.and_then(|q| between(q.at?, p.at?)).is_some_and(|m| m <= TOGETHER);
                    Some(p.who) == s.speaker || p.near && close()
                });
                let ours = self.follows.map(|f| f.0);
                s.talk = with.map(|p| p.talk).min_by_key(|talk| (Some(*talk) != ours, *talk));
                s.talks_on = s.talk.is_some();
            }
            s.muffled = screen.muffled && s.outside();
            let near = if s.up.is_some() { s.stays(settings) } else { s.away(settings) <= 1.0 };
            let known = s.known(now) || self.blind && s.voice != Voice::Announcement;
            let hurdle = match () {
                _ if s.ready => "the sound",
                _ if s.muffled => "the headphones",
                _ if !known => "who says it",
                _ if s.air.is_some() && s.chase.is_none() && settings.police_chases != settings.police_chatter => {
                    "what it is about"
                }
                _ if s.chase == Some(false) && !settings.police_chatter => "stars",
                _ if !near => "them to come near",
                _ if !s.ours(now, self.sure) => "the game's own",
                _ if screen.aside => "the game's other lines",
                _ => "",
            };
            s.free = hurdle.is_empty();
            if !s.free {
                s.hurdle = hurdle;
            }
        }
        // Who may be shown: what the police say about the player, and then the ones
        // that are up, who they talk with, and the ones that are nearest for how far
        // they carry. Or just those.
        let nearest = settings.street_priority == NEAREST;
        self.follows = self.follows.filter(|f| now < f.1);
        let follows = self.follows.map(|f| f.0);
        let mut may: Vec<(u8, f32, usize)> = Vec::new();
        for (i, s) in self.speeches.iter().enumerate().filter(|(_, s)| s.free) {
            // Whoever goes on with something else takes their last line down.
            let next = |n: &Speech| {
                n.number > s.number && n.speaker == s.speaker && (n.free || !n.ready && now >= n.began + WAIT)
            };
            let goes_on = || self.speeches.iter().any(|n| next(n) && n.piece(now, talk).is_some());
            if s.speaker.is_none() || now < s.ends || !goes_on() {
                let up = s.up.is_some();
                // Those who talk with somebody count from farther away, but that
                // doesn't bring them any closer.
                let far = s.meters / settings.street_distance as f32;
                let away = if nearest && s.talks_on { s.away(settings).max(far) } else { s.away(settings) };
                let rank = match () {
                    _ if s.urgent() => 0,
                    _ if nearest || up => 1,
                    _ if s.talk.is_some() && s.talk == follows => 2,
                    _ => 3,
                };
                may.push((rank, if nearest && up { away / CLOSER } else { away }, i));
            }
        }
        may.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut said = Vec::new();
        // The conversation has its place even while nobody in it says anything.
        let goes_on = |s: &Speech| s.free && s.talk.is_some() && s.talk == follows;
        let mut kept = usize::from(!nearest && follows.is_some() && !self.speeches.iter().any(goes_on));
        for &(rank, _, i) in &may {
            let s = &mut self.speeches[i];
            let new = s.up.is_none();
            // There's always one for somebody else, too.
            kept = kept.min(room.saturating_sub(1));
            if said.len() + if rank == 3 { kept } else { 0 } >= room {
                s.hurdle = "room";
                continue;
            }
            let Some((piece, text, [since, until])) = s.piece(now, talk) else {
                continue;
            };
            let late = now.saturating_duration_since(s.began) > LATE;
            if new && late && until.saturating_duration_since(now) < TAIL {
                continue;
            }
            let (key, text) = ((s.number, piece), text.into());
            said.push(Said { key, name: s.name(), color: s.color(), tint: s.tint(), text, since, until });
        }
        for s in &mut self.speeches {
            let shown = said.iter().any(|a| a.key.0 == s.number);
            s.up = shown.then(|| s.up.unwrap_or(now));
            s.seen |= shown;
            // The player's own words don't make everybody around them count.
            let Some((who, person)) = s.speaker.zip(s.person).filter(|(_, p)| shown && !p.player) else {
                continue;
            };
            let near = person.sounds.unwrap_or(person.meters) <= settings.street_distance as f32;
            let talk = match self.parties.iter_mut().find(|p| p.who == who) {
                Some(p) => {
                    (p.at, p.near, p.until) = (person.at, near || p.near, now + SILENCE);
                    p.talk
                }
                None => {
                    let talk = s.talk.unwrap_or_else(|| {
                        self.talks += 1;
                        self.talks
                    });
                    self.parties.push(Party { who, talk, at: person.at, near, until: now + SILENCE });
                    talk
                }
            };
            s.talk = Some(talk);
            if s.air.is_none() && self.follows.is_none_or(|f| f.0 == talk) {
                self.follows = Some((talk, now + ITS_TURN));
            }
        }
        self.write_down(settings, now, talk);
        // The next one to complain that a line went too early can tell why.
        let stopped = |s: &&Speech| s.over(now, talk) && s.seen && s.cut;
        let stopped = self.speeches.iter().filter(stopped).filter_map(|s| {
            let (heard, all) = (s.ends.saturating_duration_since(s.began).as_millis() as u32, talk.ms(s.clip));
            let what = format!("stopped after {heard} of {all} ms: {}", s.text.first()?.1);
            (heard + 500 < all).then_some((s.topic(), what))
        });
        stopped.collect::<Vec<_>>().iter().for_each(|(topic, what)| self.note(topic, what));
        self.speeches.retain(|s| !s.over(now, talk));
        said.sort_by_key(|s| s.key);
        said
    }

    /// The game has a line on screen now, so many ms after its time. True if it's
    /// on the police radio.
    pub fn shown(&mut self, number: u32, late: u32) -> bool {
        let speech = self.speeches.iter_mut().find(|s| s.number == number);
        speech.is_some_and(|s| {
            s.late.get_or_insert(late);
            s.air.is_some()
        })
    }

    /// Notes what became of each line, once that is clear.
    fn write_down(&mut self, settings: &Settings, now: Instant, talk: &Talk) {
        let mut done = Vec::new();
        for s in self.speeches.iter_mut().filter(|s| !s.noted) {
            // The game only tells a moment later that it has a line on screen.
            let told = s.late.is_some() || s.up.is_none_or(|up| now >= up + LOOK);
            let clear = if s.seen { told } else { !s.ready && now >= s.began + SEARCH };
            if !(clear || s.over(now, talk)) {
                continue;
            }
            s.noted = true;
            let unknown = s.speaker.is_none() && s.needs_speaker();
            if unknown && s.voice != Voice::Announcement {
                self.lost += 1;
            }
            let why = match s.own {
                Own::Kept | Own::LeftOut | Own::Dropped if s.seen => ", the game keeps its own subtitle for it back",
                _ if s.seen => "",
                Own::Shown => ", the game shows it itself",
                _ if s.cut && s.ends < s.began + LEAST => ", cut off before there was anything to hear",
                Own::Due(_) if !s.ours(now, self.sure) => ", the game is about to show it itself",
                _ if unknown && s.voice == Voice::Announcement => ", not shown since the game doesn't say where it is",
                _ if unknown => ", not shown since we can't find out who says it",
                _ if s.muffled => ", not shown because of the headphones",
                _ if s.chase == Some(false) && !settings.police_chatter => ", not shown since it isn't about you",
                _ if s.away(settings) > 1.0 => ", too far away",
                _ if !s.ours(now, self.sure) => ", not shown since the game has a line up",
                _ => ", no room for it",
            };
            let all = |text: &[(u32, String)]| text.iter().map(|t| &t.1[..]).collect::<Vec<_>>().join(" ");
            let ours = if s.exact { format!(" (we had: {})", all(&talk.text(s.clip))) } else { String::new() };
            done.push((s.topic(), format!("{}{why}{}: {}{ours}", s.whence(), s.delay(), all(&s.text))));
        }
        done.iter().for_each(|(topic, what)| self.note(topic, what));
        if self.lost >= LOST && !self.found && !self.blind {
            self.blind = true;
            let why = match self.people {
                Some(n) => format!("None of the {n} people in the game's list seem to say what we hear"),
                None => "The game's list of people who talk isn't where we expect it".into(),
            };
            self.notes.push(format!(
                "{why}. So all street talk that the game plays shows from now on, near or not. If that's too much, \
                 switch the street off in the menu, or with street = no in SubtitlesPlus.ini"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::talk::tests::{book, radio};
    use std::cell::RefCell;

    const NAME: &str = "generic_hi";
    fn id(name: &str) -> u32 {
        crate::clips::joaat(name) & ID
    }

    #[derive(Default)]
    struct Town {
        talkers: Vec<Talker>,
        people: Vec<(u32, Person)>,
        /// The list can't be read.
        closed: bool,
        /// Those who aren't in it.
        others: Vec<(Line, Person)>,
        /// How far along some sounds are. The rest play, and nobody knows since
        /// when.
        clocks: Vec<(usize, Clock)>,
        /// What the game has to show for some sounds. It has nothing for the rest.
        own: Vec<(usize, Own)>,
        own_text: Vec<(u32, String)>,
        radio: Option<f32>,
        aboard: bool,
        /// The player has stars, and the scanner.
        hunted: bool,
        reported: bool,
        scanner: bool,
        /// The log is to have a closer look at what the police say.
        curious: bool,
    }
    impl People for RefCell<Town> {
        fn talkers(&self) -> Option<Vec<Talker>> {
            let town = self.borrow();
            (!town.closed).then(|| town.talkers.clone())
        }
        fn person(&self, place: u32, owner: usize) -> Option<Person> {
            assert_eq!(owner, 0x1000 + place as usize);
            self.borrow().people.iter().find(|p| p.0 == place).map(|p| p.1)
        }
        fn sounds(&self) -> Vec<Line> {
            self.borrow().others.iter().map(|o| o.0).collect()
        }
        fn source(&self, line: &Line) -> Option<Person> {
            self.borrow().others.iter().find(|o| o.0 == *line).map(|o| o.1)
        }
        fn gain(&self, _: &Line) -> Option<f32> {
            None
        }
        fn aboard(&self) -> bool {
            self.borrow().aboard
        }
        fn clock(&self, line: &Line) -> Clock {
            let plays = if line.sound == 0 { Clock::Gone } else { Clock::Plays(None) };
            self.borrow().clocks.iter().find(|c| c.0 == line.sound).map_or(plays, |c| c.1)
        }
        fn own(&self, line: &Line) -> Own {
            let nothing = if line.sound == 0 { Own::Unknown } else { Own::Nothing };
            self.borrow().own.iter().find(|o| o.0 == line.sound).map_or(nothing, |o| o.1)
        }
        fn own_text(&self, _: &Line) -> Vec<(u32, String)> {
            self.borrow().own_text.clone()
        }
        fn radio(&self) -> Option<f32> {
            self.borrow().radio
        }
        fn hunted(&self) -> Option<bool> {
            Some(self.borrow().hunted)
        }
        fn reported(&self) -> bool {
            self.borrow().reported
        }
        fn scanner(&self) -> Option<bool> {
            Some(self.borrow().scanner)
        }
        fn study(&self, line: Option<&Line>) -> Option<String> {
            self.borrow().curious.then(|| format!("{:?}", line.map(|l| l.sound)))
        }
    }

    struct Corner {
        settings: Settings,
        street: Street,
        talk: Talk,
        town: RefCell<Town>,
        now: Instant,
        news: Vec<News>,
        screen: Screen,
        /// What is up.
        up: Vec<(u32, u32)>,
    }

    /// Clips: 0 and 1 are takes of one line, 2 an officer's, 3 the tower's, 4
    /// Lucia's, 5 has three texts, 6 is a short word, 7 a long noise with one.
    /// 8 is only ever on the radio, and so is 9, of a helicopter's crew.
    /// 10 is an announcement in a bus.
    /// Calls: 0 and 1 are from headquarters, 2 from a helicopter.
    fn corner() -> Corner {
        let clips = [
            (70, id("generic_hi_01"), 0, 1, 100),
            (71, id("generic_hi_123"), 0, 2, 100),
            (72, id("stop_police_01"), 1, 3, 100),
            (73, id("runway_02"), 3, 4, 100),
            (74, id("get_in_01"), 5, 5, 100),
            (75, id("rant_01"), 0, 6, 300),
            (76, id("hey_01"), 0, 7, 20),
            (77, id("cough_01"), 0, 7, 900),
            (78, id("lost_them_04"), 6, 8, 100),
            (79, id("in_route_01"), 7, 9, 100),
            (83, id("bus_arrives_01"), 0, 407_366, 100),
        ];
        let text = "407366\tThank you.\n1\tHi.\n2\tHello.\n3\tStop!\n4\tHold.\n5\tGet in!\n6\t\t500\tFirst.\t2000\tThen.\t4000\tLast.\n\
                    7\tHey.\n8\tI lost them.\n9\tOn our way.\n";
        let calls = [
            (80, id("suspect_seen_01"), 6, 2 << 16 | 1, 100),
            (81, id("backup_03"), 6, 3, 100),
            (82, id("eyes_on_01"), 7, 4, 50),
        ];
        Corner {
            settings: crate::settings::FOR_SCENES,
            street: Street::default(),
            talk: Talk {
                street: book(&clips, text),
                police: book(&calls, "1\tHe's in\n2\ta van.\n3\tCopy.\n4\tGot him.\n"),
            },
            town: RefCell::default(),
            now: Instant::now(),
            news: Vec::new(),
            screen: Screen { room: 2, ..Screen::default() },
            up: Vec::new(),
        }
    }

    /// A line that is playing, or is over, on a sound of its own.
    fn line(name: &str, live: bool, sound: usize) -> Line {
        Line { name: joaat_on(0, name.as_bytes()), take: 0, live, how: How::Spoken, air: None, sound }
    }

    impl Corner {
        fn puts(&self, place: u32, line: &str, live: bool, meters: f32, man: bool) {
            let mut town = self.town.borrow_mut();
            town.talkers.retain(|t| t.place != place);
            town.people.retain(|p| p.0 != place);
            // The sound of a line that is over is gone.
            let lines = vec![super::tests::line(line, live, if live { place as usize } else { 0 })];
            town.talkers.push(Talker { place, owner: 0x1000 + place as usize, lines });
            town.people.push((
                place,
                Person { meters, sounds: None, at: None, player: meters == 0.0, man: Some(man), officer: false },
            ));
        }
        /// The one who came last says it like this, and may be with the police.
        fn like(&self, how: How, officer: bool) {
            let mut town = self.town.borrow_mut();
            town.talkers.last_mut().unwrap().lines[0].how = how;
            town.people.last_mut().unwrap().1.officer = officer;
        }
        /// The one who came last is an officer who has it on the radio.
        fn calls_in(&self, air: Air) {
            self.like(How::Spoken, true);
            self.town.borrow_mut().talkers.last_mut().unwrap().lines[0].air = Some(air);
        }
        /// These clips begin, each on its stream.
        fn says(&mut self, lines: &[(u32, u32)]) {
            let begins = |&(stream, clip)| News { stream: (1, stream), at: self.now, begins: Some(clip), cuts: true };
            self.news.extend(lines.iter().map(begins));
        }
        fn stops(&mut self, stream: u32) {
            self.news.push(News { stream: (1, stream), at: self.now, begins: None, cuts: true });
        }
        /// What is up this many milliseconds later.
        fn after(&mut self, ms: u64) -> Vec<String> {
            let mut said = Vec::new();
            for _ in 0..ms.div_ceil(10) {
                self.now += Duration::from_millis(10);
                let news = std::mem::take(&mut self.news);
                said = self.street.step(&self.settings, self.now, &self.talk, &news, &self.screen, &self.town);
                // The game has them on screen in its next frame.
                for s in said.iter().filter(|s| !self.up.contains(&s.key)) {
                    self.street.shown(s.key.0, self.now.duration_since(s.since).as_millis() as u32);
                }
                self.up = said.iter().map(|s| s.key).collect();
            }
            said.iter().map(|s| format!("{}: {}", s.name, s.text)).collect()
        }
        /// The log, without how late lines were.
        fn log(&self) -> Vec<String> {
            let short = |note: &String| match note.split_once(", up ") {
                Some((who, late)) => format!("{who}: {}", late.split_once(": ").unwrap().1),
                None => note.clone(),
            };
            self.street
                .notes
                .iter()
                .map(short)
                .map(|n| n.replace("Police chase,", "Police radio,").replace("Police chatter,", "Police radio,"))
                .collect()
        }
    }

    #[test]
    fn knows_a_line_by_its_name() {
        let name = joaat_on(0, NAME.as_bytes());
        for take in
            ["generic_hi_01", "generic_hi_09", "GENERIC_HI_10", "generic_hi_100", "generic_hi_199", "generic_hi"]
        {
            assert!(is_take(name, id(take)), "{take}");
        }
        for other in ["generic_hi_1", "generic_hi_00", "generic_hi_200", "generic_bye_01"] {
            assert!(!is_take(name, id(other)), "{other}");
        }
    }

    #[test]
    fn shows_who_is_near() {
        let mut c = corner();
        c.puts(1, NAME, true, 4.0, true);
        c.puts(2, "stop_police", true, 25.0, true);
        c.puts(3, "rant", true, 16.0, false);
        c.says(&[(1, 0), (2, 2), (3, 5)]);
        // The police can be farther away, the woman is a little too far.
        assert_eq!(c.after(10), ["Man: Hi.", "Officer: Stop!"]);
        assert_eq!(c.after(2280), ["Man: Hi.", "Officer: Stop!"]);
        assert!(c.after(100).is_empty());
        // She comes nearer, while she goes on.
        c.puts(3, "rant", true, 14.0, false);
        assert_eq!(c.after(100), ["Woman: Then."]);
        let log = c.log().join("\n");
        assert_eq!(
            log,
            "Street, Man 4.0 m away: Hi.\nStreet, Officer 25.0 m away: Stop!\n\
             Street, Woman 16.0 m away, too far away: First. Then. Last."
        );
    }

    #[test]
    fn follows_a_longer_speech() {
        let mut c = corner();
        c.puts(3, "rant", true, 5.0, false);
        c.says(&[(3, 5)]);
        assert!(c.after(480).is_empty()); // they take a breath first
        assert_eq!(c.after(30), ["Woman: First."]);
        assert_eq!(c.after(1500), ["Woman: Then."]);
        // Out of earshot for a moment, and gone.
        c.puts(3, "rant", true, 18.0, false);
        assert_eq!(c.after(100), ["Woman: Then."]);
        c.puts(3, "rant", true, 19.0, false);
        assert!(c.after(100).is_empty());
        c.puts(3, "rant", true, 9.0, false);
        assert_eq!(c.after(2000), ["Woman: Last."]);
        // The game forgets them when they're gone; the line stays to the end.
        c.town.borrow_mut().people.clear();
        c.town.borrow_mut().talkers.clear();
        assert_eq!(c.after(1500), ["Woman: Last."]);
        assert!(c.after(700).is_empty());
        assert!(c.street.speeches.is_empty());
    }

    #[test]
    fn a_line_goes_on_in_another_stream() {
        // The game moves it, in either order, or picks it up again after a moment.
        for (stops, pause, starts) in [(0, 0, 10), (10, 0, 0), (0, 600, 0)] {
            let mut c = corner();
            c.puts(3, "rant", true, 5.0, false);
            c.says(&[(3, 5)]);
            assert_eq!(c.after(1000), ["Woman: First."]);
            // By when it began, as far as the new stream can tell.
            let began = c.now - Duration::from_millis(1000 - 10) + Duration::from_millis(pause);
            let on = News { stream: (1, 4), at: began, begins: Some(5), cuts: false };
            if starts < stops {
                c.news.push(on);
                c.after(stops);
                c.stops(3);
            } else {
                c.stops(3);
                c.after(starts + pause);
                c.news.push(on);
            }
            assert_eq!(c.after(1500), ["Woman: Then."], "{stops} {pause} {starts}");
            assert_eq!(c.after(2000), ["Woman: Last."], "{stops} {pause} {starts}");
        }
        // Heard of when it had been going on for longer than we look for somebody.
        let mut c = corner();
        c.puts(3, "rant", true, 5.0, false);
        let began = c.now - Duration::from_millis(2500);
        c.news.push(News { stream: (1, 3), at: began, begins: Some(5), cuts: false });
        assert_eq!(c.after(50), ["Woman: Then."]);
        // The game had it all ready and has given the stream to something else.
        c.news.push(News { stream: (1, 3), at: c.now, begins: Some(6), cuts: false });
        assert_eq!(c.after(1700), ["Woman: Last."]);
    }

    #[test]
    fn a_line_stays_while_the_game_plays_it() {
        let mut c = corner();
        // 1 is somewhere in this line when its stream ends, and the sound goes on.
        c.puts(1, "cough", true, 5.0, true);
        c.says(&[(1, 7)]);
        assert_eq!(c.after(300), ["Man: Hey."]);
        c.stops(1);
        assert_eq!(c.after(2000), ["Man: Hey."]);
        // Somebody else gets the stream, and the line isn't over.
        c.puts(2, NAME, true, 6.0, false);
        c.says(&[(1, 0)]);
        assert_eq!(c.after(300), ["Man: Hey.", "Woman: Hi."]);
        // Then the man really stops.
        c.town.borrow_mut().clocks = vec![(1, Clock::Gone)];
        c.after(400);
        assert_eq!(c.street.speeches.iter().filter(|s| s.clip == 7).count(), 0);
    }

    /// Everybody in one place, this far from each other along a street.
    fn stand(c: &Corner, people: &[(u32, f32)]) {
        let mut town = c.town.borrow_mut();
        for &(place, x) in people {
            town.people.iter_mut().find(|p| p.0 == place).unwrap().1.at = Some([x, 0.0, 0.0]);
        }
    }

    #[test]
    fn keeps_to_a_conversation_or_to_the_nearest() {
        for nearest in [false, true] {
            let mut c = corner();
            c.settings.street_priority = i32::from(nearest);
            // Two talk to each other, and two others begin right next to the player.
            c.puts(1, "cough", true, 12.0, true);
            c.puts(2, "rant", true, 13.0, false);
            stand(&c, &[(1, 12.0), (2, 13.0)]);
            c.says(&[(1, 7), (2, 5)]);
            assert_eq!(c.after(600), ["Man: Hey.", "Woman: First."]);
            c.puts(3, NAME, true, 3.0, true);
            stand(&c, &[(3, -3.0)]);
            c.says(&[(3, 0)]);
            let up = c.after(300);
            // The one who is closest of the two stays.
            let now: [&str; 2] = if nearest { ["Man: Hey.", "Man: Hi."] } else { ["Man: Hey.", "Woman: First."] };
            assert_eq!(up, now);
        }
    }

    #[test]
    fn a_conversation_has_its_place_between_two_lines() {
        let mut c = corner();
        c.puts(1, NAME, true, 12.0, true);
        stand(&c, &[(1, 12.0)]);
        c.says(&[(1, 0)]);
        assert_eq!(c.after(300), ["Man: Hi."]);
        c.after(2200);
        // Two strangers begin before there's an answer.
        c.puts(3, "cough", true, 3.0, true);
        c.puts(4, "rant", true, 4.0, true);
        stand(&c, &[(3, -3.0), (4, -24.0)]);
        c.says(&[(3, 7), (4, 5)]);
        assert_eq!(c.after(600), ["Man: Hey."]);
        c.puts(1, NAME, false, 12.0, true);
        c.says(&[(2, 1)]);
        c.puts(2, NAME, true, 13.0, false);
        stand(&c, &[(2, 13.0)]);
        assert_eq!(c.after(300), ["Man: Hey.", "Woman: Hello."]);
    }

    #[test]
    fn the_police_go_first_if_it_is_about_the_player() {
        for hunted in [true, false] {
            let mut c = corner();
            c.town.borrow_mut().hunted = hunted;
            c.puts(1, "cough", true, 5.0, true);
            c.puts(2, "rant", true, 6.0, false);
            c.says(&[(1, 7), (2, 5)]);
            assert_eq!(c.after(600), ["Man: Hey.", "Woman: First."]);
            c.says(&[(3, radio(0))]);
            let other = if hunted { "Dispatch: He's in a van." } else { "Woman: First." };
            assert_eq!(c.after(300), ["Man: Hey.", other]);
        }
    }

    #[test]
    fn headphones_keep_the_world_out() {
        let mut c = corner();
        c.screen.muffled = true;
        c.puts(1, NAME, true, 5.0, true);
        c.puts(2, "get_in", true, 5.0, false);
        c.says(&[(1, 0), (2, 4)]);
        assert_eq!(c.after(300), ["Lucia: Get in!"]);
        // The player takes them off.
        c.screen.muffled = false;
        assert_eq!(c.after(10), ["Man: Hi.", "Lucia: Get in!"]);
        // The police radio in the ears stays, and that of an officer doesn't.
        c.after(4000);
        c.screen.muffled = true;
        c.town.borrow_mut().radio = Some(2.0);
        for (air, up) in [(Air::Ears, true), (Air::Around, false)] {
            c.puts(1, "lost_them", true, 5.0, true);
            c.calls_in(air);
            c.says(&[(1, 8)]);
            assert_eq!(!c.after(300).is_empty(), up);
            c.after(4000);
        }
        assert!(c.street.notes.iter().any(|n| n.contains("not shown because of the headphones")));
    }

    #[test]
    fn two_calls_at_once_are_told_apart() {
        let mut c = corner();
        (c.town.borrow_mut().scanner, c.settings.police_chatter) = (true, false);
        let nowhere = Person { meters: 0.0, sounds: None, at: None, player: false, man: None, officer: false };
        let call = |take: &str, air, sound| {
            (Line { take: id(take), air: Some(air), ..line("no_name_of_ours", true, sound) }, nowhere)
        };
        c.town.borrow_mut().others = vec![call("backup_03", Air::Around, 8), call("suspect_seen_01", Air::Ears, 7)];
        c.says(&[(1, radio(1)), (2, radio(0))]);
        assert_eq!(c.after(300), ["Dispatch: He's in a van."]);
    }

    #[test]
    fn a_conversation_goes_on_farther_away() {
        // How far away the answer is and the two are from each other, with which
        // distance and cutoff, and whether it comes up.
        for (meters, apart, distance, cutoff, up) in [
            (25.0, 3.0, 0, 0, true),
            (31.0, 3.0, 0, 0, false),
            (25.0, 5.0, 0, 0, false),
            (25.0, 3.0, 20, 0, false),
            (40.0, 3.0, 50, 0, true),
            (25.0, 3.0, 0, 20, false),
            (25.0, 3.0, 1, 0, false),
        ] {
            let mut c = corner();
            (c.settings.conversation_distance, c.settings.street_cutoff) = (distance, cutoff);
            let stand = |c: &Corner, x| c.town.borrow_mut().people.last_mut().unwrap().1.at = Some([x, 0.0, 0.0]);
            c.puts(2, "hey", true, meters, true);
            stand(&c, apart);
            c.says(&[(2, 6)]);
            assert!(c.after(1500).is_empty());
            c.puts(1, NAME, true, 14.0, false);
            stand(&c, 0.0);
            c.says(&[(1, 0)]);
            assert_eq!(c.after(100), ["Woman: Hi."]);
            c.after(3000);
            c.puts(2, "hey", true, meters, true);
            stand(&c, apart);
            c.says(&[(2, 6)]);
            assert_eq!(!c.after(100).is_empty(), up, "{meters} {apart} {distance} {cutoff}");
            // Somebody next to the second one isn't part of it.
            c.puts(3, "rant", true, 29.0, true);
            stand(&c, apart + 3.0);
            c.says(&[(3, 5)]);
            assert!(!c.after(600).iter().any(|l| l.contains("First")));
            // It's over after a while.
            c.after(14_000);
            c.puts(2, "hey", true, meters, true);
            c.says(&[(2, 6)]);
            assert!(c.after(100).is_empty());
        }
    }

    #[test]
    fn a_line_stays_long_enough_to_read_and_no_longer() {
        let mut c = corner();
        c.puts(1, "hey", true, 5.0, true);
        c.says(&[(1, 6)]); // 0.4 s of sound
        assert_eq!(c.after(1200), ["Man: Hey."]);
        assert!(c.after(20).is_empty());
        c.puts(1, "cough", true, 5.0, true);
        c.says(&[(1, 7)]); // 18 s
        assert_eq!(c.after(4740), ["Man: Hey."]);
        assert!(c.after(20).is_empty());
        // Cut short.
        c.puts(1, "rant", true, 5.0, true);
        c.says(&[(1, 5)]);
        assert_eq!(c.after(600), ["Man: First."]);
        c.town.borrow_mut().clocks = vec![(1, Clock::Gone)];
        c.stops(1);
        assert_eq!(c.after(1000), ["Man: First."]);
        assert!(c.after(200).is_empty());
        assert!(c.after(1000).is_empty()); // "Then." was never said
        c.puts(1, "hey", true, 5.0, true);
        c.says(&[(1, 6)]);
        assert_eq!(c.after(100), ["Man: Hey."]);
        c.stops(1);
        assert!(c.after(500).is_empty()); // nor was this, it turns out
        // The same person goes on with something else.
        c.says(&[(1, 6)]);
        assert_eq!(c.after(500), ["Man: Hey."]);
        c.puts(1, NAME, true, 5.0, true);
        c.says(&[(2, 0)]);
        assert_eq!(c.after(10), ["Man: Hi."]);
        c.after(400);
        // Or with something that we have to wait for.
        c.puts(1, "cough", true, 5.0, true);
        c.town.borrow_mut().own = vec![(1, Own::Unknown)];
        c.stops(2);
        c.says(&[(3, 7)]);
        assert_eq!(c.after(190), ["Man: Hi."]);
        assert!(c.after(20).is_empty());
        assert_eq!(c.after(300), ["Man: Hey."]);
    }

    #[test]
    fn two_at_a_time_and_the_nearest_first() {
        let mut c = corner();
        c.puts(1, NAME, true, 8.0, true);
        c.puts(2, "rant", true, 6.0, false);
        c.puts(3, "cough", true, 7.0, true);
        c.says(&[(1, 0), (2, 5), (3, 7)]);
        // The woman is nearer, but begins after the others.
        assert_eq!(c.after(300), ["Man: Hi.", "Man: Hey."]);
        assert_eq!(c.after(1900), ["Man: Hi.", "Man: Hey."]);
        assert_eq!(c.after(200), ["Woman: Then.", "Man: Hey."]);
        c.screen.room = 1; // the radio says something
        assert_eq!(c.after(20), ["Woman: Then."]);
        c.screen.room = 0;
        assert!(c.after(20).is_empty());
        let mut c = corner();
        c.puts(1, NAME, true, 8.0, true);
        c.puts(2, "hey", true, 6.0, false);
        c.puts(3, "cough", true, 7.0, true);
        c.says(&[(1, 0), (2, 6), (3, 7)]);
        assert_eq!(c.after(300), ["Woman: Hey.", "Man: Hey."]);
        c.after(3000);
        assert!(c.street.notes[2].starts_with("Street, Man 8.0 m away, no room for it"));
    }

    #[test]
    fn stands_next_to_one_of_the_games_lines() {
        let mut c = corner();
        c.puts(1, NAME, true, 8.0, true);
        c.puts(2, "cough", true, 6.0, false);
        c.screen.theirs = vec!["~HC_0x0000abc1~Zach:~s~ Get in the car!".into()];
        c.says(&[(1, 0), (2, 7)]);
        assert_eq!(c.after(300), ["Woman: Hey."]);
        c.screen.theirs.push(String::new()); // one that we can't read
        assert!(c.after(20).is_empty());
        c.screen.theirs.clear();
        assert_eq!(c.after(20), ["Man: Hi.", "Woman: Hey."]);
        // Unless ours are to step aside.
        c.screen.aside = true;
        assert!(c.after(20).is_empty());
        c.after(4000);
        c.says(&[(1, 5)]);
        c.puts(1, "rant", true, 5.0, true);
        assert!(c.after(700).is_empty());
        c.screen.aside = false;
        assert_eq!(c.after(20), ["Man: First."]);
        // Not a line that is as good as over, though.
        c.after(8000);
        c.puts(1, NAME, true, 5.0, true);
        c.screen.aside = true;
        c.says(&[(1, 0)]);
        c.after(1500);
        c.screen.aside = false;
        assert!(c.after(20).is_empty());
    }

    #[test]
    fn leaves_out_what_the_game_shows_itself() {
        let mut c = corner();
        c.puts(1, NAME, true, 5.0, true);
        c.town.borrow_mut().own = vec![(1, Own::Shown)];
        c.says(&[(1, 0)]);
        assert!(c.after(3000).is_empty());
        // It hasn't looked yet, and then it has nothing.
        c.town.borrow_mut().own = vec![(1, Own::Unknown)];
        c.says(&[(1, 0)]);
        assert!(c.after(400).is_empty());
        c.town.borrow_mut().own.clear();
        assert_eq!(c.after(20), ["Man: Hi."]);
        c.after(3000);
        // It never gets to it.
        c.town.borrow_mut().own = vec![(1, Own::Unknown)];
        c.says(&[(1, 0)]);
        assert!(c.after(490).is_empty());
        assert_eq!(c.after(20), ["Man: Hi."]);
        c.after(3000);
        // Then any line of the game's may be this one, and so it may be if the
        // game has one that comes up some other way.
        for own in [Own::Unknown, Own::Kept] {
            c.town.borrow_mut().own = vec![(1, own)];
            c.says(&[(1, 0)]);
            c.after(100);
            c.screen.theirs = vec!["Zach: Get in the car!".into()];
            assert!(c.after(500).is_empty());
            c.screen.theirs.clear();
            assert!(c.after(3000).is_empty());
        }
        c.says(&[(1, 0)]);
        assert!(c.after(490).is_empty());
        assert_eq!(c.after(20), ["Man: Hi."]);
        c.after(3000);
        let log = [
            "The game's list of the subtitles it has up is where we expect it",
            "Street, Man 5.0 m away, the game shows it itself: Hi.",
            "Street, Man 5.0 m away: Hi.",
            "Street, Man 5.0 m away: Hi.",
            "Street, Man 5.0 m away, not shown since the game has a line up: Hi.",
            "Street, Man 5.0 m away, not shown since the game has a line up: Hi.",
            "Street, Man 5.0 m away, the game keeps its own subtitle for it back: Hi.",
        ];
        assert_eq!(c.log(), log);
    }

    #[test]
    fn leaves_out_the_same_words() {
        let mut c = corner();
        c.puts(1, "rant", true, 5.0, true);
        c.says(&[(1, 5)]);
        assert_eq!(c.after(600), ["Man: First."]);
        // The game is late, and has all of it in one line.
        c.screen.theirs = vec!["~b~Man:~s~ First, then... last!".into()];
        assert!(c.after(10).is_empty());
        c.screen.theirs.clear();
        assert!(c.after(5000).is_empty());
        // Or just the piece that is said right now.
        c.says(&[(1, 5)]);
        c.screen.theirs = vec!["Then".into()];
        assert!(c.after(5000).is_empty());

        let alike = |a, b: &str| words_of_theirs(b).iter().any(|b| alike(&words(a), b));
        for (ours, theirs) in [
            ("Hey, watch it!", "Hey, watch it!"),
            ("hey watch it", "~HC_0x0000abc1~Man:~s~ Hey! Watch it."),
            (
                "You can't be here, man, this is private property.",
                "Hey, you can't be in here! This is private property!",
            ),
            // Ours is one of several, or the other way round.
            ("I'm not going to tell you again.", "Sir, step back. I'm not going to tell you again. Step back!"),
            ("¿Qué pasa? No, no, no.", "Qué pasa? No no no."),
        ] {
            assert!(alike(ours, theirs), "{ours} / {theirs}");
        }
        for (ours, theirs) in [
            ("Hey, watch it!", "Hey, get in the car!"),
            ("What are you looking at?", "You know what we are going to do."),
            ("No.", "No, I don't think that we should."),
            ("...", "!"),
            ("", ""),
        ] {
            assert!(!alike(ours, theirs), "{ours} / {theirs}");
        }
    }

    #[test]
    fn finds_those_who_are_not_in_the_list() {
        let mut c = corner();
        let guest = |meters| Person { meters, sounds: None, at: None, player: false, man: None, officer: false };
        c.town.borrow_mut().others = vec![
            (line(NAME, true, 7), guest(40.0)),
            (line(NAME, true, 8), Person { man: Some(false), ..guest(4.0) }),
            (line("cough", true, 9), guest(3.0)),
            (line("rant", false, 0), guest(1.0)),
        ];
        c.says(&[(1, 0)]);
        assert_eq!(c.after(300), ["Woman: Hi."]);
        c.after(3000);
        // We may know where it is and nothing else.
        c.says(&[(1, 7)]);
        assert_eq!(c.after(300), ["Stranger: Hey."]);
        c.town.borrow_mut().others[2].1.meters = 30.0;
        assert!(c.after(300).is_empty());
        c.town.borrow_mut().others[2].1.meters = 5.0;
        assert_eq!(c.after(300), ["Stranger: Hey."]);
        c.after(20000);
        // This one is over.
        c.says(&[(1, 5)]);
        assert!(c.after(5000).is_empty());
        // Somebody in the list goes first.
        c.puts(1, NAME, true, 9.0, true);
        c.says(&[(1, 0)]);
        assert_eq!(c.after(300), ["Man: Hi."]);
        c.after(3000);
        let log = [
            "Street, Woman 4.0 m away: Hi.",
            "Street, Stranger 3.0 m away: Hey.",
            "Street, Stranger, not shown since we can't find out who says it: First. Then. Last.",
            "Street, Man 9.0 m away: Hi.",
        ];
        assert_eq!(c.log(), log);
    }

    #[test]
    fn announcements_come_from_somewhere() {
        let mut c = corner();
        // They are for every bus in the city.
        c.says(&[(1, 10)]);
        assert!(c.after(3000).is_empty());
        c.town.borrow_mut().aboard = true;
        c.says(&[(1, 10)]);
        assert!(c.after(150).is_empty());
        assert_eq!(c.after(100), ["Announcement: Thank you."]);
        c.after(3000);
        // Unless we know where the speaker is.
        let place = |meters| Person { meters, sounds: None, at: None, player: false, man: None, officer: false };
        c.town.borrow_mut().aboard = false;
        for (meters, shows) in [(25.0, true), (60.0, false)] {
            c.town.borrow_mut().others = vec![(line("bus_arrives", true, 7), place(meters))];
            c.says(&[(1, 10)]);
            assert_eq!(!c.after(300).is_empty(), shows);
            c.after(3000);
        }
        // They have a switch of their own.
        c.town.borrow_mut().others[0].1.meters = 25.0;
        for (street, announcements) in [(false, true), (true, false)] {
            (c.settings.street, c.settings.announcements) = (street, announcements);
            c.says(&[(1, 10)]);
            assert_eq!(!c.after(300).is_empty(), announcements);
            c.after(3000);
        }
        let log = c.log();
        assert_eq!(log[0], "Street, Announcement, not shown since the game doesn't say where it is: Thank you.");
        assert_eq!(log[3], "Street, Announcement 60.0 m away, too far away: Thank you.");
    }

    #[test]
    fn goes_by_how_far_away_it_sounds() {
        let mut c = corner();
        c.puts(1, NAME, true, 5.0, true);
        c.town.borrow_mut().people[0].1.sounds = Some(40.0);
        c.says(&[(1, 0)]);
        assert!(c.after(3000).is_empty());
        // Through the door.
        c.town.borrow_mut().people[0].1.sounds = Some(7.0);
        c.says(&[(1, 0)]);
        assert_eq!(c.after(300), ["Man: Hi."]);
        c.after(3000);
        let log = [
            "Street, Man 5.0 m away, sounds like 40.0, too far away: Hi.",
            "Street, Man 5.0 m away, sounds like 7.0: Hi.",
        ];
        assert_eq!(c.log(), log);
    }

    #[test]
    fn some_need_no_place() {
        let mut c = corner();
        c.says(&[(1, 3), (2, 4)]);
        assert_eq!(c.after(300), ["Tower: Hold.", "Lucia: Get in!"]);
        assert_eq!(c.log(), ["Street, Tower: Hold.", "Street, Lucia: Get in!"]);
        // The player's own voice, when it isn't one we know, is one of the two.
        c.after(3000);
        c.puts(1, NAME, true, 0.0, true);
        c.says(&[(1, 0)]);
        assert_eq!(c.after(300), ["Jason: Hi."]);
    }

    #[test]
    fn waits_for_a_line_that_the_game_is_about_to_show() {
        let mut c = corner();
        c.puts(1, "rant", true, 5.0, true);
        c.town.borrow_mut().own = vec![(1, Own::Due(900))];
        c.says(&[(1, 5)]);
        assert!(c.after(1000).is_empty());
        c.town.borrow_mut().own = vec![(1, Own::Shown)];
        assert!(c.after(8000).is_empty());
        // It never comes.
        c.town.borrow_mut().own = vec![(1, Own::Due(400))];
        c.says(&[(1, 5)]);
        assert!(c.after(590).is_empty());
        assert_eq!(c.after(10), ["Man: First."]);
        c.after(8000);
        // It was due, but isn't up. That takes a moment.
        c.town.borrow_mut().own = vec![(1, Own::Due(600))];
        c.says(&[(1, 5)]);
        assert!(c.after(650).is_empty());
        c.town.borrow_mut().own = vec![(1, Own::Dropped)];
        assert!(c.after(80).is_empty());
        assert_eq!(c.after(10), ["Man: First."]);
    }

    #[test]
    fn goes_by_the_games_clock() {
        let mut c = corner();
        c.puts(1, "rant", true, 5.0, true);
        // The game has it ready, and it's a while before it plays it.
        c.town.borrow_mut().clocks = vec![(1, Clock::Ready)];
        c.says(&[(1, 5)]);
        assert!(c.after(3000).is_empty());
        c.town.borrow_mut().clocks = vec![(1, Clock::Plays(Some(20)))];
        assert!(c.after(480).is_empty());
        assert_eq!(c.after(10), ["Man: First."]);
        assert_eq!(c.after(1490), ["Man: First."]);
        assert_eq!(c.after(10), ["Man: Then."]);
        assert_eq!(c.after(2000), ["Man: Last."]);
        assert_eq!(c.after(2290), ["Man: Last."]);
        assert!(c.after(10).is_empty()); // 0.3 s after the sound, by that clock
        assert_eq!(c.street.notes, ["Street, Man 5.0 m away, up after 0 ms (heard 2990 ms ahead): First. Then. Last."]);
        // Or it plays before we hear of it. But not long before.
        for (clock, wait) in [(100, 400), (100_000, 490)] {
            c.street = Street::default();
            c.town.borrow_mut().clocks = vec![(1, Clock::Plays(Some(clock)))];
            c.says(&[(1, 5)]);
            assert!(c.after(wait).is_empty());
            assert_eq!(c.after(10), ["Man: First."]);
        }
        // It never plays it, and nobody has heard a thing.
        c.street = Street::default();
        c.town.borrow_mut().clocks = vec![(1, Clock::Ready)];
        c.says(&[(1, 5)]);
        assert!(c.after(700).is_empty());
        c.town.borrow_mut().clocks = vec![(1, Clock::Gone)];
        assert!(c.after(5000).is_empty());
        assert_eq!(
            c.street.notes,
            ["Street, Man 5.0 m away, cut off before there was anything to hear: First. Then. Last."]
        );
        // It can't be ready for that long, so we must be wrong about it.
        c.town.borrow_mut().clocks = vec![(1, Clock::Ready)];
        c.says(&[(1, 5)]);
        assert!(c.after(5400).is_empty());
        assert_eq!(c.after(100), ["Man: First."]);
    }

    #[test]
    fn the_log_says_how_late_a_line_was() {
        let mut c = corner();
        c.puts(1, NAME, true, 5.0, true);
        c.town.borrow_mut().own = vec![(1, Own::Unknown)];
        c.town.borrow_mut().clocks = vec![(1, Clock::Ready)];
        c.says(&[(1, 0)]);
        c.after(60);
        c.town.borrow_mut().clocks = vec![(1, Clock::Plays(Some(0)))];
        c.after(150);
        c.town.borrow_mut().own.clear();
        c.after(3000);
        c.town.borrow_mut().clocks.clear();
        c.town.borrow_mut().talkers.clear();
        c.says(&[(1, 0)]);
        c.after(140);
        c.puts(1, NAME, true, 5.0, true);
        c.after(20);
        // In our own window nobody tells.
        c.after(3000);
        c.up = (0..9).flat_map(|n| [(n, 0), (n, 1)]).collect();
        c.says(&[(2, radio(0))]);
        let news = std::mem::take(&mut c.news);
        for ms in [10, 20, 320] {
            let now = c.now + Duration::from_millis(ms);
            c.street.step(&c.settings, now, &c.talk, &news[..usize::from(ms == 10)], &c.screen, &c.town);
        }
        let log = [
            "Street, Man 5.0 m away, up after 150 ms (heard 70 ms ahead, waited for the game's own): Hi.",
            "Street, Man 5.0 m away, up 150 ms after we heard it, waited for who says it: Hi.",
            "Police chatter, Dispatch, we can't tell from where: He's in a van.",
        ];
        assert_eq!(c.street.notes, log);
    }

    #[test]
    fn tells_two_people_with_one_line_apart() {
        let mut c = corner();
        c.puts(1, NAME, true, 4.0, true);
        c.puts(2, NAME, true, 9.0, false);
        // Both are takes of it: the man says the second one.
        c.town.borrow_mut().talkers[0].lines[0].take = 0x4000_0000 | id("generic_hi_123");
        c.town.borrow_mut().talkers[1].lines[0].take = 0xe000_0000 | id("generic_hi_01");
        c.says(&[(1, 0)]);
        assert_eq!(c.after(10), ["Woman: Hi."]);
        c.says(&[(2, 1)]);
        assert_eq!(c.after(10), ["Woman: Hi.", "Man: Hello."]);
    }

    #[test]
    fn quotes_what_the_game_leaves_out() {
        let mut c = corner();
        c.puts(1, "rant", true, 5.0, true);
        c.town.borrow_mut().own = vec![(1, Own::LeftOut)];
        let text = [(0, "Spanish: ~COLOR_BLUE~ The~n~first."), (1500, "The second."), (3000, "~s~")];
        c.town.borrow_mut().own_text = text.map(|(ms, t)| (ms, t.into())).to_vec();
        c.says(&[(1, 5)]);
        assert!(c.after(80).is_empty());
        assert_eq!(c.after(10), ["Man: Spanish: The first."]);
        assert_eq!(c.after(1420), ["Man: The second."]);
        assert_eq!(c.after(2000), ["Man: The second."]);
        // It comes up after all, and all we can tell it by is the words.
        c.screen.theirs = vec!["Guard: The second.".into()];
        assert!(c.after(10).is_empty());
        let log = "Street, Man 5.0 m away, the game keeps its own subtitle for it back: Spanish: The first. The second. \
                   (we had: First. Then. Last.)";
        assert_eq!(c.log(), [log]);
        // The same if it's due and never comes.
        let mut c = corner();
        c.puts(1, "rant", true, 5.0, true);
        c.town.borrow_mut().own = vec![(1, Own::Due(0))];
        c.town.borrow_mut().own_text = vec![(0, "The first.".into())];
        c.says(&[(1, 5)]);
        assert!(c.after(190).is_empty());
        assert_eq!(c.after(10), ["Man: The first."]);
        // Ours is better than nothing.
        let mut c = corner();
        c.puts(1, "rant", true, 5.0, true);
        c.town.borrow_mut().own = vec![(1, Own::LeftOut)];
        c.town.borrow_mut().own_text = vec![(0, "~s~ ...".into())];
        c.says(&[(1, 5)]);
        assert_eq!(c.after(510), ["Man: First."]);
    }

    #[test]
    fn believes_the_game_once_it_has_told_us_of_a_line() {
        let mut c = corner();
        c.puts(1, "rant", true, 5.0, true);
        // This isn't it, but the game says that it asked for one.
        c.screen.theirs = vec!["Zach: Get in the car!".into()];
        c.town.borrow_mut().own = vec![(1, Own::Dropped)];
        c.says(&[(1, 5)]);
        assert!(c.after(8000).is_empty());
        c.town.borrow_mut().own = vec![(1, Own::Shown)];
        c.says(&[(1, 5)]);
        assert!(c.after(8000).is_empty());
        c.town.borrow_mut().own = vec![(1, Own::Dropped)];
        c.says(&[(1, 5)]);
        assert!(c.after(490).is_empty());
        assert_eq!(c.after(20), ["Man: First."]);
        // Without a line up it can't be on screen, whatever the game says.
        let mut c = corner();
        c.puts(1, "rant", true, 5.0, true);
        c.town.borrow_mut().own = vec![(1, Own::Dropped)];
        c.says(&[(1, 5)]);
        assert!(c.after(490).is_empty());
        assert_eq!(c.after(20), ["Man: First."]);
    }

    #[test]
    fn fills_in_for_what_the_game_leaves_out() {
        let mut c = corner();
        c.puts(1, "rant", true, 5.0, true);
        c.town.borrow_mut().own = vec![(1, Own::LeftOut)];
        // Whatever else the game has up: that isn't it.
        c.screen.theirs = vec!["Zach: Get in the car!".into()];
        c.says(&[(1, 5)]);
        assert!(c.after(490).is_empty());
        assert_eq!(c.after(20), ["Man: First."]);
        // The game thinks better of it.
        c.town.borrow_mut().own = vec![(1, Own::Shown)];
        assert!(c.after(10).is_empty());
        c.after(8000);
        // On the radio it never does, and once the sound is gone we can't ask.
        c.puts(1, "stop_police", true, 200.0, true);
        c.calls_in(Air::Ears);
        c.town.borrow_mut().own = vec![(1, Own::Dropped)];
        c.says(&[(1, 2)]);
        assert!(c.after(80).is_empty());
        assert_eq!(c.after(10), ["Officer: Stop!"]);
        c.town.borrow_mut().own = vec![(1, Own::Unknown)];
        assert_eq!(c.after(1000), ["Officer: Stop!"]);
        let log = [
            "Street, Man 5.0 m away, the game keeps its own subtitle for it back: First. Then. Last.",
            "The game's list of the subtitles it has up is where we expect it",
            "Police radio, Officer 200.0 m away, on the radio in your ears, the game keeps its own subtitle for it back: \
             Stop!",
        ];
        assert_eq!(c.log(), log);
    }

    #[test]
    fn officers_call_in_from_anywhere() {
        let mut c = corner();
        for meters in [48.0, 285.0, 900.0] {
            c.puts(1, "stop_police", true, meters, true);
            c.says(&[(1, 2)]);
            c.calls_in(Air::Ears);
            assert_eq!(c.after(10), ["Officer: Stop!"], "{meters}");
            c.after(3000);
        }
        // The game doesn't say so, but nobody could hear them from there.
        c.puts(1, "stop_police", true, 285.0, true);
        c.says(&[(1, 2)]);
        assert_eq!(c.after(300), ["Officer: Stop!"]);
        c.after(3000);
        // Or it's something that they only say over the radio.
        c.puts(1, "lost_them", true, 48.0, true);
        c.puts(2, "in_route", true, 200.0, true);
        c.says(&[(1, 8), (2, 9)]);
        assert_eq!(c.after(300), ["Officer: I lost them.", "Helicopter: On our way."]);
        c.after(3000);
        // Without a place.
        let caller = Line { air: Some(Air::Ears), ..line("stop_police", true, 7) };
        let nowhere = Person { meters: 0.0, sounds: None, at: None, player: false, man: None, officer: false };
        c.town.borrow_mut().others = vec![(caller, nowhere)];
        c.puts(1, "cough", true, 5.0, true);
        c.says(&[(1, 2)]);
        assert_eq!(c.after(300), ["Officer: Stop!"]);
        // None of these is on the radio.
        c.town.borrow_mut().others.clear();
        for (meters, how) in [(60.0, How::Spoken), (129.0, How::Shouted), (200.0, How::Megaphone)] {
            c.after(3000);
            c.puts(1, "stop_police", true, meters, true);
            c.like(how, true);
            c.says(&[(1, 2)]);
            c.after(300);
        }
        let log = [
            "Police radio, Officer 48.0 m away, on the radio in your ears: Stop!",
            "Police radio, Officer 285.0 m away, on the radio in your ears: Stop!",
            "Police radio, Officer 900.0 m away, on the radio in your ears: Stop!",
            "Police radio, Officer 285.0 m away, too far for anything but the radio: Stop!",
            "Police radio, Officer 48.0 m away, though the game doesn't say that it's on the radio: I lost them.",
            "Police radio, Helicopter 200.0 m away, though the game doesn't say that it's on the radio: On our way.",
            "Police radio, Officer 0.0 m away, on the radio in your ears: Stop!",
            "Street, Officer 60.0 m away, too far away: Stop!",
            "Street, Officer shouting 129.0 m away, too far away: Stop!",
            "Street, Police with a megaphone 200.0 m away: Stop!",
        ];
        assert_eq!(c.log(), log);
    }

    #[test]
    fn some_only_come_out_of_the_radios_around() {
        let mut c = corner();
        for (officer, radio, wanted) in [
            (200.0, Some(25.0), None),
            (200.0, Some(6.0), Some(())),
            // Whoever is this near can be heard without a radio.
            (20.0, Some(20.0), Some(())),
            (200.0, Some(f32::INFINITY), None),
            // We can't tell.
            (200.0, None, Some(())),
        ] {
            c.puts(1, "lost_them", true, officer, true);
            c.calls_in(Air::Around);
            c.town.borrow_mut().radio = radio;
            c.says(&[(1, 8)]);
            let wanted: Vec<_> = wanted.map(|()| "Officer: I lost them.").into_iter().collect();
            assert_eq!(c.after(300), wanted, "{officer} {radio:?}");
            c.after(3000);
        }
        // Without a place it isn't in our ears.
        let caller = Line { air: Some(Air::Around), ..line("stop_police", true, 7) };
        let nowhere = Person { meters: 0.0, sounds: None, at: None, player: false, man: None, officer: false };
        c.town.borrow_mut().others = vec![(caller, nowhere)];
        c.town.borrow_mut().radio = Some(20.0);
        c.says(&[(1, 2)]);
        assert!(c.after(300).is_empty());
        c.after(3000);
        // Past the police car, and on.
        c.says(&[(1, 8)]);
        assert!(c.after(500).is_empty());
        c.town.borrow_mut().radio = Some(9.0);
        assert_eq!(c.after(100), ["Officer: I lost them."]);
        c.town.borrow_mut().radio = Some(23.0);
        assert!(c.after(100).is_empty());
        let log = [
            "Police radio, Officer 200.0 m away, on a radio 25.0 m away, too far away: I lost them.",
            "Police radio, Officer 200.0 m away, on a radio 6.0 m away: I lost them.",
            "Police radio, Officer 20.0 m away, on a radio 20.0 m away: I lost them.",
            "Police radio, Officer 200.0 m away, on the radio, but there's none near, too far away: I lost them.",
            "Police radio, Officer 200.0 m away, on a radio, we can't tell which one: I lost them.",
            "Police radio, Officer 0.0 m away, on a radio 20.0 m away, too far away: Stop!",
            "Police radio, Officer 200.0 m away, on a radio 9.0 m away: I lost them.",
        ];
        assert_eq!(c.log(), log);
    }

    #[test]
    fn tells_a_chase_from_other_crimes() {
        // How it comes, whether the player has the scanner and stars, and whether
        // it's about them.
        for (air, scanner, hunted, chase) in [
            (Some(Air::Ears), true, true, true),
            // That's how they get their first star.
            (Some(Air::Ears), true, false, true),
            (Some(Air::Around), true, true, false),
            (Some(Air::Around), true, false, false),
            (Some(Air::Around), false, true, true),
            (Some(Air::Around), false, false, false),
            (None, true, true, true),
            (None, true, false, false),
        ] {
            for officer in [false, true] {
                for (chases, chatter) in [(true, true), (true, false), (false, true), (false, false)] {
                    let mut c = corner();
                    (c.settings.police_chases, c.settings.police_chatter) = (chases, chatter);
                    (c.town.borrow_mut().scanner, c.town.borrow_mut().hunted) = (scanner, hunted);
                    // They have been after the player for a while.
                    c.after(16_000);
                    if officer {
                        c.puts(1, "lost_them", true, 48.0, true);
                        c.town.borrow_mut().talkers[0].lines[0].air = air;
                        c.says(&[(1, 8)]);
                    } else {
                        let call = Line { air, ..line("no_name_of_ours", true, 7) };
                        let nowhere =
                            Person { meters: 0.0, sounds: None, at: None, player: false, man: None, officer: false };
                        c.town.borrow_mut().others = vec![(call, nowhere)];
                        c.says(&[(2, radio(0))]);
                    }
                    let up = if chase { chases } else { chatter };
                    let what = format!("{air:?} {scanner} {hunted} {officer} {chases} {chatter}");
                    // It never comes up for a moment first.
                    let seen = (0..40).any(|_| !c.after(10).is_empty());
                    assert_eq!(seen, up, "{what}");
                }
            }
        }
    }

    #[test]
    fn the_first_call_counts_as_a_chase() {
        // How long after the call begins the stars come, or the case does.
        for (ms, case) in [(-9000, false), (-500, true), (0, false), (900, false), (900, true)] {
            let mut c = corner();
            (c.town.borrow_mut().scanner, c.settings.police_chatter) = (true, false);
            let found = |c: &mut Corner| {
                let mut town = c.town.borrow_mut();
                if case { town.reported = true } else { town.hunted = true }
            };
            if ms < 0 {
                found(&mut c);
                c.after(-ms as u64);
            }
            let call = Line { air: Some(Air::Around), ..line("no_name_of_ours", true, 7) };
            let nowhere = Person { meters: 0.0, sounds: None, at: None, player: false, man: None, officer: false };
            c.town.borrow_mut().others = vec![(call, nowhere)];
            c.says(&[(2, radio(0))]);
            if ms >= 0 {
                assert!(c.after(ms as u64).is_empty());
                found(&mut c);
            }
            assert_eq!(c.after(300), ["Dispatch: He's in a van."], "{ms} {case}");
            // The next one is about somebody else.
            c.after(20_000);
            c.says(&[(2, radio(0))]);
            assert!(c.after(300).is_empty(), "{ms} {case}");
            c.after(5000);
            let log = c.log();
            assert!(log.last().unwrap().contains("Dispatch"), "{log:?}");
            assert!(log.last().unwrap().contains("not shown since it isn't about you"), "{log:?}");
        }
    }

    #[test]
    fn the_radio_has_its_own_distance() {
        for (distance, radio, up) in [(0, 14.0, true), (3, 14.0, false), (3, 2.5, true), (30, 25.0, true)] {
            let mut c = corner();
            c.settings.police_radio_distance = distance;
            c.town.borrow_mut().radio = Some(radio);
            c.puts(2, "stop_police", true, 200.0, true);
            c.calls_in(Air::Around);
            c.says(&[(2, 2)]);
            assert_eq!(!c.after(300).is_empty(), up, "{distance} {radio}");
        }
    }

    #[test]
    fn the_radio_counts_without_a_speaker() {
        let mut c = corner();
        for n in 1..=2 * LOST {
            c.says(&[(n, radio(0))]);
            assert_eq!(c.after(10), ["Dispatch: He's in a van."]);
            c.after(4000);
        }
        // Nobody in the world makes those calls, but an officer might turn up.
        c.says(&[(1, 8), (2, radio(2))]);
        assert_eq!(c.after(190), ["Helicopter: Got him."]);
        assert_eq!(c.after(10), ["Officer: I lost them.", "Helicopter: Got him."]);
        // That says nothing about the street.
        assert_eq!((c.street.lost, c.street.blind), (0, false));
        // The game has a line up, and we would know it if it were this one.
        c.after(4000);
        c.screen.theirs = vec!["Zach: Get in the car!".into()];
        c.says(&[(1, radio(0))]);
        assert_eq!(c.after(300), ["Dispatch: He's in a van."]);
        c.after(4000);
        c.screen.theirs = vec!["Dispatch: He's in a van.".into()];
        c.says(&[(1, radio(0))]);
        assert!(c.after(4000).is_empty());
        let log = [
            "Police radio, Dispatch, we can't tell from where: He's in a van.",
            "Police radio, Helicopter, we can't tell from where: Got him.",
            "Police radio, Officer, we can't tell from where: I lost them.",
            "Police radio, Dispatch, we can't tell from where: He's in a van.",
            "Police radio, Dispatch, we can't tell from where, the game shows it itself: He's in a van.",
        ];
        assert_eq!(c.log()[2 * LOST as usize - 1..], log);
    }

    #[test]
    fn settings_count_right_away() {
        let mut c = corner();
        c.puts(1, NAME, true, 5.0, true);
        c.says(&[(1, 0), (2, radio(0))]);
        assert_eq!(c.after(300), ["Man: Hi.", "Dispatch: He's in a van."]);
        c.settings.street = false;
        assert_eq!(c.after(10), ["Dispatch: He's in a van."]);
        (c.settings.police_chases, c.settings.police_chatter) = (false, false);
        assert!(c.after(10).is_empty());
        c.says(&[(1, 0), (2, radio(0))]);
        assert!(c.after(300).is_empty());
        // Where an officer belongs isn't clear at first.
        for (street, radio) in [(true, false), (false, true)] {
            (c.settings.street, c.settings.police_chases, c.settings.police_chatter) = (street, radio, radio);
            c.puts(1, "stop_police", true, 10.0, true);
            c.says(&[(1, 2)]);
            assert_eq!(c.after(300).len(), usize::from(street));
            c.after(3000);
            c.calls_in(Air::Ears);
            c.says(&[(1, 2)]);
            assert_eq!(c.after(300).len(), usize::from(radio));
            c.after(3000);
        }
        c.puts(1, NAME, true, 5.0, true);
        c.settings = crate::settings::FOR_SCENES;
        c.says(&[(1, 0), (2, radio(0))]);
        assert_eq!(c.after(300), ["Man: Hi.", "Dispatch: He's in a van."]);
        c.after(4000);
        c.puts(4, "cough", true, 20.0, true);
        c.says(&[(1, 7)]);
        assert!(c.after(300).is_empty());
        c.settings.street_distance = 20;
        assert_eq!(c.after(10), ["Man: Hey."]);
        c.settings.street_distance = 5;
        assert!(c.after(10).is_empty());
    }

    #[test]
    fn lines_go_when_somebody_walks_off() {
        // How far off, with which cutoff, and whether a line that is up stays.
        for (meters, cutoff, stays) in
            [(18.0, 0, true), (19.5, 0, false), (24.0, 25, true), (25.5, 25, false), (14.5, 3, true), (15.5, 3, false)]
        {
            let mut c = corner();
            c.settings.street_cutoff = cutoff;
            c.puts(1, "cough", true, 10.0, true);
            c.says(&[(1, 7)]);
            assert_eq!(c.after(300), ["Man: Hey."]);
            c.puts(1, "cough", true, meters, true);
            assert_eq!(!c.after(50).is_empty(), stays, "{meters} m, cutoff {cutoff}");
        }
    }

    #[test]
    fn the_log_has_a_closer_look_at_the_police() {
        let mut c = corner();
        c.town.borrow_mut().curious = true;
        c.puts(1, "stop_police", true, 200.0, true);
        c.puts(2, NAME, true, 5.0, true);
        c.says(&[(1, 2), (2, 0), (3, radio(0))]);
        c.after(300);
        let mut looks = std::mem::take(&mut c.street.notes);
        looks.retain(|n| n.starts_with("A closer look"));
        let (stop, van) = (id("stop_police_01"), id("suspect_seen_01"));
        let log = [
            format!("A closer look at \"Stop!\", Police chatter, take {stop:x}: Some(1)"),
            format!("A closer look at \"He's in a van.\", Police chatter, take {van:x}: None"),
        ];
        assert_eq!(looks, log);
        // Enough is enough, but only for one kind of line.
        for _ in 0..STUDIES + 10 {
            c.says(&[(3, radio(0))]);
            c.after(400);
        }
        c.puts(1, "stop_police", true, 10.0, true);
        c.says(&[(1, 2)]);
        c.after(400);
        c.street.notes.retain(|n| n.starts_with("A closer look"));
        assert_eq!(c.street.notes.len(), STUDIES as usize);
        assert!(c.street.notes.last().unwrap().contains("Stop!"));
    }

    #[test]
    fn shouts_and_megaphones_carry_farther() {
        let mut c = corner();
        c.puts(1, "hey", true, 28.0, false);
        c.says(&[(1, 6)]);
        assert!(c.after(300).is_empty());
        c.after(3000);
        c.like(How::Shouted, false);
        c.says(&[(1, 6)]);
        assert_eq!(c.after(300), ["Woman: Hey."]);
        c.after(3000);
        c.puts(1, "stop_police", true, 120.0, true);
        c.says(&[(1, 2)]);
        assert!(c.after(300).is_empty());
        c.after(3000);
        c.like(How::Megaphone, true);
        c.says(&[(1, 2)]);
        assert_eq!(c.after(300), ["Police: Stop!"]);
        c.after(3000);
        // On the phone, say.
        c.puts(1, NAME, true, 2000.0, false);
        c.says(&[(1, 0)]);
        assert!(c.after(300).is_empty());
        c.after(3000);
        c.like(How::InEars, false);
        c.says(&[(1, 0)]);
        assert_eq!(c.after(300), ["Woman: Hi."]);
        let log = [
            "Street, Woman 28.0 m away, too far away: Hey.",
            "Street, Woman shouting 28.0 m away: Hey.",
            "Street, Officer 120.0 m away, too far away: Stop!",
            "Street, Police with a megaphone 120.0 m away: Stop!",
            "Street, Stranger, not shown since we can't find out who says it: Hi.",
            "Street, Woman in your ears, 2000.0 m away: Hi.",
        ];
        assert_eq!(c.log(), log);
    }

    #[test]
    fn the_police_go_before_others() {
        let mut c = corner();
        c.screen.room = 1;
        c.puts(1, NAME, true, 8.0, true);
        c.puts(2, "stop_police", true, 14.0, true);
        c.says(&[(1, 0), (2, 2)]);
        assert_eq!(c.after(300), ["Officer: Stop!"]);
        c.after(3000);
        // They also say what everybody says.
        c.puts(1, "hey", true, 25.0, true);
        c.like(How::Spoken, true);
        c.says(&[(1, 6)]);
        assert_eq!(c.after(300), ["Officer: Hey."]);
    }

    #[test]
    fn who_talks_goes_before_who_has_talked() {
        let mut c = corner();
        // The man next to us said the same an hour ago, in another voice.
        c.puts(1, NAME, false, 2.0, true);
        c.puts(2, NAME, true, 30.0, false);
        c.says(&[(1, 1)]);
        assert!(c.after(300).is_empty());
        // Without anybody who is talking right now, he's the best guess.
        c.after(3000);
        c.puts(2, "runway", true, 30.0, false);
        c.says(&[(1, 1)]);
        assert_eq!(c.after(300), ["Man: Hello."]);
        // An echo of it isn't somebody else.
        c.says(&[(2, 1)]);
        assert_eq!(c.after(200), ["Man: Hello."]);
        // The game puts people in its list a moment late.
        c.after(3000);
        c.town.borrow_mut().talkers.clear();
        c.says(&[(1, 0)]);
        assert!(c.after(300).is_empty());
        c.puts(1, NAME, true, 2.0, true);
        assert_eq!(c.after(200), ["Man: Hi."]);
        // So somebody who has said it before isn't it yet.
        c.after(3000);
        c.puts(1, NAME, false, 2.0, true);
        c.says(&[(1, 0)]);
        c.after(50);
        c.puts(2, NAME, true, 4.0, false);
        assert_eq!(c.after(250), ["Woman: Hi."]);
    }

    #[test]
    fn a_pause_stops_the_clock() {
        let mut c = corner();
        c.puts(1, NAME, true, 5.0, true);
        c.says(&[(1, 0)]);
        assert_eq!(c.after(1000), ["Man: Hi."]);
        for _ in 0..100 {
            c.now += Duration::from_millis(100);
            c.street.wait(c.now);
        }
        assert_eq!(c.after(1000), ["Man: Hi."]);
        assert!(c.after(400).is_empty());
    }

    #[test]
    fn shows_everything_if_it_cannot_tell_who_talks() {
        let mut c = corner();
        c.town.borrow_mut().closed = true;
        for n in 1..=LOST {
            c.says(&[(n, 0)]);
            assert!(c.after(3000).is_empty());
        }
        assert_eq!(c.street.notes.iter().filter(|n| n.contains("isn't where we expect it")).count(), 1);
        c.says(&[(1, 0)]);
        assert_eq!(c.after(300), ["Stranger: Hi."]);
        // But not if it could before: then that's just someone we don't know.
        let mut c = corner();
        c.puts(1, NAME, true, 5.0, true);
        c.says(&[(1, 0)]);
        c.after(3000);
        c.town.borrow_mut().talkers.clear();
        for n in 1..=2 * LOST {
            c.says(&[(n, 0)]);
            assert!(c.after(3000).is_empty());
        }
        assert!(c.street.notes.last().unwrap().contains("we can't find out who says it"));
    }

    #[test]
    fn the_log_stays_short() {
        let mut c = corner();
        c.puts(1, NAME, true, 5.0, true);
        for _ in 0..NOTES + 50 {
            c.says(&[(1, 0)]);
            c.after(250);
        }
        assert_eq!(c.street.notes.len(), NOTES as usize + 1);
    }
}
