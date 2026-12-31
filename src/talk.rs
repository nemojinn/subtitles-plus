//! What people say in the street and what comes over the police radio: how to
//! recognise each of those clips, who it belongs to and the text. There are a
//! million and a half of them, so nothing here gets a memory of its own; it all
//! stays the way it is in the files.

use std::sync::Arc;

use crate::clips::{BadFile, ID, PACKET_MS, STEP, plain, sound, words};

/// Line numbers go up to this.
const MOST: u32 = 1 << 20;
/// The police radio's packets are played slower than they were made for.
const RADIO_PACKET_MS: u32 = 30;
/// Tells the clips of the police radio from the rest.
pub const RADIO: u32 = 1 << 31;
/// Text that is longer than this doesn't fit on screen in one piece.
const FITS: usize = 104;
/// The lines of street.txt that come out of the speakers of buses, trains,
/// stations and other public places.
const ANNOUNCED: std::ops::RangeInclusive<u32> = 407_363..=407_577;
/// The next piece comes up this long before its first word, in ms.
const LEAD: u32 = 100;

/// Whose clip it is, as far as the files know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Anyone,
    Officer,
    /// The police, over the loudspeaker of a helicopter or a megaphone.
    Loudspeaker,
    /// The airport's, over an aircraft's radio.
    Tower,
    Jason,
    Lucia,
    /// The two with calls on the police radio: headquarters, and helicopters.
    Dispatch,
    Helicopter,
    /// An officer, and the crew of a helicopter, with something that they only
    /// ever say over the radio.
    Caller,
    Crew,
    /// Nobody in person: an announcement in a bus, a station, a hospital.
    Announcement,
}

impl Voice {
    /// Whether it's only ever heard over the police radio.
    pub fn on_radio(self) -> bool {
        self.calls() || matches!(self, Self::Caller | Self::Crew)
    }

    /// Whether nobody in the world says it.
    pub fn calls(self) -> bool {
        matches!(self, Self::Dispatch | Self::Helicopter)
    }
}

/// The contents of one `.bin` file and the `.txt` that goes with it.
#[derive(Clone, Default)]
pub struct Book {
    /// Per clip: its id, with the voice in the bits that ids don't need; its
    /// text; and its length in packets.
    clips: Arc<Vec<[u32; 3]>>,
    /// Sorted fingerprints and, side by side, where each belongs: clip index
    /// in the top 21 bits, packet / STEP in the rest.
    prints: Arc<Vec<u64>>,
    places: Arc<Vec<u32>>,
    text: Arc<String>,
    /// Where in `text` each line begins and ends, by its number.
    lines: Arc<Vec<(u32, u32)>>,
}

impl Book {
    /// `name` is that of the two files.
    pub fn read(name: &str, fingerprints: &[u8], text: String) -> Result<Self, BadFile> {
        let lines = read_text(name, &text)?;
        let damaged = || BadFile(format!("{name}.bin is damaged or from another version"));
        let body = sound(fingerprints, b"OVS2").ok_or_else(damaged)?;
        let words = |from: usize, n: usize| words(body, from, n).ok_or_else(damaged);
        let head = words(4, 2)?;
        let (n, total) = (head[0] as usize, head[1] as usize);
        let clips = words(12, n * 3)?.as_chunks().0.to_vec();
        let at = 12 + n * 12;
        let prints = body.get(at..at + total * 8).ok_or_else(damaged)?;
        let prints: Vec<_> = prints.as_chunks().0.iter().map(|&h| u64::from_le_bytes(h)).collect();
        let places = words(at + total * 8, total)?;
        if body.len() != at + total * 12
            || !prints.is_sorted_by(|a, b| a < b)
            || places.iter().any(|&p| (p >> 11) as usize >= n)
        {
            return Err(damaged());
        }
        let (clips, prints, places) = (Arc::new(clips), Arc::new(prints), Arc::new(places));
        Ok(Self { clips, prints, places, text: Arc::new(text), lines: Arc::new(lines) })
    }

