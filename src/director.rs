//! Decides, a few dozen times a second, which lines belong on screen.
//!
//! The rule for the radio is short: it is on, a station is tuned, and the clip
//! we hear is one that station plays. Where the player sits doesn't matter, so
//! getting out of a car and back in, or into a taxi, needs no special case.
//! With no radio of their own on, it's one that stands close by, like the one
//! in the house. Those of other cars never count.
//!
//! Which video the player hears, `screens` knows. The game has subtitles of its
//! own for some of what is said in them, but often leaves them out. So here we
//! show those, and fill in the rest.

use std::time::{Duration, Instant};

use crate::clips::{Clip, Kind, Library, Line, PACKET_MS, joaat};
use crate::ears::Heard;
use crate::screens::{Playing, Wish};
use crate::settings::{Settings, foreign};

/// The station that plays podcasts and other things picked by hand.
const ON_DEMAND: &str = "radio_media_player";
/// After the pause menu closes, the radio takes a few seconds to come back.
const RESUME: Duration = Duration::from_secs(4);
/// Coming in this late, a line needs at least `TAIL_MS` left to be worth showing.
const LATE_MS: u32 = 400;
const TAIL_MS: u32 = 700;
/// The radio we follow may be this much farther away than another one, or than
/// the limit, before we let go of it.
const NEARBY_LEEWAY: f32 = 1.5;
pub const AT_ONCE: usize = 2;
/// Lines of one conversation in the game are this close together at most;
/// popping up in between would be worse than staying away.
const GAME_GAP: Duration = Duration::from_millis(1500);
/// If a line that the game has for a video could have been up for this long and
/// isn't, it won't be.
pub const SETTLED_MS: u32 = 80;
/// If we can't even find it by then, ours has to do. The game says when it wants
/// a line. If we can't read that, or have never seen it say so, all we can go by
/// is what is on screen.
const NO_SHOW_MS: [u32; 2] = [200, 600];
/// Stands for the clip of a line that isn't one of ours, but the game's.
pub const THEIRS: u32 = u32::MAX;
/// Added to the number of a line that the game shows itself, translated, when
/// all that is up to us is what is spoken.
pub const ONLY_SPOKEN: u32 = 1 << 30;

/// Something the tuned station has loaded, as the game describes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub seconds: f64,
    /// What sort of thing it is, and the hashes of its names. For the log.
    pub category: u32,
    pub names: [u32; 2],
    /// Memory of the game's own description, searched for a clip's hashes.
    pub words: Vec<u32>,
}

/// The radio the player listens to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Radio {
    pub on: bool,
    /// Somebody on it says something: the DJ, an ad or a jingle.
    pub talk: bool,
    /// Name hash of the tuned station.
    pub station: Option<u32>,
    /// In a vehicle, but not as the driver. For the log.
    pub riding: bool,
    /// On foot, with one of their own: headphones.
    pub portable: bool,
    /// How far away it is, if it's one that stands around.
    pub away: Option<f32>,
    pub tracks: Vec<Track>,
}

/// A radio that stands around in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearby {
    pub id: usize,
    /// What the game counts it as. For the log.
    pub kind: u32,
    pub station: usize,
    /// Name hash of the station.
    pub name: u32,
    pub on: bool,
    /// How loud it's set, from 0 to 1.
    pub loud: f32,
    pub meters: f32,
}

impl Nearby {
    /// Of all of them the one the player listens to. `current` is the last one,
    /// and stays that a little longer.
    pub fn nearest(all: &[Self], current: Option<usize>, limit: f32) -> Option<Self> {
        let leeway = |radio: &Self| if current == Some(radio.id) { NEARBY_LEEWAY } else { 0.0 };
        let near = all.iter().filter(|r| r.on && r.loud > 0.0 && r.meters <= limit + leeway(r));
        near.min_by(|a, b| (a.meters - leeway(a)).total_cmp(&(b.meters - leeway(b)))).copied()
    }
}

