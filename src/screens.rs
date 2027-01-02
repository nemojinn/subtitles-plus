//! Keeps track of the videos the game has open, and knows which of them the
//! player can hear and how far along it is.
//!
//! TV programs, ads on screens and the videos on the phone are Bink files. The
//! game plays those apart from everything else, so `ears` never gets to hear
//! them. `hook` says when one opens and closes, `game` looks up where it is.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::clips::Library;
use crate::settings::Settings;
use crate::street::plain;

/// A video that hasn't moved on for this long stands still.
const STILL: Duration = Duration::from_millis(500);
/// A TV this quiet, in decibels, is as good as muted.
const MUTED: f32 = -60.0;
/// The TV we follow may be this much farther away than another one before we go
/// over to that.
const LEEWAY: f32 = 2.0;
/// ... and than the limit, unless the settings say from where it goes.
const LIMIT_LEEWAY: f32 = 1.0;
/// How often to ask for the game's own lines until it has loaded them.
const ASK: Duration = Duration::from_millis(500);
/// The end of a text that the game asks for is this close to the end of the
/// line it stands for, in ms. In a real game it was 40 or less.
const CLOSE: u32 = 500;

/// Where a video plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// On the phone or the whole screen: as loud wherever the player goes.
    Front,
    /// On something in the world. The nearest one is this many meters away.
    World { meters: f32, decibels: f32 },
    /// In the world, but nothing shows it at the moment.
    Nowhere,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub ms: u32,
    pub place: Place,
}

/// A line of its own that the game would like to have on screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wish {
    pub number: u32,
    /// Without the "In Spanish:".
    pub text: String,
    /// It had that. The game shows such a line all in grey.
    pub foreign: bool,
    /// We show it in the game's place.
    pub ours: bool,
    /// It has it on screen. It doesn't if the TV is too far away or too quiet for
    /// its taste, or if there's no room.
    pub up: bool,
    /// For how many ms it could have been up by now, and for how many it still
    /// can.
    pub ms: u32,
    pub left_ms: u32,
    /// How many ms ago the game asked for it.
    pub asked_ms: u32,
}

/// How "Spanish" begins in the languages of the game.
const SPANISH: [&str; 6] = ["spanish", "español", "espagnol", "spagnolo", "espanhol", "испанск"];

/// A line of the game's without the "In Spanish:" in front of what somebody
/// says, and whether it had one. Where a second person begins, a dash stays.
pub fn without_label(text: &str) -> (String, bool) {
    let all: Vec<_> = text.split_whitespace().collect();
    let (mut out, mut foreign, mut i) = (Vec::new(), false, 0);
    while let Some(&word) = all.get(i) {
        // "In Spanish:", "En espagnol :", "По-испански:"
        let begins = |at: usize| {
            let word = all.get(at)?;
            let is_it = SPANISH.iter().any(|language| word.to_lowercase().contains(language));
            let colon = if word.ends_with(':') { at } else { at + 1 };
            (is_it && (colon == at || all.get(colon) == Some(&":"))).then_some(colon + 1)
        };
        let small = word.chars().count() <= 3;
        match begins(i).or_else(|| small.then(|| begins(i + 1)).flatten()) {
            Some(next) => {
                out.extend((!out.is_empty()).then_some("-"));
                (foreign, i) = (true, next);
            }
            None => {
                out.push(word);
                i += 1;
            }
        }
    }
    (if foreign { out.join(" ") } else { text.to_owned() }, foreign)
}

/// What the game knows about an open video. `bink` is the player's handle.
pub trait Source {
    fn reading(&self, bink: usize) -> Option<Reading>;
    /// From when to when it has lines of its own; `None` until they're loaded.
    fn lines(&self, bink: usize) -> Option<Vec<(u32, u32)>>;
    /// Those it would like to have on screen now; `None` if we can't tell. All
    /// we know is which TV they're from, so on a TV with several channels there
    /// may be some of the others'.
    fn wishes(&self, bink: usize) -> Option<Vec<Wish>>;
}

/// A video that the player can hear.
#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    /// Index into the library's clips.
    pub clip: u32,
    pub ms: u32,
    /// From when to when the game has lines of its own for it.
    pub theirs: Arc<[(u32, u32)]>,
    /// Those it would like to have on screen now; `None` if we can't tell.
    pub wishes: Option<Vec<Wish>>,
}

