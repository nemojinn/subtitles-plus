"""Who is who on GTA VI's radio, and which clip belongs to which station.

The transcript's speaker labels were guessed by a machine from what is said
("Hey, Kerry" made a KERRY out of Brian). This table keeps the ones that hold
up, spells them the way the stations do, and drops the rest: a line without a
name is better than a line with the wrong one.
"""
import collections, re

# RadioStuff's station names -> the game's own radio station names.
STATIONS = {
    "Afrobank FM": "radio_afrobank_fm",
    "Back Country Radio": "radio_back_country",
    "The Chamber 106.6": "radio_the_chamber",
    "Circoloco Records Radio": "radio_circoloco",
    "Cocoteo FM": "radio_cocoteo_fm",
    "Dirty South Classics": "radio_dirty_south_classics",
    "Emotion 98.3": "radio_emotion",
    "Flash FM": "radio_flash_fm",
    "Gloriana Blues Radio": "radio_gloriana_blues",
    "Honey FM": "radio_honey_fm",
    "Kaleidoscope FM": "radio_kaleidoscope_fm",
    "Radio La Ola": "radio_la_ola",
    "Leonida Jazz Radio": "radio_leonida_jazz_radio",
    "Radio On-U": "radio_on_u",
    "Stockyard FM": "radio_stockyard_fm",
    "Symphony FM": "radio_symphony_fm",
    "The Vault Radio": "radio_the_vault",
    "The Wipe Talk Radio": "radio_the_wipe",
    "Vice City Rap Radio": "radio_vcrr",
    "Vice City FM": "radio_vice_city_fm",
    "V-Rock": "radio_v_rock",
    "WKTT Talk Radio": "radio_wktt",
    "Worldwide FM": "radio_wwfm",
}
STATIONS |= {s: "radio_media_player" for s in (
    "Drunk Kings", "Final Act", "Fuck Marry Murder", "The Safe Trap",
    "Vice City True Stories", "The Sniper of La Perle")}

# The archive stores one station after another; these are the clip ids of each.
REGIONS = [
    (1, 53, "Afrobank FM"), (69, 141, "Back Country Radio"), (164, 251, "Circoloco Records Radio"),
    (271, 335, "Cocoteo FM"), (364, 451, "Dirty South Classics"), (481, 537, "Emotion 98.3"),
    (559, 645, "Flash FM"), (687, 753, "Gloriana Blues Radio"), (788, 927, "Honey FM"),
    (946, 1022, "Kaleidoscope FM"), (1033, 1089, "Leonida Jazz Radio"), (1260, 1319, "Radio La Ola"),
    (1533, 1533, "The Wipe Talk Radio"), (1559, 1608, "Stockyard FM"), (1614, 1629, "Symphony FM"),
    (1655, 1668, "Symphony FM"), (1672, 1723, "The Chamber 106.6"), (1725, 1805, "The Wipe Talk Radio"),
    (1820, 1877, "V-Rock"), (1934, 2045, "Vice City Rap Radio"), (2074, 2144, "Vice City FM"),
    (2148, 2206, "WKTT Talk Radio"),
]


def regions(clips):
    return {c: STATIONS[s] for a, b, s in REGIONS for c in range(a, b + 1) if c in clips}


# Clips RadioStuff doesn't have, whose words are worth showing.
JINGLES = {c: "ident" for a, b in (
    (35, 40), (103, 109), (209, 213), (307, 311), (438, 442), (445, 451), (504, 510), (592, 596), (734, 738),
    (796, 797), (871, 876), (975, 980), (1006, 1022), (1066, 1070), (1087, 1089), (1314, 1319), (1586, 1590),
    (1691, 1698), (1710, 1710), (1855, 1859), (2016, 2018), (2020, 2020), (2108, 2112), (2174, 2175),
) for c in range(a, b + 1)}
JINGLES |= {c: "banter" for c in range(975, 981)} | {1710: "banter", 2174: "talk", 2175: "talk"}

# How much later RadioStuff's lines start than the transcript's (median, ms).
LATE_MS = {"ident": 310, "banter": 180, "talk": 200, "show": 200, "news": 380, "podcast": 170, "advert": 140, "mix": 200}

