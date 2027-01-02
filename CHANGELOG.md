# Changelog

## Subtitles Plus v1.4.0

### New

- Italian for the radio, podcasts, TV, phone videos and police radio.
- French for all of the street talk, about 418,000 lines.
- Settings page in the pause menu, under VISE Plugins. Needs VISE 1.2 or later. The page in VISE's own menu stays.
- The menu is in the language of the subtitles, and has presets: Calm, Normal and Everything.
- The name of a song comes up on a small card once the DJ is done talking. Position, size, background and time can be changed.
- Support for your own `.lrc` lyrics files, in `SubtitlesPlus\lyrics`. No lyrics are included.
- Subtitles for the announcements on buses, trains and at the hospital, with a switch.
- Separate switches for police chases, which are about you, and police chatter, which is about other crimes.
- Headphones block surroundings: no subtitles for people, announcements and TVs around you while you listen to the radio or a podcast on foot.
- Line colors: blue for the police, and optionally orange for Jason and green for Lucia. Off by default.
- Street priority: stay with the conversation you are following, or go to whoever is nearest.
- Conversation distance and police radio distance.

### Changed

- People count by how far away they sound, so walls make a difference. The default distances are now 12 meters for the street, 6 for TVs and 4 for the police radio.
- Police chatter is off by default. Police calls about you go before everything else on the street.
- More lines say who is talking: DJ, News, Ad, Jingle or Stranger where there is no name.
- Spanish TV shows have their translation in white and no longer start with "In Spanish:".
- The mod reads the game's memory less often, and the log says how much time it takes.

### Fixed

- Conversations broke off after a line or two.
- Long lines stopped after their first part, or went away while the person was still talking.
- The readme and the Linux installer named PengVIn, which can't load this mod.

Thanks to KandoOo777 for the street talk in French and the ideas for the police radio, and primefield for finding out why conversations broke off.

## Subtitles Plus v1.3.0

### New

- New installer. It finds VISE with any launcher, such as Vodka, Vodka Continued, Tequila, LMB, Darner and Suspect, and can install to several at once. The one you played last is on top, and backups and downloads stay out of the list.
- Installer for Linux, for launchers that use Proton such as PengVIn.
- Spanish for all of the street talk, about 418,000 lines. 1.2 had 51,000.
- Portuguese (Brazil) for the radio, podcasts, TV, phone videos, police radio and street talk.
- Two languages at once: when somebody on the radio or TV speaks Spanish, the Spanish is in grey and its translation underneath. The new setting Foreign languages shows both, the original only or the translation only.
- French for the 90 videos added in 1.2, and for the police calls that were still in English.
- English for about 1,000 radio lines that are spoken in Spanish, for example on Cocoteo FM and La Ola.
- Subtitles for radios around you, like the one in a safehouse, with a switch and a distance in the menu.
- The settings can also be in the game's own menu, with Native Settings. Both menus share them. With VISE 1.2.1, Native Settings 0.2.2 needs a fix that isn't out yet.
- Changes in `SubtitlesPlus.ini` work while the game runs.

### Changed

- Shorter names for the notification settings and for two sections of the menu.

### Fixed

- Radio, street and police radio subtitles in versions that decode the game's sound in another way. Not confirmed on Darner yet.
- French for the lines spoken in Spanish on the radio and TV, which was partly garbled.
- French for the police radio: many calls were translated too literally, and names of shops and streets now stay as they are.

Thanks to agl0503 for the street talk in Spanish, gugutab and phillipeque for the Portuguese translation, and JGtm for the settings in the game's own menu.

## Subtitles Plus v1.2.0

### New

- French for the radio, podcasts, police radio, and most of the TV and phone videos.
- 90 more videos with subtitles: Snapmatic, Weazel News and Megamundo News reports, shows and ads.
- Spanish for the short lines that people in the street say most, about 51,000, and for the GPS voice.
- Options for the size, background, edge and position of the mod's subtitles. Auto, the default, follows the game's settings.
- Cutoff distances in meters for TVs, people, shouts and the police radio.
- A note when the game's own subtitles are off or mission-only, since nothing shows then.
- A note when the mod starts, and one when a new version is out. The mod asks GitHub once per start and never downloads anything. Each note can be switched off.
- Support for more native versions, like Vodka Continued 1.1.4's. Not tested there yet.

### Changed

- Subtitles go away sooner when you walk or drive away.
- Improved Russian for the police radio and names.
- Corrected English subtitles for the GPS voice.

### Fixed

- Some phone videos showed the subtitles of another video.

Thanks to KandoOo777 for the French translation and ideas, matveef2016-hash for the Russian corrections, icheered and Kronik19 for ideas, and primefields for pointing out the GPS voice.

## Subtitles Plus v1.1.0

- Subtitles follow the game's language, or the one chosen in the menu.
- Spanish and Russian for the radio, podcasts, TV, phone videos and police radio. Street talk is still in English.

Thanks to matveef2016-hash for the Russian translation, and to PotentialLegend, nights and yulzer_y for reporting bugs.

## Subtitles Plus v1.0.2

- Support for Tequila 0.8.1. Its native version is supported but still untested.
- After changing the channel on a TV, the subtitles of the previous channel no longer stay on.

## Subtitles Plus v1.0.0

- First release.
