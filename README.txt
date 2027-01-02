SUBTITLES PLUS 1.4.0
More subtitles for GTA VI: radio, podcasts, TV, phone videos, police radio and
people in the street, in the game's own subtitle style.


INSTALL

You need GTA VI build 1.0.2.1 and VISE 0.9.10 or later
(https://github.com/letilav0/VISE/releases), on any launcher that VISE runs
on: Vodka, Vodka Continued, Tequila, LMB, Darner, Suspect and others.

With the installer:

1. Close the game and unpack the whole zip.
2. Double-click Install.cmd. It looks for VISE on your computer, shows the
   launchers it's in, and copies the mod to the ones you choose. It asks before
   it switches off a mod that clashes with this one.

On Linux, for launchers that run the game with Proton or Wine: run
./install.sh. PengVIn runs the game without them, so the mod can't be used
there.

Windows may warn about a file from the internet. The installers are plain
text, so you can read what they do.

By hand:

1. Close the game.
2. Find VISE's plugins folder. It's next to vise_core.dll: beside the
   launcher's .exe, or in the mods, native or bin folder there.
3. Copy what is in this zip's plugins folder in there: SubtitlesPlus.asi and the
   SubtitlesPlus folder. The two have to stay next to each other.
4. If you have radio-subs.asi, remove it. Otherwise podcasts get two sets of
   subtitles.

To uninstall, start Uninstall.cmd (Linux: ./install.sh --uninstall) or delete
SubtitlesPlus.asi and the SubtitlesPlus folder.

Set Subtitles to On in the game's own settings. With Off or mission-only,
nothing from this mod shows either. Size, background and speaker names follow
those settings too.


WHAT GETS SUBTITLES

    Radio          All 20 podcast episodes, talk shows, DJs, jingles, news and
                   ads, with the speaker's name where it's known.
    TV and phone   234 videos, with the ones on Snapmatic and Weazel News.
                   Shows in another language get subtitles in yours.
    Street         Passers-by, clerks, gangs, the police, Jason and Lucia, and
                   the announcements on buses, trains and at the hospital.
    Police radio   Dispatch, helicopters, and officers who call in.

The text is in English, Spanish, Russian, French, Portuguese (Brazil) and
Italian, and follows the game's language. You can also choose one in the menu.
Street talk is in English, Spanish, French and Portuguese, and not in Russian
or Italian yet. What isn't translated shows in English. Most of the street
lines were written down by a machine, and much of the text was translated by
one, so expect a wrong word now and then.

When a song starts, you see its name on a small card. Lyrics aren't in it, but
you can add your own .lrc files: see READ ME.txt in SubtitlesPlus\lyrics.

Some videos have no subtitles: those with only music or no speech, four phone
videos that the mod can't tell from others yet, and three cartoon episodes on
TV.

When somebody on the radio or TV speaks Spanish, the Spanish is in grey, with
what it means underneath. "Foreign languages" in the menu can show only one
of the two.

What the game shows itself doesn't come up twice, and the radio and TV step
aside while the game shows a line of its own.


SETTINGS

The mod has its own page in the pause menu, under VISE Plugins, with VISE 1.2
or later. With any VISE it's also in VISE's own menu: press F4 or Insert, then
go to Extensions & Custom Menus and Subtitles Plus. Every kind of subtitle has
its own switch there: podcasts, talk shows, DJs, jingles, news, ads, song
names, TV, phone videos, people in the street, announcements, police chases,
police chatter and radios around you. Police chatter is about other crimes in
the city and is off unless you switch it on. Preset changes several at once:
Calm, Normal or Everything.

Headphones block surroundings: while you listen to the radio or a podcast on
foot, people, announcements and TVs around you get no subtitles.

Street priority decides who gets a subtitle when many people talk at once: the
conversation you are following, or whoever is nearest. Line colors gives whole
lines the color of the police, or of Jason and Lucia as well. The song card has
settings for its position, size, background and time.

To keep the screen calm, TVs only count within 6 meters, and people within 12.
Walls in between add to that. The police, Jason, Lucia and anybody who shouts
count from twice as far, megaphones from anywhere. A radio around you, like the
one in a safehouse, counts within 8 meters and while your own is off. The
radios of other cars never count. Once somebody's line was up, the rest of
their conversation counts from twice the street distance. Want more or less?
Change these distances in the menu, up to 100 meters.

The look can be changed too: size, background, edge and position. Auto, the
default, follows the game's settings. With anything else the mod draws its
subtitles itself, which needs the game borderless or in a window.

When you start to play, a note says that the mod runs, and another one if
there's a newer version. For that the mod asks GitHub once per start. It never
downloads or installs anything. Both can be switched off, and then it doesn't
go online.

Subtitles stay too long when you walk or drive away? Set a cutoff in meters for
TVs, people, shouts or the police radio.

The same settings are in SubtitlesPlus\SubtitlesPlus.ini, which the mod makes
the first time the game starts. Updates leave it alone.

With Native Settings 0.2.2 or later you can have them in the game's own
settings as well: close the game, move SubtitlesPlus.ini one folder up, next to
SubtitlesPlus.asi, and only then copy the section from
NativeSettings-SubtitlesPlus.xml into your NativeSettings.xml, the way its
first lines say. Both menus share the same settings.


IF SOMETHING LOOKS OFF

SubtitlesPlus\SubtitlesPlus.log says what the mod heard, and why a line came up
or didn't. Please add it when you report a bug.

You can correct any line yourself: subtitles.txt has the radio, tv.txt the
videos, street.txt the street and police.txt the police radio. Each explains
its format at the top.


Source code and bug reports: https://github.com/nemojinn/subtitles-plus
Licensed under the GNU GPL, version 3: see LICENSE.txt. Credits: credits.txt.
An unofficial fan mod, not affiliated with Rockstar Games or Take-Two.