FIXES = [(re.compile(a, re.I), b) for a, b in (
    (r"^(you|bye|hello|thank you)\.?$", ""),
    (r"\bAfro ?Bank\b", "AfroBank"), (r"\bBackcountry\b", "Back Country"),
    (r"\bCirc[oa] Lo(cal|co) Records\b", "Circoloco Records"), (r"\bCocoteo EPM\b", "Cocoteo FM"),
    (r"\bDirty Stop Classics\b|\bDirty South Class is\b|^35 Classics\b|\bDirty South Classic\b", "Dirty South Classics"),
    (r"^(.*\b)?\w*[lr]i\w*a blues radio\b|^on a blues radio\b", "Gloriana Blues Radio"), (r"^8 FM\b", "Honey FM"),
    (r"\b(Glidoscope|Kaleidoskop)\b", "Kaleidoscope"), (r"\bL-J-R\b", "LJR"), (r"\bYousef Days\b", "Yussef Dayes"),
    (r"\bStockard\b", "Stockyard"), (r"\b106\.46\b", "106.6"), (r"\bRadio La(\.\.\.|\.| Hola\.)$", "Radio La Ola."),
    (r"\bChili\b", "Chilli"), (r"\bT-Bars\b", "T-Boz"), (r"\bBastian\b", "Bastion"), (r"\bWeasel\b", "Weazel"), (r"\bNiter\b", "Nita"),
)]


# Names that both sources spell in more than one way.
SPELLING = [(re.compile(a, re.I), b) for a, b in (
    (r"\bBack ?country Radio\b", "Back Country Radio"), (r"\bDelta Dawn\b", "Delta Dawne"),
    (r"\bVice City\b", "Vice City"), (r"\bLos Santos\b", "Los Santos"), (r"\bLiberty City\b", "Liberty City"),
    (r"\bLeonida\b", "Leonida"), (r"\bBaton Rouge\b", "Baton Rouge"), (r"\bCocoteo FM\b", "Cocoteo FM"),
    (r"\bDJ\b", "DJ"), (r"\bFM\b", "FM"), (r"\bTV\b", "TV"), (r"\b(?:ask )?Dr\. Nita\b", lambda m: m.group()[:-8].title() + "Dr. Nita"),
    (r"\bRichard Bastion\b", "Richard Bastion"), (r"\bHit the Bricks\b", "Hit the Bricks"),
    (r"\bLeonida Jazz Radio\b", "Leonida Jazz Radio"), (r"\bDominic jr\b\.?", "Dominic Jr."), (r"\bweasel ass news\b", "Weazel-ass news"),
    (r"\bwhere was i\?", "where was I?"), (r"\bFlash FM\b", "Flash FM"), (r"\bHoney FM\b", "Honey FM"), (r"\bJT\b", "JT"),
    (r"\bStevie J\b\.?", "Stevie J"), (r"\bDJ (?:al|tom|kerry)\b", lambda m: "DJ " + m.group()[3:].title()),
    (r"\bmadame brigitte\b", "Madame Brigitte"), (r"\bVice City Rap Radio\b", "Vice City Rap Radio"), (r"\bSkipper Junior\b", "Skipper Junior"),
)]


# Written small in places.
PROPER = {w.lower(): w for w in """
    African Aiden America American Angeles Anthony Arabian Arlene Atlantic Azteca BBL Bastion Bedouin Brazilian Bruce
    Bryce BushLover123 Capri Caribbean Catalan Chicago Chinese Cosmo CTE Cuban Cubans Daniela DJing Dominic Draper
    Enrique Ferris Floyd Franklin French Friday Hebert IAA India Jessica Johnson Latin Latinas LCPD LeonidaGov.org Lexi
    Louisiana Manuel Marie Marvin Mauritius Mexico Mia Monday Nathaniel NippleTwister1998 PhD Philippines Pyongyang Ragnar
    Ricky Romero Saturday Seth Stevie Steve STI Stockyard Sunday Thursday Tiana Trevor Tuesday Tyler V-Rockers Victoria
    Wednesday WKTT Yukon
""".split()}


