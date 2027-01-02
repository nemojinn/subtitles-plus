//! The data files: how to recognise a clip of the radio or a video, and what is
//! said in it.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// Milliseconds in one packet of the radio's Opus streams.
pub const PACKET_MS: u32 = 20;
/// The game's audio files keep this much of a name's hash.
pub const ID: u32 = 0x1FFF_FFFF;
/// One packet in this many has a fingerprint.
pub const STEP: u32 = 10;
/// Frames per second of all the game's videos.
const FRAMES: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Podcast,
    Talk,
    Show,
    Banter,
    Mix,
    Ident,
    News,
    Advert,
    /// A video on a TV or another screen in the world.
    Tv,
    /// A video on the player's phone.
    Phone,
}

impl Kind {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "podcast" => Self::Podcast,
            "talk" => Self::Talk,
            "show" => Self::Show,
            "banter" => Self::Banter,
            "mix" => Self::Mix,
            "ident" => Self::Ident,
            "news" => Self::News,
            "advert" => Self::Advert,
            "tv" => Self::Tv,
            "phone" => Self::Phone,
            _ => return None,
        })
    }

    pub fn is_video(self) -> bool {
        matches!(self, Self::Tv | Self::Phone)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub start: u32,
    pub end: u32,
    /// Index into the clip's cast.
    pub who: Option<u8>,
    pub text: String,
    /// The words themselves, if they aren't in the language of the rest and
    /// the text is what they mean.
    pub spoken: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Clip {
    /// Our own number for it; for a video, the hash of its path.
    pub number: u32,
    pub kind: Kind,
    /// Name hashes of the stations that play it; empty when any can.
    pub stations: Vec<u32>,
    pub packets: u32,
    /// Hashes the game's own files use for this clip.
    pub ids: Vec<u32>,
    pub cast: Vec<(String, u8)>,
    pub title: String,
    pub lines: Vec<Line>,
}

impl Clip {
    pub fn seconds(&self) -> f64 {
        f64::from(self.packets) * f64::from(PACKET_MS) / 1000.0
    }

    /// What to call whoever talks when no line says who it is, if the clip is
    /// of a sort that speaks for itself.
    pub fn label(&self) -> Option<&'static str> {
        match self.kind {
            Kind::News => Some("News"),
            Kind::Advert => Some("Ad"),
            Kind::Ident => Some("Jingle"),
            // The titles of ours say what a video is.
            Kind::Tv | Kind::Phone => {
                let mut words = self.title.split(|c: char| !c.is_alphanumeric());
                let news = ["Weazel News", "Megamundo News"].iter().any(|show| self.title.starts_with(show));
                if news { Some("News") } else { words.any(|word| word == "ad").then_some("Ad") }
            }
            _ => None,
        }
    }

    /// Lines to have on screen at `ms`, oldest first.
    pub fn at(&self, ms: u32) -> impl Iterator<Item = (usize, &Line)> {
        let until = self.lines.partition_point(|l| l.start <= ms);
        // No line lasts longer than this, so older ones can't still be up.
        let from = self.lines[..until].partition_point(|l| l.start + 60_000 <= ms);
        (from..until).map(|i| (i, &self.lines[i])).filter(move |(_, l)| ms < l.end)
    }
}

/// How to know a video of the game's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Video {
    /// Index into the library's clips.
    pub clip: u32,
    pub frames: u32,
    /// Width and height, if no other video has the same ones and is as long.
    pub size: Option<(u32, u32)>,
    /// The archive it's in, if others have the same size but aren't in there.
    pub archive: Option<String>,
}

/// Jenkins one-at-a-time over the lowercase name: the game's hash for names.
pub fn joaat(name: &str) -> u32 {
    joaat_end(joaat_on(0, name.as_bytes()))
}

