#!/usr/bin/env bash
# Installs Subtitles Plus on Linux, for launchers that run the game with Proton
# or Wine, like PengVIn. Finds VISE by its vise_core.dll.
#   ./install.sh [--uninstall] [folder of your launcher]
set -u
version=1.4.0
package=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/plugins
if [ -t 1 ]; then c=$'\e[96m' y=$'\e[93m' g=$'\e[92m' r=$'\e[91m' w=$'\e[97m' d=$'\e[90m' n=$'\e[0m'; else c= y= g= r= w= d= n=; fi
stop() { printf '\n  %sX%s %s\n' "$r" "$n" "$1"; exit 1; }
good() { printf '    %s√%s %s\n' "$g" "$n" "$1"; }
step() { printf '\n  %s%s%s %s%s%s ────────────────────────────\n' "$y" "$1" "$n" "$w" "$2" "$n"; }

out=
if [ "${1:-}" = --uninstall ]; then out=yes; shift; fi
printf '\n  %s█▀▀▀ █  █ █▀▀▄ ▀█▀ █ ▀█▀ █   █▀▀ █▀▀▀%s   %s█▀▀█ █   █  █ █▀▀▀%s\n' "$c" "$n" "$y" "$n"
printf '  %s▀▀▀█ █  █ █▀▀▄  █  █  █  █   █▀  ▀▀▀█%s   %s█▀▀▀ █   █  █ ▀▀▀█%s\n' "$c" "$n" "$y" "$n"
printf '  %s▀▀▀▀ ▀▀▀▀ ▀▀▀   ▀  ▀  ▀  ▀▀▀ ▀▀▀ ▀▀▀▀%s   %s▀    ▀▀▀ ▀▀▀▀ ▀▀▀▀%s\n' "$c" "$n" "$y" "$n"
what=Installer none='No VISE here (its Windows version, 0.9.10 or later). Get it from https://github.com/letilav0/VISE/releases'
if [ -n "$out" ]; then what=Uninstaller none='Subtitles Plus is in none of the places with VISE.'; fi
printf '  %s%s · version %s · for GTA VI with VISE%s\n' "$d" "$what" "$version" "$n"
[ -f "$package/SubtitlesPlus.asi" ] || stop 'The plugins folder is missing. Unpack the whole zip first, then start this again.'

plugins_of() { # the folder VISE takes plugins from
    local own=
    [ -f "$1/vise.ini" ] && own=$(sed -n 's/^[[:space:]]*plugins_dir[[:space:]]*=[[:space:]]*\([^;#]*\).*/\1/p' "$1/vise.ini" | tr -d '\r"' | sed 's/[[:space:]]*$//' | tail -n 1 | tr '\\' '/')
    case $own in '') echo "$1/plugins" ;; /*) echo "$own" ;; *) echo "$1/$own" ;; esac
}
look() { timeout 25 find "$@" -maxdepth 7 \( -name node_modules -o -name .cache -o -name .git -o -name proc \) -prune -o \( -name vise_core.dll -o -name libvise_core.so \) -print 2>/dev/null; }

step 1/3 'Looking for VISE'
if [ -n "${1:-}" ]; then roots=("$1"); [ -d "$1" ] || stop "There is no folder $1"; else
    roots=("$HOME"); for m in /mnt /media /run/media; do [ -d "$m" ] && [ -n "$(ls -A "$m" 2>/dev/null)" ] && [ -z "${INSTALLER_HOME_ONLY:-}" ] && roots+=("$m"); done
fi
places=() native=()
while IFS= read -r file; do
    case $file in *.so) native+=("$(dirname "$file")") ;; *) places+=("$(dirname "$file")") ;; esac
done < <(look "${roots[@]}" | sort -u)
if [ -n "$out" ]; then
    kept=(); for p in "${places[@]+"${places[@]}"}"; do [ -f "$(plugins_of "$p")/SubtitlesPlus.asi" ] && kept+=("$p"); done; places=("${kept[@]+"${kept[@]}"}")
fi
for p in "${native[@]+"${native[@]}"}"; do printf "    %s!%s %s has VISE for Linux, which can't load this mod.\n      Use VISE's Windows version with Proton there.\n" "$y" "$n" "$p"; done
[ ${#places[@]} -gt 0 ] || stop "$none"
echo
for i in "${!places[@]}"; do printf '    %s%2d%s  %s\n' "$y" $((i + 1)) "$n" "${places[$i]}"; done
echo
pick=1
if [ ${#places[@]} -gt 1 ]; then
    while :; do
        printf '    %sWhich one? Its number:%s ' "$w" "$n"; read -r pick || pick=
        [ -n "$pick" ] || stop 'Nothing was changed.'
        [[ $pick =~ ^[0-9]{1,3}$ ]] && [ "$((10#$pick))" -ge 1 ] && [ "$((10#$pick))" -le ${#places[@]} ] && break
    done
else
    printf '    %sGo on? [Y/n]%s ' "$w" "$n"; read -r answer || answer=
    case $answer in [nN]*) stop 'Nothing was changed.' ;; esac
fi
vise=${places[$((10#$pick - 1))]} to=$(plugins_of "${places[$((10#$pick - 1))]}")

step 2/3 'Checking'
if ps -eo args= 2>/dev/null | grep -F -- "$vise/" | grep -qv 'install.sh\|grep'; then stop 'The game is running. Close it, then start this again.'; fi
good 'The game is closed'
if [ -n "$out" ]; then
    step 3/3 'Taking Subtitles Plus out'
    (cd "$package" && find . -type f -print0) | while IFS= read -r -d '' file; do rm -f -- "$to/$file"; done
    find "$to/SubtitlesPlus" -depth -type d -empty -delete 2>/dev/null
    good "$to"
    [ -d "$to/SubtitlesPlus" ] && printf '      %sYour settings are still in SubtitlesPlus.%s\n' "$d" "$n"
    exit 0
fi
for clash in Overheard.asi radio-subs.asi; do
    [ -f "$to/$clash" ] || continue
    mkdir -p "$to/.disabled" && mv -n "$to/$clash" "$to/.disabled/" && good "$clash does the same job, so it's in .disabled now"
done
step 3/3 'Copying Subtitles Plus'
mkdir -p "$to" && cp -r "$package/." "$to/" || stop "No permission to write to $to"
good "$to"
printf '\n    %sSubtitles Plus %s is installed.%s\n\n' "$g" "$version" "$n"
printf '    %sIn the game%s   set Subtitles to On in its settings\n    %sMod options%s   F4 or Insert > Extensions & Custom Menus > Subtitles Plus\n' "$w" "$n" "$w" "$n"
