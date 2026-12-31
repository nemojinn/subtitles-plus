#!/usr/bin/env python3
"""The installer against folders laid out the way each launcher has them: installer.py <pwsh>.
Runs with PowerShell 7 on Linux. What needs Windows (drives, shortcuts, Windows PowerShell 5.1) isn't in here."""
import os, shutil, subprocess, sys, tempfile, time
from pathlib import Path

root = Path(__file__).resolve().parent.parent
work = Path(tempfile.mkdtemp(prefix="games", dir=Path.home()))  # not in /tmp, which counts as a place for copies
package, home = work / "package", work / "home"
local, roaming = home / "Local", home / "Roaming"


def touch(path, text=""):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


for name in ("SubtitlesPlus.asi", "SubtitlesPlus/tv.txt", "SubtitlesPlus/es/tv.txt"):
    touch(package / "plugins" / name, name * 100)
shutil.copytree(root / "installer", package / "installer")

# The launchers the list should have, what it should call them, and where VISE is in each.
expected = {
    home / "Desktop" / "vodka-win64": ("Vodka", ["mods"]), home / "Desktop" / "tequila-win64": ("Tequila", ["mods", "native"]),
    home / "Games" / "GTA": ("Darner", ["native"]), home / "Downloads" / "Larp" / "bin": ("LarpCity", ["."]),
    local / "AmericasLauncher" / "Runners" / "vodka-continued": ("Vodka Continued", ["."]), local / "Programs" / "LMB": ("LMB (Larp More Better)", ["."]),
    home / "Games" / "PengVIn": ("PengVIn", ["."]), local / "Suspect" / "native" / "v3": ("Suspect", ["native"]),
}
# And what should only show when asked for: no launcher there, a backup, a second one in Downloads.
copies = [home / "Documents" / "gta" / "unknown", home / "Desktop" / "vodka backup", home / "Downloads" / "tequila-win64" / "mods"]
odd = work / "far" / "[odd] name & co"
for exe in ("Desktop/vodka-win64/vodka.exe", "Desktop/tequila-win64/tequila.exe", "Desktop/tequila-win64/tequila-launcher.exe", "Desktop/tequila-win64/native/tequila-native.exe",
            "Games/GTA/darner.exe", "Games/GTA/native/darner.exe", "Downloads/Larp/bin/larp.exe", "Local/AmericasLauncher/Runners/vodka-continued/vodka-continued.exe",
            "Local/Programs/LMB/larp-launcher.exe", "Games/PengVIn/pengvin", "Local/Suspect/native/v3/suspect-native.exe", "Games/Foxhound/foxhound.exe", "Downloads/vodka-setup.exe",
            "Desktop/vodka backup/vodka.exe", "Downloads/tequila-win64/tequila.exe"):
    touch(home / exe)
vises = [at / sub for at, (_, subs) in expected.items() for sub in subs]
for at in [*vises, *copies, odd / "mods"]:
    touch(at / "vise_core.dll")