    /// Puts the lines of a file in another language in the place of ours.
    /// What isn't in it stays the way it is.
    pub fn translate(&mut self, name: &str, text: &str) -> Result<(), BadFile> {
        let theirs = read_text(name, text)?;
        let start = self.text.len() as u32;
        for (ours, (from, to)) in Arc::make_mut(&mut self.lines).iter_mut().zip(theirs) {
            if from < to {
                *ours = (start + from, start + to);
            }
        }
        self.text = Arc::new(format!("{}{text}", self.text));
        Ok(())
    }

    pub fn clips(&self) -> usize {
        self.clips.len()
    }

    fn find(&self, print: u64) -> Option<(u32, u32)> {
        let i = self.prints.binary_search(&print).ok()?;
        Some((self.places[i] >> 11, (self.places[i] & 0x7FF) * STEP))
    }

    fn line(&self, number: u32) -> &str {
        let (from, to) = self.lines.get(number as usize).copied().unwrap_or_default();
        &self.text[from as usize..to as usize]
    }
}

#[derive(Clone, Default)]
pub struct Talk {
    /// `street.bin` and `street.txt`. A clip's text is the number of a line.
    pub street: Book,
    /// `police.bin` and `police.txt`. A clip's text is the numbers of two
    /// lines, how it begins and how it ends, with 16 bits for each.
    pub police: Book,
}

impl Talk {
    /// Clip index and number of the packet with this fingerprint.
    pub fn find(&self, print: u64) -> Option<(u32, u32)> {
        self.street.find(print).or_else(|| self.police.find(print).map(|(clip, n)| (RADIO | clip, n)))
    }

    fn clip(&self, clip: u32) -> [u32; 3] {
        let book = if clip & RADIO == 0 { &self.street } else { &self.police };
        book.clips[(clip & !RADIO) as usize]
    }

    pub fn packets(&self, clip: u32) -> u32 {
        self.clip(clip)[2]
    }

    /// How long this many of its packets last.
    pub fn after(clip: u32, packets: u32) -> u32 {
        packets.saturating_mul(if clip & RADIO == 0 { PACKET_MS } else { RADIO_PACKET_MS })
    }

    pub fn ms(&self, clip: u32) -> u32 {
        Self::after(clip, self.packets(clip))
    }

    /// The hash of its name, as far as the audio files keep it.
    pub fn id(&self, clip: u32) -> u32 {
        self.clip(clip)[0] & ID
    }

    pub fn voice(&self, clip: u32) -> Voice {
        match (self.clip(clip)[0] >> 29, clip & RADIO != 0) {
            (1, _) => Voice::Officer,
            (2, _) => Voice::Loudspeaker,
            (3, _) => Voice::Tower,
            (4, _) => Voice::Jason,
            (5, _) => Voice::Lucia,
            (6, true) => Voice::Dispatch,
            (7, true) => Voice::Helicopter,
            (6, false) => Voice::Caller,
            (7, false) => Voice::Crew,
            (0, false) if ANNOUNCED.contains(&self.clip(clip)[1]) => Voice::Announcement,
            _ => Voice::Anyone,
        }
    }

    /// Its text piece by piece, each with the time in ms that it starts at.
    /// There is none if somebody took the text out of the file.
    pub fn text(&self, clip: u32) -> Vec<(u32, String)> {
        let text = self.clip(clip)[1];
        let mut found: Vec<_> = if clip & RADIO == 0 {
            pieces(self.street.line(text)).map(|(at, text)| (at, plain(text))).collect()
        } else {
            let whole = [text & 0xFFFF, text >> 16].map(|half| self.police.line(half)).join(" ");
            let pieces = cut(whole.trim(), self.ms(clip)).into_iter();
            pieces.map(|(at, text)| (at.saturating_sub(LEAD), plain(text))).collect()
        };
        found.retain(|p| !p.1.is_empty());
        found
    }
}

