#!/usr/bin/env python3
"""End to end under Wine: run.py <release .asi> <wine prefix> <game|videos|street|chase|menu|lost|refused|old|late|language|style|pause>.
Needs mingw, Wine and Xvfb.

game: with ViceHook, prints every change in the subtitle box. Two more copies of the mod have to stay out of it, one of
them without its folder. With GAME_IMAGE=<the exe of your own game>, the game's own code checks where we look for a
taxi's radio.
videos: the same for TVs and the phone. street: for people around the player. chase: for the police radio and what the
police shout. menu: changes the settings in a stand-in for VISE's menu, and starts the game again to see if they're
still there. With VISE_MENU=<vise-menu.asi of your own VISE>, the log says whether that takes the page. lost: when the
list of people isn't where it was. language: the game changes its language, and somebody chooses one in the menu.
pause: our page in the game's pause menu, with a stand-in for that part of VISE, and the names and words of songs.
style: chooses another look there, with pictures of our window.
The others end up with our window and take pictures of it. refused: a ViceHook that turns lines down after the first two. old: one without the subtitle calls.
late: one that only turns up at the end. They can run side by side.
With "-native" behind it (game-native, street-native), the game is the one of a native version, Tequila's or Vodka
Continued's. With NATIVE=2 its new sections have other names. With ONLINE=1, the mod's
question for a newer version goes through your proxy."""
import os, shutil, struct, subprocess, sys, time
from pathlib import Path

here = Path(__file__).resolve().parent
asi, prefix, name = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3]
root = here.parent.parent
work = root / "target" / "fakegame" / name
native, name = name.endswith("-native"), name.removesuffix("-native")
shipped = next(d for d in (root / "data", root.parent / "SubtitlesPlus") if d.is_dir())
default_ini = root / "src" / "SubtitlesPlus.ini"
M64 = (1 << 64) - 1
CLIPS = {373, 601, 1110, 1233, 1400}
MONO = {373}
# What people say: number, whose voice (build_street.py), packets, the game's name for it, text.
STREET = [
    (2001, 0, 90, "get_off_hood_female_02", "Get off the hood, asshole!"),
    (2002, 0, 75, "generic_hi_01", "Hey, how's it going?"),
    (2003, 1, 80, "arrest_shout_14", "Get on the ground!"),
    (2004, 2, 110, "heli_land_now_01", "Aircraft, land now."),
    (2005, 5, 200, "partner_chat_03", "Jay, look at that.\t2100\tYou see it?"),
    (2006, 0, 450, "blathering1_setup_anywhere_male_rant_01", "You know what I hate?\t2400\tPeople who talk all day.\t6000\tAll day!"),
    (2007, 0, 25, "generic_curse_med_07", "Shit!"),
    (2008, 0, 60, "phone_call_110", "Yeah, I'm on my way."),
    (2009, 0, 90, "megaphone_pull_over_03", "Driver, pull over."),
    (2010, 2, 110, "megaphone_pull_over_final_warning_01", "Stop the car! This is your final warning!"),
    (2011, 1, 100, "suspect_headed_05", "726 headed towards erratic male suspect."),
    (2012, 7, 90, "heli_in_route_02", "Copy. We're on the way now."),
    (2013, 6, 210, "still_moving_03", "Dispatch, they're still moving.\t2300\tSend more units."),
    (2014, 0, 75, "generic_hi_02", "What's up?"),
]
# What comes over the police radio (build_police.py): the same, with the text in two halves.
POLICE = [
    (3001, 6, 100, "suspect_on_foot_01", "Suspect is on foot near", "the Farm."),
    (3002, 7, 60, "heli_lost_visual_02", "Copy, we've lost", "visual."),
    (3003, 6, 240, "gunfire_report_03", "All available units, report to Bayview Apartments on NW 20th St. in Vice City.",
     "We're receiving reports of gunfire in the area, so use extreme caution."),
    (3004, 6, 100, "public_fight_14", "We have reports of a fight outside of", "Dock Coal Co."),
]


# Three songs of songs.txt, one with words of our own.
SONGS = [
    next(l.split("\t")[0] for l in (shipped / "songs.txt").read_text(encoding="utf-8").splitlines() if l.split("\t")[1:] == song)
    for song in (["Suzuki", "Fuerza Regida"], ["Drive", "The Cars"], ["Gold Dust Woman", "Waylon Jennings"])
]
WORDS = "[ti:Suzuki]\n[00:06.00]Line at six\n[00:08.50]Line at eight and a half\n[00:10.50]\n[00:24.00]Line at twenty-four\n"


def joaat(name):
    h = 0
    for x in name.encode():
        h = (h + x) * 1025 & 0xFFFFFFFF
        h ^= h >> 6
    h = h * 9 & 0xFFFFFFFF
    return (h ^ h >> 11) * 32769 & 0xFFFFFFFF