def spell(text):
    for pattern, new in SPELLING:
        text = pattern.sub(new, text)
    return re.sub(r"[\w.-]*\w", lambda m: PROPER.get(m.group(), m.group()), text)


# What a machine heard in the videos, and how the videos themselves or the checked radio text write it.
ON_SCREEN = [(re.compile(a), b) for a, b in (
    (r"\bWeasel News\b", "Weazel News"), (r"\bGhelhorn\b", "Gellhorn"), (r"\bAmmunation\b", "Ammu-Nation"),
    (r"\bPee ?[Ww]ee's\b", "Pee Wee's"), (r"\bAndres de Leon\b", "Andrés de León"), (r"\bMac?ka\b", "Macca"),
    (r"\bTisha Walka\b", "Tishawaka"), (r"\bSolarica\b", "Cellerica"), (r"\bHimenez\b", "Jimenez"),
    (r"\bPeecole\b", "Peekhole"), (r"\bLuster\b", "Lustré"), (r"\bPenetrante\b", "Pénétrante"), (r"\bOjo\b", "iOjo"),
    (r"\bShe-e-o\b", "She-E-O"), (r"\bLa Ultima\b", "La Última"), (r"\bLetitia\b", "Leticia"),
)]


def on_screen(text):
    for pattern, new in ON_SCREEN:
        text = pattern.sub(new, text)
    return text


def fix(text):
    for pattern, new in FIXES:
        text = pattern.sub(new, text)
    return text.strip()


HOSTS = {
    "radio_afrobank_fm": {"BERNA": "Burna", "BURNER": "Burna", "PALMS": "Palmsy", "PALMSY": "Palmsy", "ARCHIVIST": "Palmsy"},
    "radio_back_country": {"DELTA": "Delta Dawne", "M.W.": "MW", "MW": "MW", "MUD": "Mud Dog Mike"},
    "radio_circoloco": {"ANTONIO": "Antonio", "SETH": "Seth"},
    "radio_cocoteo_fm": {"GATA": "La Gata", "MARTILLO": "El Martillo"},
    "radio_dirty_south_classics": {"TRICK": "Trick Daddy", "TRINA": "Trina"},
    "radio_flash_fm": {"ROBIN": "Robyn", "ALEX": "Alex"},
    "radio_gloriana_blues": {"BUDDY": "Buddy", "CHARLIE": "Buddy", "KEITH": "Keith"},
    "radio_honey_fm": {"CHILI": "Chilli", "HONEY": "Chilli", "T-BOZ": "T-Boz", "T-BOX": "T-Boz", "T-BOSS": "T-Boz",
                       "T-BUZZ": "T-Boz", "T": "T-Boz", "LIQUID": "Liquid", "WILSON": "Liquid", "LEONIDAS": "Liquid",
                       "PROFESSOR": "Liquid"},
    "radio_leonida_jazz_radio": {"RANDY": "Randy", "STANLEY": "Stanley", "YOUSEF": "Yussef", "YUSUF": "Yussef",
                                 "YOUSSEF": "Yussef"},
    "radio_la_ola": {"EMILIO": "Emilio", "GLORIA": "Gloria"},
    "radio_stockyard_fm": {"HARRISON": "Harrison", "VICTORIA": "Victoria"},
    "radio_the_chamber": {"BRIAN": "Big Fan Brian", "BIG": "Big Fan Brian"},
    "radio_v_rock": {"SKIPPER": "Skipper McD", "BUCK": "The Buck"},
    "radio_vice_city_fm": {"AL": "Al", "BRIGITTE": "Brigitte"},
    "radio_vcrr": {"JT": "JT", "STEVIE": "DJ Stevie", "CHARLAMAGNE": "Charlamagne", "IVY": "Ivy"},
    "radio_the_wipe": {"DR.": "Dr. Nita", "NITA": "Dr. Nita", "ENRIQUE": "Enrique", "TISH": "Tish"},
    "radio_wktt": {"RICHARD": "Richard Bastion", "BASTION": "Richard Bastion", "DOMINIC": "Dominic", "DOM": "Dominic"},
    "radio_on_u": {"ADRIAN": "Adrian Sherwood"},
    "radio_wwfm": {"GILES": "Gilles Peterson"},
    "radio_the_vault": {"PRETZEL": "DJ Pretzel"},
}
# One voice does all the talking there.
ALONE = {
    ("radio_emotion", "banter"): "Doug", ("radio_emotion", "talk"): "Doug",
    ("radio_kaleidoscope_fm", "banter"): "DJ Dicky", ("radio_symphony_fm", "banter"): "Yuja",
    ("radio_dirty_south_classics", "talk"): "Guwop",
}
# Who it is whenever a DJ talks and the transcript doesn't say. Most stations
# have two DJs, and then all we know is that it's one of them.
DJS = {"radio_v_rock": "The Buck"}
# Somebody calls in, and nothing tells who says what.
CALLS = {1714, 2118}
# Clips where the labels are plainly off.
CLIPS = {
    899: {"LEONIDA": None}, 917: {"HOST": "Liquid"}, 920: {"MARVIN": "Liquid"},
    922: {"KELLY": "Liquid", "CALLER": "Kelly"}, 924: {"CALLER": None}, 926: {"HOST": "Liquid"},
    862: {"T-BOZ": "Liquid"}, 863: {"T-BOZ": "Liquid"}, 1862: {"BUCK": lambda t: "The Buck" if re.search(
        r"who better|out on the ocean|what a challenge", t, re.I) else "Skipper McD"},
}
for clip in range(975, 981):
    CLIPS[clip] = {"HOST": "DJ Dicky"}
