//! The lines that should be on screen and the ones that are. The worker sets
//! the first; a script on the game's own thread makes the second match, since
//! that's the only place the game accepts subtitles from.

use std::ffi::{CStr, CString};
use std::time::{Duration, Instant};

use crate::paint::Named;

/// A line outlives its time by this much, in case nobody comes to clear it.
const SPARE_MS: u32 = 400;
const RETRY: Duration = Duration::from_millis(250);
/// A line of the game's that is still there after so many turns won't go.
const TRIES: u32 = 30;

#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub key: (u32, u32),
    pub name: Option<String>,
    /// Index into the palette; `None` leaves the name white.
    pub color: Option<u8>,
    /// The name has it.
    pub named: bool,
    /// The text has that color, too.
    pub all: bool,
    /// In grey, on a line of its own above the text.
    pub above: Option<String>,
    pub text: String,
    /// When its time came, and when that's over.
    pub since: Instant,
    pub until: Instant,
}

/// The game's subtitle box.
pub trait Screen {
    /// Puts a line up; 0 when the game won't.
    fn show(&mut self, line: &CStr, ms: i32) -> u32;
    fn clear(&mut self, handle: u32);
    /// What is in its three places.
    fn handles(&self) -> Option<[u32; 3]>;
    /// Where in the box these of the game's texts are.
    fn handles_of(&self, texts: &[u32]) -> Vec<u32>;
    /// Takes a line of the game's down, a frame later maybe.
    fn take_down(&mut self, handle: u32);
}

#[derive(Debug)]
struct Shown {
    key: (u32, u32),
    handle: u32,
    at: Instant,
}

#[derive(Debug, Default)]
pub struct Stage {
    want: Vec<Want>,
    shown: Vec<Shown>,
    /// The game's colors for the names; empty leaves them white.
    pub palette: Vec<Named>,
    pub grey: Option<Named>,
    /// Names or their colors have been switched on or off, so the lines that
    /// are up have to go up again.
    pub renamed: bool,
    /// Our own window shows the lines, so they stay out of the box.
    pub window: bool,
    /// Texts of the game's that we show ourselves, so its own go.
    pub take: Vec<u32>,
    /// One that stayed up all the same, and for how many turns.
    stays: (u32, u32),
    /// The script has had a turn.
    pub runs: bool,
    /// Lines we took down a moment ago.
    past: Vec<(u32, Instant)>,
    /// The numbers we get are the ones in the box, so we can look ours up.
    same_handles: bool,
    retry: Option<Instant>,
    /// Lines the game has turned down since the last one it took.
    pub refused: u32,
    /// Those that went up since the worker last looked, and how many ms after
    /// their time that was.
    pub went_up: Vec<((u32, u32), u32)>,
}

/// The line the way the game writes its own: the name in its color, the text
/// in the default one.
fn markup(w: &Want, color: Option<u32>, grey: Option<u32>) -> CString {
    let above = match (&w.above, grey) {
        (Some(above), Some(grey)) => format!("~HC_0x{grey:08x}~{above}~s~"),
        (Some(above), None) => above.clone(),
        (None, _) => String::new(),
    };
    let between = if above.is_empty() || w.text.is_empty() { "" } else { "~n~" };
    let text = match color.filter(|_| w.all && !w.text.is_empty()) {
        Some(color) => format!("{above}{between}~HC_0x{color:08x}~{}~s~", w.text),
        None => above + between + &w.text,
    };
    let line = match (&w.name, color) {
        (Some(name), Some(color)) if w.named => format!("~HC_0x{color:08x}~{name}:~s~ {text}"),
        (Some(name), _) => format!("{name}: {text}"),
        (None, _) => text,
    };
    CString::new(line).unwrap_or_default()
}

impl Stage {
    pub const fn new() -> Self {
        Self {
            want: Vec::new(),
            shown: Vec::new(),
            palette: Vec::new(),
            grey: None,
            renamed: false,
            window: false,
            take: Vec::new(),
            stays: (0, 0),
            runs: false,
            past: Vec::new(),
            same_handles: false,
            retry: None,
            refused: 0,
            went_up: Vec::new(),
        }
    }

