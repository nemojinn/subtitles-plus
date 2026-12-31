//! Follows every stream the game decodes and knows which clip it is and how far
//! along. Runs on the game's audio threads, so it only looks.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::clips::{Library, STEP, fnv1a64};
use crate::talk::Talk;

/// A stream without packets for this long has stopped (or the game paused).
pub const IDLE: Duration = Duration::from_millis(1500);
const FORGET: Duration = Duration::from_secs(60);
/// Fingerprints in a row that may fail before a clip is given up.
const MISSES: u8 = 2;
/// Opus doesn't make longer packets out of one frame.
const LONGEST: usize = 1276;
/// A clip that stops with this many packets to go was over anyway.
const TAIL: u32 = 10;
/// Nobody picks up the news while the mod is stuck.
const MOST_NEWS: usize = 500;

/// An audio connection and the number of a stream on it.
pub type Key = (usize, u32);

/// One stream playing a known clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heard {
    /// Index into the library's clips.
    pub clip: u32,
    pub packet: u32,
    pub last: Instant,
}

/// Somebody in the street or on the police radio began to say something, or was
/// cut short. The end of a clip is no news.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct News {
    pub stream: Key,
    /// When that was. A clip began when its first packet came.
    pub at: Instant,
    /// Index into the talk's clips.
    pub begins: Option<u32>,
    /// What was on this stream before wasn't over. The game decodes some sounds
    /// long before they're heard, so without this they play on.
    pub cuts: bool,
}

#[derive(Default)]
struct Stream {
    heard: Option<Heard>,
    misses: u8,
    seen: Option<Instant>,
    /// What somebody says on it that isn't on the radio in a car, and the
    /// packet that is at.
    talk: Option<(u32, u32)>,
}

pub struct Ears {
    pub library: Library,
    pub talk: Talk,
    streams: Mutex<HashMap<Key, Stream>>,
    news: Mutex<Vec<News>>,
    /// Packets by their first byte, which says how the sound is encoded.
    formats: [AtomicU32; 256],
}

impl Stream {
    /// Moves on by one packet. True when that packet has to be looked up.
    fn packet(&mut self, library: &Library, talk: &Talk, now: Instant) -> bool {
        self.seen = Some(now);
        self.talk = self.talk.map(|(clip, n)| (clip, n + 1)).filter(|&(clip, n)| n < talk.packets(clip));
        let Some(h) = &mut self.heard else {
            return true;
        };
        h.packet += 1;
        h.last = now;
        let over = h.packet >= library.clips[h.clip as usize].packets;
        let check = library.has_print(h.clip, h.packet);
        self.misses += u8::from(check);
        if over || self.misses > MISSES {
            self.heard = None;
        }
        // Otherwise there is nothing to compare it with, and no doubt so far.
        over || self.misses > 0
    }

    /// The packet we expected, or the start of something else.
    fn found(&mut self, (clip, packet): (u32, u32), now: Instant) {
        self.misses = 0;
        self.heard = Some(Heard { clip, packet, last: now });
        self.talk = None;
    }

    /// The same for what is in `Talk`. If it's the start, this says whether it
    /// cuts something else short.
    fn talks(&mut self, talk: &Talk, (clip, packet): (u32, u32)) -> Option<bool> {
        let before = self.talk.replace((clip, packet));
        let starts = before.is_none_or(|(old, n)| old != clip || n > packet);
        starts.then(|| before.is_some_and(|before| unfinished(talk, before)))
    }
}

/// Whether there's more to come of a clip at this packet.
fn unfinished(talk: &Talk, (clip, n): (u32, u32)) -> bool {
    n + TAIL < talk.packets(clip)
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|e| e.into_inner())
}

impl Ears {
    pub fn new(library: Library, talk: Talk) -> Self {
        let formats = [const { AtomicU32::new(0) }; 256];
        Self { library, talk, streams: Mutex::default(), news: Mutex::default(), formats }
    }

