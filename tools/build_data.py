#!/usr/bin/env python3
"""Builds the data files for the radio from the two projects that Subtitles Plus borrows from.

  build_data.py <RadioStuff>/RadioSubs/GameSub <radio-subs>/data <clips.txt> <clips.bin> <out>

In:  tracks.sqlite and subtitles.zh-Hans.sqlite (Veyra-LocalizationPlus): the
     checked English text of each radio clip, its type and its station.
     fingerprints.bin and en.txt (radio-subs): how to recognise each clip while
     the game decodes it, and a machine transcript that says who is talking.
     clips.txt and clips.bin (list_clips.py, read_clips.ps1): the same for what
     DJs say over a song, which radio-subs doesn't have.
Out: fingerprints.bin and subtitles.txt.

The text comes from the first, the speakers from the second. All display timing
(how long a line stays, which lines overlap) is settled here, so the mod only
has to compare the playback position with two numbers.
"""
import collections, difflib, json, re, sqlite3, statistics, struct, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import list_clips, names as N
from clips import STEP, Clips, fnv

LEAD_MS = 100          # a line appears this long before its first word
HOLD_MS = 300          # and stays this long after its last one
BRIDGE_MS = 900        # shorter silences between lines don't blank the box
MIN_MS = 1200          # shortest time a line is up
MAX_CHARS = 104        # longer lines are split in two
JOIN_CHARS = 74        # short neighbours of one speaker are joined up to this
MAX_AT_ONCE = 2
PACKET_MS = 20
FIRST_DJ = 3001        # number of the first clip that radio-subs doesn't have


# ---------------------------------------------------------------- the sources

def read_fingerprints(path):
    d = path.read_bytes()
    assert d[:4] == b"RSH1" and fnv(d[:-8]) == struct.unpack_from("<Q", d, len(d) - 8)[0]
    banks, runs, total = struct.unpack_from("<III", d, 4)
    at, clips, spans = 16, {}, []
    for _ in range(banks):
        clip, offset, packets = struct.unpack_from("<IQI", d, at)
        clips[clip] = (offset, packets)
        at += 16
    for _ in range(runs):
        spans.append(struct.unpack_from("<III", d, at))
        at += 12
    words = struct.unpack_from(f"<{total}Q", d, at)
    hashes, k = {}, 0
    for clip, first, count in spans:
        for i in range(count):
            hashes.setdefault(words[k], (clip, first + i * STEP))
            k += 1
    return clips, hashes


def read_transcript(path):
    out = collections.defaultdict(list)
    for line in path.read_text(encoding="utf-8").splitlines()[1:]:
        f = line.split("\t")
        if len(f) == 5:
            out[int(f[0])].append((int(f[1]), int(f[2]), f[3].strip(), f[4].strip()))
    return out


def read_radio_pack(folder):
    ro = lambda name: sqlite3.connect(f"file:{folder / name}?mode=ro&immutable=1", uri=True)
    tracks = {}
    for audio_id, title, info in ro("tracks.sqlite").execute("select id, title, info from tracks"):
        info = json.loads(info)
        offset = info.get("bank") or info.get("bank_offset")
        if offset:
            tracks.setdefault(int(offset, 16), (audio_id, title, info))
    lines = collections.defaultdict(list)
    for audio_id, a, b, src in ro("subtitles.zh-Hans.sqlite").execute(
            "select audio_id, a, b, src from subtitle_cue order by audio_id, a"):
        lines[audio_id].append((round(a * 1000), round(b * 1000), src or ""))
    return tracks, lines


# ----------------------------------------------------------------------- text

WORD = re.compile(r"[^\W_]+(?:['’.\-][^\W_]+)*")
NOTE = re.compile(r"\[[^\]]*\]|\((?:laughs?|laughter|chuckles|sighs|gasps|music)[^)]*\)", re.I)
END = re.compile(r"(?<=[.?!…])[\"”']?\s+")


def norm(word):
    return re.sub(r"[^a-z0-9áéíóúñü]", "", word.lower())


def words(text):
    return [(norm(m.group()), m.start()) for m in WORD.finditer(text) if norm(m.group())]


NO_APOSTROPHE = [(re.compile(a, re.I), b) for a, b in (
    (r"\b(i) (m|ll|ve|d)\b", r"\1'\2"), (r"\b(you|we|they|he|she|it|that|there|who) (re|ll|ve|d)\b", r"\1'\2"),
    (r"\b(\w+n) t\b", r"\1't"), (r"(?<=[a-z]t)y s\b", "ies"), (r"(?<=[a-z][a-z]) s\b(?![.'-])", "'s"),
)]