impl Playing {
    /// Takes note of the game's lines on screen. What we see there is surer than
    /// what we find in its lists.
    pub fn sees(&mut self, lines: &[(u32, String)]) {
        for wish in self.wishes.iter_mut().flatten() {
            wish.up |= lines.iter().any(|(_, line)| without_label(&plain(line)).0.contains(&wish.text));
        }
    }

    /// From here on we show those that only say what something in another
    /// language means, so that the words and what they mean go together.
    pub fn take_over(&mut self) {
        for wish in self.wishes.iter_mut().flatten().filter(|wish| wish.foreign) {
            (wish.ours, wish.up) = (true, false);
        }
    }
}

/// How far a text is from the nearest line of a video that is at `ms`: at its
/// end, and at both ends together.
fn misses(wish: &Wish, ms: u32, lines: &[(u32, u32)]) -> Option<(u32, u32)> {
    let (from, to) = (ms.saturating_sub(wish.asked_ms), ms.saturating_add(wish.left_ms));
    let miss = |&(start, end): &(u32, u32)| (to.abs_diff(end), to.abs_diff(end).saturating_add(from.abs_diff(start)));
    lines.iter().map(miss).min_by_key(|miss| miss.1)
}

struct Open {
    bink: usize,
    path: String,
    /// Frames, width and height.
    shape: Option<[u32; 3]>,
    /// The clip with its text; `None` before we looked and if there is none.
    clip: Option<u32>,
    looked: bool,
    /// How loud the game sets each of its tracks.
    levels: Vec<(u32, i32)>,
    ms: Option<u32>,
    moved: Option<Instant>,
    theirs: Option<Arc<[(u32, u32)]>>,
    asked: Option<Instant>,
}

#[derive(Default)]
pub struct Screens {
    open: Vec<Open>,
    /// Handle of the one the player hears.
    current: Option<usize>,
    /// Numbers of the texts the game asks for on the TV, and which video each
    /// belongs to, if any. Found out once: a pause can shift the two clocks.
    owners: Vec<(u32, Option<usize>)>,
    /// Paths and places that are in the log already.
    noted: HashSet<String>,
    /// Lines for the log. The game's own threads shouldn't wait for a file.
    pub notes: Vec<String>,
}

impl Screens {
    /// The game opened a video. Runs on its loading threads.
    pub fn opened(&mut self, bink: usize, path: String, shape: Option<[u32; 3]>) {
        self.closed(bink);
        self.open.push(Open {
            bink,
            path,
            shape,
            clip: None,
            looked: false,
            levels: Vec::new(),
            ms: None,
            moved: None,
            theirs: None,
            asked: None,
        });
    }

    pub fn closed(&mut self, bink: usize) {
        self.open.retain(|o| o.bink != bink);
    }

    pub fn level(&mut self, bink: usize, track: u32, level: i32) {
        if let Some(o) = self.open.iter_mut().find(|o| o.bink == bink) {
            match o.levels.iter_mut().find(|l| l.0 == track) {
                Some(l) => l.1 = level,
                None => o.levels.push((track, level)),
            }
        }
    }

    fn note(&mut self, line: String) {
        if self.noted.insert(line.clone()) {
            self.notes.push(line);
        }
    }

    /// The game is paused. Videos stand still now, and none of them is over.
    pub fn wait(&mut self, now: Instant) {
        self.open.iter_mut().for_each(|o| o.moved = o.moved.map(|_| now));
    }