    fn streams(&self) -> MutexGuard<'_, HashMap<Key, Stream>> {
        lock(&self.streams)
    }

    fn tell(&self, news: News) {
        let mut all = lock(&self.news);
        if all.len() < MOST_NEWS {
            all.push(news);
        }
    }

    /// The game hands `packet` to the decoder of `stream`.
    pub fn packet(&self, connection: usize, stream: u32, packet: &[u8]) {
        // The first byte tells most sounds of the game from its radio, but not
        // safely: talk and music come in stereo, the DJs in mono. So every
        // packet is looked up, which takes less than a microsecond.
        let Some(&format) = packet.first().filter(|_| packet.len() <= LONGEST) else {
            return;
        };
        self.formats[usize::from(format)].fetch_add(1, Ordering::Relaxed);
        let (key, now) = ((connection, stream), Instant::now());
        if !self.streams().entry(key).or_default().packet(&self.library, &self.talk, now) {
            return;
        }
        let print = fnv1a64(packet);
        if let Some(place) = self.library.find(print) {
            self.streams().entry(key).or_default().found(place, now);
        } else if let Some((clip, n)) = self.talk.find(print)
            && let Some(cuts) = self.streams().entry(key).or_default().talks(&self.talk, (clip, n))
        {
            let since = Duration::from_millis(Talk::after(clip, n).into());
            self.tell(News { stream: key, at: now.checked_sub(since).unwrap_or(now), begins: Some(clip), cuts });
        }
    }

    /// The decoder was reset, stopped or given to another sound.
    pub fn reset(&self, connection: usize, stream: u32) {
        let key = (connection, stream);
        let was = self.streams().remove(&key).and_then(|s| s.talk);
        if was.is_some_and(|was| unfinished(&self.talk, was)) {
            self.tell(News { stream: key, at: Instant::now(), begins: None, cuts: true });
        }
    }

    /// What happened since the last time.
    pub fn news(&self) -> Vec<News> {
        std::mem::take(&mut *lock(&self.news))
    }

    pub fn has_news(&self) -> bool {
        !lock(&self.news).is_empty()
    }

    /// Clips playing right now, on any radio in the world.
    pub fn heard(&self, now: Instant) -> Vec<Heard> {
        let mut all = self.streams();
        all.retain(|_, s| s.seen.is_some_and(|t| now.saturating_duration_since(t) < FORGET));
        all.values().filter_map(|s| s.heard).filter(|h| now.saturating_duration_since(h.last) <= IDLE).collect()
    }

    /// First bytes seen so far and how often, the most common ones first.
    pub fn formats(&self) -> Vec<(u8, u32)> {
        let count = |(i, n): (usize, &AtomicU32)| (i as u8, n.load(Ordering::Relaxed));
        let mut all: Vec<_> = self.formats.iter().enumerate().map(count).filter(|f| f.1 > 0).collect();
        all.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        all
    }
}