def clean(text):
    for pattern, new in NO_APOSTROPHE:
        text = pattern.sub(new, text)
    text = re.sub(r"\[beep\]", "(beep)", text.replace("♪", " ").replace("~", "-"), flags=re.I)
    text = NOTE.sub(" ", re.sub(r"\[static\]", "...", text, flags=re.I))
    text = text.replace("N-O-R-E", "N.O.R.E.").replace("N.O.R.E..", "N.O.R.E.")
    text = text.replace("’", "'").replace("‘", "'").replace("…", "...")
    text = re.sub(r"\s+/\s+", ", ", text)
    text = re.sub(r"\s+", " ", text).lstrip(" /,.").rstrip(" /") if not text.lstrip().startswith("...") else re.sub(r"\s+", " ", text).strip(" /")
    text = re.sub(r"\s+([.,!?])(?!\.)", r"\1", text)
    return re.sub(r"\bi(?=['’](?:m|ve|ll|d)\b)|(?<![\w'’-])i(?![\w'’-])(?=\s+[a-z])", "I", text)


def readable(text):
    return bool(re.search(r"[^\W\d_]", text)) and not re.search(r"[\u2e80-\u9fff\uac00-\ud7af]", text)


def recase(lines, mine, common):
    """Some clips have no capitals: take them from the transcript."""
    firsts = re.findall(r"(?:^|[.?!]\s+)[\"'¿¡—-]*\s*([^\W\d_])", " ".join(l[2] for l in lines))
    if sum(c.islower() for c in firsts) <= len(firsts) * 0.2:
        return lines
    a = [m.group() for l in mine for m in WORD.finditer(l[3])]
    b = [m.group() for l in lines for m in WORD.finditer(l[2])]
    cased = {}
    sm = difflib.SequenceMatcher(None, [norm(x) for x in a], [norm(x) for x in b], autojunk=False)
    for m in sm.get_matching_blocks():
        for k in range(m.size):
            cased[m.b + k] = a[m.a + k]
    out, k, start = [], 0, True
    for s, e, text in lines:
        def one(m):
            nonlocal k, start
            w = m.group()
            c = cased.get(k)
            k += 1
            if c and c.lower() == w.lower() and (c[1:] != c[1:].lower() or not start):
                w = c if c[0].isupper() and norm(c) not in common and sentence_inside(a, c) else w
            if w == "i" or w.startswith("i'"):
                w = "I" + w[1:]
            if start:
                w = w[0].upper() + w[1:]
            after = text[m.end():m.end() + 2]
            start = bool(re.match(r"[.?!]", after))
            return w
        out.append((s, e, WORD.sub(one, text)))
    return out


# Full stops that don't end a sentence, and dots that trail off.
NO_STOP = re.compile(r"(?:\b(?:vs|mr|mrs|ms|dr|st|jr|sr|feat|ft|etc|inc|co|[a-z])|\.\.)$", re.I)


def capitals(lines):
    """Gives sentences that lack one their capital, line by line."""
    fresh = True
    for line in lines:
        text = line[3]
        first = re.match(r"[\"'(¿¡-]*([^\W\d_])", text)
        if fresh and first:
            text = text[:first.start(1)] + first.group(1).upper() + text[first.end():]
        text = re.sub(r"(?<=[.?!])\s+[\"'(¿¡-]*[^\W\d_]", lambda m: m.group().upper()
                      if text[m.start() - 1] != "." or not NO_STOP.search(text[:m.start() - 1]) else m.group(), text)
        line[3] = text
        end = text.rstrip("\"')")
        fresh = end[-1:] in "?!" or end[-1:] == "." and not NO_STOP.search(end[:-1])


def sentence_inside(transcript_words, word):
    """Capitalised every time it appears, so it is a name and not a first word."""
    same = [w for w in transcript_words if w.lower() == word.lower()]
    return all(w[0].isupper() for w in same)


# -------------------------------------------------------------------- merging

Part = collections.namedtuple("Part", "start end who text")


def at_char(start, end, text, char):
    return start + (end - start) * char / max(1, len(text))