/// The hash of a name's beginning, taken further by what comes next.
pub fn joaat_on(start: u32, name: &[u8]) -> u32 {
    name.iter().fold(start, |h, b| {
        let h = h.wrapping_add(u32::from(b.to_ascii_lowercase()));
        let h = h.wrapping_add(h << 10);
        h ^ h >> 6
    })
}

pub fn joaat_end(h: u32) -> u32 {
    let h = h.wrapping_add(h << 3);
    let h = h ^ h >> 11;
    h.wrapping_add(h << 15)
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

#[derive(Debug, PartialEq, Eq)]
pub struct BadFile(pub String);

impl fmt::Display for BadFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone)]
pub struct Library {
    /// Those of the radio, then the videos.
    pub clips: Vec<Clip>,
    pub videos: Vec<Video>,
    /// Every station name in the subtitle file, by hash.
    pub stations: Vec<(u32, String)>,
    /// Sorted fingerprints and, side by side, where each belongs:
    /// clip index in the top 16 bits, packet / STEP in the rest.
    prints: Arc<Vec<u64>>,
    places: Arc<Vec<u32>>,
    /// Per clip, one bit for each packet / STEP that has a fingerprint.
    known: Arc<Vec<Vec<u64>>>,
}

impl Library {
    pub fn read(fingerprints: &[u8], subtitles: &str) -> Result<Self, BadFile> {
        let (clips, stations) = read_subtitles(subtitles)?;
        let damaged = || BadFile("fingerprints.bin is damaged or from another version".into());
        let body = sound(fingerprints, b"OVH2").ok_or_else(damaged)?;
        let words = |from: usize, n: usize| words(body, from, n).ok_or_else(damaged);
        let head = words(4, 2)?;
        let (n, total) = (head[0] as usize, head[1] as usize);
        let index = words(12, n * 2)?;
        let by_number: HashMap<u32, usize> = (0..n).map(|at| (index[at * 2], at)).collect();
        // Subtitles may leave clips out (a partial translation), not add any.
        let mut slot = vec![None; n];
        for (i, c) in clips.iter().enumerate() {
            match by_number.get(&c.number) {
                Some(&at) if index[at * 2 + 1] == c.packets => slot[at] = Some(i as u32),
                _ => {
                    return Err(BadFile(format!("subtitles.txt: clip @{} doesn't match fingerprints.bin", c.number)));
                }
            }
        }
        let at = 12 + n * 8;
        let hashes = body.get(at..at + total * 8).ok_or_else(damaged)?;
        let places = words(at + total * 8, total)?;
        if body.len() != at + total * 12 {
            return Err(damaged());
        }
        let mut known: Vec<_> = clips.iter().map(|c| vec![0; (c.packets / STEP / 64 + 1) as usize]).collect();
        let (mut ours, mut whose) = (Vec::with_capacity(total), Vec::with_capacity(total));
        for (h, place) in hashes.as_chunks().0.iter().zip(places) {
            let h = u64::from_le_bytes(*h);
            let (clip, step) = (place >> 16, place & 0xFFFF);
            if ours.last().is_some_and(|&last| last >= h) {
                return Err(damaged());
            }
            if let Some(clip) = *slot.get(clip as usize).ok_or_else(damaged)? {
                let bits: &mut Vec<u64> = &mut known[clip as usize];
                *bits.get_mut((step / 64) as usize).ok_or_else(damaged)? |= 1 << (step % 64);
                ours.push(h);
                whose.push(clip << 16 | step);
            }
        }
        let (prints, places, known) = (Arc::new(ours), Arc::new(whose), Arc::new(known));
        Ok(Self { clips, videos: Vec::new(), stations, prints, places, known })
    }