/// "Hey.\t1200\tYou." is "Hey." at once and "You." after 1.2 s.
fn pieces(text: &str) -> impl Iterator<Item = (u32, &str)> {
    let mut parts = text.split('\t');
    let first = parts.next().map(|text| (0, text));
    let rest = std::iter::from_fn(move || Some((parts.next()?.trim().parse().unwrap_or(0), parts.next()?)));
    first.into_iter().chain(rest)
}

/// Text that takes this long to say, in pieces that fit. It is cut into equal
/// ones, or near there if that's where a sentence ends or a comma is.
fn cut(text: &str, ms: u32) -> Vec<(u32, &str)> {
    let length = text.chars().count();
    let pieces = length.div_ceil(FITS);
    let spaces = text.char_indices().enumerate().filter(|(_, (_, c))| *c == ' ').map(|(n, (at, _))| (n, at));
    let fits = |&(n, _): &(usize, usize)| pieces > 1 && n <= FITS && length - n - 1 <= (pieces - 1) * FITS;
    let off = |&(n, at): &(usize, usize)| {
        let sentence = text[at + 1..].starts_with(|c: char| !c.is_lowercase());
        let good = match text[..at].chars().last() {
            Some('.' | '?' | '!') if sentence => 40,
            Some(',' | ':' | ';') => 12,
            _ => 0,
        };
        n.abs_diff(length / pieces) as i32 - good
    };
    let Some((n, at)) = spaces.filter(fits).min_by_key(off) else {
        return if text.is_empty() { Vec::new() } else { vec![(0, text)] };
    };
    let then = (u64::from(ms) * n as u64 / length as u64) as u32;
    let rest = cut(&text[at + 1..], ms - then).into_iter().map(|(at, text)| (then + at, text));
    std::iter::once((0, &text[..at])).chain(rest).collect()
}