/// The state of the game that matters here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    /// In a session with a player, menus or not.
    pub playing: bool,
    pub paused: bool,
    /// The game's own Subtitles option.
    pub subtitles: bool,
    /// The game has a line of its own on screen.
    pub game_line: bool,
    pub radio: Radio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caption {
    /// Index into the library's clips, and into that clip's lines. Or `THEIRS`,
    /// and the number that the game has for its line.
    pub clip: u32,
    pub line: u32,
    /// How long ago its time came, and how much is left of it.
    pub age_ms: u32,
    pub left_ms: u32,
}

impl Caption {
    pub fn is(&self, other: &Self) -> bool {
        (self.clip, self.line) == (other.clip, other.line)
    }
}

/// How we know that a clip comes from the player's radio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Only this station plays it.
    Station,
    /// The game says the station is playing something with this clip's hashes.
    Hash,
    /// ... or with exactly this clip's length.
    Length,
}

impl Track {
    pub fn is(&self, clip: &Clip) -> Option<Why> {
        // Stream hashes keep 29 of their 32 bits in the audio files.
        let same = |a: u32, b: u32| a == b || (a ^ b) & 0x1FFF_FFFF == 0;
        if clip.ids.iter().any(|&id| self.words.iter().any(|&w| same(w, id))) {
            return Some(Why::Hash);
        }
        // Jingles are too alike to go by length.
        (clip.seconds() >= 12.0 && (self.seconds - clip.seconds()).abs() < 0.1).then_some(Why::Length)
    }
}

#[derive(Default)]
pub struct Director {
    current: Vec<Caption>,
    paused: bool,
    resumed: Option<Instant>,
    /// When the game last had a line of its own up, and one of a video's.
    game_line: Option<Instant>,
    video_line: Option<Instant>,
    /// When we last found one that it wanted to have up for a video.
    wish: Option<Instant>,
    /// Clips the game has confirmed on a station. It drops a track from its
    /// list a moment before we hear the end of it.
    proven: Vec<(u32, u32)>,
}

impl Director {
    /// Stations with a place on the dial, as opposed to the podcast player.
    fn on_dial(library: &Library, station: u32) -> bool {
        station != joaat(ON_DEMAND) && library.stations.iter().any(|(h, _)| *h == station)
    }

    /// Whether `station` has this clip on its program.
    pub fn plays(library: &Library, station: u32, clip: &Clip) -> bool {
        match clip.kind {
            Kind::News => Self::on_dial(library, station),
            // Nobody else plays podcasts, so the station only has to be one
            // that isn't on the dial.
            _ if clip.stations.contains(&joaat(ON_DEMAND)) => !Self::on_dial(library, station),
            _ => clip.stations.contains(&station),
        }
    }

    /// Whether `clip` is what the player's radio is playing, and how we know.
    pub fn ours(library: &Library, clip: &Clip, radio: &Radio) -> Option<Why> {
        let station = radio.station.filter(|_| radio.on)?;
        if !Self::plays(library, station, clip) {
            return None;
        }
        match clip.kind {
            // Every station can play the news, and most ads have several:
            // someone else's radio could be the one we hear.
            Kind::News | Kind::Advert => radio.tracks.iter().find_map(|t| t.is(clip)),
            _ => Some(Why::Station),
        }
    }

    /// Whether the game has to be asked what the station is playing.
    pub fn needs_proof(library: &Library, heard: &[Heard]) -> bool {
        heard.iter().any(|h| matches!(library.clips[h.clip as usize].kind, Kind::News | Kind::Advert))
    }

    /// Whether the game has a line of its own up, or had one a moment ago.
    pub fn game_talks(&self, now: Instant) -> bool {
        self.game_line.is_some_and(|t| now.saturating_duration_since(t) < GAME_GAP)
    }