    /// Puts the lines of a file in another language in the place of ours, for
    /// the radio or for videos. Clips that aren't in it keep theirs.
    pub fn translate(&mut self, input: &str, videos: bool) -> Result<(), BadFile> {
        let clips = if videos { read_videos(input)?.0 } else { read_subtitles(input)?.0 };
        let ours = self.clips.iter_mut().filter(|c| c.kind.is_video() == videos);
        let mut ours: HashMap<u32, &mut Clip> = ours.map(|c| (c.number, c)).collect();
        let mut strange = 0;
        for clip in clips {
            match ours.get_mut(&clip.number) {
                Some(our) if our.packets == clip.packets => {
                    if !clip.lines.is_empty() {
                        let mut clip = clip;
                        for line in &mut clip.lines {
                            let same = our.lines.iter_mut().find(|l| l.start == line.start && l.spoken.is_some());
                            line.spoken = same.and_then(|l| l.spoken.take());
                        }
                        (our.cast, our.lines) = (clip.cast, clip.lines);
                    }
                }
                _ => strange += 1,
            }
        }
        if strange > 0 {
            let file = if videos { "tv.txt" } else { "subtitles.txt" };
            return Err(BadFile(format!("{file} has {strange} clips that aren't ours; those are left out")));
        }
        Ok(())
    }

    /// Adds the videos, from `tv.txt`. If something is wrong with the file, none of them.
    pub fn add_videos(&mut self, input: &str) -> Result<(), BadFile> {
        let (clips, mut videos) = read_videos(input)?;
        for video in &mut videos {
            video.clip += self.clips.len() as u32;
        }
        self.clips.extend(clips);
        self.videos = videos;
        Ok(())
    }

    /// Adds what is said in Spanish, from `spoken.txt`. Lines that aren't ours
    /// are left out.
    pub fn add_spoken(&mut self, input: &str) -> Result<(), BadFile> {
        let mut ours: HashMap<(bool, u32), &mut Clip> =
            self.clips.iter_mut().map(|c| ((c.kind.is_video(), c.number), c)).collect();
        let (mut now, mut strange) = (None, 0);
        for raw in input.trim_start_matches('\u{feff}').lines() {
            if raw.trim().is_empty() || raw.starts_with('#') {
                continue;
            }
            if let Some(head) = raw.strip_prefix('@') {
                let (number, kind) = head.split_once('\t').unwrap_or((head, "radio"));
                let video = kind.trim() == "video";
                now =
                    u32::from_str_radix(number.trim(), if video { 16 } else { 10 }).ok().map(|number| (video, number));
                continue;
            }
            let line = raw.split_once('\t').and_then(|(start, text)| {
                let start: u32 = start.trim().parse().ok()?;
                let line = ours.get_mut(&now?)?.lines.iter_mut().find(|l| l.start == start)?;
                line.spoken = Some(plain(text)).filter(|text| !text.is_empty());
                Some(())
            });
            strange += u32::from(line.is_none());
        }
        match strange {
            0 => Ok(()),
            _ => Err(BadFile(format!("spoken.txt has {strange} lines that aren't ours; those are left out"))),
        }
    }

    /// The clip of the video at this path, or else of the only one with these
    /// frames, width and height; and whether it was the path that told.
    pub fn video(&self, path: &str, shape: Option<[u32; 3]>) -> Option<(u32, bool)> {
        // The path may start with a device and end without ".bk2".
        let path = path.to_ascii_lowercase().replace('\\', "/");
        let archive = path.split_once(':').map(|(archive, _)| archive);
        let path = path.rsplit(':').next().unwrap_or_default().trim_start_matches('/').trim_end_matches(".bk2");
        let names = [joaat(&format!("{path}.bk2")), joaat(&format!("movies/{path}.bk2"))];
        let at = |v: &&Video| names.contains(&self.clips[v.clip as usize].number);
        let like = |v: &&Video| {
            shape.is_some_and(|[f, w, h]| v.frames == f && v.size == Some((w, h)))
                && (v.archive.is_none() || v.archive.as_deref() == archive)
        };
        let found = |v: Option<&Video>, by_path| v.map(|v| (v.clip, by_path));
        found(self.videos.iter().find(at), true).or_else(|| found(self.videos.iter().find(like), false))
    }