    pub fn set(&mut self, want: Vec<Want>) {
        self.want = want;
    }

    /// Whether lines of the game's go if we want them to.
    pub fn can_take(&self) -> bool {
        self.runs && self.stays.1 < TRIES
    }

    pub fn wants(&self) -> &[Want] {
        &self.want
    }

    /// The lines in the box that aren't ours. As long as our numbers may not be
    /// the ones in the box, all we know is how many there are: those are 0.
    pub fn game_lines(&self, now: Instant, handles: [u32; 3]) -> Vec<u32> {
        let past = self.past.iter().filter(|(_, t)| now.saturating_duration_since(*t) < Duration::from_secs(1));
        let ours: Vec<_> = self.shown.iter().map(|s| s.handle).chain(past.map(|p| p.0)).collect();
        let mut up: Vec<_> = handles.into_iter().filter(|&h| h != 0).collect();
        if self.same_handles || ours.is_empty() {
            up.retain(|h| !ours.contains(h));
            up
        } else {
            vec![0; up.len().saturating_sub(ours.len())]
        }
    }

    /// The script's turn, once per frame.
    pub fn turn(&mut self, now: Instant, screen: &mut impl Screen) {
        self.runs = true;
        let renamed = std::mem::take(&mut self.renamed);
        let Self { want, shown, past, .. } = self;
        let want = if self.window { &[][..] } else { &want[..] };
        past.retain(|(_, t)| now.saturating_duration_since(*t) < Duration::from_secs(1));
        // Old lines go first: the next one then takes their place at once.
        shown.retain(|s| {
            let stays = !renamed && want.iter().any(|w| w.key == s.key);
            if !stays {
                screen.clear(s.handle);
                past.push((s.handle, now));
            }
            stays
        });
        if !self.take.is_empty() && self.stays.1 < TRIES {
            let up = screen.handles().unwrap_or_default();
            for handle in screen.handles_of(&self.take).into_iter().filter(|h| up.contains(h)) {
                screen.take_down(handle);
                self.stays = (handle, if self.stays.0 == handle { self.stays.1 + 1 } else { 1 });
                past.retain(|p| p.0 != handle);
                past.push((handle, now));
            }
        }
        // Most of the time there's nothing to do, and this is the game's own thread.
        if want.is_empty() && shown.is_empty() {
            return;
        }
        let up = screen.handles();
        self.same_handles |= up.is_some_and(|up| shown.iter().any(|s| s.handle != 0 && up.contains(&s.handle)));
        if self.retry.is_some_and(|t| now < t) {
            return;
        }
        self.retry = None;
        // A fourth line would push the oldest out, and that may be the game's.
        let free = |h: &&u32| **h == 0 || past.iter().any(|p| p.0 == **h);
        let mut room = up.map_or(3, |up| up.iter().filter(free).count());
        for w in want {
            let left = w.until.saturating_duration_since(now).as_millis() as u32;
            let old = shown.iter().position(|s| s.key == w.key);
            if let Some(i) = old {
                // The game counts down again as soon as a pause ends, while the
                // radio still takes seconds to return; and three new lines push
                // the oldest out. Either way ours has time left but is gone.
                let gone = self.same_handles && up.is_some_and(|up| !up.contains(&shown[i].handle));
                if !gone || left < 500 || now.saturating_duration_since(shown[i].at) < RETRY {
                    continue;
                }
                shown.remove(i);
            } else if left < 100 {
                continue;
            }
            if room == 0 {
                break;
            }
            let color = w.color.and_then(|i| self.palette.get(usize::from(i)));
            let line = markup(w, color.map(|c| c.hash), self.grey.map(|c| c.hash));
            match screen.show(&line, (left + SPARE_MS).min(30_000) as i32) {
                0 => {
                    self.refused += 1;
                    self.retry = Some(now + RETRY);
                }
                handle => {
                    self.refused = 0;
                    room -= 1;
                    shown.push(Shown { key: w.key, handle, at: now });
                    self.went_up.push((w.key, now.saturating_duration_since(w.since).as_millis() as u32));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's box, as its code works: three places, each line with a timer.
    #[derive(Default)]
    struct Box3 {
        lines: Vec<(u32, String, i32)>,
        next: u32,
        refuse: bool,
        /// Give out numbers that aren't the ones in the box.
        other_numbers: bool,
        /// Lines of the game's own stay, whatever we do.
        stubborn: bool,
    }
    impl Box3 {
        fn add(&mut self, text: &str, ms: i32) -> u32 {
            self.next += 1;
            if self.lines.len() == 3 {
                self.lines.remove(0);
            }
            self.lines.push((self.next, text.into(), ms));
            self.next
        }
        fn pass(&mut self, ms: i32) {
            self.lines.iter_mut().for_each(|l| l.2 -= ms);
            self.lines.retain(|l| l.2 > 0);
        }
        fn texts(&self) -> Vec<&str> {
            self.lines.iter().map(|l| l.1.as_str()).collect()
        }
    }
    impl Screen for Box3 {
        fn show(&mut self, line: &CStr, ms: i32) -> u32 {
            if self.refuse {
                return 0;
            }
            let h = self.add(line.to_str().unwrap(), ms);
            if self.other_numbers { h + 1000 } else { h }
        }
        fn clear(&mut self, handle: u32) {
            let h = if self.other_numbers { handle - 1000 } else { handle };
            self.lines.retain(|l| l.0 != h);
        }
        fn handles_of(&self, texts: &[u32]) -> Vec<u32> {
            // A text's number is a hundred more than its line's.
            texts.iter().map(|text| text - 100).collect()
        }
        fn take_down(&mut self, handle: u32) {
            self.lines.retain(|l| l.0 != handle || self.stubborn);
        }
        fn handles(&self) -> Option<[u32; 3]> {
            let mut h = [0; 3];
            self.lines.iter().enumerate().for_each(|(i, l)| h[i] = l.0);
            Some(h)
        }
    }

    fn want(line: u32, name: &str, color: u8, text: &str, until: Instant) -> Want {
        let name = (!name.is_empty()).then(|| name.into());
        Want {
            key: (1, line),
            name,
            color: Some(color),
            named: true,
            all: false,
            above: None,
            text: text.into(),
            since: until,
            until,
        }
    }
    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn writes_names_like_the_game_does() {
        let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3::default());
        s.palette = [0xabc0, 0xabc1].map(|hash| Named { hash, rgb: [0; 3] }).into();
        s.set(vec![want(0, "Robyn", 1, "Hey.", t + 900 * MS), want(1, "Alex", 9, "Yo.", t + 900 * MS)]);
        s.turn(t, &mut b);
        assert_eq!(b.texts(), ["~HC_0x0000abc1~Robyn:~s~ Hey.", "Alex: Yo."]);
        assert_eq!(b.lines[0].2, 1300);
    }

    #[test]
    fn colors_the_name_or_all_of_it() {
        let line = Want { name: Some("Officer".into()), ..want(1, "", 2, "Stop!", Instant::now()) };
        let say = |w: &Want| markup(w, Some(0xab), None).into_string().unwrap();
        assert_eq!(say(&line), "~HC_0x000000ab~Officer:~s~ Stop!");
        let all = Want { all: true, ..line.clone() };
        assert_eq!(say(&all), "~HC_0x000000ab~Officer:~s~ ~HC_0x000000ab~Stop!~s~");
        assert_eq!(say(&Want { named: false, ..all.clone() }), "Officer: ~HC_0x000000ab~Stop!~s~");
        assert_eq!(say(&Want { named: false, all: false, ..all }), "Officer: Stop!");
    }

    #[test]
    fn puts_what_is_spoken_above_what_it_means() {
        let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3::default());
        let line = |n, name, text| Want { above: Some("Hola.".into()), ..want(n, name, 9, text, t + 900 * MS) };
        s.set(vec![line(0, "Dolores", "Hello."), line(1, "", "")]);
        s.turn(t, &mut b);
        assert_eq!(b.texts(), ["Dolores: Hola.~n~Hello.", "Hola."]);
        s.grey = Some(Named { hash: 0x99, rgb: [0; 3] });
        s.renamed = true;
        s.turn(t + 20 * MS, &mut b);
        s.turn(t + 40 * MS, &mut b);
        assert_eq!(b.texts(), ["Dolores: ~HC_0x00000099~Hola.~s~~n~Hello.", "~HC_0x00000099~Hola.~s~"]);
    }

    #[test]
    fn tells_how_late_a_line_went_up() {
        let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3::default());
        let line = |n, ms: u32| Want { since: t + ms * MS, ..want(n, "", 0, "Hey.", t + 5000 * MS) };
        s.set(vec![line(0, 0), line(1, 30)]);
        s.turn(t + 25 * MS, &mut b);
        s.turn(t + 50 * MS, &mut b);
        assert_eq!(s.went_up, [((1, 0), 25), ((1, 1), 0)]);
        // One that the game doesn't take isn't up.
        (b.refuse, s.went_up) = (true, vec![]);
        s.set(vec![line(2, 60)]);
        s.turn(t + 100 * MS, &mut b);
        assert!(s.went_up.is_empty());
    }

    #[test]
    fn a_line_changes_along_with_the_names() {
        let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3::default());
        s.palette = vec![Named { hash: 0xabc0, rgb: [0; 3] }];
        let line = want(0, "Robyn", 0, "Hey.", t + 5000 * MS);
        s.set(vec![line.clone()]);
        s.turn(t, &mut b);
        assert_eq!(b.texts(), ["~HC_0x0000abc0~Robyn:~s~ Hey."]);
        s.set(vec![Want { color: None, ..line.clone() }]);
        s.renamed = true;
        s.turn(t + 1000 * MS, &mut b);
        assert_eq!(b.texts(), ["Robyn: Hey."]);
        assert_eq!(b.lines[0].2, 4400);
        s.set(vec![Want { name: None, ..line }]);
        s.renamed = true;
        s.turn(t + 1020 * MS, &mut b);
        s.turn(t + 1040 * MS, &mut b);
        assert_eq!((b.texts(), b.next), (vec!["Hey."], 3));
    }