    /// The lines to have on screen now, oldest first. `screen` is the video that
    /// the player hears, if there is one.
    pub fn step(
        &mut self,
        settings: &Settings,
        library: &Library,
        now: Instant,
        heard: &[Heard],
        screen: Option<&Playing>,
        view: &View,
    ) -> &[Caption] {
        if view.playing && view.paused {
            // The game's own lines freeze with the pause menu; so do ours.
            self.paused = true;
            return &self.current;
        }
        if std::mem::take(&mut self.paused) {
            self.resumed = Some(now);
        }
        if view.game_line {
            self.game_line = Some(now);
        }
        let wishes = screen.and_then(|playing| playing.wishes.as_deref()).unwrap_or_default();
        if !wishes.is_empty() {
            self.wish = Some(now);
        }
        if wishes.iter().any(|wish| wish.up || wish.ours) {
            self.video_line = Some(now);
        }
        let hide = settings.hide_for_game_lines && self.game_talks(now);
        let mut lines: Vec<Caption> = Vec::new();
        if view.playing && view.subtitles {
            if !hide {
                self.radio(settings, library, now, heard, &view.radio, &mut lines);
            }
            if let Some(playing) = screen.filter(|p| !hide || self.has_game_line(now, p)) {
                self.video(settings, library, now, playing, &mut lines);
            }
        }
        lines.sort_by_key(|c| (std::cmp::Reverse(c.age_ms), c.clip, c.line));
        let extra = lines.len().saturating_sub(AT_ONCE);
        self.current = lines.split_off(extra);
        &self.current
    }

    /// Adds the lines of the player's radio.
    fn radio(
        &mut self,
        settings: &Settings,
        library: &Library,
        now: Instant,
        heard: &[Heard],
        radio: &Radio,
        lines: &mut Vec<Caption>,
    ) {
        let station = radio.station.filter(|_| radio.on).unwrap_or(0);
        self.proven.retain(|&(clip, on)| on == station && heard.iter().any(|h| h.clip == clip));
        let mut ours: Vec<Heard> = Vec::new();
        for h in heard {
            let clip = &library.clips[h.clip as usize];
            if !settings.shows(clip.kind) {
                continue;
            }
            if !self.proven.contains(&(h.clip, station)) {
                match Self::ours(library, clip, radio) {
                    None => continue,
                    Some(Why::Station) => {}
                    Some(_) => self.proven.push((h.clip, station)),
                }
            }
            // A car next to ours can have the same station on.
            match ours.iter_mut().find(|o| o.clip == h.clip) {
                Some(o) if (h.last, h.packet) > (o.last, o.packet) => *o = *h,
                Some(_) => {}
                None => ours.push(*h),
            }
        }
        if ours.is_empty() {
            if self.resumed.is_some_and(|t| now.saturating_duration_since(t) < RESUME) && station != 0 {
                let radio = |c: &&Caption| {
                    let kind = library.clips.get(c.clip as usize).map(|clip| clip.kind);
                    kind.is_some_and(|kind| settings.shows(kind) && !kind.is_video())
                };
                lines.extend(self.current.iter().filter(radio));
            }
            return;
        }
        self.resumed = None;
        for h in ours {
            let at = (h.packet * PACKET_MS).saturating_add_signed(-settings.delay_ms);
            let now = library.clips[h.clip as usize].at(at);
            lines.extend(now.filter_map(|(i, line)| self.caption(h.clip, i as u32, [line.start, at, line.end])));
        }
    }

    /// Adds the lines of a video that the game doesn't show itself.
    fn video(&self, settings: &Settings, library: &Library, now: Instant, playing: &Playing, lines: &mut Vec<Caption>) {
        let at = playing.ms.saturating_add_signed(-settings.tv_delay_ms);
        let up = library.clips[playing.clip as usize].at(at).filter(|(_, line)| !self.is_theirs(now, playing, line));
        lines.extend(up.filter_map(|(i, line)| self.caption(playing.clip, i as u32, [line.start, at, line.end])));
        // The words of the game's own are exact, and so are their times.
        let left_out = playing.wishes.iter().flatten().filter(|wish| !wish.up).filter_map(|wish| {
            let at = wish.ms.saturating_add_signed(-settings.tv_delay_ms);
            let end = at.saturating_add(wish.left_ms);
            (wish.ours || at >= SETTLED_MS).then(|| self.caption(THEIRS, wish.number, [0, at, end])).flatten()
        });
        lines.extend(left_out);
        // What it shows itself is only what they mean.
        let shows = match &playing.wishes {
            Some(wishes) => wishes.iter().any(|wish| wish.up),
            None => self.game_line == Some(now),
        };
        if shows && settings.foreign_languages == foreign::BOTH {
            let up = library.clips[playing.clip as usize].at(at);
            let up = up.filter(|(_, line)| line.spoken.is_some() && self.is_theirs(now, playing, line));
            lines.extend(up.filter_map(|(i, line)| {
                self.caption(playing.clip, i as u32 | ONLY_SPOKEN, [line.start, at, line.end])
            }));
        }
    }