const _: () = assert!(STEP == 10);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clips::tests::{fingerprints, packet};
    use crate::talk::tests::{book, radio};

    fn ears() -> Ears {
        let text = "@7\ttalk\tradio_wktt\t600\t\t\tA\n0\t900\t\tHi.\n@8\ttalk\tradio_wktt\t300\t\t\tB\n0\t900\t\tHo.\n";
        let library = Library::read(&fingerprints(&[(7, 600), (8, 300)]), text).unwrap();
        let street = book(&[(70, 1, 0, 1, 50), (71, 2, 0, 1, 30)], "1\tHey.\n");
        Ears::new(library, Talk { street, police: book(&[(80, 3, 6, 1, 40)], "1\t10-4.\n") })
    }
    fn now(e: &Ears) -> Option<(u32, u32)> {
        e.heard(Instant::now()).first().map(|h| (h.clip, h.packet))
    }

    #[test]
    fn locks_on_within_ten_packets_and_counts() {
        let e = ears();
        (213..220).for_each(|n| e.packet(1, 4, &packet(7, n)));
        assert_eq!(now(&e), None);
        (220..247).for_each(|n| e.packet(1, 4, &packet(7, n)));
        assert_eq!(now(&e), Some((0, 246)));
        // The same stream number on another connection is another stream.
        e.packet(2, 4, &packet(8, 50));
        assert_eq!(e.heard(Instant::now()).len(), 2);
    }

    #[test]
    fn gives_up_and_moves_on() {
        let e = ears();
        (0..15).for_each(|n| e.packet(1, 1, &packet(7, n)));
        assert_eq!(now(&e), Some((0, 14)));
        // Another clip without a reset: the check at 20 fails, and the next
        // fingerprint of the new clip locks on to it.
        (103..112).for_each(|n| e.packet(1, 1, &packet(8, n)));
        assert_eq!(now(&e), Some((1, 111)));
        // Something unknown: two checks may fail, the third ends it.
        (112..140).for_each(|_| e.packet(1, 1, &[0xfc, 1, 2]));
        assert_eq!(now(&e), Some((1, 139)));
        e.packet(1, 1, &[0xfc, 1, 2]);
        assert_eq!(now(&e), None);
        (150..155).for_each(|n| e.packet(1, 1, &packet(8, n)));
        assert_eq!(now(&e), Some((1, 154)));
        e.reset(1, 1);
        assert_eq!(now(&e), None);
        // The last packet of a clip ends it.
        (590..600).for_each(|n| e.packet(1, 1, &packet(7, n)));
        assert_eq!(now(&e), Some((0, 599)));
        e.packet(1, 1, &[0xfc, 1, 2]);
        assert_eq!(now(&e), None);
    }

    #[test]
    fn a_damaged_packet_is_no_reason_to_stop() {
        let e = ears();
        (0..20).for_each(|n| e.packet(1, 1, &packet(7, n)));
        e.packet(1, 1, &[0xfc, 1, 2]);
        (21..40).for_each(|n| e.packet(1, 1, &packet(7, n)));
        assert_eq!((now(&e), e.streams()[&(1, 1)].misses), (Some((0, 39)), 0));
        // Not even at two checks in a row, if the third is right.
        for n in 40..61 {
            e.packet(1, 1, &if n % 20 == 0 && n < 60 || n == 50 { vec![0xfc, 1, 2] } else { packet(7, n) });
        }
        assert_eq!((now(&e), e.streams()[&(1, 1)].misses), (Some((0, 60)), 0));
    }

    #[test]
    fn mono_or_stereo() {
        let e = ears();
        (20..25).for_each(|n| e.packet(1, 1, &packet(7, n)));
        assert_eq!(now(&e), Some((0, 24)));
        e.reset(1, 1);
        // The DJs. The mod before this one, and 1.0, never heard them.
        (20..28).for_each(|n| e.packet(1, 1, &packet(8, n)));
        assert_eq!(now(&e), Some((1, 27)));
        assert_eq!(e.formats(), [(0xf8, 8), (0xfc, 5)]);
    }

    #[test]
    fn hears_who_begins_and_who_is_cut_short() {
        let e = ears();
        let said = |e: &Ears| e.news().iter().map(|n| (n.stream.1, n.begins)).collect::<Vec<_>>();
        (0..50).for_each(|n| e.packet(1, 1, &packet(70, n)));
        assert_eq!(said(&e), [(1, Some(0))]); // once, though it has two fingerprints
        e.reset(1, 1);
        assert_eq!(said(&e), []);
        // The next one, on the same stream and without a reset; somebody hits them.
        (0..12).for_each(|n| e.packet(1, 1, &packet(71, n)));
        e.reset(1, 1);
        assert_eq!(said(&e), [(1, Some(1)), (1, None)]);
        // Right after its last packets, that is no news.
        (0..25).for_each(|n| e.packet(1, 1, &packet(71, n)));
        e.reset(1, 1);
        assert_eq!(said(&e), [(1, Some(1))]);
        // The same words again, and two at a time.
        for _ in 0..2 {
            (0..15).for_each(|n| e.packet(1, 2, &packet(70, n)));
        }
        (0..15).for_each(|n| e.packet(1, 3, &packet(70, n)));
        assert_eq!(said(&e), [(2, Some(0)), (2, Some(0)), (3, Some(0))]);
        // Whether one that is followed by another was over by then.
        for (heard, cuts) in [(15, true), (50, false)] {
            (0..heard).for_each(|n| e.packet(1, 6, &packet(70, n)));
            (0..15).for_each(|n| e.packet(1, 6, &packet(71, n)));
            assert_eq!(e.news().iter().map(|n| n.cuts).collect::<Vec<_>>(), [false, cuts]);
            e.reset(1, 6);
            e.news();
        }
        // When we miss the start, the time still counts from there.
        let before = Instant::now();
        (8..12).for_each(|n| e.packet(1, 4, &packet(71, n)));
        let news = e.news();
        assert!(news.len() == 1 && news[0].at < before);
        // On the police radio, ten packets are 300 ms.
        (10..12).for_each(|n| e.packet(1, 5, &packet(80, n)));
        let (news, after) = (e.news(), Instant::now());
        assert_eq!((news.len(), news[0].begins), (1, Some(radio(0))));
        let since = |t: Instant| t.duration_since(news[0].at).as_millis();
        assert!(since(before) <= 300 && since(after) >= 300);
        // It never gets in the way of the radio.
        (0..12).for_each(|n| e.packet(1, 1, &packet(7, n)));
        assert_eq!((now(&e), said(&e).len()), (Some((0, 11)), 0));
        (0..2000).for_each(|n| e.packet(1, n, &packet(70, 0)));
        assert_eq!(e.news().len(), MOST_NEWS);
    }

    #[test]
    fn other_sounds_are_nothing() {
        let e = ears();
        e.packet(1, 1, &[0x7c, 1, 2, 3]);
        e.packet(1, 1, &[0; 5000]);
        e.packet(1, 1, &[]);
        assert_eq!((now(&e), e.formats()), (None, vec![(0x7c, 1)]));
    }
}