    pub fn fingerprints(&self) -> usize {
        self.prints.len()
    }

    /// Clip index and number of the packet with this fingerprint.
    pub fn find(&self, print: u64) -> Option<(u32, u32)> {
        let i = self.prints.binary_search(&print).ok()?;
        Some((self.places[i] >> 16, (self.places[i] & 0xFFFF) * STEP))
    }

    pub fn has_print(&self, clip: u32, packet: u32) -> bool {
        let step = packet / STEP;
        packet.is_multiple_of(STEP)
            && self.known[clip as usize].get((step / 64) as usize).is_some_and(|w| w >> (step % 64) & 1 != 0)
    }
}

/// What is in a file of fingerprints, if it is one of this kind and in one piece.
pub fn sound<'a>(file: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    let (body, sum) = file.split_last_chunk()?;
    (body.starts_with(kind) && fnv1a64(body) == u64::from_le_bytes(*sum)).then_some(body)
}

/// `n` numbers of such a file, starting at byte `from`.
pub fn words(body: &[u8], from: usize, n: usize) -> Option<Vec<u32>> {
    let bytes = body.get(from..from.checked_add(n.checked_mul(4)?)?)?;
    Some(bytes.as_chunks().0.iter().map(|&c| u32::from_le_bytes(c)).collect())
}

type Stations = Vec<(u32, String)>;

/// "Robyn=0;Alex=1": the speakers and the number of each one's color.
fn cast(column: &str) -> Vec<(String, u8)> {
    let one = |one: &str| {
        let (name, color) = one.rsplit_once('=')?;
        Some((plain(name), color.trim().parse().ok()?))
    };
    column.split(';').filter_map(one).collect()
}

fn read_subtitles(input: &str) -> Result<(Vec<Clip>, Stations), BadFile> {
    let mut stations: Stations = Vec::new();
    let clips = read_clips(input, "subtitles.txt", |f| {
        let mut next = || f.next().map(str::trim);
        let number = next().and_then(|n| n.parse().ok()).ok_or("the clip number isn't a number")?;
        let (kind, on, packets, ids, who) = (next(), next(), next(), next(), next());
        let kind = kind.and_then(Kind::parse).filter(|k| !k.is_video()).ok_or("unknown kind of clip")?;
        let packets =
            packets.and_then(|p| p.parse().ok()).filter(|&p| p > 0).ok_or("the clip's length isn't a number")?;
        let mut hashes = Vec::new();
        for name in on.unwrap_or("*").split(',').map(str::trim).filter(|s| !s.is_empty() && *s != "*") {
            let hash = joaat(name);
            hashes.push(hash);
            if !stations.iter().any(|(h, _)| *h == hash) {
                stations.push((hash, name.to_owned()));
            }
        }
        let ids = ids.unwrap_or_default().split(',').filter_map(|h| u32::from_str_radix(h, 16).ok()).collect();
        let (cast, title) = (cast(who.unwrap_or_default()), next().unwrap_or_default().to_owned());
        Ok(Clip { number, kind, stations: hashes, packets, ids, cast, title, lines: Vec::new() })
    })?;
    Ok((clips, stations))
}

/// The clips of `tv.txt`, and how to know each one's video.
fn read_videos(input: &str) -> Result<(Vec<Clip>, Vec<Video>), BadFile> {
    let mut videos = Vec::new();
    let clips = read_clips(input, "tv.txt", |f| {
        let mut next = || f.next().map(str::trim).unwrap_or_default();
        let number = u32::from_str_radix(next(), 16).map_err(|_| "the hash of the path isn't a number")?;
        let kind = Kind::parse(next()).filter(|k| k.is_video()).ok_or("unknown kind of video")?;
        let frames: u32 =
            next().parse().ok().filter(|f| (1..1 << 20).contains(f)).ok_or("the length isn't a number")?;
        let size = next();
        let (archive, size) = size.split_once(':').map_or((None, size), |(archive, size)| (Some(archive.into()), size));
        let size = size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
        videos.push(Video { clip: videos.len() as u32, frames, size, archive });
        Ok(Clip {
            number,
            kind,
            stations: Vec::new(),
            packets: (frames * 1000).div_ceil(FRAMES * PACKET_MS),
            ids: Vec::new(),
            cast: cast(next()),
            title: next().to_owned(),
            lines: Vec::new(),
        })
    })?;
    Ok((clips, videos))
}