    /// Drops the texts of the TV's other channels. Those run on, muted, and the
    /// game goes on asking for their lines; only the times tell them apart.
    fn only_its_own(&mut self, bink: usize, now: Instant, game: &impl Source, wishes: &mut Vec<Wish>) {
        self.owners.retain(|(number, _)| wishes.iter().any(|wish| wish.number == *number));
        if wishes.iter().any(|wish| !self.owners.iter().any(|(number, _)| *number == wish.number)) {
            let mut channels = Vec::new();
            for o in &mut self.open {
                if o.theirs.is_none() && o.asked.is_none_or(|t| now.saturating_duration_since(t) >= ASK) {
                    o.asked = Some(now);
                    // It may have none only because it isn't on a TV yet.
                    o.theirs = game.lines(o.bink).filter(|lines| !lines.is_empty()).map(Arc::from);
                }
                if let (Some(lines), Some(reading)) = (&o.theirs, game.reading(o.bink)) {
                    channels.push((o.bink, reading.ms, lines.clone()));
                }
            }
            for wish in wishes.iter() {
                if self.owners.iter().any(|(number, _)| *number == wish.number) {
                    continue;
                }
                let near = channels.iter().filter_map(|(b, ms, lines)| Some((misses(wish, *ms, lines)?, *b)));
                // If two are equally near, it's the one that the player hears.
                let owner = near.filter(|(miss, _)| miss.0 <= CLOSE).min_by_key(|(miss, b)| (miss.1, *b != bink));
                self.owners.push((wish.number, owner.map(|(_, b)| b)));
            }
        }
        // What is on screen is up to the game.
        wishes.retain(|wish| wish.up || self.owners.contains(&(wish.number, Some(bink))));
    }

