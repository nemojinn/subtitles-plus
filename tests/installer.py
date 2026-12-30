#!/usr/bin/env python3
"""The installer against folders laid out the way each launcher has them: installer.py <pwsh>.
Runs with PowerShell 7 on Linux. What needs Windows (drives, shortcuts, Windows PowerShell 5.1) isn't in here."""
import os, shutil, subprocess, sys, tempfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent
work = Path(tempfile.mkdtemp())
package, home = work / "package", work / "home"
local, roaming = home / "Local", home / "Roaming"


def touch(path, text=""):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


for name in ("SubtitlesPlus.asi", "SubtitlesPlus/tv.txt", "SubtitlesPlus/es/tv.txt"):
    touch(package / "plugins" / name, name * 100)
shutil.copytree(root / "installer", package / "installer")

# Where VISE is and what the list should call that place.
expected = {
    home / "Desktop" / "vodka-win64" / "mods": "Vodka", home / "Desktop" / "tequila-win64" / "mods": "Tequila",
    home / "Desktop" / "tequila-win64" / "native": "Tequila (native)", home / "Games" / "GTA" / "native": "Darner (native)",
    home / "Downloads" / "Larp" / "bin": "LarpCity", local / "AmericasLauncher" / "Runners" / "vodka-continued": "Vodka Continued",
    local / "Programs" / "LMB": "LMB (Larp More Better)", home / "Games" / "PengVIn": "PengVIn", local / "Suspect" / "native" / "v3" / "native": "Suspect (native)",
    work / "far" / "[odd] name & co" / "mods": "Vodka RDNA", home / "Documents" / "unknown": "VISE",
}
for exe in ("Desktop/vodka-win64/vodka.exe", "Desktop/tequila-win64/tequila.exe", "Desktop/tequila-win64/tequila-launcher.exe", "Desktop/tequila-win64/native/tequila-native.exe",
            "Games/GTA/darner.exe", "Games/GTA/native/darner.exe", "Downloads/Larp/bin/larp.exe", "Local/AmericasLauncher/Runners/vodka-continued/vodka-continued.exe",
            "Local/Programs/LMB/larp-launcher.exe", "Games/PengVIn/pengvin", "Local/Suspect/native/v3/suspect-native.exe", "Games/Foxhound/foxhound.exe", "Downloads/vodka-setup.exe"):
    touch(home / exe)
for at in expected:
    touch(at / "vise_core.dll")
touch(work / "far" / "[odd] name & co" / "vodka-rdna.exe")
touch(home / "Desktop" / "tequila-win64" / "mods" / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.log", "[    0.000] Subtitles Plus 1.2.0\n")
touch(home / "Desktop" / "tequila-win64" / "mods" / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.ini", "mine")
touch(home / "Desktop" / "tequila-win64" / "mods" / "plugins" / "SubtitlesPlus.asi", "old")
touch(home / "Games" / "PengVIn" / "vise.ini", "[vise]\nplugins_dir = asi\n")
touch(home / "Desktop" / "vodka-win64" / "mods" / "plugins" / "radio-subs.asi")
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
    odd = work / "far" / "[odd] name & co"
    # Only the launcher's settings lead to this one.
    touch(roaming / "app.skuza.vodka" / "launcher-config.json", '{"paths": {"larpExe": "%s"}}' % (odd / "vodka-rdna.exe"))
    out = run("-Folder", str(odd), "-Yes")
    print(out)
    assert all(m.is_file() for m in mods(odd / "mods"))
    shutil.rmtree(odd / "mods" / "plugins")
    found = {k: v for k, v in expected.items() if odd not in k.parents}  # paths in settings are looked for as Windows writes them
    run("-Yes", good=False)
    out = run(typed="0\n99\nx\n\n", good=False)
    print(out)
    lines = [line.strip() for line in out.splitlines()]
    for at, label in found.items():
        assert str(at) in lines, at
        said = lines[lines.index(str(at)) - 1]
        assert said.split("  ")[1] == label, (said, label)
    assert "Subtitles Plus 1.2.0 is in here" in out and any("Foxhound" in line for line in lines) and "Nothing was changed" in out
    assert not any(m.exists() for at in found for m in mods(at)[1:])
    print(out := run("-All", "-Yes"))
    for at in found:
        assert all(m.read_text().startswith("SubtitlesPlus") for m in mods(at)), at
    tequila, vodka = home / "Desktop" / "tequila-win64" / "mods", home / "Desktop" / "vodka-win64" / "mods"
    assert (tequila / "plugins" / "SubtitlesPlus" / "SubtitlesPlus.ini").read_text() == "mine"
    assert not (vodka / "plugins" / "radio-subs.asi").exists() and (vodka / "plugins" / ".disabled" / "radio-subs.asi").exists()
    print(run("-Uninstall", typed="A\ny\n"))
    assert not any(m.exists() for at in found for m in mods(at))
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