def split_speakers(raw):
    """'— Yes! — No!' is two people in one line."""
    raw = NOTE.sub(" ", raw)
    if "\n" in raw and re.search(r"(^|\n)\s*[-—–]\s*\S", raw):
        parts = re.split(r"\n\s*[-—–]\s*", "\n" + raw.strip())
    elif len(re.findall(r"(?:^|(?<=[\s.?!—]))[—–]\s?(?=[\"“¿¡]?[\w.])", raw)) >= 2 or re.match(r"\s*—", raw):
        parts = re.split(r"(?:^|(?<=[.?!…,—\s]))\s*—\s?(?=[\"“¿¡]?[\w.])", raw)
    else:
        return [raw]
    parts = [p.strip() for p in parts if p and p.strip(" -—–\n")]
    return parts or [raw]


def merge(theirs, mine, kind):
    """Their text cut where our transcript says the voice changes."""
    a, a_who, a_time, a_first = [], [], [], {}
    for i, (s, e, who, text) in enumerate(mine):
        for j, (w, c) in enumerate(words(text)):
            if j == 0:
                a_first[len(a)] = i
            a.append(w); a_who.append(who); a_time.append(at_char(s, e, text, c))

    pieces = []            # (start, end, text, is another voice than the piece before)
    for s, e, raw in theirs:
        parts, done, total = split_speakers(raw), 0, len(raw)
        for k, p in enumerate(parts):
            size = max(1, len(p))
            pieces.append([at_char(s, e, raw, min(done, total)), at_char(s, e, raw, min(done + size, total)), p, k > 0])
            done += size + 2
        pieces[-1][1] = e

    b, b_piece, b_first, b_time = [], [], {}, []
    for i, (s, e, text, _) in enumerate(pieces):
        for j, (w, c) in enumerate(words(text)):
            if j == 0:
                b_first[len(b)] = i
            b.append(w); b_piece.append((i, c)); b_time.append(at_char(s, e, text, c))

    who = [None] * len(b)
    used = set()
    shifts = []
    for m in difflib.SequenceMatcher(None, a, b, autojunk=False).get_matching_blocks():
        for k in range(m.size):
            if abs(a_time[m.a + k] - b_time[m.b + k]) > 9000:
                continue
            who[m.b + k] = a_who[m.a + k]
            used.add(m.a + k)
            if m.size > 1 and m.a + k in a_first and m.b + k in b_first:
                shifts.append(pieces[b_first[m.b + k]][0] - mine[a_first[m.a + k]][0])
    shift = statistics.median(shifts) if len(shifts) >= 3 else N.LATE_MS[kind]
    shift = min(700, max(-200, shift))

    for k in range(len(b)):         # words with no match: whoever talks then
        if who[k] is None:
            t = b_time[k] - shift
            near = [l for l in mine if l[0] - 250 <= t <= l[1] + 250]
            who[k] = near[0][2] if len(near) == 1 else None

    out = []
    by_piece = collections.defaultdict(list)
    for k, (i, c) in enumerate(b_piece):
        by_piece[i].append((c, who[k]))
    for i, (s, e, text, other) in enumerate(pieces):
        ws = by_piece[i]
        cuts = [0] + [m.end() for m in END.finditer(text)] + [len(text)]
        runs = []
        for c0, c1 in zip(cuts, cuts[1:]):
            votes = collections.Counter(w for c, w in ws if c0 <= c < c1 and w)
            best = votes.most_common(1)[0][0] if votes else None
            if runs and (best is None or runs[-1][2] in (best, None)):
                runs[-1][1] = c1
                runs[-1][2] = runs[-1][2] or best
            else:
                runs.append([c0, c1, best])
        # a word or two inside somebody's sentence is noise, not a new voice
        for c0, c1, best in runs:
            piece = text[c0:c1].strip()
            if piece:
                out.append([at_char(s, e, text, c0), at_char(s, e, text, c1), best, piece, other and c0 == 0])

    # lines only the transcript has
    extra = []
    for i, (s, e, w, text) in enumerate(mine):
        ks = [k for k in range(len(a)) if a_time[k] >= s and a_time[k] <= e]
        ks = [k for k in ks if a_who[k] == w]
        if len(ks) < 3 or sum(k in used for k in ks) > len(ks) * 0.34:
            continue
        s2, e2 = s + shift, e + shift
        if all(e2 <= x[0] + 150 or s2 >= x[1] - 150 for x in out):
            extra.append([s2, e2, w, text, False])
    out = sorted(out + extra, key=lambda x: x[0])
    return out, shift, len(extra)


# ----------------------------------------------------------------- the display