/// Reads a file of clips and their lines. `head` makes a clip out of the
/// columns of an @ line, or says what is wrong with them.
fn read_clips(
    input: &str,
    file: &str,
    mut head: impl FnMut(&mut std::str::Split<char>) -> Result<Clip, &'static str>,
) -> Result<Vec<Clip>, BadFile> {
    let mut clips: Vec<Clip> = Vec::new();
    for (n, raw) in input.trim_start_matches('\u{feff}').lines().enumerate() {
        let error = |why: &str| BadFile(format!("{file}, line {}: {why}", n + 1));
        if raw.trim().is_empty() || raw.starts_with('#') {
            continue;
        }
        if let Some(columns) = raw.strip_prefix('@') {
            clips.push(head(&mut columns.split('\t')).map_err(error)?);
            continue;
        }
        let clip = clips.last_mut().ok_or_else(|| error("a line before the first clip"))?;
        let mut f = raw.split('\t');
        let (Some(start), Some(end), Some(who), Some(text), None) = (f.next(), f.next(), f.next(), f.next(), f.next())
        else {
            return Err(error("expected start, end, speaker and text separated by tabs"));
        };
        let (Ok(start), Ok(end)) = (start.trim().parse(), end.trim().parse()) else {
            return Err(error("the times aren't numbers"));
        };
        if start >= end || end - start > 60_000 || clip.lines.last().is_some_and(|l| l.start > start) {
            return Err(error("the times are out of order"));
        }
        let (who, text) = (plain(who), plain(text));
        if text.is_empty() {
            continue;
        }
        let who = (!who.is_empty()).then(|| {
            clip.cast.iter().position(|(name, _)| *name == who).unwrap_or_else(|| {
                clip.cast.push((who, clip.cast.len() as u8));
                clip.cast.len() - 1
            }) as u8
        });
        clip.lines.push(Line { start, end, who, text, spoken: None });
    }
    if clips.is_empty() {
        return Err(BadFile(format!("{file} has no clips")));
    }
    Ok(clips)
}