    #[test]
    fn the_next_line_takes_the_place_of_the_last() {
        let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3::default());
        for (i, text) in ["One.", "Two.", "Three."].into_iter().enumerate() {
            let now = t + 1000 * MS * i as u32;
            s.set(vec![want(i as u32, "", 0, text, now + 1000 * MS)]);
            for k in 0..50 {
                s.turn(now + 20 * MS * k, &mut b);
                assert_eq!(b.texts(), [text]); // never two, never none
                assert!(s.game_lines(now + 20 * MS * k, b.handles().unwrap()).is_empty());
                b.pass(20);
            }
        }
        s.set(vec![]);
        s.turn(t + 3000 * MS, &mut b);
        assert!(b.texts().is_empty());
        assert_eq!(b.next, 3); // each line put up once
    }

    #[test]
    fn tells_our_lines_from_the_games() {
        for other_numbers in [false, true] {
            let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3 { other_numbers, ..Default::default() });
            let theirs = |s: &Stage, b: &Box3, ms: u32| s.game_lines(t + ms * MS, b.handles().unwrap());
            let early = b.add("Zach: Hey!", 10);
            assert_eq!(theirs(&s, &b, 0), [early]);
            b.pass(10);
            assert!(theirs(&s, &b, 0).is_empty());
            s.set(vec![want(0, "", 0, "Ours.", t + 5000 * MS)]);
            s.turn(t, &mut b);
            s.turn(t + 20 * MS, &mut b);
            assert!(theirs(&s, &b, 20).is_empty());
            let line = b.add("Zach: Get in!", 2000);
            let known = if other_numbers { 0 } else { line };
            assert_eq!(theirs(&s, &b, 40), [known]);
            s.set(vec![]);
            s.turn(t + 60 * MS, &mut b);
            assert_eq!(b.texts(), ["Zach: Get in!"]);
            // With numbers that aren't the box's it takes a second to be sure.
            assert_eq!(theirs(&s, &b, 80), vec![line; usize::from(!other_numbers)]);
            assert_eq!(theirs(&s, &b, 1100), [line]);
            b.lines.retain(|l| l.0 != line);
            assert!(theirs(&s, &b, 90).is_empty());
            assert_eq!(b.next, 3);
        }
    }

    #[test]
    fn never_pushes_a_line_of_the_games_out() {
        let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3::default());
        s.set(vec![want(0, "", 0, "Ours.", t + 5000 * MS)]);
        s.turn(t, &mut b);
        // They come in right after we have looked, and we have a new one.
        b.add("Zach: Get in!", 1000);
        b.add("Robyn: Wait!", 2000);
        s.set(vec![want(0, "", 0, "Ours.", t + 5000 * MS), want(1, "", 0, "Too.", t + 5000 * MS)]);
        s.turn(t + 20 * MS, &mut b);
        assert_eq!(b.texts(), ["Ours.", "Zach: Get in!", "Robyn: Wait!"]);
        // The place of our last one is good for the next.
        s.set(vec![want(1, "", 0, "Too.", t + 5000 * MS)]);
        s.turn(t + 40 * MS, &mut b);
        assert_eq!(b.texts(), ["Zach: Get in!", "Robyn: Wait!", "Too."]);
        s.set(vec![want(1, "", 0, "Too.", t + 5000 * MS), want(2, "", 0, "Three.", t + 5000 * MS)]);
        s.turn(t + 60 * MS, &mut b);
        assert_eq!(b.texts().len(), 3);
        b.pass(1000);
        s.turn(t + 1100 * MS, &mut b);
        assert_eq!(b.texts(), ["Robyn: Wait!", "Too.", "Three."]);
    }

    #[test]
    fn takes_a_line_of_the_games_down_to_show_it_itself() {
        let t = Instant::now();
        let (mut stage, mut screen) = (Stage::new(), Box3::default());
        screen.add("Turn that off.", 9000);
        screen.add("In Spanish: Hello.", 9000);
        stage.take = vec![102];
        stage.set(vec![want(1, "", 0, "Hello.", t + 900 * MS)]);
        stage.turn(t, &mut screen);
        assert_eq!(screen.texts(), ["Turn that off.", "Hello."]);
        stage.turn(t + 16 * MS, &mut screen);
        assert_eq!(stage.game_lines(t, screen.handles().unwrap()), [1]);
        assert!(stage.can_take());
        // If that doesn't work, the game's stays and we leave it alone.
        let (mut stage, mut screen) = (Stage::new(), Box3 { stubborn: true, ..Box3::default() });
        screen.add("In Spanish: Hello.", 9000);
        stage.take = vec![101];
        (0..TRIES).for_each(|n| stage.turn(t + n * MS, &mut screen));
        assert!(!stage.can_take());
    }

    #[test]
    fn puts_a_line_back_if_the_game_dropped_it_too_soon() {
        let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3::default());
        s.set(vec![want(0, "", 0, "Ours.", t + 1000 * MS)]);
        s.turn(t, &mut b);
        s.turn(t + 20 * MS, &mut b);
        // Paused and back: the radio is late, so the line still has 900 ms.
        b.pass(5000);
        s.set(vec![want(0, "", 0, "Ours.", t + 4900 * MS)]);
        s.turn(t + 4000 * MS, &mut b);
        assert_eq!(b.texts(), ["Ours."]);
        // With next to nothing left it stays gone.
        b.pass(5000);
        s.turn(t + 4500 * MS, &mut b);
        assert!(b.texts().is_empty());
    }

    #[test]
    fn a_refusal_waits_before_trying_again() {
        let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3 { refuse: true, ..Default::default() });
        s.set(vec![want(0, "", 0, "Ours.", t + 5000 * MS)]);
        (0..100).for_each(|i| s.turn(t + 10 * MS * i, &mut b));
        assert_eq!(s.refused, 4);
        b.refuse = false;
        s.turn(t + 1300 * MS, &mut b);
        assert_eq!((b.texts(), s.refused), (vec!["Ours."], 0));
    }

    #[test]
    fn leaves_the_box_to_the_game_once_the_window_takes_over() {
        let (t, mut s, mut b) = (Instant::now(), Stage::new(), Box3::default());
        s.set(vec![want(0, "", 0, "Ours.", t + 5000 * MS)]);
        s.turn(t, &mut b);
        s.window = true;
        s.turn(t + 20 * MS, &mut b);
        assert!(b.texts().is_empty());
        assert_eq!(s.wants().len(), 1);
    }
}