def fnv(data):
    h = 0xCBF29CE484222325
    for x in data:
        h = ((h ^ x) * 0x100000001B3) & M64
    return h


def prints(kind, heads, rows):
    """A file of fingerprints: what each clip is, then a sorted list of packets with the place of each."""
    b = kind + struct.pack("<II", len(heads), len(rows)) + b"".join(heads)
    rows.sort()
    b += b"".join(struct.pack("<Q", h) for h, _ in rows) + b"".join(struct.pack("<I", p) for _, p in rows)
    return b + struct.pack("<Q", fnv(b))


def packet(clip, n):
    return (b"\xf8" if clip in MONO else b"\xfc") + struct.pack("<II", n, clip) + bytes(3)


def speech(path, clips):
    """What talk.rs reads. Per clip: its number, the voice, its length, its name and its text."""
    rows = [(fnv(packet(clip[0], step * 10)), i << 11 | step) for i, clip in enumerate(clips) for step in (0, 1)]
    heads = [struct.pack("<III", who << 29 | joaat(name) & 0x1FFFFFFF, text, packets) for _, who, packets, name, text in clips]
    path.write_bytes(prints(b"OVS2", heads, rows))


def keep_video(number):
    """The lines of one of our videos."""
    text = (shipped / "tv.txt").read_text(encoding="utf-8")
    return text.split(f"@{number}\t")[1].split("\n@")[0].splitlines()[1:]