NOBODY = {"HOST", "AD", "THE", "LA", "EL", "DJ", "WHITE", "WIPE", "LEONIDA", "LEONIDAS", "MAN", "WOMAN", "VOICE",
          "ANNOUNCER", "TALK", "NEWS", "VICE", "FM", "RADIO"}
PODCAST = {"N-O-R-E": "N.O.R.E.", "DWNPLY": "DWNPLY", "MAN 1": "Man", "MAN 2": "Man", "VICTIM 4": "Victim", "KODAK": "Kodak Black",
           "J.B. BRADSHAW": "J.B. Bradshaw", "BAE-LUXE": "Bae-Luxe"}
KEEP = {"DJ", "EFN", "MW", "JT", "II", "III", "IV", "PA", "VC", "TV", "LSPD", "VCPD"}


def proper(label):
    def one(w):
        if w in KEEP:
            return w
        return "-".join(p[:1] + p[1:].lower() for p in w.split("-"))
    return " ".join(one(w) for w in label.split())


class Cast:
    def __init__(self, clip, kind, stations):
        self.clip, self.kind = clip, kind
        self.station = stations[0] if len(stations) == 1 else None
        self.known = {}
        self.unsure = False

    def meet(self, labels, text):
        """Everybody who could be talking in this clip, by first name."""
        if self.kind not in ("banter", "talk", "show", "podcast"):
            return
        if self.kind in ("banter", "show") and (self.station, self.kind) not in ALONE and self.clip not in CLIPS:
            # One label for everything, and that person gets talked to: two
            # hosts chatting that the transcript couldn't tell apart.
            named = {self.name(l, "") for l in labels} - {None}
            if len(named) == 1 and not self.introduced(text, named):
                first = next(iter(named)).split()[-1]
                self.unsure = bool(re.search(rf"\b{re.escape(first)}\b", text, re.I))
        people = set(HOSTS.get(self.station, {}).values())
        people |= {self.name(l, "") for l in set(labels)} - {None, "Caller", "Man"}
        for p in people:
            for key in {p.lower(), p.lower().removeprefix("dj ").removeprefix("the ").split()[0]}:
                self.known[key] = p

    def doubt(self, lines):
        """Nobody calls themselves by name ("What next, Delta?"): if a line
        does, the transcript mixed the voices up and no name here is safe."""
        if self.kind not in ("banter", "show"):
            return
        for label, text in lines:
            who = self.name(label, text)
            if who and not self.introduced(text):
                for w in {who.split()[0], who.split()[-1]} - {"DJ", "The", "La", "El", "Big", "Fan"}:
                    w = re.escape(w)
                    if re.search(rf"(?:^|[,.?!] |\b(?:hey|yo|okay|ok|yes|yeah|no|girl|thanks|you) ){w}[,.?!]|, {w}[.?!]", text, re.I):
                        self.unsure = True
                        return

    def introduced(self, text, people=None):
        """The name someone gives as their own: "And I'm Ivy.\""""
        if people is not None:
            words = "|".join(re.escape(p.split()[-1]) for p in people)
            return re.search(rf"\b(?:I'm|this is|this your|it's your|your (?:boy|girl),?|name is)\s+(?:\w+\s+)?(?:{words})\b", text, re.I)
        for m in re.finditer(r"\b(?:I'm|my name is|my name's|this is your (?:boy|girl)|it's your (?:boy|girl)|"
                             r"this your (?:boy|girl)|this is|it's (?=DJ ))\s*,?\s*((?:DJ |Dr\. )?[\w.\-]+(?: [A-Z][\w.\-]+)?)", text):
            who = m.group(1).strip().lower()
            for key in (who, who.rstrip("."), who.removeprefix("dj ").split()[0].rstrip(".,!?")):
                if key in self.known:
                    return self.known[key]
        return None

    def name(self, label, text):
        if label is None or self.unsure or self.kind in ("news", "advert"):
            return None
        special = CLIPS.get(self.clip, {})
        if label in special:
            v = special[label]
            return v(text) if callable(v) else v
        if self.kind == "ident":
            return None
        if self.kind == "podcast":
            return None if label in NOBODY else PODCAST.get(label) or proper(label)
        alone = ALONE.get((self.station, self.kind))
        if alone:
            return "Caller" if label == "CALLER" and self.kind == "talk" else alone
        if label in HOSTS.get(self.station, {}):
            return HOSTS[self.station][label]
        if self.kind == "mix":
            return PODCAST.get(label) if label == "KODAK" else None
        if label in NOBODY or self.kind == "banter":     # guesses, mostly wrong
            return None
        if self.station == "radio_v_rock":
            return None
        return proper(label)