    /// What is spoken while one of the game's own lines for a video is up, if
    /// that isn't what the line says.
    pub fn spoken_with(library: &Library, playing: &Playing, wish: &Wish) -> Option<String> {
        let (from, to) = (playing.ms.saturating_sub(wish.ms), playing.ms.saturating_add(wish.left_ms));
        let mostly = |line: &&Line| {
            let both = line.end.min(to).saturating_sub(line.start.max(from));
            both > 0 && both * 2 >= (line.end - line.start).min(to - from)
        };
        let lines = library.clips[playing.clip as usize].lines.iter().filter(mostly);
        let spoken: Vec<_> = lines.filter_map(|line| line.spoken.as_deref()).collect();
        (!spoken.is_empty()).then(|| spoken.join(" "))
    }

    /// Whether the game has its own idea of this line of a video, and either
    /// shows that itself or tells us so that we can.
    fn is_theirs(&self, now: Instant, playing: &Playing, line: &Line) -> bool {
        let same = |&&(start, end): &&(u32, u32)| {
            // Not to the millisecond the same, but at the same time for the most part.
            let both = line.end.min(end).saturating_sub(line.start.max(start));
            both > 0 && both * 2 >= (line.end - line.start).min(end.saturating_sub(start))
        };
        let (last, wait) = match playing.wishes {
            Some(_) if self.wish.is_some() => (self.wish, NO_SHOW_MS[0]),
            _ => (self.game_line, NO_SHOW_MS[1]),
        };
        playing.theirs.iter().filter(same).any(|&(start, _)| {
            let since = playing.ms.saturating_sub(start);
            since < wait || last.is_some_and(|t| now.saturating_duration_since(t).as_millis() <= since.into())
        })
    }

    /// Whether the line that the game has or just had up may be one of this video's.
    fn has_game_line(&self, now: Instant, playing: &Playing) -> bool {
        let gap = GAME_GAP.as_millis() as u32;
        match playing.wishes {
            Some(_) if self.wish.is_some() => {
                self.video_line.is_some_and(|t| now.saturating_duration_since(t) < GAME_GAP)
            }
            _ => playing.theirs.iter().any(|&(start, end)| (start..end.saturating_add(gap)).contains(&playing.ms)),
        }
    }

