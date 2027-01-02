//! `SubtitlesPlus.ini`.

use std::ffi::CStr;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io};

use crate::clips::Kind;
use crate::language;

/// Where the settings are: in the mod's folder, or next to the .asi if somebody
/// put the file there. Menus of other mods, like Native Settings, only change
/// files that lie in the plugins folder itself.
pub fn place(dir: &Path) -> PathBuf {
    let outside = dir.with_extension("ini");
    if outside.is_file() { outside } else { dir.join("SubtitlesPlus.ini") }
}

/// Notices when the settings file is another one than the mod last read.
pub struct Watch {
    file: PathBuf,
    read: Option<Stamp>,
    /// What it was when we last looked.
    seen: Option<Stamp>,
}

type Stamp = (SystemTime, u64);

fn stamp(file: &Path) -> Option<Stamp> {
    let about = fs::metadata(file).ok()?;
    Some((about.modified().ok()?, about.len()))
}

impl Watch {
    /// To be made before the file is read, so that no change is missed.
    pub fn new(file: &Path) -> Self {
        let now = stamp(file);
        Self { file: file.to_owned(), read: now, seen: now }
    }

    /// The new text, once the file has stayed the same since the last look:
    /// whoever writes it may not be done yet.
    pub fn look(&mut self) -> Option<String> {
        let now = stamp(&self.file);
        let settled = std::mem::replace(&mut self.seen, now) == now;
        if now.is_none() || !settled || now == self.read {
            return None;
        }
        let text = fs::read_to_string(&self.file).ok()?;
        self.read = now;
        Some(text)
    }
}

/// How our subtitles look. auto, the first of each, is what the game does.
const SIZES: Choices = &[("auto", c"Auto"), ("small", c"Small"), ("medium", c"Medium"), ("large", c"Large")];
const BACKGROUNDS: Choices = &[("auto", c"Auto"), ("none", c"None"), ("light", c"Light"), ("dark", c"Dark")];
const EDGES: Choices =
    &[("auto", c"Auto"), ("none", c"None"), ("thin", c"Thin"), ("thick", c"Thick"), ("shadow", c"Shadow")];
/// What shows when somebody speaks another language than the subtitles have. So
/// far that is known for Spanish.
const FOREIGN: Choices = &[("both", c"Both"), ("original", c"Original only"), ("translation", c"Translation only")];
/// The numbers of those.
pub mod foreign {
    pub const BOTH: i32 = 0;
    pub const ORIGINAL: i32 = 1;
}
/// Who keeps their place if more people talk than there is room for.
const PRIORITIES: Choices = &[("conversation", c"Conversation"), ("nearest", c"Nearest")];
/// The number of the second.
pub const NEAREST: i32 = 1;
/// Whose lines have the color of their name.
const LINE_COLORS: Choices = &[("off", c"Off"), ("police", c"Police"), ("characters", c"Police and main characters")];
/// Where the card with a song's name goes, how large it is, and what is behind it.
const SONG_POSITIONS: Choices = &[
    ("left", c"Left"),
    ("top_left", c"Top left"),
    ("top", c"Top"),
    ("top_right", c"Top right"),
    ("right", c"Right"),
    ("bottom_right", c"Bottom right"),
];
const SONG_SIZES: Choices = &[("small", c"Small"), ("medium", c"Medium"), ("large", c"Large")];
const SONG_BACKGROUNDS: Choices = &[("dark", c"Dark"), ("light", c"Light"), ("none", c"None")];
const POSITIONS: Choices = &[("auto", c"Auto"), ("higher", c"Higher"), ("top", c"Top")];