def dj(clip, kind, stations, title, cues):
    """A name for all of a clip in which a DJ talks and none has one, if any."""
    if kind != "banter" or clip in CALLS or len(stations) != 1 or "jingle" in title or any(who for _, _, who, _ in cues):
        return None
    return DJS.get(stations[0], "DJ")


COLORS = 6


def colors(blocks):
    """Hosts keep one color everywhere; guests share the others."""
    group = lambda kind, stations, title: title.split(" · ")[0] if kind == "podcast" else ",".join(stations)
    seen, where = collections.defaultdict(collections.Counter), {}
    for clip, _, kind, stations, _, title, cues in blocks:
        g = group(kind, stations, title)
        for _, _, who, _ in cues:
            if who:
                seen[g][who] += 1
                where[(tuple(stations), who)] = g
    rank = {(g, w): i for g, c in seen.items() for i, (w, _) in enumerate(c.most_common())}

    def pick(stations, cast):
        out, taken = [], set()
        for w in sorted(cast, key=lambda w: rank[(where[(tuple(stations), w)], w)]):
            r = rank[(where[(tuple(stations), w)], w)]
            c = r if r < 2 else 2 + (r - 2) % (COLORS - 2)
            for _ in range(COLORS):
                if c not in taken:
                    break
                c = (c + 1) % COLORS
            taken.add(c)
            out.append((w, c))
        return out
    return pick


def title(text, kind, stations):
    text = text.replace("新闻", "News").replace("广告", "Ad").replace("\t", " ")
    text = re.sub(r"[^\x20-\x7e\u00a1-\u024f·]", "", text)
    return re.sub(r"\s*·\s*", ", ", re.sub(r"\s+", " ", text)).strip(" ,")[:90]


HEADER = """\
# Subtitles Plus: what GTA VI's radio says, in English.
#
# A clip starts with an @ line:
#   @number  kind  stations  length (20 ms packets)  ids  speaker=color;...  title
# and its lines follow:
#   start ms  end ms  speaker  text
# Columns are separated by tabs. Change the text and the speakers as you like
# (a speaker needs the same spelling in the @ line to keep a color); keep the rest."""