/// Text the game's own subtitle call accepts: `~` starts a tag there, and
/// control characters are refused.
pub fn plain(text: &str) -> String {
    let mut out: String = text.trim().chars().filter(|c| !c.is_control() && *c != '~').collect();
    while out.len() > 400 {
        out.pop();
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A stand-in for packet `n` of clip `number`. The even ones are in mono.
    pub(crate) fn packet(number: u32, n: u32) -> Vec<u8> {
        let mut p = vec![if number.is_multiple_of(2) { 0xf8 } else { 0xfc }];
        p.extend(n.to_le_bytes());
        p.extend(number.to_le_bytes());
        p.extend([0; 3]);
        p
    }

    pub(crate) fn fingerprints(clips: &[(u32, u32)]) -> Vec<u8> {
        let mut rows = Vec::new();
        for (i, &(number, packets)) in clips.iter().enumerate() {
            rows.extend((0..packets).step_by(10).map(|n| (fnv1a64(&packet(number, n)), ((i as u32) << 16) | (n / 10))));
        }
        rows.sort_unstable();
        let mut b = b"OVH2".to_vec();
        b.extend((clips.len() as u32).to_le_bytes());
        b.extend((rows.len() as u32).to_le_bytes());
        for (number, packets) in clips {
            b.extend(number.to_le_bytes());
            b.extend(packets.to_le_bytes());
        }
        rows.iter().for_each(|r| b.extend(r.0.to_le_bytes()));
        rows.iter().for_each(|r| b.extend(r.1.to_le_bytes()));
        let sum = fnv1a64(&b);
        b.extend(sum.to_le_bytes());
        b
    }

    const TEXT: &str = "# note\n@7\ttalk\tradio_flash_fm,radio_wktt\t600\t0d0e2091\tRobyn=0;Alex=1\tA clip\n\
        0\t1000\tRobyn\tHey ~s~there.\n1000\t2500\tAlex\tWhat's up?\n2000\t3000\t\tBoth.\n@9\tnews\t*\t100\t\t\tNews\n10\t900\t\tWeazel News.\n";

    #[test]
    fn hashes_are_the_games() {
        assert_eq!(joaat("radio_flash_fm"), 0x8929_0e4e);
        assert_eq!(joaat("RADIO_MEDIA_PLAYER"), 0x4854_8c26);
        // The game's own code compares with this one, for lines whose name begins with it.
        assert_eq!(joaat_on(0, b"on_fire"), 0xc6e0_c121);
        assert_eq!(joaat_end(joaat_on(joaat_on(0, b"radio_"), b"flash_fm")), joaat("radio_flash_fm"));
    }

    #[test]
    fn reads_both_files() {
        let lib = Library::read(&fingerprints(&[(7, 600), (8, 50), (9, 100)]), TEXT).unwrap();
        assert_eq!((lib.clips.len(), lib.fingerprints()), (2, 70)); // clip 8 has no text
        assert_eq!(lib.clips[0].stations, [joaat("radio_flash_fm"), joaat("radio_wktt")]);
        assert!(lib.clips[1].stations.is_empty());
        assert_eq!(lib.clips[0].lines[0].text, "Hey sthere.");
        let find = |clip, n| lib.find(fnv1a64(&packet(clip, n)));
        assert_eq!((find(9, 30), find(8, 30), find(7, 31)), (Some((1, 30)), None, None));
        assert!(lib.has_print(0, 590) && !lib.has_print(0, 600) && !lib.has_print(0, 31));
        let at = |ms| lib.clips[0].at(ms).map(|(i, _)| i).collect::<Vec<_>>();
        assert_eq!((at(999), at(1000), at(2100), at(2600), at(3000)), (vec![0], vec![1], vec![1, 2], vec![2], vec![]));
    }

    #[test]
    fn says_what_is_wrong() {
        let prints = fingerprints(&[(7, 600), (9, 100)]);
        let bad = |from: &str, to: &str| Library::read(&prints, &TEXT.replace(from, to)).err().unwrap().0;
        assert_eq!(bad("10\t900", "900\t10"), "subtitles.txt, line 7: the times are out of order");
        assert_eq!(
            bad("\tWeazel", " Weazel"),
            "subtitles.txt, line 7: expected start, end, speaker and text separated by tabs"
        );
        assert_eq!(bad("@9", "@10"), "subtitles.txt: clip @10 doesn't match fingerprints.bin");
        let mut cut = prints.clone();
        cut[40] ^= 1;
        assert!(Library::read(&cut, TEXT).err().unwrap().0.contains("fingerprints.bin is damaged"));
    }

    #[test]
    fn finds_a_video_by_its_path_or_its_shape() {
        let mut lib = Library::read(&fingerprints(&[(7, 600), (9, 100)]), TEXT).unwrap();
        let tv = "@e15f0d91\ttv\t2350\t1920x1080\t\tTime to Act\n60\t900\t\tOne.\n\
                  @a0172187\tphone\t265\t\tBro=3\tA car\n0\t800\tBro\tHey.\n";
        lib.add_videos(tv).unwrap();
        let clip = &lib.clips[2];
        assert_eq!((clip.kind, clip.packets, clip.lines.len()), (Kind::Tv, 3917, 1)); // 78.34 s
        assert_eq!((lib.clips[3].cast[0].1, lib.clips[3].lines[0].who), (3, Some(0)));
        for path in
            ["movies/tv/promo_time.bk2", "platform:/movies/tv/PROMO_TIME", "tv\\promo_time", "/tv/promo_time.bk2"]
        {
            assert_eq!(lib.video(path, None), Some((2, true)), "{path}");
        }
        assert_eq!(lib.video("snapmatic/sm_v_geco_sg58_video", Some([2350, 1920, 1080])), Some((3, true)));
        assert_eq!(lib.video("?", Some([2350, 1920, 1080])), Some((2, false)));
        // One that shares its size with videos from elsewhere.
        let mut shared = Library::read(&fingerprints(&[(7, 600), (9, 100)]), TEXT).unwrap();
        shared.add_videos(&tv.replace("1920x1080", "story000:1920x1080")).unwrap();
        let video = |path| shared.video(path, Some([2350, 1920, 1080]));
        assert_eq!(video("story000:/movies/misc/a.bk2"), Some((2, false)));
        assert_eq!((video("common:/movies/misc/a.bk2"), video("")), (None, None));
        assert_eq!((lib.video("?", Some([265, 720, 1280])), lib.video("", None)), (None, None));
        // A mistake in there leaves the radio as it was.
        let mut lib = Library::read(&fingerprints(&[(7, 600), (9, 100)]), TEXT).unwrap();
        let bad = lib.add_videos(&tv.replace("phone", "talk")).unwrap_err().0;
        assert_eq!((bad.as_str(), lib.clips.len()), ("tv.txt, line 3: unknown kind of video", 2));
    }

    /// The files that ship with the mod.
    #[test]
    fn shipped_files_load() {
        let text = |name| String::from_utf8(crate::shipped(name)).unwrap();
        let mut lib = Library::read(&crate::shipped("fingerprints.bin"), &text("subtitles.txt")).unwrap();
        assert!(lib.clips.len() > 5000 && lib.fingerprints() > 600_000);
        lib.add_videos(&text("tv.txt")).unwrap();
        assert!(lib.videos.len() > 220);
        // The story's videos are only known by their size, so no other video may have the same.
        let sizes: Vec<_> = lib.videos.iter().filter_map(|v| v.size.map(|s| (v.frames, s, &v.archive))).collect();
        assert_eq!(sizes.iter().collect::<std::collections::HashSet<_>>().len(), sizes.len());
        let (clip, by_path) = lib.video("movies/story/unknown.bk2", Some([150, 720, 1280])).unwrap();
        assert!(!by_path && lib.clips[clip as usize].title.contains("Just married"));
        let numbers: std::collections::HashSet<_> =
            lib.videos.iter().map(|v| lib.clips[v.clip as usize].number).collect();
        assert_eq!(numbers.len(), lib.videos.len());
        // What the sorts that have no speakers go by.
        let called = |title: &str| lib.clips.iter().find(|c| c.title.contains(title)).unwrap().label();
        assert_eq!(called("Sprunk Fuel ad"), Some("Ad"));
        assert_eq!(called("Big Ball Burger ad (Marbles)"), Some("Ad"));
        assert_eq!(called("banana drought"), Some("News"));
        assert_eq!(called("The Tyrone Show"), None);
        assert_eq!(called("a ladder and pig shit"), None);
        for (kind, label) in [(Kind::News, Some("News")), (Kind::Advert, Some("Ad")), (Kind::Banter, None)] {
            assert!(lib.clips.iter().filter(|c| c.kind == kind).all(|c| c.label() == label));
        }
        for c in &lib.clips {
            assert!(c.lines.iter().all(|l| l.end <= c.packets * PACKET_MS), "clip {}", c.number);
            assert!(c.lines.iter().all(|l| c.at(l.start).count() <= 2), "clip {}", c.number);
        }
    }
}