def data(out):
    """The real subtitles of a few clips and some people of our own, with fingerprints of made-up packets."""
    keep, on, clips = [], False, []
    for l in (shipped / "subtitles.txt").read_text(encoding="utf-8").splitlines():
        if l.startswith("@"):
            f = l.split("\t")
            on = int(f[0][1:]) in CLIPS
            if on:
                clips.append((int(f[0][1:]), int(f[3])))
        if on:
            keep.append(l)
    out.mkdir(parents=True)
    (out / "subtitles.txt").write_text("\n".join(keep) + "\n", encoding="utf-8")
    rows = [(fnv(packet(c, n)), i << 16 | n // 10) for i, (c, packets) in enumerate(clips) for n in range(0, packets, 10)]
    (out / "fingerprints.bin").write_bytes(prints(b"OVH2", [struct.pack("<II", *c) for c in clips], rows))
    speech(out / "street.bin", [(*line[:4], i) for i, line in enumerate(STREET)])
    (out / "street.txt").write_text("".join(f"{i}\t{line[-1]}\n" for i, line in enumerate(STREET)), encoding="utf-8")
    halves = [half for call in POLICE for half in call[4:]]
    speech(out / "police.bin", [(*call[:4], (i * 2 + 2) << 16 | i * 2 + 1) for i, call in enumerate(POLICE)])
    (out / "police.txt").write_text("".join(f"{i}\t{half}\n" for i, half in enumerate(halves, 1)), encoding="utf-8")
    # Some of it in Russian: the radio for real, one of the two halves of the calls, and no street.
    ru, on, keep = out / "ru", False, []
    ru.mkdir()
    for l in (shipped / "ru" / "subtitles.txt").read_text(encoding="utf-8").splitlines():
        on = int(l.split("\t")[0][1:]) in CLIPS if l.startswith("@") else on
        keep += [l] * on
    (ru / "subtitles.txt").write_text("\n".join(keep) + "\n", encoding="utf-8")
    (ru / "police.txt").write_text("1\tПодозреваемый идёт пешком возле\n", encoding="utf-8")
    shutil.copy(shipped / "ru" / "names.txt", ru)
    if name == "pause":  # the others press rows by their English names
        shutil.copy(shipped / "ru" / "menu.txt", ru)
    shutil.copy(shipped / "songs.txt", out)
    (out / "lyrics").mkdir()
    (out / "lyrics" / "Fuerza Regida - Suzuki.lrc").write_text(WORDS, encoding="utf-8")
    # "old" starts without one, as after an installation. The scenes are laid out for these distances.
    if name != "old":
        ini = default_ini.read_text(encoding="utf-8")
        ini = ini.replace("tv_distance = 6", "tv_distance = 12").replace("street_distance = 12", "street_distance = 15")
        ini = ini.replace("police_chatter = no", "police_chatter = yes")
        if name == "chase":
            ini = ini.replace("line_colors = off", "line_colors = police")
        (out / "SubtitlesPlus.ini").write_text(ini, encoding="utf-8")
        if name == "language":  # there it's next to the .asi, for the menus of other mods
            (out / "SubtitlesPlus.ini").replace(out.parent / "SubtitlesPlus.ini")
    shutil.copy(shipped / "tv.txt", out)
    # What is said in Spanish, and as if one line of a trailer was, too: the game has its own line for that.
    spoken = (shipped / "spoken.txt").read_text(encoding="utf-8")
    line = next(l.split("\t")[0] for l in keep_video("e15f0d91") if "challenging role" in l)
    (out / "spoken.txt").write_text(f"{spoken}@e15f0d91\tvideo\n{line}\tEl papel más difícil de su vida.\n", encoding="utf-8")


shutil.rmtree(work, ignore_errors=True)
work.mkdir(parents=True)
cc = ["x86_64-w64-mingw32-gcc", "-O1", "-Wall", "-static"]
flags = {"refused": ["-DREFUSE"], "old": ["-DOLD"]}.get(name, [])
(work / "street.h").write_text("".join(f'{{{line[0]}, {line[2]}, "{line[3]}"}},\n' for line in STREET + POLICE))
subprocess.run(cc + ["-I", work, f"-DSPANISH={joaat('es')}u", f"-DSUZUKI=0x{SONGS[0]}", f"-DOTHER=0x{SONGS[1]}", f"-DTHIRD=0x{SONGS[2]}", "-o", work / "game.exe", here / "game.c", "-lgdi32"], check=True)
subprocess.run(cc + flags + ["-shared", "-o", work / "ViceHook.dll", here / "vicehook.c"], check=True)
data(work / "plugins" / "SubtitlesPlus")
shutil.copy(asi, work / "plugins" / "SubtitlesPlus.asi")
if name == "menu" and (real := os.environ.get("VISE_MENU")):
    shutil.copy(real, work / "vise-menu.asi")
elif name in ("menu", "language", "style", "pause"):
    subprocess.run(cc + ["-shared", "-o", work / "vise-menu.asi", here / "menu.c"], check=True)
if name == "pause":
    subprocess.run(cc + ["-shared", "-o", work / "vise_core.dll", here / "core.c"], check=True)
display = f":{80 + ['game', 'videos', 'street', 'chase', 'menu', 'lost', 'refused', 'old', 'late', 'language', 'style', 'pause'].index(name) + 20 * native}"
# A prefix of its own, so that no other run's window can take the focus.
own = work / "prefix"
shutil.copytree(prefix, own, symlinks=True, ignore=lambda d, _: ["drive_c"])
(own / "drive_c").symlink_to(Path(prefix).resolve() / "drive_c")
env = {"PATH": os.environ["PATH"], "HOME": os.environ["HOME"], "WINEPREFIX": str(own), "WINEDEBUG": "-all", "DISPLAY": display} | ({"NATIVE": os.environ.get("NATIVE", "1")} if native else {}) | ({"https_proxy": os.environ.get("https_proxy", "")} if "ONLINE" in os.environ else {})
screen = subprocess.Popen(["Xvfb", display, "-screen", "0", "1920x1080x24"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1)
win = lambda p: "Z:" + str(p).replace("/", "\\")
wine = "/usr/lib/wine/wine64" if Path("/usr/lib/wine/wine64").exists() else "wine"
mode = {"game": "lines", "refused": "pictures", "old": "pictures"}.get(name, name)
args = [win(work / "plugins" / "SubtitlesPlus.asi"), mode, win(work / "ViceHook.dll")]
if name == "game":
    for copy in ("mods", "scripts"):
        (work / copy).mkdir()
        shutil.copy(asi, work / copy)
        args += [win(work / copy / asi.name)]
    data(work / "scripts" / "SubtitlesPlus")
    if image := os.environ.get("GAME_IMAGE"):
        args += [win(Path(image).resolve())]


def play(*args):
    p = subprocess.Popen([wine, str(work / "game.exe"), *args], env=env, cwd=work, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
    for line in p.stdout:
        print(line.rstrip())
        if "SHOT" in line:
            subprocess.run(["import", "-display", display, "-window", "root", work / f"{line.split('SHOT ')[1].strip()}.png"])
    print("exit code", p.wait())
    for log in sorted(work.glob("*/**/SubtitlesPlus.log")):
        print(log.relative_to(work), log.read_text(encoding="utf-8"), sep="\n")


try:
    play(*args)
    if name == "old":
        made = work / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.ini"
        print("a new SubtitlesPlus.ini, the default one:", made.read_text(encoding="utf-8") == default_ini.read_text(encoding="utf-8"))
    if name == "menu":
        before, after = (d.read_text(encoding="utf-8").splitlines() for d in (default_ini, work / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.ini"))
        print("SubtitlesPlus.ini has", len(after), "lines, as before," if len(after) == len(before) else "lines, NOT AS BEFORE,", "and now says", [a for a, b in zip(after, before) if a != b])
        print("files:", sorted(f.name for f in (work / "plugins" / "SubtitlesPlus").iterdir()))
        play(args[0], "load", args[2])
finally:
    screen.terminate()
    screen.wait()
