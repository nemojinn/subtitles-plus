# Subtitles Plus

![Subtitles Plus](images/cover.png)

Adds the subtitles GTA VI is missing: radio, podcasts, TV, phone videos, police radio and street talk. Same look as the game's own.

**Supported languages:** English, Spanish, Russian, French, Portuguese (Brazil), Italian

## What's new in 1.4

- **Italian:** radio, podcasts, TV, phone videos and police radio.
- **French street talk**, by KandoOo777: all of it, about 418,000 lines.
- **Settings in the pause menu**, under VISE Plugins, in the language of the subtitles. With presets: Calm, Normal and Everything.
- **Song names** on a small card when a song starts. You can also add your own `.lrc` lyrics files.
- **Announcements** on buses, trains and at the hospital.
- **Police chases and police chatter** have a switch each. Chatter about other crimes is off by default.
- **Better street talk:** conversations no longer break off, lines stay as long as the voice, and only people you can really hear get subtitles.
- **Headphones:** while you listen to the radio on foot, the world around you gets no subtitles.
- **Line colors** for the police, Jason and Lucia. Optional.

The full list is in the [changelog](CHANGELOG.md).

## Features

- **Radio and podcasts:** all 20 podcast episodes, talk shows, DJs, jingles, news and ads, and the name of each song when it starts.
- **TV and phone:** 234 videos, with the ones on Snapmatic and Weazel News. Shows in another language get subtitles in yours.
- **Street:** passers-by, clerks, gangs, the police, Jason and Lucia, and the announcements on buses, trains and at the hospital.
- **Police radio:** over a million calls from dispatch, helicopters and officers.
- **[Its own menu](#settings):** switch each kind of subtitle on or off in the game, and set how near people and TVs have to be.
- **Looks like the game:** same subtitle box, same size, and the speaker's name where it's known. What the game already shows never comes up twice.

## Supported languages

| | English | Spanish | Russian | French | Portuguese (Brazil) | Italian |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| Radio and podcasts | 100% | 100% | 100% | 99% | 99% | 99% |
| TV and phone | 100% | 100% | 100% | 99% | 99% | 97% |
| Police radio | 100% | 100% | 100% | 99% | 99% | 100% |
| [Street](#street-talk) | 100% | 100% | 0% | 99% | 99% | 0% |

That's how much of the text is translated. What isn't shows in English.

The mod follows the game's language. You can also pick one in the menu. When somebody on the radio or TV speaks Spanish, you see the Spanish in grey and what it means underneath. [The menu](#settings) can show only one of the two. In the Spanish version they keep their original words.

Song lyrics aren't included, but the mod can show [your own](#your-own-lyrics). Most of the street lines were transcribed by a machine, so expect a wrong word now and then. Most of the Spanish was translated by an AI, and not all of it has been checked, the French is a first version completed by an AI, and its street talk a machine translation, most of the Portuguese was made with the help of an AI, the Italian was translated by an AI, and [corrections are welcome](#help-improve-the-mod).

Missing your language? [Help translate it](#help-improve-the-mod).

### Videos still without subtitles

Not every video has subtitles yet:

- Most of those without have only music or no speech at all. Songs are left out, since lyrics aren't included.
- Four short phone videos are as long and as large as another one, and the mod can't tell them apart yet.
- Three cartoon episodes on TV don't have subtitles.

Found another one? Fan-made subtitles are welcome: open an [issue](https://github.com/nemojinn/subtitles-plus/issues/new) with what is said and when, and the `Video` line for it from `SubtitlesPlus\SubtitlesPlus.log`. You'll be named in the changelog.

### Street talk

Spanish, French and Portuguese have it all. In Russian and Italian it's still in English. It's by far the biggest part of the mod: about 418,000 lines, against 31,000 for all of the radio and podcasts. Translating it well takes a long time.

**Want to help?** Translate [`data/street.txt`](data/street.txt) into Russian, Italian or another language and send it in, and it goes into the next version with your name in the credits. It doesn't have to be complete: lines you leave out stay in English, so even a few thousand are useful.

- Open an [issue](https://github.com/nemojinn/subtitles-plus/issues/new) before you start, so two people don't translate the same lines. A Russian version is already in the works.
- Change only the text. Keep the number at the start of each line, and the tabs and times.
- Send the file as a zip in that issue, or open a pull request with it as `data/<language>/street.txt`.

## Install

You need GTA VI build 1.0.2.1 and [VISE](https://github.com/letilav0/VISE/releases) 0.9.10 or later, on any launcher that VISE runs on: Vodka, Vodka Continued, Tequila, LMB, Darner, Suspect and others. Download the zip from [Releases](https://github.com/nemojinn/subtitles-plus/releases).

**With the installer:** close the game, unpack the whole zip and double-click `Install.cmd`. It looks for VISE on your computer, shows the launchers it's in with the one you played last on top, copies the mod to the ones you choose with the arrow keys and Space, and asks before it switches off a mod that clashes with this one.

**On Linux**, for launchers that run the game with Proton or Wine: run `./install.sh`. PengVIn runs the game without them, so this mod can't be used there.

**By hand:**

1. Close the game.
2. Find VISE's `plugins` folder. It's next to `vise_core.dll`: beside the launcher's `.exe`, or in the `mods`, `native` or `bin` folder there.
3. Copy `SubtitlesPlus.asi` and the `SubtitlesPlus` folder into it, next to each other.
4. If you have `radio-subs.asi`, remove it. Otherwise podcasts get two sets of subtitles.

**Set Subtitles to On in the game's own settings.** With Off or mission-only, nothing from this mod shows either. The mod tells you when that's the case.

To uninstall, run `Uninstall.cmd` (on Linux `./install.sh --uninstall`) or delete the same two things.

## Settings

The mod has its own page in the pause menu, where you can switch each kind of subtitle on or off: podcasts, talk shows, DJs, jingles, news, ads, song names, TV, phone videos, people in the street, announcements, police chases, police chatter and radios around you. Police chatter, which is about other crimes in the city, is off unless you switch it on.

- **In the pause menu**, with VISE 1.2 or later: go to **VISE Plugins**, then **Subtitles Plus**.
- **In VISE's menu**, with any version: press F4 or Insert, then go to **Extensions & Custom Menus** and **Subtitles Plus**.

![The way to the Subtitles Plus page in VISE's menu](images/menu.png)

Both have the same settings, in the language of the subtitles. **Preset** changes several at once: Calm has no street, police radio, ads or jingles, Normal is how the mod comes, and Everything also shows what is farther away and the police chatter. Custom is your own mix.

**Street priority** decides who gets a subtitle when more people talk than there is room for. Conversation stays with the one you are following until it ends, and Nearest goes to whoever is clearly closer. Police calls about you go first either way.

**Headphones block surroundings** leaves out people, announcements and TVs around you while you listen to the radio or a podcast on foot.

**Line colors** gives whole lines the color of the speaker: the police (blue), or Jason (orange) and Lucia (green) as well.

**Song name:** the name of a song comes up on a small card once it has begun and the DJ is done talking. Under **Look** you can choose where the card goes, how large it is, what is behind it and for how many seconds it stays.

**Foreign languages** decides what you see when somebody speaks another language: both (the original in grey, the translation underneath), the original only, or the translation only. For now it works for Spanish on the radio and TV, like Cocoteo FM or the shows on Megamundo. Lines that mix both languages stay as they are said.

Under **Look of these subtitles** you can choose the size, background, edge and position. Auto, the default, puts them in the game's own subtitle box, so they have the size and background from the game's settings. With anything else the mod draws its subtitles itself, which needs the game borderless or in a window. The game's own subtitles stay the way they are.

When you start to play, a note says that the mod runs, and another one if there's a newer version. For that the mod asks GitHub once per start. It never downloads or installs anything, and both notes can be switched off. With **Update notification** off, the mod doesn't go online at all.

Changes work right away. The same settings are in `SubtitlesPlus\SubtitlesPlus.ini`, which the mod makes at its first start. What you change in the file works while the game runs, too, except for the check for a new version.

**In the game's own settings:** with [Native Settings](https://gitlab.com/rdtg/native-settings) 0.2.2 or later you can have them there as well. Close the game, move `SubtitlesPlus.ini` one folder up, next to `SubtitlesPlus.asi`, and only then copy the section from `NativeSettings-SubtitlesPlus.xml` into your `NativeSettings.xml`, the way the first lines of that file say. Both menus share the same settings: what you change in one shows in the other. With VISE 1.2.1, Native Settings 0.2.2 needs a fix that isn't out yet.

To keep the screen calm, TVs only count within 6 meters, and people within 12. Walls in between add to that, just as they make a voice harder to hear. The police, Jason, Lucia and anybody who shouts count from twice as far, and megaphones from anywhere. A radio around you, like the one in a safehouse, counts within 8 meters and while your own is off. The radios of other cars never count. Once somebody's line was up, the rest of their conversation counts from twice the street distance, so that it doesn't break off. Want more on the screen? Raise the street distance and the TV distance, up to 100 meters. Want less? Switch off People in the street or Police chases (what the police radio says about you). Do subtitles stay too long when you walk or drive away? Set a cutoff in meters for TVs, people, shouts or the police radio. Conversations and the police radio have distances of their own in the menu, too.

### Your own lyrics

The mod can show the words of a song if you have an `.lrc` file for it, the kind that many music players use. It comes with none. Put the file into `SubtitlesPlus\lyrics` and name it after the song, like `Artist - Song.lrc` or just `Song.lrc`. The names of all the songs are in `SubtitlesPlus\songs.txt`.

## Building

With Rust 1.98.1 and mingw-w64:

```sh
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-pc-windows-gnu
sh package.sh target/x86_64-pc-windows-gnu/release/subtitles_plus.dll
```

`cargo test` checks the rules and the data files. `tests/fakegame/run.py` plays the finished mod against a stand-in for the game (needs Wine and Xvfb). `tools/run.sh` rebuilds the data files.

## Help improve the mod

You don't need to know how to code.

**Translations.** Much of the text was translated by an AI, and only one or two people per language have gone through it, so a native speaker will find things to fix. If you speak one of them, corrections are very welcome, even for a single line:

- **The easy way:** open a [translation fix](https://github.com/nemojinn/subtitles-plus/issues/new?template=translation.yml) and write how the line should read.
- **With a pull request:** edit the files in [`data/es`](data/es), [`data/ru`](data/ru), [`data/fr`](data/fr), [`data/pt`](data/pt) or [`data/it`](data/it). Change only the text, and leave the numbers, times and tabs as they are.
- **A new language:** open an issue first, so two people don't translate the same thing. Each language is a folder in `data/` with the same files as the English.

**Bugs.** Open a [bug report](https://github.com/nemojinn/subtitles-plus/issues/new?template=bug.md), say where in the game it happened, and attach `SubtitlesPlus\SubtitlesPlus.log`. The log says what the mod heard, and why a line came up or didn't.

**Code.** Pull requests are welcome. For something bigger, open an issue first so we can talk about it.

If your fix or report gets used, your name goes in the changelog. What you send in is shared under the same license as the mod.

## Credits and license

Made by nemo, with code and research by Claude (Anthropic). It builds on radio-subs, Veyra-LocalizationPlus, gamesub-overlay, LeonidaPedia, SixNG, VISE and others: see [credits.txt](credits.txt).

GNU GPL, version 3. An unofficial fan mod, not affiliated with Rockstar Games or Take-Two. It has no files from the game in it.

<!-- portwatch-verify-jtnnxzn1hzfz -->