def join_short(parts):
    out = []
    for p in parts:
        s, e, who, text, other = p
        if out and not other:
            q = out[-1]
            gap, both = s - q[1], len(q[3]) + 1 + len(text)
            short = q[1] - q[0] < 1500 or len(q[3]) < 24 or e - s < 900
            if q[2] == who and gap < 350 and both <= JOIN_CHARS and short and e - q[0] <= 5000:
                q[1], q[3] = e, f"{q[3]} {text}"
                continue
        out.append(list(p))
    return out


def split_long(parts):
    out = []
    todo = collections.deque(parts)
    while todo:
        s, e, who, text, other = todo.popleft()
        if len(text) <= MAX_CHARS:
            out.append([s, e, who, text, other])
            continue
        mid = len(text) / 2
        spots = [(abs(m.end() - mid) - (24 if m.group()[0] in ".?!;" else 12 if m.group()[0] in ",:-—" else 0), m.end())
                 for m in re.finditer(r"[.?!;,:—-]*\s", text) if 12 < m.end() < len(text) - 12]
        cut = min(spots)[1] if spots else int(mid)
        t = at_char(s, e, text, cut)
        todo.appendleft([t, e, who, text[cut:].strip(), False])
        todo.appendleft([s, t, who, text[:cut].strip(), other])
    return out


def windows(parts, length_ms):
    cues = []
    for s, e, who, text, _ in sorted(parts, key=lambda x: x[0]):
        start = max(0, round(s - LEAD_MS))
        cues.append([start, max(round(e + HOLD_MS), start + MIN_MS), round(e - LEAD_MS), who, text])
    for i, c in enumerate(cues):
        if i + 1 == len(cues):
            break
        nxt = cues[i + 1]
        if c[2] <= nxt[0] or c[3] == nxt[3]:            # one after the other
            if nxt[0] - c[2] < BRIDGE_MS or c[1] > nxt[0]:
                spare = nxt[0] - c[0]
                # too short to read: leave it up next to the following line
                c[1] = nxt[0] if spare >= 800 or c[3] == nxt[3] else c[0] + MIN_MS
    for i, c in enumerate(cues):                        # never a third line
        later = [d for d in cues[i + 1:i + 6] if d[0] < c[1]]
        if len(later) >= MAX_AT_ONCE:
            c[1] = later[MAX_AT_ONCE - 1][0]
        c[1] = min(c[1], length_ms)
    return [(c[0], c[1], c[3], c[4]) for c in cues if c[1] - c[0] >= 200]


def over_songs(pack, lines, found):
    """What DJs say over the start or the end of a song, or before the news."""
    where = {place: i for i, place in enumerate(found.places)}
    for number, (place, audio_id, info) in enumerate(sorted(list_clips.djs(pack)), FIRST_DJ):
        i = where[place]
        station = next(r["station"] for r in info["refs"] if r.get("station"))
        cast = N.Cast(number, "banter", [N.STATIONS[station]])
        cast.meet([], "")
        parts = []
        for start, end, text in lines[audio_id]:
            done, pieces = 0, split_speakers(text)
            total = sum(map(len, pieces))
            for k, piece in enumerate(pieces):
                at, done = at_char(start, end, text, len(text) * done / total), done + len(piece)
                piece = N.spell(clean(piece))
                if readable(piece):
                    until = at_char(start, end, text, len(text) * done / total)
                    parts.append([at, until, cast.introduced(piece) or cast.name("HOST", piece), piece, k > 0])
        capitals(parts)
        cues = windows(split_long(join_short(parts)), found.packets[i] * PACKET_MS)
        if cues:
            title = f"{station} · {info.get('resolved_wave_name') or 'over a song'}"
            yield (number, found.packets[i], "banter", [N.STATIONS[station]], [], title, cues), found.of(i)


# ----------------------------------------------------------------------- main

def stations_of(info):
    found = []
    for r in (info.get("refs") or []) + (info.get("wave_references") or []):
        s = isinstance(r, dict) and r.get("station")
        if s and s not in found:
            found.append(s)
    return found