fn read_text(name: &str, input: &str) -> Result<Vec<(u32, u32)>, BadFile> {
    let mut found = Vec::new();
    let start = input.as_ptr() as usize;
    for (n, line) in input.trim_start_matches('\u{feff}').lines().enumerate() {
        let error = |why: &str| BadFile(format!("{name}.txt, line {}: {why}", n + 1));
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let (number, text) = line.split_once('\t').ok_or_else(|| error("expected a number, a tab and the text"))?;
        let number = number.trim().parse::<u32>().ok().filter(|&n| n < MOST);
        let number = number.ok_or_else(|| error("it doesn't begin with a number of ours"))? as usize;
        // Text and times take turns, and the times go up.
        let mut last = 0;
        let mut times = text.split('\t').skip(1).step_by(2).map(|t| t.trim().parse::<u32>());
        let up = times.all(|t| t.is_ok_and(|t| std::mem::replace(&mut last, t) < t));
        if text.split('\t').count().is_multiple_of(2) || !up {
            return Err(error("expected text, time in ms, text and so on, separated by tabs"));
        }
        if found.len() <= number {
            found.resize(number + 1, (0, 0));
        }
        let from = text.as_ptr() as usize - start;
        found[number] = (from as u32, (from + text.len()) as u32);
    }
    Ok(found)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::clips::fnv1a64;
    use crate::clips::tests::packet;

    /// Clips by number: id, voice, text, packets.
    fn prints(clips: &[(u32, u32, u32, u32, u32)]) -> Vec<u8> {
        let mut rows = Vec::new();
        let mut b = b"OVS2".to_vec();
        for (i, &(number, .., packets)) in (0u32..).zip(clips) {
            let steps = 0..packets.div_ceil(STEP).min(2);
            rows.extend(steps.map(|step| (fnv1a64(&packet(number, step * STEP)), i << 11 | step)));
        }
        rows.sort_unstable();
        b.extend((clips.len() as u32).to_le_bytes());
        b.extend((rows.len() as u32).to_le_bytes());
        for &(_, id, voice, text, packets) in clips {
            [voice << 29 | id, text, packets].iter().for_each(|w| b.extend(w.to_le_bytes()));
        }
        rows.iter().for_each(|r| b.extend(r.0.to_le_bytes()));
        rows.iter().for_each(|r| b.extend(r.1.to_le_bytes()));
        let sum = fnv1a64(&b);
        b.extend(sum.to_le_bytes());
        b
    }

    pub(crate) fn book(clips: &[(u32, u32, u32, u32, u32)], text: &str) -> Book {
        Book::read("some", &prints(clips), text.into()).unwrap()
    }

    fn lines(book: &Book) -> usize {
        book.lines.iter().filter(|(from, to)| from < to).count()
    }

    /// The index that the clips of the police radio have.
    pub(crate) const fn radio(clip: u32) -> u32 {
        RADIO | clip
    }

    const TEXT: &str = "# note\n1\tHey, watch it!\n7\tWell.\t1500\tI never liked this town.\n\n8\t\t900\tMove!\n";

    #[test]
    fn reads_both_files() {
        let clips = [(70, 0x123, 0, 1, 50), (71, 0x1FFF_FFFF, 5, 7, 200), (72, 5, 6, 8, 9), (73, 6, 7, 9, 80)];
        for text in [TEXT.to_owned(), format!("\u{feff}{}", TEXT.replace('\n', "\r\n"))] {
            let talk = Talk { street: book(&clips, &text), ..Talk::default() };
            let find = |clip, n| talk.find(fnv1a64(&packet(clip, n)));
            assert_eq!((find(71, 0), find(71, 10), find(71, 20)), (Some((1, 0)), Some((1, 10)), None));
            assert_eq!((talk.id(1), talk.voice(1), talk.ms(1)), (0x1FFF_FFFF, Voice::Lucia, 4000));
            assert_eq!((talk.voice(0), talk.voice(2), talk.voice(3)), (Voice::Anyone, Voice::Caller, Voice::Crew));
            let text = |clip| talk.text(clip);
            assert_eq!(text(0), [(0, "Hey, watch it!".into())]);
            assert_eq!(text(1), [(0, "Well.".into()), (1500, "I never liked this town.".into())]);
            assert_eq!(text(2), [(900, "Move!".into())]);
            assert!(text(3).is_empty()); // there is no text 9
            assert_eq!((talk.street.clips(), lines(&talk.street), talk.police.clips()), (4, 3, 0));
        }
    }

    #[test]
    fn puts_the_halves_of_a_call_together() {
        let halves = "1\tCopy, 5-2-9.\n2\tHe's near\n3\tthe Farm.\n4\t10-4.\n";
        let calls =
            [(80, 9, 6, 3 << 16 | 2, 100), (81, 10, 7, 4, 40), (82, 11, 6, 2 << 16 | 1, 50), (83, 12, 6, 9, 50)];
        let talk = Talk { street: book(&[(70, 9, 0, 1, 50)], "1\tHey.\n"), police: book(&calls, halves) };
        let find = |clip, n| talk.find(fnv1a64(&packet(clip, n))).unwrap();
        assert_eq!((find(70, 0), find(80, 10)), ((0, 0), (radio(0), 10)));
        let said = |i| talk.text(radio(i)).into_iter().map(|t| t.1).collect::<Vec<_>>();
        assert_eq!((said(0), said(1)), (vec!["He's near the Farm.".into()], vec!["10-4.".into()]));
        assert_eq!((said(2), said(3).len()), (vec!["Copy, 5-2-9. He's near".into()], 0));
        assert_eq!((talk.voice(radio(0)), talk.voice(radio(1))), (Voice::Dispatch, Voice::Helicopter));
        // 30 ms each.
        assert_eq!((talk.id(radio(1)), talk.ms(radio(1)), talk.ms(0)), (10, 1200, 1000));
        assert_eq!((Talk::after(radio(1), 10), Talk::after(0, 10)), (300, 200));
    }

    #[test]
    fn cuts_long_text_where_it_reads_well() {
        assert_eq!((cut("", 900), cut("Hey.", 900)), (vec![], vec![(0, "Hey.")]));
        let (a, b) = ("We are getting reports of a hit and run near the Dock Coal Co. on NW 8th St. in", "Vice City.");
        let short = format!("{a} {b}");
        assert_eq!(cut(&short, 900), [(0, &short[..])]);
        // After a sentence, and not at the "St." or "Co." that look like the end of one.
        let (a, b) = (
            "All available units, report to Bayview Apartments near Cooper Co. on NW 20th St. in Vice City.",
            "We're receiving reports of gunfire.",
        );
        let long = format!("{a} {b}");
        assert_eq!(cut(&long, 13_000), [(0, a), (13_000 * a.len() as u32 / long.len() as u32, b)]);
        // At a comma, or just at a word.
        let (a, b) = (
            "and so on and on and on and on and on and on and on and on,",
            "and on and on and on and on and on and on",
        );
        assert_eq!(
            cut(&format!("{a} {b} and on"), 5000).iter().map(|p| p.1).collect::<Vec<_>>(),
            [a, "and on and on and on and on and on and on and on"]
        );
        let words = "suspect ".repeat(50);
        let pieces = cut(words.trim(), 40_000);
        assert_eq!((pieces.len(), pieces.iter().map(|p| p.1.len()).max()), (4, Some(103)));
        assert!(pieces.is_sorted_by(|a, b| a.0 + 9000 < b.0));
        // Nothing to cut at.
        let noise = "a".repeat(150);
        assert_eq!(cut(&noise, 1000), [(0, &noise[..])]);
    }

    #[test]
    fn says_what_is_wrong() {
        let prints = prints(&[(70, 1, 0, 1, 50)]);
        let bad = |from: &str, to: &str| Book::read("street", &prints, TEXT.replace(from, to)).err().unwrap().0;
        assert_eq!(bad("1\tHey", "1 Hey"), "street.txt, line 2: expected a number, a tab and the text");
        assert_eq!(bad("7\t", "seven\t"), "street.txt, line 3: it doesn't begin with a number of ours");
        let odd = "street.txt, line 3: expected text, time in ms, text and so on, separated by tabs";
        for (from, to) in [("1500\t", "1500 "), ("1500", "soon"), ("town.", "town.\t900\tNo.")] {
            assert_eq!(bad(from, to), odd);
        }
        let mut cut = prints.clone();
        cut[20] ^= 1;
        let error = Book::read("police", &cut, TEXT.into()).err().unwrap().0;
        assert_eq!(error, "police.bin is damaged or from another version");
    }

    /// The files that ship with the mod.
    #[test]
    fn shipped_files_load() {
        let shipped = |name: &str| {
            let text = String::from_utf8(crate::shipped(&format!("{name}.txt"))).unwrap();
            Book::read(name, &crate::shipped(&format!("{name}.bin")), text).unwrap()
        };
        let talk = Talk { street: shipped("street"), police: shipped("police") };
        let (street, police) = (&talk.street, &talk.police);
        assert!(street.clips() > 500_000 && lines(street) > 400_000 && street.prints.len() > 1_000_000);
        assert!(police.clips() > 1_000_000 && lines(police) > 50_000 && police.prints.len() > 2_000_000);
        let mut callers = 0;
        for clip in (0..street.clips() as u32).chain((0..police.clips() as u32).map(radio)) {
            let text = talk.text(clip);
            assert!(!text.is_empty() && talk.packets(clip) > 0, "clip {clip}");
            assert_eq!(talk.voice(clip).calls(), clip & RADIO != 0);
            callers += usize::from(talk.voice(clip).on_radio() && clip & RADIO == 0);
            for (start, text) in text {
                assert!(start < talk.ms(clip) && text.chars().count() <= FITS, "{text}");
                assert!(crate::clips::plain(&text) == text, "{text}");
            }
        }
        assert!(callers > 10_000);
    }
}