/// What the file says when the mod makes it, at its first start.
pub const FILE: &str = include_str!("SubtitlesPlus.ini");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// The game's subtitles if they can be reached, our own window if not.
    Auto,
    Game,
    Window,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Which of `language::CHOICES`.
    pub language: i32,
    /// Which of `FOREIGN`.
    pub foreign_languages: i32,
    pub podcasts: bool,
    pub talk_shows: bool,
    pub djs: bool,
    pub jingles: bool,
    pub news: bool,
    pub ads: bool,
    pub tv: bool,
    pub phone_videos: bool,
    pub street: bool,
    /// What comes out of the speakers of buses, trains, stations and the like.
    pub announcements: bool,
    /// What the police say over the radio about the player, and the rest.
    pub police_chases: bool,
    pub police_chatter: bool,
    /// The world around stays without subtitles while the player has headphones on.
    pub headphones: bool,
    /// Radios that stand around, like the one in the house.
    pub other_radios: bool,
    /// The names of songs, and their words if the player has a file with them.
    pub song_names: bool,
    pub lyrics: bool,
    /// How far away one of those radios may be, in meters, a TV, and somebody who
    /// says something.
    pub radio_distance: i32,
    pub tv_distance: i32,
    pub street_distance: i32,
    /// The same for the rest of a conversation, 0 for twice that, and for the
    /// radios of officers and police cars, 0 for the same as people.
    pub conversation_distance: i32,
    pub police_radio_distance: i32,
    /// Which of `PRIORITIES`.
    pub street_priority: i32,
    /// From how far away a line that is up goes, in meters. 0 is a little
    /// farther than where it comes up, and it's never nearer than that.
    pub tv_cutoff: i32,
    pub street_cutoff: i32,
    pub shout_cutoff: i32,
    pub police_radio_cutoff: i32,
    /// Which of `SIZES`, `BACKGROUNDS`, `EDGES` and `POSITIONS`.
    pub size: i32,
    pub background: i32,
    pub edge: i32,
    pub position: i32,
    /// Which of `SONG_POSITIONS`, `SONG_SIZES` and `SONG_BACKGROUNDS`, and for how
    /// many seconds.
    pub song_position: i32,
    pub song_size: i32,
    pub song_background: i32,
    pub song_seconds: i32,
    pub names: bool,
    pub name_colors: bool,
    /// Which of `LINE_COLORS`.
    pub line_colors: i32,
    /// The first is for the radio and TV, the second for people and the police
    /// radio.
    pub hide_for_game_lines: bool,
    pub next_to_game_lines: bool,
    pub delay_ms: i32,
    pub tv_delay_ms: i32,
    /// Say so if the game's subtitles are off.
    pub warn_if_off: bool,
    /// Say that the mod runs, and whether GitHub has a newer version.
    pub note_at_start: bool,
    pub check_for_updates: bool,
    pub draw: Draw,
}

impl Settings {
    const NEW: Self = Self {
        language: 0,
        foreign_languages: foreign::BOTH,
        podcasts: true,
        talk_shows: true,
        djs: true,
        jingles: true,
        news: true,
        ads: true,
        tv: true,
        phone_videos: true,
        street: true,
        announcements: true,
        police_chases: true,
        police_chatter: false,
        headphones: true,
        other_radios: true,
        song_names: true,
        lyrics: true,
        radio_distance: 8,
        tv_distance: 6,
        street_distance: 12,
        conversation_distance: 0,
        police_radio_distance: 4,
        street_priority: 0,
        tv_cutoff: 0,
        street_cutoff: 0,
        shout_cutoff: 0,
        police_radio_cutoff: 0,
        size: 0,
        background: 0,
        edge: 0,
        position: 0,
        song_position: 0,
        song_size: 1,
        song_background: 0,
        song_seconds: 5,
        names: true,
        name_colors: true,
        line_colors: 0,
        hide_for_game_lines: true,
        next_to_game_lines: true,
        delay_ms: 0,
        tv_delay_ms: 0,
        warn_if_off: true,
        note_at_start: true,
        check_for_updates: true,
        draw: Draw::Auto,
    };
}

impl Default for Settings {
    fn default() -> Self {
        Self::NEW
    }
}

/// What a setting can be, by its name in the file, and what the menu calls that.
pub type Choices = &'static [(&'static str, &'static CStr)];