touch(odd / "vodka-rdna.exe")
# When each was played last: this one now, that one some days ago.
touch(home / "Games" / "PengVIn" / "vise.log")
touch(home / "Desktop" / "vodka-win64" / "mods" / "vise.log")
os.utime(home / "Desktop" / "vodka-win64" / "mods" / "vise.log", (time.time() - 3 * 86400,) * 2)
touch(home / "Desktop" / "tequila-win64" / "mods" / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.log", "[    0.000] Subtitles Plus 1.2.0\n")
touch(home / "Desktop" / "tequila-win64" / "mods" / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.ini", "mine")
touch(home / "Desktop" / "tequila-win64" / "mods" / "plugins" / "SubtitlesPlus.asi", "old")
touch(home / "Games" / "PengVIn" / "vise.ini", "[vise]\nplugins_dir = asi\n")
touch(home / "Desktop" / "vodka-win64" / "mods" / "plugins" / "radio-subs.asi")
os.utime(home / "Desktop" / "tequila-win64" / "mods" / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.log", (time.time() - 5 * 86400,) * 2)
env = os.environ | {"LOCALAPPDATA": str(local), "APPDATA": str(roaming), "USERPROFILE": str(home), "DOTNET_SYSTEM_GLOBALIZATION_INVARIANT": "1"}


def run(*args, typed="", good=True):
    p = subprocess.run([sys.argv[1], "-NoProfile", "-File", str(package / "installer" / "install.ps1"), *args], input=typed, env=env, capture_output=True, text=True)
    if (p.returncode == 0) != good:
        sys.exit(f"exit code {p.returncode} for {args}\n{p.stdout}\n{p.stderr}")
    return p.stdout


def mods(at):
    plugins = at / ("asi" if at.name == "PengVIn" else "plugins")
    return (plugins / "SubtitlesPlus.asi", plugins / "SubtitlesPlus" / "es" / "tv.txt")


try:
    # Only the launcher's settings lead to this one.
    touch(roaming / "app.skuza.vodka" / "launcher-config.json", '{"paths": {"larpExe": "%s"}}' % (odd / "vodka-rdna.exe"))
    out = run("-Folder", str(odd), "-Yes")
    print(out)
    assert all(m.is_file() for m in mods(odd / "mods"))
    shutil.rmtree(odd / "mods" / "plugins")
    run("-Yes", good=False)
    out = run(typed="0\n99\nx\nm\n\n", good=False)
    print(out)
    first, rest = out.split("Not shown: 3 other copies")
    lines = [line.strip() for line in first.splitlines()]
    for at, (label, _) in expected.items():
        assert str(at) in lines, at
        said = lines[lines.index(str(at)) - 1]
        assert said.split("  ")[1] == label, (said, label)
    assert lines[lines.index(str(home / "Games" / "PengVIn")) - 1].startswith("1  PengVIn  played today")
    assert "2  Vodka  played 3 days ago" in first and "update 1.2.0 to 1.4.0" in first
    assert not any(str(at) in first for at in copies) and "vodka backup" in rest and str(copies[0]) in rest
    assert any("Foxhound" in line for line in out.splitlines()) and "Nothing was changed" in out
    assert not any(m.exists() for at in vises for m in mods(at)[1:])
    print(out := run("-All", "-Yes"))
    for at in vises:
        assert all(m.read_text().startswith("SubtitlesPlus") for m in mods(at)), at
    tequila, vodka = home / "Desktop" / "tequila-win64" / "mods", home / "Desktop" / "vodka-win64" / "mods"
    assert (tequila / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.ini").read_text() == "mine"
    assert not (vodka / "plugins" / "radio-subs.asi").exists() and (vodka / "plugins" / ".disabled" / "radio-subs.asi").exists()
    assert not any(m.exists() for at in copies for m in mods(at))
    print(run("-Uninstall", typed="A\ny\n"))
    assert not any(m.exists() for at in vises for m in mods(at))
    assert (tequila / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.ini").exists() and not (vodka / "plugins" / "SubtitlesPlus").exists()
    # The one for Linux, for a launcher that runs under Proton, and one that runs VISE for Linux.
    touch(home / "Games" / "native-one" / "libvise_core.so")
    shutil.copy(root / "installer" / "install.sh", package)
    linux = lambda typed, *args: subprocess.run(["bash", str(package / "install.sh"), *args], input=typed, env=env | {"HOME": str(home)}, capture_output=True, text=True)
    out = linux("99\n\n").stdout
    print(out)
    number = next(line.split()[0] for line in out.splitlines() if "PengVIn" in line)
    assert "native-one" in out
    p = linux(number + "\n")
    print(p.stdout, p.stderr)
    pengvin = home / "Games" / "PengVIn"
    assert p.returncode == 0 and all(m.is_file() for m in mods(pengvin))
    p = linux("y\n", "--uninstall", str(pengvin))
    print(p.stdout, p.stderr)
    assert p.returncode == 0 and not (pengvin / "asi" / "SubtitlesPlus").exists() and not mods(pengvin)[0].exists()
    print("ALL GOOD")
finally:
    shutil.rmtree(work)