def main(pack, old, wanted, found, out):
    clips, hashes = read_fingerprints(old / "fingerprints.bin")
    transcript = read_transcript(old / "en.txt")
    tracks, their_lines = read_radio_pack(pack / "radio")
    region = N.regions(clips)
    common = collections.Counter(norm(m.group()) for ls in their_lines.values() for l in ls
                                 for m in WORD.finditer(l[2]) if m.group()[0].islower())
    common = {w for w, n in common.items() if n >= 4}
    blocks, stats = [], collections.Counter()
    for clip, (offset, packets) in sorted(clips.items()):
        length, mine = packets * PACKET_MS, transcript.get(clip, [])
        if offset in tracks:
            audio_id, title, info = tracks[offset]
            kind = (info.get("categories") or ["mix"])[0]
            stations = [N.STATIONS[s] for s in stations_of(info)]
            if kind in ("banter", "talk", "show", "ident"):
                stations = [region[clip]]               # the archive groups clips by station
            if kind == "podcast" or "radio_media_player" in stations:
                stations = ["radio_media_player"]
            marks = {r[k] for r in info.get("wave_references") or [] for k in ("wave_hash", "bank_hash") if r.get(k)}
            marks |= {info[k] for k in ("stream_id", "stem_id") if re.fullmatch(r"[0-9a-f]{8}", info.get(k) or "") and int(info[k], 16)}
            theirs = [(s, e, t) for s, e, t in their_lines[audio_id] if readable(clean(t))]
            theirs = recase(theirs, mine, common)
        elif clip in N.JINGLES and mine:
            title, kind, stations, marks, theirs = "jingle", N.JINGLES[clip], [region[clip]], set(), []
        else:
            stats["songs left out"] += 1
            continue
        if theirs:
            parts, shift, extra = merge(theirs, mine, kind)
            stats["lines only the transcript had"] += extra
        else:
            shift = N.LATE_MS[kind]
            parts = [[s + shift, e + shift, w, N.fix(t), False] for s, e, w, t in mine if N.fix(t)]
            stats[f"{kind}: transcript only"] += 1
        cast = N.Cast(clip, kind, stations)
        named = []
        cast.meet([w for _, _, w, _ in mine], " ".join(p[3] for p in parts))
        cast.doubt((w, t) for _, _, w, t, _ in parts)
        for s, e, who, text, other in parts:
            text = N.spell(clean(text))
            if readable(text):
                named.append([s, e, cast.introduced(text) or cast.name(who, text), text, other])
        capitals(named)
        cues = windows(split_long(join_short(named)), length)
        alone = N.dj(clip, kind, stations, title, cues)
        cues = [(s, e, who or alone, line) for s, e, who, line in cues]
        if not cues:
            stats[f"{kind}: no text"] += 1
            continue
        stats[kind] += 1
        stats[f"{kind} lines"] += len(cues)
        blocks.append((clip, packets, kind, stations, sorted(marks), title, cues))
    for block, prints in over_songs(pack, their_lines, Clips(wanted, found)):
        blocks.append(block)
        stats["over songs"] += 1
        stats["over songs: lines"] += len(block[-1])
        for h, step in prints:
            hashes.setdefault(h, (block[0], step * STEP))

    colors = N.colors(blocks)
    text = [N.HEADER]
    for clip, packets, kind, stations, marks, title, cues in blocks:
        cast = []
        for _, _, who, _ in cues:
            if who and who not in cast:
                cast.append(who)
        cast = ";".join(f"{w}={c}" for w, c in colors(stations, cast))
        title = N.title(title, kind, stations)
        text.append("\t".join(["@" + str(clip), kind, ",".join(stations) or "*", str(packets), ",".join(marks), cast, title]))
        text += [f"{s}\t{e}\t{who or ''}\t{line}" for s, e, who, line in cues]
    out.mkdir(parents=True, exist_ok=True)
    (out / "subtitles.txt").write_text("\n".join(text) + "\n", encoding="utf-8", newline="\n")

    used = {b[0]: i for i, b in enumerate(blocks)}
    rows = sorted((h, used[c], p // STEP) for h, (c, p) in hashes.items() if c in used)
    body = b"OVH2" + struct.pack("<II", len(blocks), len(rows))
    body += b"".join(struct.pack("<II", b[0], b[1]) for b in blocks)
    body += b"".join(struct.pack("<Q", h) for h, _, _ in rows)
    assert len(blocks) < 1 << 16 and max(p for _, _, p in rows) < 1 << 16
    body += b"".join(struct.pack("<I", c << 16 | p) for _, c, p in rows)
    (out / "fingerprints.bin").write_bytes(body + struct.pack("<Q", fnv(body)))
    for k, v in sorted(stats.items()):
        print(f"{v:7} {k}")
    print(len(blocks), "clips,", sum(len(b[6]) for b in blocks), "lines,", len(rows), "fingerprints")


if __name__ == "__main__":
    if len(sys.argv) != 6:
        sys.exit(__doc__)
    main(*map(Path, sys.argv[1:]))