/// Where one of the settings is kept, and for a number how far it goes.
enum Field<'a> {
    Switch(&'a mut bool),
    Number(&'a mut i32, RangeInclusive<i32>),
    /// The number of one of these.
    Choice(&'a mut i32, Choices),
}

impl Settings {
    /// The one with this name in the file, for all but `draw`.
    fn field(&mut self, key: &str) -> Option<Field<'_>> {
        const METERS: RangeInclusive<i32> = 1..=100;
        const CUTOFF: RangeInclusive<i32> = 0..=200;
        const DELAY: RangeInclusive<i32> = -5000..=5000;
        Some(match key {
            "language" => Field::Choice(&mut self.language, &language::CHOICES),
            "foreign_languages" => Field::Choice(&mut self.foreign_languages, FOREIGN),
            "podcasts" => Field::Switch(&mut self.podcasts),
            "talk_shows" => Field::Switch(&mut self.talk_shows),
            "djs" => Field::Switch(&mut self.djs),
            "jingles" => Field::Switch(&mut self.jingles),
            "news" => Field::Switch(&mut self.news),
            "ads" => Field::Switch(&mut self.ads),
            "tv" => Field::Switch(&mut self.tv),
            "phone_videos" => Field::Switch(&mut self.phone_videos),
            "street" => Field::Switch(&mut self.street),
            "announcements" => Field::Switch(&mut self.announcements),
            "police_chases" => Field::Switch(&mut self.police_chases),
            "police_chatter" => Field::Switch(&mut self.police_chatter),
            "headphones" => Field::Switch(&mut self.headphones),
            "other_radios" => Field::Switch(&mut self.other_radios),
            "song_names" => Field::Switch(&mut self.song_names),
            "lyrics" => Field::Switch(&mut self.lyrics),
            "radio_distance" => Field::Number(&mut self.radio_distance, METERS),
            "tv_distance" => Field::Number(&mut self.tv_distance, METERS),
            "street_distance" => Field::Number(&mut self.street_distance, METERS),
            "conversation_distance" => Field::Number(&mut self.conversation_distance, CUTOFF),
            "police_radio_distance" => Field::Number(&mut self.police_radio_distance, CUTOFF),
            "street_priority" => Field::Choice(&mut self.street_priority, PRIORITIES),
            "tv_cutoff" => Field::Number(&mut self.tv_cutoff, CUTOFF),
            "street_cutoff" => Field::Number(&mut self.street_cutoff, CUTOFF),
            "shout_cutoff" => Field::Number(&mut self.shout_cutoff, CUTOFF),
            "police_radio_cutoff" => Field::Number(&mut self.police_radio_cutoff, CUTOFF),
            "size" => Field::Choice(&mut self.size, SIZES),
            "background" => Field::Choice(&mut self.background, BACKGROUNDS),
            "edge" => Field::Choice(&mut self.edge, EDGES),
            "position" => Field::Choice(&mut self.position, POSITIONS),
            "song_position" => Field::Choice(&mut self.song_position, SONG_POSITIONS),
            "song_size" => Field::Choice(&mut self.song_size, SONG_SIZES),
            "song_background" => Field::Choice(&mut self.song_background, SONG_BACKGROUNDS),
            "song_seconds" => Field::Number(&mut self.song_seconds, 2..=20),
            "names" => Field::Switch(&mut self.names),
            "name_colors" => Field::Switch(&mut self.name_colors),
            "line_colors" => Field::Choice(&mut self.line_colors, LINE_COLORS),
            "hide_for_game_lines" => Field::Switch(&mut self.hide_for_game_lines),
            "next_to_game_lines" => Field::Switch(&mut self.next_to_game_lines),
            "delay_ms" => Field::Number(&mut self.delay_ms, DELAY),
            "tv_delay_ms" => Field::Number(&mut self.tv_delay_ms, DELAY),
            "warn_if_off" => Field::Switch(&mut self.warn_if_off),
            "note_at_start" => Field::Switch(&mut self.note_at_start),
            "check_for_updates" => Field::Switch(&mut self.check_for_updates),
            _ => return None,
        })
    }

    /// Somebody wants another look than the game's own subtitles have.
    pub fn has_own_look(&self) -> bool {
        [self.size, self.background, self.edge, self.position] != [0; 4]
    }

    /// The value of a switch, 0 or 1, or of a number.
    pub fn get(mut self, key: &str) -> i32 {
        match self.field(key) {
            Some(Field::Switch(on)) => (*on).into(),
            Some(Field::Number(number, _) | Field::Choice(number, _)) => *number,
            None => 0,
        }
    }

    pub fn set(&mut self, key: &str, value: i32) {
        match self.field(key) {
            Some(Field::Switch(on)) => *on = value != 0,
            Some(Field::Number(number, range)) => *number = value.clamp(*range.start(), *range.end()),
            Some(Field::Choice(number, all)) => *number = value.clamp(0, all.len() as i32 - 1),
            None => {}
        }
    }

    /// From where to where a number goes; `None` for anything else.
    pub fn range(key: &str) -> Option<RangeInclusive<i32>> {
        match Self::default().field(key)? {
            Field::Number(_, range) => Some(range),
            _ => None,
        }
    }

    pub fn choices(key: &str) -> Option<Choices> {
        match Self::default().field(key)? {
            Field::Choice(_, all) => Some(all),
            _ => None,
        }
    }

    /// These settings, the way the file has them, in one line.
    pub fn list(self, keys: &[&str]) -> String {
        let one = |key: &&str| format!("{key} = {}", self.written(key));
        keys.iter().map(one).collect::<Vec<_>>().join(", ")
    }

    /// A value the way the file has it.
    fn written(self, key: &str) -> String {
        match (Self::range(key), Self::choices(key)) {
            (Some(_), _) => self.get(key).to_string(),
            (_, Some(all)) => all[self.get(key) as usize].0.into(),
            _ => ["no", "yes"][usize::from(self.get(key) != 0)].into(),
        }
    }

    /// Takes over one line of the file, or says what is wrong with it.
    fn take(&mut self, key: &str, value: &str) -> Result<(), String> {
        match self.field(key) {
            Some(Field::Switch(on)) => {
                *on = match value {
                    "yes" | "on" | "true" | "1" => true,
                    "no" | "off" | "false" | "0" => false,
                    _ => return Err(format!("{key} is yes or no")),
                }
            }
            Some(Field::Number(number, range)) => {
                let wrong = || format!("{key} goes from {} to {}", range.start(), range.end());
                *number = value.parse().ok().filter(|n| range.contains(n)).ok_or_else(wrong)?;
            }
            Some(Field::Choice(number, all)) => {
                let names = || all.iter().map(|one| one.0).collect::<Vec<_>>().join(", ");
                let which = all.iter().position(|one| one.0 == value);
                *number = which.ok_or_else(|| format!("{key} is one of {}", names()))? as i32;
            }
            None if key == "draw" => {
                self.draw = match value {
                    "auto" => Draw::Auto,
                    "game" => Draw::Game,
                    "window" => Draw::Window,
                    _ => return Err("draw is auto, game or window".into()),
                }
            }
            // Until 1.3 there was one for both. Everybody has that in their file,
            // so a yes there doesn't ask for the chatter.
            None if key == "police_radio" => {
                self.take("police_chases", value).map_err(|_| "police_radio is yes or no")?;
                self.police_chatter &= self.police_chases;
            }
            None => return Err(format!("there is no setting called {key}")),
        }
        Ok(())
    }

    /// Reads the file and lists what it couldn't make sense of; those settings
    /// keep their default.
    pub fn read(input: &str) -> (Self, Vec<String>) {
        let mut s = Self::default();
        let mut wrong = Vec::new();
        for (n, line) in input.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with([';', '#', '[']) {
                continue;
            }
            let taken = match line.split_once('=') {
                Some((key, value)) => s.take(&key.trim().to_ascii_lowercase(), &value.trim().to_ascii_lowercase()),
                None => Err("expected name = value".into()),
            };
            wrong.extend(taken.err().map(|e| format!("line {}: {e}", n + 1)));
        }
        (s, wrong)
    }

    /// The text of the file with these settings changed, and everything else
    /// the way it was. What isn't in there yet goes at the end.
    fn write(self, keys: &[&str], input: &str) -> String {
        let mut out = String::new();
        let mut missing = keys.to_vec();
        for line in input.split_inclusive('\n') {
            let named = |(name, value)| {
                let name: &str = name;
                let key = keys.iter().find(|k| name.trim_start_matches('\u{feff}').trim().eq_ignore_ascii_case(k))?;
                Some((name, *key, value))
            };
            let Some((name, key, value)) = line.split_once('=').and_then(named) else {
                out += line;
                continue;
            };
            missing.retain(|k| *k != key);
            let value: &str = value;
            let rest = value.trim_start_matches([' ', '\t']);
            let (before, after) = (&value[..value.len() - rest.len()], &rest[rest.trim_end().len()..]);
            out += &format!("{name}={before}{}{after}", self.written(key));
        }
        let end = if input.contains("\r\n") { "\r\n" } else { "\n" };
        for key in missing {
            let new_line = if out.is_empty() || out.ends_with('\n') { "" } else { end };
            out += &format!("{new_line}{key} = {}{end}", self.written(key));
        }
        out
    }

    /// Changes these settings in the file.
    pub fn save(self, keys: &[&str], file: &Path) -> io::Result<()> {
        // One that is gone comes back whole. With only these in it, the others
        // would go back to their defaults.
        let all: Vec<_>;
        let (old, keys) = match fs::read_to_string(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let names = FILE.lines().filter_map(|line| Some(line.split_once('=')?.0.trim()));
                all = names.filter(|key| Self::default().field(key).is_some()).collect();
                (FILE.replace('\r', "").replace('\n', "\r\n"), &all[..])
            }
            old => (old?, keys),
        };
        // It takes the place of the old one in one go, so that it's always whole.
        let new = file.with_extension("new");
        let saved = fs::write(&new, self.write(keys, &old)).and_then(|()| fs::rename(&new, file));
        if saved.is_err() {
            let _ = fs::remove_file(&new);
        }
        saved
    }

    pub fn shows(&self, kind: Kind) -> bool {
        match kind {
            Kind::Podcast => self.podcasts,
            Kind::Talk | Kind::Show => self.talk_shows,
            Kind::Banter | Kind::Mix => self.djs,
            Kind::Ident => self.jingles,
            Kind::News => self.news,
            Kind::Advert => self.ads,
            Kind::Tv => self.tv,
            Kind::Phone => self.phone_videos,
        }
    }
}