    /// A line that goes from start to end, unless it's too late to begin with it.
    fn caption(&self, clip: u32, line: u32, [start, now, end]: [u32; 3]) -> Option<Caption> {
        let caption = Caption { clip, line, age_ms: now - start, left_ms: end - now };
        let up = self.current.iter().any(|c| c.is(&caption));
        (up || caption.age_ms <= LATE_MS || caption.left_ms >= TAIL_MS).then_some(caption)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clips::tests::fingerprints;

    #[test]
    fn follows_the_nearest_radio_and_keeps_to_it() {
        let radio = |id, meters| Nearby { id, kind: 3, station: 1, name: 1, on: true, loud: 0.5, meters };
        let nearest = |all: &[Nearby], current| Nearby::nearest(all, current, 8.0).map(|r| r.id);
        assert_eq!(nearest(&[radio(1, 5.0), radio(2, 4.0)], None), Some(2));
        assert_eq!(nearest(&[radio(1, 5.0), radio(2, 4.0)], Some(1)), Some(1));
        assert_eq!(nearest(&[radio(1, 6.0), radio(2, 4.0)], Some(1)), Some(2));
        assert_eq!(nearest(&[radio(1, 9.0)], None), None);
        assert_eq!(nearest(&[radio(1, 9.0)], Some(1)), Some(1));
        assert_eq!(nearest(&[radio(1, 10.0)], Some(1)), None);
        let (off, silent) = (Nearby { on: false, ..radio(1, 1.0) }, Nearby { loud: 0.0, ..radio(2, 1.0) });
        assert_eq!(nearest(&[off, silent, radio(3, 7.0)], Some(1)), Some(3));
    }

    const FLASH: &str = "radio_flash_fm";
    const WKTT: &str = "radio_wktt";

    fn library() -> Library {
        let text = "\
@1\ttalk\tradio_wktt\t1000\t\tDominic=0\tTalk\n0\t2000\tDominic\tOne.\n2000\t5000\tDominic\tTwo.\n4000\t6000\t\tThree.\n\
@2\tpodcast\tradio_media_player\t5000\t\t\tPodcast\n0\t3000\t\tHello.\n3000\t90000\t\tA.\n"
            .replace("3000\t90000", "3000\t9000")
            + "@3\tadvert\tradio_flash_fm,radio_wktt\t1500\t8c29e420\t\tAd\n0\t9000\t\tBuy.\n\
@4\tnews\t*\t2000\t\t\tNews\n0\t9000\t\tWeazel News.\n@5\tbanter\tradio_flash_fm\t800\t\t\tDJ\n0\t9000\t\tHey.\n";
        let prints = fingerprints(&[(1, 1000), (2, 5000), (3, 1500), (4, 2000), (5, 800)]);
        let mut library = Library::read(&prints, &text).unwrap();
        let tv = "@1\ttv\t900\t\t\tShow\n1000\t3000\t\tA.\n3000\t5000\t\tB.\n5000\t8000\t\tC.\n";
        library.add_videos(tv).unwrap();
        library
    }

    struct Play {
        settings: Settings,
        lib: Library,
        d: Director,
        view: View,
        now: Instant,
        screen: Option<Playing>,
        wishes: Option<Vec<Wish>>,
    }

    impl Play {
        fn on(station: &str) -> Self {
            let radio = Radio { on: true, station: Some(joaat(station)), ..Radio::default() };
            Self {
                settings: Settings::default(),
                lib: library(),
                d: Director::default(),
                view: View { playing: true, subtitles: true, radio, ..View::default() },
                now: Instant::now(),
                screen: None,
                wishes: None,
            }
        }
        /// Lines shown with these clips at these times, as (clip, line). Those
        /// that are the game's own have clip 0.
        fn at(&mut self, heard: &[(u32, u32)]) -> Vec<(u32, u32)> {
            self.now += Duration::from_millis(20);
            let heard: Vec<_> =
                heard.iter().map(|&(clip, ms)| Heard { clip: clip - 1, packet: ms / 20, last: self.now }).collect();
            let screen = self.screen.as_ref();
            let shown = self.d.step(&self.settings, &self.lib, self.now, &heard, screen, &self.view);
            shown.iter().map(|c| (c.clip.wrapping_add(1), c.line)).collect()
        }
        /// The same for a video, clip 6, on a TV.
        fn watch(&mut self, ms: u32, theirs: &[(u32, u32)]) -> Vec<u32> {
            self.screen = Some(Playing { clip: 5, ms, theirs: theirs.into(), wishes: self.wishes.clone() });
            self.at(&[]).into_iter().filter(|c| c.0 != 1).map(|c| if c.0 == 6 { c.1 } else { 100 + c.1 }).collect()
        }
        /// The game would like to have line 7 on screen, or has it there.
        fn wants(&mut self, up: bool, ms: u32, left_ms: u32) {
            self.wishes =
                Some(vec![Wish { number: 7, text: "Hi.".into(), up, ms, left_ms, asked_ms: ms, ..Wish::default() }]);
        }
    }

    #[test]
    fn shows_only_the_tuned_station() {
        let mut p = Play::on(WKTT);
        assert_eq!(p.at(&[(1, 100), (5, 100)]), [(1, 0)]); // Flash FM is a passing car
        assert_eq!(p.at(&[(1, 2000)]), [(1, 1)]);
        assert_eq!(p.at(&[(1, 4500)]), [(1, 1), (1, 2)]); // two people at once
        assert_eq!(p.at(&[(1, 5000)]), [(1, 2)]);
        assert_eq!(p.at(&[(1, 6500)]), []);
        p.view.radio.station = Some(joaat(FLASH));
        assert_eq!(p.at(&[(1, 2500), (5, 100)]), [(5, 0)]);
        p.view.radio.on = false;
        assert_eq!(p.at(&[(1, 2500), (5, 200)]), []);
    }

    #[test]
    fn comes_back_with_the_car() {
        // The bug of the mod before: out of the car and back in, no more lines.
        for station in [WKTT, "radio_media_player", "some_podcast_station"] {
            let clip = if station == WKTT { 1 } else { 2 };
            let mut p = Play::on(station);
            assert_eq!(p.at(&[(clip, 100)]), [(clip, 0)]);
            let tuned = std::mem::take(&mut p.view.radio); // on foot: radio off, no station
            assert_eq!(p.at(&[(clip, 300)]), []);
            for _ in 0..500 {
                assert_eq!(p.at(&[]), []);
            }
            p.view.radio = tuned; // the car turns its radio on by itself
            assert_eq!(p.at(&[]), []);
            assert_eq!(p.at(&[(clip, 1000)]), [(clip, 0)]);
        }
    }

    #[test]
    fn a_ride_is_like_our_own_car() {
        let mut p = Play::on(WKTT);
        p.view.radio.riding = true; // a taxi with WKTT on, next to a car with Flash FM
        assert_eq!(p.at(&[(1, 100), (5, 100)]), [(1, 0)]);
        p.view.radio.station = Some(joaat("radio_media_player"));
        assert_eq!(p.at(&[(1, 300), (2, 100)]), [(2, 0)]);
        p.view.radio.on = false; // the driver turns it off
        assert_eq!(p.at(&[(2, 200)]), []);
    }

    #[test]
    fn podcasts_need_a_station_off_the_dial() {
        assert_eq!(Play::on("radio_media_player").at(&[(2, 100)]), [(2, 0)]);
        assert_eq!(Play::on(FLASH).at(&[(2, 100)]), []);
    }

    #[test]
    fn news_and_ads_need_proof() {
        let mut p = Play::on(FLASH);
        assert_eq!(p.at(&[(3, 100), (4, 100)]), []);
        p.view.radio.tracks = vec![Track { seconds: 40.03, words: vec![], ..Default::default() }];
        assert_eq!(p.at(&[(3, 100), (4, 100)]), [(4, 0)]); // the news is 40 s long
        // Confirmed once is enough, until another station is tuned.
        p.view.radio.tracks.clear();
        assert_eq!(p.at(&[(3, 300), (4, 300)]), [(4, 0)]);
        p.view.radio.station = Some(joaat(WKTT));
        assert_eq!(p.at(&[(3, 400), (4, 400)]), []);
        p.view.radio.tracks = vec![Track { seconds: 0.0, words: vec![1, 0xAC29_E420], ..Default::default() }];
        assert_eq!(p.at(&[(3, 500), (4, 500)]), [(3, 0)]);
        // The podcast player has no news, whatever the length says.
        let mut p = Play::on("radio_media_player");
        p.view.radio.tracks = vec![Track { seconds: 40.0, words: vec![], ..Default::default() }];
        assert_eq!(p.at(&[(4, 100)]), []);
    }

    #[test]
    fn a_pause_freezes_the_line() {
        let mut p = Play::on(WKTT);
        assert_eq!(p.at(&[(1, 2200)]), [(1, 1)]);
        p.view.paused = true;
        for _ in 0..1000 {
            assert_eq!(p.at(&[]), [(1, 1)]);
        }
        p.view.paused = false;
        // The sound comes back a moment later, and so does nothing in between.
        for _ in 0..100 {
            assert_eq!(p.at(&[]), [(1, 1)]);
        }
        assert_eq!(p.at(&[(1, 2220)]), [(1, 1)]);
        assert_eq!(p.at(&[]), []); // this time the radio really went quiet
        // If the sound never comes back, the line goes after a few seconds.
        assert_eq!(p.at(&[(1, 2220)]), [(1, 1)]);
        p.view.paused = true;
        p.at(&[]);
        p.view.paused = false;
        let mut wait = |ticks| (0..ticks).fold(vec![], |_, _| p.at(&[]));
        assert_eq!(wait(195), [(1, 1)]);
        assert_eq!(wait(10), []);
    }

    #[test]
    fn gives_way_to_the_game() {
        let mut p = Play::on(WKTT);
        assert_eq!(p.at(&[(1, 2200)]), [(1, 1)]);
        p.view.game_line = true;
        assert_eq!(p.at(&[(1, 2300)]), []);
        p.view.game_line = false;
        for _ in 0..70 {
            assert_eq!(p.at(&[(1, 2300)]), []); // the next line may follow
        }
        p.now += GAME_GAP;
        assert_eq!(p.at(&[(1, 3000)]), [(1, 1)]); // still 2 s to go
        p.view.subtitles = false;
        assert_eq!(p.at(&[(1, 3100)]), []);
        p.view.subtitles = true;
        // Too little of "Two." left to read, "Three." has just begun.
        assert_eq!(p.at(&[(1, 4400)]), [(1, 2)]);
    }

    #[test]
    fn one_line_for_two_radios_on_one_station() {
        let mut p = Play::on(WKTT);
        assert_eq!(p.at(&[(1, 100), (1, 140)]), [(1, 0)]);
    }

    #[test]
    fn settings_apply() {
        let mut p = Play::on(WKTT);
        p.settings.delay_ms = 300;
        assert_eq!(p.at(&[(1, 2200)]), []); // 1900: the last 100 ms of line one
        assert_eq!(p.at(&[(1, 2300)]), [(1, 1)]);
        p.settings.talk_shows = false;
        assert_eq!(p.at(&[(1, 2400)]), []);
        // Nor does the last line wait for the radio to come back after a pause.
        p.settings = Settings::default();
        assert_eq!(p.at(&[(1, 2200)]), [(1, 1)]);
        p.view.paused = true;
        p.at(&[]);
        p.view.paused = false;
        assert_eq!(p.at(&[]), [(1, 1)]);
        p.settings.talk_shows = false;
        assert_eq!(p.at(&[]), []);
    }

    #[test]
    fn a_tv_needs_no_radio() {
        let mut p = Play::on(WKTT);
        assert_eq!(p.watch(2000, &[]), [0]);
        p.view.radio = Radio::default();
        assert_eq!(p.watch(2500, &[]), [0]);
        assert_eq!(p.watch(3000, &[]), [1]);
        // With the radio on as well, both of them talk.
        p.view.radio = Radio { on: true, station: Some(joaat(WKTT)), ..Radio::default() };
        assert_eq!(p.at(&[(1, 100)]), [(1, 0), (6, 1)]);
        p.settings.tv_delay_ms = 1500;
        assert_eq!(p.watch(3200, &[]), [0]);
        p.screen = None;
        assert_eq!(p.at(&[]), []);
        p.view.subtitles = false;
        assert_eq!(p.watch(3200, &[]), []);
    }

    #[test]
    fn a_pause_keeps_the_radios_line_and_not_the_tvs() {
        let mut p = Play::on(WKTT);
        p.screen = Some(Playing { clip: 5, ms: 1500, theirs: [].into(), wishes: None });
        assert_eq!(p.at(&[(1, 2200)]), [(6, 0), (1, 1)]);
        p.view.paused = true;
        assert_eq!(p.at(&[]), [(6, 0), (1, 1)]);
        p.view.paused = false;
        p.screen = None;
        assert_eq!(p.at(&[]), [(1, 1)]);
    }

    #[test]
    fn fills_in_what_the_game_leaves_out() {
        let mut p = Play::on(WKTT);
        // The game has the middle line, and begins with it a little later.
        let theirs = [(3200, 5100)];
        assert_eq!(p.watch(1000, &theirs), [0]);
        assert_eq!(p.watch(2990, &theirs), [0]);
        assert_eq!(p.watch(3010, &theirs), []);
        p.view.game_line = true;
        assert_eq!(p.watch(3300, &theirs), []);
        assert_eq!(p.watch(4900, &theirs), []);
        assert_eq!(p.watch(5000, &theirs), [2]); // no need to wait here, it's all one video
        p.view.game_line = false;
        assert_eq!(p.watch(5200, &theirs), [2]);
        // Somebody in the game says something: that goes first.
        p.now += GAME_GAP;
        p.view.game_line = true;
        assert_eq!(p.watch(7000, &theirs), []);
        // And if the game never shows the line that it has, we do.
        let mut p = Play::on(WKTT);
        assert_eq!(p.watch(3300, &theirs), []);
        assert_eq!(p.watch(3700, &theirs), []);
        assert_eq!(p.watch(3800, &theirs), [1]);
    }

    #[test]
    fn shows_the_games_own_lines_for_a_video_if_it_does_not() {
        let mut p = Play::on(WKTT);
        // Again that's the middle line, number 107 here.
        let theirs = [(3200, 5100)];
        p.wishes = Some(vec![]);
        assert_eq!(p.watch(1000, &theirs), [0]);
        assert_eq!(p.watch(2990, &theirs), [0]);
        assert_eq!(p.watch(3190, &theirs), []);
        p.wants(false, 0, 1900);
        assert_eq!(p.watch(3200, &theirs), []); // it could still come up
        p.wants(false, SETTLED_MS, 1820);
        assert_eq!(p.watch(3280, &theirs), [107]);
        p.wants(false, 1790, 110);
        assert_eq!(p.watch(4990, &theirs), [107]);
        assert_eq!(p.watch(5000, &theirs), [107, 2]);
        p.wishes = Some(vec![]);
        assert_eq!(p.watch(5100, &theirs), [2]);
        // Not as much as a word of ours comes in between.
        let mut p = Play::on(WKTT);
        p.wants(false, 1000, 100);
        assert_eq!(p.watch(4200, &theirs), []);
        p.wishes = Some(vec![]);
        assert_eq!(p.watch(4300, &theirs), []);
        assert_eq!(p.watch(4900, &theirs), []);
        // It shows that one itself.
        let mut p = Play::on(WKTT);
        p.view.game_line = true;
        p.wants(true, 0, 1900);
        assert_eq!(p.watch(3200, &theirs), []);
        p.wants(true, 1000, 900);
        assert_eq!(p.watch(4200, &theirs), []);
        p.wants(true, 1850, 50);
        assert_eq!(p.watch(5050, &theirs), [2]); // the rest can stand next to it
        // Somebody talks, so those on TV have to be quiet.
        p.now += GAME_GAP;
        p.wants(false, 200, 900);
        assert_eq!(p.watch(5300, &[(5000, 6100)]), []);
        p.view.game_line = false;
        p.now += GAME_GAP;
        assert_eq!(p.watch(5300, &[(5000, 6100)]), [107]);
        p.settings.tv_delay_ms = 200;
        assert_eq!(p.watch(5300, &[(5000, 6100)]), []);
        p.settings.tv_delay_ms = 0;
        p.view.subtitles = false;
        assert_eq!(p.watch(5300, &[(5000, 6100)]), []);
        // It never even wants to.
        let mut p = Play::on(WKTT);
        p.wants(false, 0, 100);
        assert_eq!(p.watch(900, &theirs), []);
        p.now += Duration::from_secs(1);
        p.wishes = Some(vec![]);
        assert_eq!(p.watch(3390, &theirs), []);
        assert_eq!(p.watch(3410, &theirs), [1]);
    }

    #[test]
    fn does_not_believe_that_the_game_wants_nothing_before_it_wanted_something() {
        let theirs = [(3200, 5100)];
        let mut p = Play::on(WKTT);
        p.wishes = Some(vec![]);
        assert_eq!(p.watch(3410, &theirs), []);
        p.view.game_line = true; // there it is
        assert_eq!(p.watch(3700, &theirs), []);
        assert_eq!(p.watch(4900, &theirs), []);
        assert_eq!(p.watch(5000, &theirs), [2]);
        let mut p = Play::on(WKTT);
        p.wishes = Some(vec![]);
        assert_eq!(p.watch(3790, &theirs), []);
        assert_eq!(p.watch(3810, &theirs), [1]);
    }

    #[test]
    fn a_pause_leaves_nothing_of_the_games_own() {
        let mut p = Play::on(WKTT);
        p.wants(false, 500, 1400);
        assert_eq!(p.watch(3700, &[(3200, 5100)]), [107]);
        p.view.paused = true;
        assert_eq!(p.at(&[]), [(0, 7)]);
        p.view.paused = false;
        p.screen = None;
        assert_eq!(p.at(&[]), []);
    }
}