    /// The one video that the player hears now: what is on the phone if there
    /// is something, the nearest TV otherwise.
    pub fn look(
        &mut self,
        now: Instant,
        library: &Library,
        settings: &Settings,
        game: &impl Source,
    ) -> Option<Playing> {
        // How far away it is, or nothing if it's on the phone.
        let mut best: Option<(Option<f32>, usize)> = None;
        let mut notes = Vec::new();
        for (i, o) in self.open.iter_mut().enumerate() {
            if !std::mem::replace(&mut o.looked, true) {
                let found = library.video(&o.path, o.shape);
                o.clip = found.map(|(clip, _)| clip);
                let title = o.clip.map_or("we have no text for it", |c| &library.clips[c as usize].title);
                let by_shape = found.is_some_and(|(_, by_path)| !by_path);
                let how = if by_shape { " (going by its size and length)" } else { "" };
                let path = if o.path.is_empty() { "without a path" } else { &o.path };
                notes.push(format!("Video {path} {:?}: {title}{how}", o.shape.unwrap_or_default()));
            }
            let Some(clip) = o.clip.map(|c| &library.clips[c as usize]).filter(|c| settings.shows(c.kind)) else {
                continue;
            };
            let Some(reading) = game.reading(o.bink) else {
                o.moved = None;
                continue;
            };
            if o.ms.replace(reading.ms).is_some_and(|before| before != reading.ms) {
                o.moved = Some(now);
            }
            if o.moved.is_none_or(|t| now.saturating_duration_since(t) > STILL) {
                continue;
            }
            // The one we follow has to be clearly farther away than another
            // one, or than the limit, to lose its place.
            let current = self.current == Some(o.bink);
            let leeway = if current { LEEWAY } else { 0.0 };
            let limit = match (settings.tv_distance as f32, settings.tv_cutoff) {
                (near, _) if !current => near,
                (near, 0) => near + LIMIT_LEEWAY,
                (near, cutoff) => near.max(cutoff as f32),
            };
            let away = match reading.place {
                Place::Nowhere => continue,
                Place::Front if !o.levels.is_empty() && o.levels.iter().all(|l| l.1 <= 0) => {
                    notes.push(format!("Muted: {}", clip.title));
                    continue;
                }
                Place::Front => None,
                Place::World { decibels, .. } if decibels <= MUTED => {
                    notes.push(format!("On a muted TV: {}", clip.title));
                    continue;
                }
                Place::World { meters, .. } if meters > limit => {
                    notes.push(format!("On a TV that is too far away: {}", clip.title));
                    continue;
                }
                Place::World { meters, .. } => Some(meters - leeway),
            };
            if best.is_none_or(|(least, _)| away < least) {
                best = Some((away, i));
            }
        }
        let current = best.map(|(_, i)| self.open[i].bink);
        let changed = std::mem::replace(&mut self.current, current) != current;
        let mut playing = best.map(|(away, i)| {
            let o = &mut self.open[i];
            let (clip, ms) = (o.clip.unwrap_or_default(), o.ms.unwrap_or_default());
            let title = &library.clips[clip as usize].title;
            if changed {
                let place = away.map_or("on your phone or full screen".into(), |m| format!("on a TV {m:.1} m away"));
                self.notes.push(format!("Now {place}, at {} s: {title}", ms / 1000));
            }
            if o.theirs.is_none() && o.asked.is_none_or(|t| now.saturating_duration_since(t) >= ASK) {
                o.asked = Some(now);
                o.theirs = game.lines(o.bink).map(Arc::from);
                if let Some(theirs) = &o.theirs {
                    notes.push(format!("The game has {} lines of its own for {title}", theirs.len()));
                }
            }
            let theirs = o.theirs.clone().unwrap_or_default();
            let wishes = if theirs.is_empty() { None } else { game.wishes(o.bink) };
            Playing { clip, ms, theirs, wishes }
        });
        if let (Some(bink), Some(wishes)) = (current, playing.as_mut().and_then(|p| p.wishes.as_mut())) {
            self.only_its_own(bink, now, game, wishes);
        }
        notes.into_iter().for_each(|n| self.note(n));
        playing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clips::tests::fingerprints;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Fake {
        videos: RefCell<HashMap<usize, Reading>>,
        lines: RefCell<Option<Vec<(u32, u32)>>>,
        /// Those of one video, if they aren't the same for all.
        others: HashMap<usize, Vec<(u32, u32)>>,
        wishes: Vec<Wish>,
    }
    impl Source for Fake {
        fn reading(&self, bink: usize) -> Option<Reading> {
            self.videos.borrow().get(&bink).copied()
        }
        fn lines(&self, bink: usize) -> Option<Vec<(u32, u32)>> {
            self.others.get(&bink).cloned().or_else(|| self.lines.borrow().clone())
        }
        fn wishes(&self, _: usize) -> Option<Vec<Wish>> {
            Some(self.wishes.clone())
        }
    }

    struct Room {
        screens: Screens,
        game: Fake,
        library: Library,
        settings: Settings,
        now: Instant,
    }
    const TV: Place = Place::World { meters: 5.0, decibels: 0.0 };
    impl Room {
        fn new() -> Self {
            let mut library = Library::read(&fingerprints(&[(7, 600)]), "@7\ttalk\t*\t600\n0\t9\t\tHi.\n").unwrap();
            let video = |path: &str, kind| {
                let hash = crate::clips::joaat(&format!("movies/{path}.bk2"));
                format!("@{hash:08x}\t{kind}\t900\t\t\t{path}\n0\t9000\t\tHello.\n")
            };
            library.add_videos(&(video("tv/a", "tv") + &video("tv/b", "tv") + &video("snapmatic/c", "phone"))).unwrap();
            let (screens, game) = (Screens::default(), Fake::default());
            Self { screens, game, library, settings: crate::settings::FOR_SCENES, now: Instant::now() }
        }
        /// A third of a second later, with the videos at these places. They all move on.
        fn at(&mut self, places: &[(usize, Place)]) -> Option<(u32, u32)> {
            for step in 0..10 {
                self.now += Duration::from_millis(33);
                let mut videos = self.game.videos.borrow_mut();
                for &(bink, place) in places {
                    let ms = videos.get(&bink).map_or(1000, |r| r.ms + 33);
                    videos.insert(bink, Reading { ms, place });
                }
                drop(videos);
                let playing = self.screens.look(self.now, &self.library, &self.settings, &self.game);
                if step == 9 {
                    return playing.map(|p| (p.clip, p.ms));
                }
            }
            None
        }
        fn hears(&mut self, places: &[(usize, Place)]) -> Option<u32> {
            self.at(places).map(|p| p.0)
        }
    }

    #[test]
    fn hears_a_tv_nearby_while_it_runs() {
        let mut r = Room::new();
        assert_eq!(r.at(&[]), None);
        r.screens.opened(0x10, "platform:/movies/tv/a".into(), None);
        r.screens.opened(0x20, "platform:/movies/ui/logo".into(), Some([115, 2560, 1440]));
        assert_eq!(r.at(&[(0x10, TV)]), Some((1, 1000 + 9 * 33)));
        // A pause changes nothing; without one it's over.
        r.now += Duration::from_secs(9);
        r.screens.wait(r.now);
        assert_eq!(r.hears(&[]), Some(1));
        r.now += Duration::from_secs(1);
        assert_eq!(r.at(&[]), None);
        assert_eq!(r.hears(&[(0x10, TV)]), Some(1));
        r.screens.closed(0x10);
        assert_eq!(r.at(&[(0x10, TV)]), None);
        assert!(
            r.screens
                .notes
                .iter()
                .any(|n| n == "Video platform:/movies/ui/logo [115, 2560, 1440]: we have no text for it")
        );
        assert_eq!(r.screens.notes.iter().filter(|n| n.contains("on a TV 5.0 m away")).count(), 2);
    }

    #[test]
    fn distance_and_volume_count_in_the_world() {
        let mut r = Room::new();
        r.screens.opened(0x10, "tv/a".into(), None);
        let away = |meters, decibels| [(0x10, Place::World { meters, decibels })];
        assert_eq!(r.hears(&away(12.5, 0.0)), None);
        assert_eq!(r.hears(&away(11.5, 0.0)), Some(1));
        assert_eq!(r.hears(&away(12.5, 0.0)), Some(1)); // a step back is no reason to stop
        assert_eq!(r.hears(&away(13.5, 0.0)), None);
        assert_eq!(r.hears(&away(12.5, 0.0)), None);
        // The settings can say from where it goes, but not nearer than where it comes.
        for (cutoff, stays, goes) in [(20, 19.5, 20.5), (3, 12.0, 12.5)] {
            r.settings.tv_cutoff = cutoff;
            assert_eq!(r.hears(&away(11.5, 0.0)), Some(1));
            assert_eq!(r.hears(&away(stays, 0.0)), Some(1));
            assert_eq!(r.hears(&away(goes, 0.0)), None);
        }
        assert_eq!(r.hears(&away(2.0, -100.0)), None);
        assert_eq!(r.hears(&[(0x10, Place::Nowhere)]), None);
        r.settings.tv = false;
        assert_eq!(r.hears(&away(2.0, 0.0)), None);
    }

    #[test]
    fn one_at_a_time() {
        let mut r = Room::new();
        r.screens.opened(0x10, "tv/a".into(), None);
        r.screens.opened(0x20, "tv/b".into(), None);
        r.screens.opened(0x30, "snapmatic/c".into(), None);
        let two = |a, b| [a, b].map(|meters| Place::World { meters, decibels: 0.0 });
        let places = |a, b| [(0x10, two(a, b)[0]), (0x20, two(a, b)[1])];
        assert_eq!(r.hears(&places(6.0, 5.0)), Some(2));
        assert_eq!(r.hears(&places(4.0, 5.0)), Some(2)); // hardly nearer
        assert_eq!(r.hears(&places(2.0, 5.0)), Some(1));
        // The phone is in the player's hand.
        assert_eq!(r.hears(&[(0x10, TV), (0x30, Place::Front)]), Some(3));
        r.screens.level(0x30, 0, 0);
        r.screens.level(0x30, 1, 0);
        assert_eq!(r.hears(&[(0x10, TV), (0x30, Place::Front)]), Some(1));
        r.screens.level(0x30, 1, 0x8000);
        assert_eq!(r.hears(&[(0x10, TV), (0x30, Place::Front)]), Some(3));
    }

    #[test]
    fn asks_for_the_games_own_lines_until_it_has_them() {
        let mut r = Room::new();
        r.screens.opened(0x10, "tv/a".into(), None);
        r.game.wishes = vec![Wish { number: 5, text: "Hi.".into(), up: true, left_ms: 900, ..Wish::default() }];
        let theirs = |r: &mut Room| {
            r.at(&[(0x10, TV)]);
            r.at(&[(0x10, TV)]);
            let playing = r.screens.look(r.now, &r.library, &r.settings, &r.game).unwrap();
            (playing.theirs.to_vec(), playing.wishes.map(|w| w.len()))
        };
        assert_eq!(theirs(&mut r), (vec![], None));
        *r.game.lines.borrow_mut() = Some(vec![(1000, 2000)]);
        assert_eq!(theirs(&mut r), (vec![(1000, 2000)], Some(1)));
        *r.game.lines.borrow_mut() = None;
        assert_eq!(theirs(&mut r), (vec![(1000, 2000)], Some(1)));
    }

    #[test]
    fn leaves_out_the_other_channels_of_a_tv() {
        let mut r = Room::new();
        r.screens.opened(0x10, "tv/a".into(), None);
        r.screens.opened(0x20, "tv/b".into(), None);
        // One we have no text for can be on another channel too.
        r.screens.opened(0x30, "tv/unknown".into(), None);
        r.game.others =
            [(0x10, vec![(1000, 3000), (50_000, 53_000)]), (0x20, vec![(1200, 4000)]), (0x30, vec![(1100, 2500)])]
                .into();
        let muted = Place::World { meters: 5.0, decibels: -100.0 };
        let [on_a, on_b] = [[(0x10, TV), (0x20, muted), (0x30, muted)], [(0x10, muted), (0x20, TV), (0x30, muted)]];
        assert_eq!(r.at(&on_a), Some((1, 1297)));
        // All three at 1297 ms: what each of them asked for when it was due, a
        // frame late, and what a channel that's gone by now had asked for.
        let wish = |number, start: u32, end: u32| {
            let asked_ms = 1297_u32.saturating_sub(start + 33);
            Wish {
                number,
                text: "Hi.".into(),
                up: false,
                ms: asked_ms,
                left_ms: end - 1297,
                asked_ms,
                ..Wish::default()
            }
        };
        r.game.wishes = vec![wish(1, 1000, 3000), wish(2, 1200, 4000), wish(3, 1100, 2500), wish(4, 1000, 9000)];
        let mut hears = |places: &[(usize, Place)], ms: u32| {
            for (bink, place) in places {
                r.game.videos.borrow_mut().insert(*bink, Reading { ms, place: *place });
            }
            r.now += Duration::from_millis(20);
            let playing = r.screens.look(r.now, &r.library, &r.settings, &r.game).unwrap();
            (playing.clip, playing.wishes.unwrap().iter().map(|w| w.number).collect::<Vec<_>>())
        };
        // The first look at them comes at the very time they were made for.
        assert_eq!(hears(&on_a, 1297), (1, vec![1]));
        // Changing the channel, there and back; and the clocks may drift apart.
        assert_eq!(hears(&on_b, 1330).0, 2);
        assert_eq!(hears(&on_b, 1363), (2, vec![2]));
        assert_eq!(hears(&on_a, 2400), (1, vec![1]));
    }

    #[test]
    fn believes_what_is_on_screen() {
        let wish = |number, text: &str, up| Wish {
            number,
            text: text.into(),
            up,
            ms: 90,
            left_ms: 900,
            asked_ms: 110,
            ..Wish::default()
        };
        let wishes = Some(vec![wish(1, "Buy one now!", false), wish(2, "Or two.", false), wish(3, "Bye.", true)]);
        let mut playing = Playing { clip: 1, ms: 0, theirs: [].into(), wishes };
        let up = |p: &Playing| p.wishes.iter().flatten().map(|wish| wish.up).collect::<Vec<_>>();
        playing.sees(&[(7, "~HC_0x00000333~Lucia:~s~ Bye.".into())]);
        assert_eq!(up(&playing), [false, false, true]);
        playing.sees(&[(7, "Lucia: Bye.".into()), (8, "~HC_0x00000222~TV:~s~ Buy one~n~now!".into())]);
        assert_eq!(up(&playing), [true, false, true]);
    }

    #[test]
    fn takes_lines_over_that_say_what_language_it_is() {
        for (line, without) in [
            ("In Spanish: Easy, my love.", "Easy, my love."),
            ("In Spanish: José Luis... In Spanish: Father?", "José Luis... - Father?"),
            ("In Spanish: Stick to the plan: distract Marisol", "Stick to the plan: distract Marisol"),
            ("En espagnol : Où est Marisol ?", "Où est Marisol ?"),
            ("In spagnolo: Dov'è?", "Dov'è?"),
            ("По-испански: Где она?", "Где она?"),
        ] {
            assert_eq!(without_label(line), (without.into(), true));
        }
        for line in ["It's easy: speak Spanish.", "Learn this in Spanish class: hola.", "Lucia:  Hi."] {
            assert_eq!(without_label(line), (line.into(), false));
        }
        let wish = |number, foreign| Wish { number, text: "Easy.".into(), foreign, ..Wish::default() };
        let mut playing =
            Playing { clip: 1, ms: 0, theirs: [].into(), wishes: Some(vec![wish(1, true), wish(2, false)]) };
        playing.sees(&[(7, "~HC_0x00000333~In Spanish: Easy.~s~".into())]);
        playing.take_over();
        let all: Vec<_> = playing.wishes.iter().flatten().map(|wish| (wish.ours, wish.up)).collect();
        assert_eq!(all, [(true, false), (false, true)]);
    }
}