/// The distances that the scenes in the tests are laid out for.
#[cfg(test)]
pub const FOR_SCENES: Settings = {
    let mut s = Settings::NEW;
    s.tv_distance = 12;
    s.street_distance = 15;
    s.police_radio_distance = 0;
    s.police_chatter = true;
    s
};

/// What a line in the file can begin with.
#[cfg(test)]
pub const KEYS: [&str; 47] = [
    "language",
    "foreign_languages",
    "podcasts",
    "talk_shows",
    "djs",
    "jingles",
    "news",
    "ads",
    "tv",
    "phone_videos",
    "street",
    "announcements",
    "police_chases",
    "police_chatter",
    "headphones",
    "other_radios",
    "song_names",
    "lyrics",
    "radio_distance",
    "tv_distance",
    "street_distance",
    "conversation_distance",
    "police_radio_distance",
    "street_priority",
    "tv_cutoff",
    "street_cutoff",
    "shout_cutoff",
    "police_radio_cutoff",
    "size",
    "background",
    "edge",
    "position",
    "song_position",
    "song_size",
    "song_background",
    "song_seconds",
    "names",
    "name_colors",
    "line_colors",
    "hide_for_game_lines",
    "next_to_game_lines",
    "delay_ms",
    "tv_delay_ms",
    "warn_if_off",
    "note_at_start",
    "check_for_updates",
    "draw",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> String {
        FILE.into()
    }

    #[test]
    fn the_new_file_is_the_default() {
        let file = shipped();
        assert_eq!(Settings::read(&file), (Settings::default(), vec![]));
        // ... and mentions every setting there is.
        for key in KEYS {
            assert!(file.lines().any(|l| l.starts_with(&format!("{key} ="))), "{key}");
        }
    }

    #[test]
    fn the_file_next_to_the_mod_goes_first_and_changes_are_noticed() {
        let plugins = std::env::temp_dir().join(format!("subtitlesplus-place-{}", std::process::id()));
        let dir = plugins.join("SubtitlesPlus");
        fs::create_dir_all(&dir).unwrap();
        let inside = dir.join("SubtitlesPlus.ini");
        assert_eq!(place(&dir), inside);
        fs::write(&inside, "news = no\n").unwrap();
        assert_eq!(place(&dir), inside);
        let outside = plugins.join("SubtitlesPlus.ini");
        fs::write(&outside, "ads = no\n").unwrap();
        assert_eq!(place(&dir), outside);

        let mut watch = Watch::new(&outside);
        assert_eq!((watch.look(), watch.look()), (None, None));
        fs::write(&outside, "ads = yes\n").unwrap();
        // It could still be in the middle of that.
        assert_eq!(watch.look(), None);
        assert_eq!(watch.look().as_deref(), Some("ads = yes\n"));
        assert_eq!(watch.look(), None);
        // While it's gone nothing changes, and it may come back.
        fs::remove_file(&outside).unwrap();
        assert_eq!((watch.look(), watch.look()), (None, None));
        fs::write(&outside, "ads = no\nnews = no\n").unwrap();
        assert_eq!((watch.look(), watch.look().is_some()), (None, true));
        fs::remove_dir_all(&plugins).unwrap();
    }

    /// The section for Native Settings has our keys, and what each can be.
    #[test]
    fn the_section_for_native_settings_fits() {
        let text = include_str!("../NativeSettings-SubtitlesPlus.xml");
        let part = |line: &str, name: &str| {
            line.split_once(&format!("{name}=\"")).map(|(_, rest)| rest.split('"').next().unwrap().to_owned())
        };
        let (mut key, mut values, mut rows) = (String::new(), Vec::new(), 0);
        for line in text.split_once("<section").unwrap().1.lines() {
            if let (Some(name), Some(default)) = (part(line, " key"), part(line, " default")) {
                let (s, wrong) = Settings::read(&format!("{name} = {default}"));
                assert_eq!((s, wrong), (Settings::default(), vec![]), "{name}");
                (key, values, rows) = (name, Vec::new(), rows + 1);
            } else if let Some(value) = part(line, "<choice value") {
                assert_eq!(Settings::read(&format!("{key} = {value}")).1, Vec::<String>::new());
                values.push(value);
            } else if let (true, Some(all)) = (line.contains("</row>"), Settings::choices(&key)) {
                assert_eq!(values, all.iter().map(|(value, _)| *value).collect::<Vec<_>>(), "{key}");
            }
        }
        assert_eq!(rows, 18);
    }

    #[test]
    fn mistakes_keep_the_default() {
        let (s, wrong) = Settings::read(
            "\u{feff}news = off\nads=maybe\nshout = yes\nhello\ndelay_ms = -150\ndraw = Window\ntv_distance = 0\nlanguage = RU\nlanguage = xx\n",
        );
        assert_eq!((s.news, s.ads, s.delay_ms, s.draw, s.tv_distance), (false, true, -150, Draw::Window, 6));
        assert_eq!(s.written("language"), "ru");
        let wants = [
            "line 2: ads is yes or no",
            "line 3: there is no setting called shout",
            "line 4: expected name = value",
            "line 7: tv_distance goes from 1 to 100",
            "line 9: language is one of auto, en, es, ru, fr, pt, it",
        ];
        assert_eq!(wrong, wants);
    }

    #[test]
    fn any_setting_can_change_and_nothing_else_does() {
        for file in [shipped().replace('\r', ""), shipped().replace('\r', "").replace('\n', "\r\n")] {
            for key in KEYS.into_iter().filter(|k| *k != "draw") {
                let mut s = Settings::default();
                let to = if Settings::range(key).is_some() { 17 } else { 1 - s.get(key) };
                s.set(key, to);
                assert_eq!((s.get(key), s == Settings::default()), (to, false), "{key}");
                let new = s.write(&[key], &file);
                assert_eq!(Settings::read(&new), (s, vec![]), "{key}");
                let changed: Vec<_> = file.lines().zip(new.lines()).filter(|(a, b)| a != b).collect();
                assert_eq!(changed.len(), 1, "{key}");
                assert_eq!(new.lines().count(), file.lines().count());
                assert_eq!(new.matches("\r\n").count(), file.matches("\r\n").count());
                assert_eq!(Settings::default().write(&[key], &new), file);
            }
        }
    }

    #[test]
    fn the_old_switch_for_the_police_radio_still_counts() {
        let mut s = Settings::default();
        // It was on for everybody, and that doesn't ask for the chatter.
        s.take("police_radio", "yes").unwrap();
        assert_eq!(s, Settings::default());
        s.take("police_chatter", "yes").unwrap();
        s.take("police_radio", "no").unwrap();
        assert_eq!((s.police_chases, s.police_chatter), (false, false));
        s.take("police_chases", "yes").unwrap();
        assert_eq!((s.police_chases, s.police_chatter), (true, false));
        assert!(s.take("police_radio", "maybe").is_err());
    }

    #[test]
    fn writes_into_a_file_that_somebody_has_changed() {
        let s = Settings { news: false, tv_distance: 20, street: false, ..Settings::default() };
        let keys = ["news", "tv_distance", "street"];
        let file = "\u{feff}News=on  \n; news = yes\n[mine]\nTV_distance =\t5\r\nstreet = what?\nnews = off\nads = no";
        let new = "\u{feff}News=no  \n; news = yes\n[mine]\nTV_distance =\t20\r\nstreet = no\nnews = no\nads = no";
        assert_eq!(s.write(&keys, file), new);
        // Only what is asked for, and what wasn't there goes at the end.
        assert_eq!(s.write(&["street"], "ads = no"), "ads = no\nstreet = no\n");
        assert_eq!(s.write(&["street", "news"], "ads = no\r\n"), "ads = no\r\nstreet = no\r\nnews = no\r\n");
        assert_eq!(s.write(&["tv_distance"], ""), "tv_distance = 20\n");
        assert_eq!(s.write(&["news"], "news ="), "news =no");
    }

    #[test]
    fn auto_is_the_games_own_look() {
        assert!(!Settings::default().has_own_look());
        for key in ["size", "background", "edge", "position"] {
            assert_eq!(Settings::choices(key).unwrap()[0].0, "auto");
            let mut s = Settings::default();
            s.set(key, 1);
            assert!(s.has_own_look(), "{key}");
        }
    }

    #[test]
    fn a_number_stays_in_its_range() {
        let mut s = Settings::default();
        s.set("street_distance", 1000);
        s.set("tv_delay_ms", -9000);
        s.set("draw", 1);
        assert_eq!((s.street_distance, s.tv_delay_ms, s.draw), (100, -5000, Draw::Auto));
        assert_eq!((Settings::range("tv_distance"), Settings::range("tv")), (Some(1..=100), None));
    }

    #[test]
    fn saves_the_file() {
        let dir = std::env::temp_dir().join(format!("subtitlesplus-settings-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("SubtitlesPlus.ini");
        let s = Settings { ads: false, news: false, ..Settings::default() };
        s.save(&["ads"], &file).unwrap();
        assert_eq!(Settings::read(&fs::read_to_string(&file).unwrap()), (s, vec![]));
        fs::write(&file, "ads = yes\nnews = no\n").unwrap();
        s.save(&["ads"], &file).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "ads = no\nnews = no\n");
        // One that isn't UTF-8 is somebody's, and stays the way it is.
        fs::write(&file, b"; \xe8\nads = yes\n").unwrap();
        assert!(s.save(&["ads"], &file).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"; \xe8\nads = yes\n");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(&dir).unwrap();
        assert!(s.save(&["ads"], &file).is_err());
    }
}
