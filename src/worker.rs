//! Loads the files, waits for the game and then keeps the stage up to date.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HMODULE};
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleFileNameW, GetModuleHandleExW,
    GetModuleHandleW,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::core::w;

use crate::card::Style;
use crate::clips::{Clip, Kind, Library};
use crate::cost;
use crate::director::{AT_ONCE, Director, Nearby, ONLY_SPOKEN, Radio, SETTLED_MS, THEIRS, Track, View, Why};
use crate::ears::{Ears, Heard};
use crate::game::{Game, Options};
use crate::language::{self, Words};
use crate::log::{self, log};
use crate::menu::{self, Menu, Own, Page, Search, Texts};
use crate::pause::{self, Pause};
use crate::screens::Playing;
use crate::settings::{self, Draw, Settings, Watch, foreign};
use crate::songs::{self, Names};
use crate::stage::Want;
use crate::street::{Screen, Street, bare};
use crate::talk::{Book, Talk};
use crate::vicehook::{self, Hook, stage};
use crate::window::{self, Look};
use crate::{hook, paint, update};

const TICK: Duration = Duration::from_millis(15);
/// With nothing to show or to follow, it does a whole round this often. Each one
/// reads the game's memory a few dozen times, which takes far longer on Linux.
const QUIET: Duration = Duration::from_millis(90);
/// How often to look at the game's options.
const OPTIONS: Duration = Duration::from_millis(250);
/// VISE loads along with Vodka; if it isn't here by now it isn't coming.
const WAIT_FOR_VISE: Duration = Duration::from_secs(20);
/// Lines may go unseen for this long before our window takes over: with our
/// script running, and without. VISE starts its scripts along with the story.
const PATIENCE: [Duration; 2] = [Duration::from_secs(8), Duration::from_secs(60)];
/// The game's subtitles have been off for this long while somebody plays, so we
/// say that.
const OFF: Duration = Duration::from_secs(5);
/// A note in our window stays this long.
const NOTE: Duration = Duration::from_secs(9);
/// How often to look for VISE's menu until it's there, and after how many times
/// to say that it isn't.
const LOOK: Duration = Duration::from_secs(1);
const LOOKS: u32 = 60;
/// VISE can have its functions for the pause menu some time after the start.
const GIVE_UP: Duration = Duration::from_secs(600);
/// What is chosen there goes into the file once nothing has changed for this
/// long.
const SAVE: Duration = Duration::from_millis(500);
/// The game has loaded what it plays videos with by then, or never will.
const WAIT_FOR_VIDEOS: Duration = Duration::from_secs(60);
/// We know a clip within a fifth of a second. If the game has been playing it
/// for this long and we still don't, something is wrong.
const DEAF: Duration = Duration::from_secs(4);
/// Somebody has been playing this long and nothing has made a sound.
const NO_SOUND: Duration = Duration::from_secs(10);
/// Somebody in the street has said something by then.
const SILENT: Duration = Duration::from_secs(300);
/// How often we see what is chosen in the pause menu.
const POLL: Duration = Duration::from_millis(100);
/// How often we look at what the station plays while there's something to show for
/// songs.
const SONGS: Duration = Duration::from_millis(100);
/// Tells the lines of the street from the clips of the library.
const STREET: u32 = 1 << 31;
/// Stands for the clip of what we have to say ourselves.
const NOTICE: u32 = u32::MAX - 1;
/// And this for a song.
const SONG: u32 = u32::MAX - 2;
/// So many of the game's own lines go into the log.
const MOST: u32 = 600;
/// How often we look for a radio close by.
const LOOK_AROUND: Duration = Duration::from_millis(250);
/// The log tells of a radio again when it comes closer than this, in meters.
const NEAR: f32 = 15.0;
/// How often the log says how late lines came, if there were any.
const SUM_UP: Duration = Duration::from_secs(180);

fn path_of(module: HMODULE) -> PathBuf {
    let mut name = [0u16; 1024];
    // SAFETY: our own module, and a buffer of the length given.
    let n = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&name[..n]))
}

/// Whether no other copy runs in this game. Two of them, say one in mods and
/// one in plugins, would show every line twice. The name is the one that this
/// mod had before its first release, so that an old copy counts too.
fn first_copy() -> bool {
    let name: Vec<u16> = format!("Overheard in {}\0", std::process::id()).encode_utf16().collect();
    // SAFETY: a zero-terminated name. The mutex stays for as long as the game
    // runs; it only has to exist.
    unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()).is_null() || GetLastError() != ERROR_ALREADY_EXISTS }
}

/// The language that the game would start in: Windows's own, or the one that
/// was chosen in Tequila.
fn systems_language() -> &'static str {
    let chosen = std::env::var("LARP_GAME_LANGUAGE").unwrap_or_default();
    if !matches!(&chosen.trim().to_ascii_lowercase()[..], "" | "auto" | "default" | "system") {
        return language::of_a_locale(chosen.trim());
    }
    let mut name = [0u16; 85];
    // SAFETY: a buffer of the length given.
    let n = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    language::of_a_locale(&String::from_utf16_lossy(&name[..(n - 1).max(0) as usize]))
}

/// Where our folder is: next to the .asi. VISE can watch its plugins for changes,
/// and then it loads a copy out of a folder of its own.
fn folder(asi: &Path) -> PathBuf {
    let copied = asi.parent().filter(|parent| parent.file_name().is_some_and(|name| name == ".vise-hot"));
    copied.unwrap_or(asi).with_file_name("SubtitlesPlus")
}

/// Keeps us loaded until the game ends, also if VISE lets go of its plugins sooner:
/// our threads still run.
fn stay(module: HMODULE) {
    let mut same = std::ptr::null_mut();
    // SAFETY: any address inside our own module says which one it is.
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
            module as *const u16,
            &mut same,
        )
    };
}

pub fn run(module: HMODULE) {
    stay(module);
    let dir = folder(&path_of(module));
    // Without the folder, the log at least says so next to the .asi.
    let _ = log::open(&dir.join("SubtitlesPlus.log")) || log::open(&dir.with_extension("log"));
    log!("Subtitles Plus {}", env!("CARGO_PKG_VERSION"));
    // This goes first: a copy that has lost its folder mustn't keep a complete
    // one out.
    if !dir.is_dir() {
        return log!(
            "The SubtitlesPlus folder isn't next to SubtitlesPlus.asi, so there's nothing to show. The mod stops here"
        );
    }
    if !first_copy() {
        return log!(
            "Another copy of Subtitles Plus (or Overheard, its old name) already runs in this game, so this one stops. \
             Look in mods and in plugins"
        );
    }
    if std::panic::catch_unwind(|| work(module as usize, &dir)).is_err() {
        log!("Something went wrong inside the mod. It stops here; the game isn't affected");
        stage().set(Vec::new());
    }
}

fn load(dir: &Path) -> Result<(Library, Talk), String> {
    let bytes = |name: &str| std::fs::read(dir.join(name)).map_err(|e| format!("SubtitlesPlus\\{name}: {e}"));
    let text = |name: &str| String::from_utf8(bytes(name)?).map_err(|_| format!("{name} isn't saved as UTF-8"));
    let mut library = Library::read(&bytes("fingerprints.bin")?, &text("subtitles.txt")?).map_err(|e| e.to_string())?;
    let videos = text("tv.txt").and_then(|t| library.add_videos(&t).map_err(|e| e.to_string()));
    if let Err(e) = videos {
        log!("{e}. So there are no subtitles for TV and phone videos");
    }
    // Without it, the lines are there all the same.
    match text("spoken.txt").map(|t| library.add_spoken(&t)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => log!("{e}"),
        Err(e) => log!("{e}. So what is said in Spanish shows only in translation"),
    }
    let book = |name: &str, what: &str| {
        let read = || {
            let bin = bytes(&format!("{name}.bin"))?;
            Book::read(name, &bin, text(&format!("{name}.txt"))?).map_err(|e| e.to_string())
        };
        read().unwrap_or_else(|e| {
            log!("{e}. So there are no subtitles for {what}");
            Book::default()
        })
    };
    // Both of them even if they're switched off, since the menu can change that.
    let (street, police) = (book("street", "people in the street"), book("police", "the police radio"));
    Ok((library, Talk { street, police }))
}

fn load_songs(dir: &Path) -> Names {
    let text = std::fs::read_to_string(dir.join("songs.txt")).unwrap_or_else(|e| {
        log!("SubtitlesPlus\\songs.txt: {e}. So songs have no names");
        String::new()
    });
    Names::read(&text, &dir.join("lyrics"))
}

fn work(module: usize, dir: &Path) {
    let file = settings::place(dir);
    let mut watch = Watch::new(&file);
    let (settings, wrong) = match std::fs::read_to_string(&file) {
        Ok(text) => Settings::read(&text),
        // The package has no settings file, so that updates never touch it.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let wrong = std::fs::write(&file, settings::FILE.replace('\n', "\r\n")).err();
            watch = Watch::new(&file);
            (Settings::default(), wrong.map(|e| format!("can't write it: {e}")).into_iter().collect())
        }
        Err(e) => (Settings::default(), vec![format!("{e}; using the defaults")]),
    };
    if file.parent() != Some(dir) {
        log!("The settings are those in the SubtitlesPlus.ini next to SubtitlesPlus.asi");
    }
    wrong.iter().for_each(|w| log!("SubtitlesPlus.ini, {w}"));
    let own: Vec<_> = menu::keys().filter(|key| settings.get(key) != Settings::default().get(key)).collect();
    if !own.is_empty() {
        log!("Your own settings: {}", settings.list(&own));
    }
    let (library, talk) = match load(dir) {
        Ok(files) => files,
        Err(e) => return log!("{e}. Without it there's nothing to show, so the mod stops here"),
    };
    log!(
        "{} clips, {} videos, {} lines, {} fingerprints",
        library.clips.len() - library.videos.len(),
        library.videos.len(),
        library.clips.iter().map(|c| c.lines.len()).sum::<usize>(),
        library.fingerprints()
    );
    log!("{} clips of people in the street, {} of the police radio", talk.street.clips(), talk.police.clips());
    let songs = load_songs(dir);
    log!("{} songs, and {} lyrics files of yours", songs.len(), songs.files());
    let words = Words::english(library.clone(), talk.clone());
    // They live as long as the game does.
    let ears: &'static Ears = Box::leak(Box::new(Ears::new(library, talk)));
    let Some(game) = hook::install(ears) else {
        return;
    };
    // SAFETY: looks up a loaded module by name.
    if !unsafe { GetModuleHandleW(w!("radio-subs.asi")) }.is_null() {
        log!("radio-subs.asi is running too. Take it out of the mods folder, or podcasts get two sets of subtitles");
    }
    let newer = settings.check_for_updates.then(ask_for_a_newer_one);
    let worker = Worker {
        module,
        settings,
        file,
        watch,
        watched: Instant::now(),
        menu: None,
        look: Some(Instant::now()),
        looks: 0,
        pause: None,
        look_for_pause: Some(Instant::now()),
        polled: None,
        texts: Texts::default(),
        stale: false,
        own: Own::default(),
        unsaved: Vec::new(),
        save: None,
        ears,
        words: vec![(language::ENGLISH, words)],
        language: 0,
        told: None,
        dir: dir.to_owned(),
        game,
        director: Director::default(),
        street: Street::default(),
        songs,
        song: songs::Follower::default(),
        song_told: None,
        song_name: None,
        looked_at_songs: None,
        started: Instant::now(),
        round: Instant::now(),
        took: TICK,
        quiet: false,
        options: None,
        looked_at_options: None,
        videos: false,
        hook: Hook::Absent,
        script_runs: false,
        unseen: Duration::ZERO,
        window: None,
        speaker_names: true,
        off: Duration::ZERO,
        note: None,
        notes: Vec::new(),
        greeted: false,
        newer,
        deaf: Some((Instant::now(), 0)),
        around: None,
        looked_around: None,
        diary: Diary::default(),
    };
    worker.run();
}

/// Asks GitHub in the background. The answer only comes if there is one.
fn ask_for_a_newer_one() -> Receiver<String> {
    let (tell, newer) = channel();
    let _ = std::thread::Builder::new().name("SubtitlesPlus update".into()).spawn(move || match update::look() {
        Ok(Some(version)) => {
            log!("Subtitles Plus {version} is out, on GitHub");
            let _ = tell.send(version);
        }
        Ok(None) => log!("There is no newer version of Subtitles Plus"),
        Err(why) => log!("Can't tell whether there's a newer version: {why}"),
    });
    newer
}

struct Worker {
    module: usize,
    settings: Settings,
    /// Where they come from.
    file: PathBuf,
    /// Whether somebody else has changed them there, and when we last looked.
    watch: Watch,
    watched: Instant,
    /// Our page in VISE's menu, once it's there.
    menu: Option<Menu>,
    /// When to look for that menu, if we still have to, and how often we have.
    look: Option<Instant>,
    looks: u32,
    /// The one in the game's pause menu, until when we look for that, and when we
    /// last saw what is chosen there.
    pause: Option<Pause>,
    look_for_pause: Option<Instant>,
    polled: Option<Instant>,
    /// What both say, and whether the second still says it in another language.
    texts: Texts,
    stale: bool,
    /// What there was before a preset.
    own: Own,
    /// What has been chosen there and isn't in the file yet, and when to save.
    unsaved: Vec<&'static str>,
    save: Option<Instant>,
    ears: &'static Ears,
    /// What the subtitles say, in English and every language that was needed
    /// so far, and which of those is in use.
    words: Vec<(&'static str, Words)>,
    language: usize,
    /// The game's language as the log has it: what it says, and what we make of it.
    told: Option<(Option<u32>, &'static str)>,
    /// Where the languages are.
    dir: PathBuf,
    game: Game,
    director: Director,
    street: Street,
    /// The songs we know, and those that play.
    songs: Names,
    song: songs::Follower,
    /// The last one whose name went up.
    song_told: Option<u32>,
    /// The last name that was up.
    song_name: Option<(String, String)>,
    looked_at_songs: Option<Instant>,
    /// When the last round began, how long after the one before, and whether
    /// there was nothing to do.
    round: Instant,
    took: Duration,
    quiet: bool,
    options: Option<Options>,
    looked_at_options: Option<Instant>,
    started: Instant,
    /// We follow the videos, or have given up on that.
    videos: bool,
    hook: Hook,
    script_runs: bool,
    /// Time spent offering lines to the game since it last took one.
    unseen: Duration,
    /// Whether our window shows the lines; `None` before it ever did.
    window: Option<bool>,
    /// The game's own Speaker Name option.
    speaker_names: bool,
    /// How long somebody has been playing with the game's subtitles off, and
    /// until when our window says so.
    off: Duration,
    note: Option<(Instant, Vec<String>)>,
    /// What we have yet to say, and whether we have said hello.
    notes: Vec<String>,
    greeted: bool,
    /// Where the answer about a newer version comes from.
    newer: Option<Receiver<String>>,
    /// Since when somebody plays without any sound coming by, and how often we
    /// have looked for it elsewhere. `None` once that's settled.
    deaf: Option<(Instant, u32)>,
    /// The radio close by that the player listens to, and when we last looked.
    around: Option<Nearby>,
    looked_around: Option<Instant>,
    diary: Diary,
}

impl Worker {
    fn run(mut self) {
        loop {
            if self.quiet && self.round.elapsed() < QUIET && !self.ears.has_news() {
                std::thread::sleep(TICK);
                continue;
            }
            self.took = std::mem::replace(&mut self.round, Instant::now()).elapsed().min(2 * QUIET);
            cost::ROUNDS.measure(|| {
                self.find_the_videos();
                self.find_a_screen();
                self.follow_the_language();
                self.follow_the_menu(Instant::now());
                self.follow_the_file(Instant::now());
                self.tick(Instant::now());
            });
            std::thread::sleep(TICK);
        }
    }

    fn find_the_videos(&mut self) {
        if self.videos {
            return;
        }
        self.videos = hook::watch_videos(self.game);
        if !self.videos && self.started.elapsed() > WAIT_FOR_VIDEOS {
            log!("The game doesn't seem to play videos the way we know, so TV and phone get no subtitles");
            self.videos = true;
        }
    }

    /// Puts our page into VISE's menu, and takes over what is chosen there.
    fn follow_the_menu(&mut self, now: Instant) {
        if self.look.is_some_and(|due| now >= due) {
            self.looks += 1;
            self.look = None;
            match menu::find(&self.settings, &self.texts) {
                Search::Absent => {
                    self.look = Some(now + LOOK);
                    if self.looks == LOOKS {
                        log!("VISE's menu isn't running, so the settings are only in SubtitlesPlus.ini");
                    }
                }
                Search::Refused => {
                    log!(
                        "This VISE's menu doesn't take pages from other mods, so the settings are only in SubtitlesPlus.ini"
                    )
                }
                Search::Found(menu, missing) => {
                    self.menu = Some(menu);
                    log!("VISE's menu has a page for Subtitles Plus now, under Extensions & Custom Menus");
                    if missing > 0 {
                        log!("It couldn't take {missing} of the settings. Those are only in SubtitlesPlus.ini");
                    }
                }
            }
        }
        self.look_for_the_pause_menu(now);
        // What is chosen on one page shows on the other, too.
        let mut changed = Vec::new();
        let mut before = self.settings;
        if let Some(menu) = &self.menu {
            changed = menu::changes(menu, &mut self.settings, &mut self.own);
            if let Some(pause) = self.pause.as_ref().filter(|_| !changed.is_empty()) {
                menu::follow(pause, &before, &self.settings);
            }
        }
        if let Some(pause) = self.pause.as_ref().filter(|_| passed(&mut self.polled, now, POLL)) {
            before = self.settings;
            let more = menu::changes(pause, &mut self.settings, &mut self.own);
            if let Some(menu) = self.menu.as_ref().filter(|_| !more.is_empty()) {
                menu::follow(menu, &before, &self.settings);
            }
            changed.extend(more);
        }
        // So that one sees what it does.
        if changed.iter().any(|key| key.starts_with("song_") && *key != "song_names") {
            let (name, artist) = self.song_name.as_ref().map_or(("Subtitles Plus", update::VERSION), |(n, a)| (n, a));
            self.show_card(name, artist);
        }
        for key in changed {
            stage().renamed |= matches!(key, "names" | "name_colors" | "foreign_languages");
            if !self.unsaved.contains(&key) {
                self.unsaved.push(key);
            }
            self.save = Some(now + SAVE);
        }
        if self.save.is_some_and(|due| now >= due) {
            self.save = None;
            let list = self.settings.list(&self.unsaved);
            match self.settings.save(&self.unsaved, &self.file) {
                Ok(()) => {
                    log!("From the menu, and saved in SubtitlesPlus.ini: {list}");
                    self.unsaved.clear();
                }
                // They stay on the list for the next time something changes.
                Err(e) => {
                    log!("From the menu, but only until the game closes: {list}. Can't save SubtitlesPlus.ini: {e}")
                }
            }
        }
    }

    /// Puts our page into the game's pause menu as soon as VISE can do that.
    fn look_for_the_pause_menu(&mut self, now: Instant) {
        if let Some(pause) = self.pause.as_mut().filter(|_| self.stale && now >= self.look_for_pause.unwrap_or(now)) {
            self.stale = !pause.say(&self.settings, &self.texts);
            self.look_for_pause = Some(now + LOOK);
        }
        if self.pause.is_some() || self.look_for_pause.is_none_or(|due| now < due) {
            return;
        }
        let late = self.started.elapsed() > GIVE_UP;
        self.look_for_pause = (!late).then_some(now + LOOK);
        match Pause::find(&self.settings, &self.texts) {
            pause::Search::Absent if late => {
                log!("No page in the game's pause menu: that takes VISE 1.2 or later");
            }
            pause::Search::Refused(why) if late => log!("VISE doesn't take our page into the pause menu ({why})"),
            pause::Search::Found(pause, missing) => {
                self.pause = Some(pause);
                log!("The pause menu has a page for Subtitles Plus now, under VISE Plugins");
                if missing > 0 {
                    log!("It couldn't take {missing} of the settings");
                }
            }
            _ => {}
        }
    }

    /// Takes over what somebody has changed in the file, by hand or from the
    /// menu of another mod. What was chosen in VISE's menu and isn't in there
    /// yet counts for more.
    fn follow_the_file(&mut self, now: Instant) {
        if self.save.is_some() || now.saturating_duration_since(self.watched) < LOOK {
            return;
        }
        self.watched = now;
        let Some(text) = self.watch.look() else {
            return;
        };
        let (mut settings, wrong) = Settings::read(&text);
        wrong.iter().for_each(|w| log!("SubtitlesPlus.ini, {w}"));
        self.unsaved.iter().for_each(|key| settings.set(key, self.settings.get(key)));
        let before = std::mem::replace(&mut self.settings, settings);
        let pages = [self.menu.as_ref().map(|m| m as &dyn Page), self.pause.as_ref().map(|p| p as &dyn Page)];
        pages.into_iter().flatten().for_each(|page| menu::follow(page, &before, &settings));
        let changed: Vec<_> = menu::keys().filter(|key| settings.get(key) != before.get(key)).collect();
        if !changed.is_empty() {
            stage().renamed |= changed.iter().any(|key| matches!(*key, "names" | "name_colors" | "foreign_languages"));
            log!("From SubtitlesPlus.ini: {}", settings.list(&changed));
        }
    }

    /// Goes over to the game's language, or to the chosen one.
    fn follow_the_language(&mut self) {
        let answer = vicehook::language();
        let wanted = match self.settings.language {
            0 => answer.and_then(language::of_the_game).unwrap_or_else(systems_language),
            chosen => language::CHOICES[chosen as usize].0,
        };
        if self.told.replace((answer, wanted)) == Some((answer, wanted)) {
            return;
        }
        let from = match answer {
            _ if self.settings.language != 0 => "as SubtitlesPlus.ini or the menu says".into(),
            Some(answer) if language::of_the_game(answer).is_some() => {
                format!("since that's the game's ({answer:#010x})")
            }
            Some(answer) => format!("going by Windows, since we don't know the game's ({answer:#010x})"),
            None => "going by Windows until the game tells us its language".into(),
        };
        if let Some(there) = self.words.iter().position(|(language, _)| *language == wanted) {
            self.language = there;
        } else if let Some(folder) = Words::folder(&self.dir, wanted) {
            let (words, notes) = self.words[0].1.translated(&folder);
            notes.iter().for_each(|note| log!("Language {wanted}: {note}. That part stays in English"));
            self.language = self.words.len();
            self.words.push((wanted, words));
        } else {
            log!("There is no text for the language {wanted} yet, so it's English");
            self.language = 0;
        }
        log!("Subtitles are in {}, {from}", self.words[self.language].0);
        // The menu speaks it, too.
        if self.texts != self.words[self.language].1.menu {
            self.texts = self.words[self.language].1.menu.clone();
            self.stale = true;
            if self.menu.is_some()
                && let Search::Found(menu, _) = menu::find(&self.settings, &self.texts)
            {
                self.menu = Some(menu);
            }
        }
        stage().renamed = true;
    }

    /// The game's own box if we can get to it, our window otherwise.
    fn find_a_screen(&mut self) {
        if self.hook == Hook::Absent && self.settings.draw != Draw::Window {
            self.hook = vicehook::start(self.module as HMODULE, self.game);
            match self.hook {
                Hook::Absent => {}
                Hook::TooOld => {
                    log!("This ViceHook has no subtitle functions. VISE 0.9.9 and later bring one that does")
                }
                Hook::Ready => log!("Lines go into the game's own subtitles, through ViceHook"),
            }
        }
        let reason = match (self.settings.draw, self.hook) {
            (Draw::Game, _) => None,
            (Draw::Window, _) => Some("as SubtitlesPlus.ini says"),
            (Draw::Auto, _) if self.settings.has_own_look() => Some("to have the look that was chosen"),
            (Draw::Auto, Hook::Ready) if self.script_runs => {
                (self.unseen > PATIENCE[0]).then_some("because the game doesn't take them")
            }
            (Draw::Auto, Hook::Ready) => (self.unseen > PATIENCE[1]).then_some("because VISE doesn't run our script"),
            (Draw::Auto, Hook::TooOld) => Some("since this ViceHook can't"),
            (Draw::Auto, Hook::Absent) => {
                (self.started.elapsed() > WAIT_FOR_VISE).then_some("since VISE isn't running")
            }
        };
        if self.window.unwrap_or(false) == reason.is_some() {
            return;
        }
        if let Some(reason) = reason {
            log!("Lines go into a window over the game, {reason}");
        } else {
            log!("Lines go into the game's own subtitles again");
        }
        if self.window.replace(reason.is_some()).is_none() {
            let game = self.game;
            let thread = std::thread::Builder::new().name("SubtitlesPlus window".into());
            let _ = thread.spawn(move || window::run(move || game.paused() || !game.playing()));
        }
        stage().window = reason.is_some();
    }

    /// The radio that stands close by and that the player hears, if there is one.
    fn radio_around(&mut self, now: Instant, heard: &[Heard]) -> Option<Nearby> {
        if !self.settings.other_radios || heard.is_empty() {
            self.around = None;
        } else if passed(&mut self.looked_around, now, LOOK_AROUND) {
            let all = self.game.radios_around();
            let limit = self.settings.radio_distance as f32;
            self.around = Nearby::nearest(&all, self.around.map(|near| near.id), limit);
            self.diary.around(&self.words[self.language].1.library, &all);
        }
        self.around
    }

    fn tick(&mut self, now: Instant) {
        let heard = self.ears.heard(now);
        let mut radio = self.game.radio();
        let around = if radio.on { None } else { self.radio_around(now, &heard) };
        let words = &self.words[self.language].1;
        let library = &words.library;
        if passed(&mut self.looked_at_options, now, OPTIONS) {
            self.options = self.game.options();
        }
        let options = self.options;
        if let Some(near) = around {
            radio = Radio { on: true, station: Some(near.name), away: Some(near.meters), ..Radio::default() };
        }
        let songs = (self.settings.song_names || self.settings.lyrics) && passed(&mut self.looked_at_songs, now, SONGS);
        let fresh = radio.on && (Director::needs_proof(library, &heard) || self.diary.asks(now, &heard) || songs);
        if fresh {
            radio.tracks = around.map_or_else(|| self.game.tracks(), |near| Game::tracks_of(near.station));
            self.diary.tracks(now, library, &radio);
        }
        radio.talk = heard.iter().any(|h| {
            let clip = &library.clips[h.clip as usize];
            !clip.kind.is_video() && Director::ours(library, clip, &radio).is_some()
        });
        let (theirs, went_up) = {
            // Read under the stage's lock, so that no line of ours comes in between.
            let mut stage = stage();
            let theirs = self.game.subtitle_handles().map_or(Vec::new(), |h| stage.game_lines(now, h));
            // Those that are about to go don't count.
            let going = self.game.handles_of(&stage.take);
            let theirs: Vec<_> = theirs.into_iter().filter(|h| !going.contains(h)).collect();
            (theirs, std::mem::take(&mut stage.went_up))
        };
        for (key, ms) in went_up {
            let from = match key.0 {
                THEIRS => From::Video,
                SONG | NOTICE => continue,
                what if what & STREET != 0 && self.street.shown(what & !STREET, ms) => From::Police,
                what if what & STREET != 0 => From::Street,
                clip if library.clips[clip as usize].kind.is_video() => From::Video,
                _ => From::Radio,
            };
            self.diary.went_up(from, key, ms);
        }
        self.diary.sum_up(now);
        let view = View {
            playing: self.game.playing(),
            paused: self.game.paused(),
            subtitles: options.is_none_or(|o| o.subtitles),
            game_line: !theirs.is_empty(),
            radio,
        };
        let theirs: Vec<_> = theirs.into_iter().map(|h| (h, self.game.subtitle(h).unwrap_or_default())).collect();
        self.diary.theirs(&theirs);
        if let Some(o) = options {
            self.speaker_names = o.speaker_names;
        }
        let size = options.map_or(1, |o| o.size);
        let texts =
            if self.window == Some(true) { theirs.iter().map(|(_, text)| text.clone()).collect() } else { Vec::new() };
        window::look(Look {
            size: if self.settings.size > 0 { self.settings.size } else { size },
            background: match self.settings.background {
                0 => options.map_or(0, |o| o.background),
                chosen => chosen - 1,
            },
            edge: self.settings.edge,
            position: self.settings.position,
            theirs: (size, texts),
        });
        self.diary.options(options);
        self.diary.radio(&self.game, library, &view, &heard);
        self.diary.unheard(now, self.ears, &view, &heard);
        if view.playing {
            self.diary.colors(&self.game, now);
            self.diary.waits(&self.game);
        }
        // With headphones on, nobody hears a TV.
        let mut settings = self.settings;
        settings.tv &= !(settings.headphones && view.radio.portable);
        let (mut playing, notes) = {
            let mut screens = hook::screens();
            if view.paused {
                screens.wait(now);
            }
            (screens.look(now, library, &settings, &self.game), std::mem::take(&mut screens.notes))
        };
        notes.iter().for_each(|note| log!("{note}"));
        if let Some(playing) = &mut playing {
            playing.sees(&theirs);
            if stage().can_take() && self.game.can_take_down() {
                playing.take_over();
            }
        }
        self.diary.wishes(playing.as_ref());
        let names = self.settings.names && self.speaker_names;
        let colors = self.settings.name_colors;
        let captions = self.director.step(&settings, library, now, &heard, playing.as_ref(), &view);
        let ours = playing.iter().flat_map(|p| p.wishes.iter().flatten()).filter(|wish| wish.ours);
        let take = ours.filter(|wish| captions.iter().any(|c| c.clip == THEIRS && c.line == wish.number));
        let take = take.map(|wish| wish.number).collect();
        let words = &self.words[self.language].1;
        let mut want: Vec<Want> = captions
            .iter()
            .filter_map(|c| {
                let mut label = None;
                let (who, spoken, text) = if c.clip == THEIRS {
                    let playing = playing.as_ref()?;
                    let wish = playing.wishes.as_ref()?.iter().find(|wish| wish.number == c.line)?;
                    (None, Director::spoken_with(library, playing, wish), wish.text.clone())
                } else {
                    let clip = &library.clips[c.clip as usize];
                    let line = &clip.lines[(c.line & !ONLY_SPOKEN) as usize];
                    // The game's own line says who it is.
                    let theirs = c.line & ONLY_SPOKEN != 0;
                    let who = line.who.filter(|_| names && !theirs).map(|i| &clip.cast[usize::from(i)]);
                    label = clip.label().filter(|_| names && !theirs && line.who.is_none());
                    (who, line.spoken.clone(), if theirs { String::new() } else { line.text.clone() })
                };
                let (above, text) = match (self.settings.foreign_languages, spoken) {
                    (foreign::BOTH, Some(spoken)) if spoken != text => (Some(spoken), text),
                    (foreign::ORIGINAL, Some(spoken)) => (None, spoken),
                    _ => (None, text),
                };
                Some(Want {
                    key: (c.clip, c.line),
                    name: who.map(|(name, _)| name.clone()).or_else(|| label.map(|name| words.name(name))),
                    color: who.filter(|_| colors).map(|(_, color)| *color),
                    named: true,
                    all: false,
                    above,
                    text,
                    since: now.checked_sub(Duration::from_millis(c.age_ms.into())).unwrap_or(now),
                    until: now + Duration::from_millis(c.left_ms.into()),
                })
            })
            .collect();
        vicehook::pause(view.paused || !view.playing);
        self.follow_the_street(now, &view, theirs, names, &mut want);
        self.follow_the_songs(now, &view, fresh, &mut want);
        self.mind_the_silence(now, &view);
        self.say(now, &view, &mut want);
        self.quiet =
            want.is_empty() && self.street.quiet() && playing.is_none() && (!view.radio.on || heard.is_empty());
        if !view.paused {
            let mut stage = stage();
            if stage.runs && !std::mem::replace(&mut self.script_runs, true) {
                self.unseen = Duration::ZERO;
            } else if self.hook == Hook::Ready && !stage.window && !want.is_empty() {
                let unseen = !stage.runs || stage.refused > 0;
                self.unseen = if unseen { self.unseen + self.took } else { Duration::ZERO };
            }
            stage.set(want);
            stage.take = take;
        }
    }

    /// Looks for the game's sound elsewhere if none of it has come by yet.
    fn mind_the_silence(&mut self, now: Instant, view: &View) {
        let Some((since, tries)) = &mut self.deaf else {
            return;
        };
        if !self.ears.formats().is_empty() {
            if *tries > 0 {
                log!("Now the game's sound does come by");
            }
            self.deaf = None;
        } else if !view.playing || view.paused {
            *since = now;
        } else if now.saturating_duration_since(*since) > NO_SOUND {
            log!("{}", hook::listen_elsewhere(self.game));
            (*since, *tries) = (now, *tries + 1);
            if *tries == 3 {
                self.deaf = None;
            }
        }
    }

    /// Says hello, that there's a newer version, and that nothing of ours shows
    /// while the game's subtitles are off, or people think the mod doesn't work.
    fn say(&mut self, now: Instant, view: &View, want: &mut Vec<Want>) {
        let language = self.words[self.language].0;
        if view.subtitles {
            self.off = Duration::ZERO;
        } else if view.playing && !view.paused && self.off < OFF {
            self.off += self.took;
            if self.off >= OFF {
                log!("The game's subtitles are off or only on for missions, so nothing shows. Set them to On");
                if self.settings.warn_if_off {
                    self.notes.extend(language::subtitles_are_off(language).map(Into::into));
                }
            }
        }
        if view.playing && !view.paused {
            if !std::mem::replace(&mut self.greeted, true) && self.settings.note_at_start {
                self.notes.push(language::it_runs(language, update::VERSION));
            }
            if let Some(version) = self.newer.as_ref().and_then(|newer| newer.try_recv().ok()) {
                self.notes.push(language::there_is_a_new_one(language, &version));
            }
            // VISE puts them up in the corner, our window among the subtitles.
            if self.notes.is_empty() || self.script_runs && vicehook::note(&self.notes) {
                self.notes.clear();
            } else if self.window == Some(true) {
                let before = self.note.take().filter(|(until, _)| now < *until).map_or(Vec::new(), |(_, lines)| lines);
                self.note = Some((now + NOTE, before.into_iter().chain(self.notes.drain(..)).collect()));
            } else if self.script_runs {
                log!("This ViceHook can't put up notes, so only the log says: {}", self.notes.join(" "));
                self.notes.clear();
            }
        }
        if self.window == Some(true)
            && let Some((until, lines)) = self.note.as_ref().filter(|(until, _)| now < *until)
        {
            want.extend((0..).zip(lines).map(|(line, text)| Want {
                key: (NOTICE, line),
                name: None,
                color: None,
                named: true,
                all: false,
                above: None,
                text: text.clone(),
                since: *until - NOTE,
                until: *until,
            }));
        }
    }

    /// Shows the name of a song on a card. False if there can't be one.
    fn show_card(&self, name: &str, artist: &str) -> bool {
        let Settings { song_position: position, song_size: size, song_background: background, .. } = self.settings;
        let can = self.script_runs && vicehook::has_cards();
        let card = can.then(|| window::card(Style { position, size, background }, name, artist)).flatten();
        let time = Duration::from_secs(self.settings.song_seconds as u64);
        card.map(|card| vicehook::show(card, format!("\"{name}\" - {artist}"), time)).is_some()
    }

    /// Adds the name of a song that begins, and its words, if there's room.
    fn follow_the_songs(&mut self, now: Instant, view: &View, fresh: bool, want: &mut Vec<Want>) {
        if view.paused {
            return self.song.wait(now);
        }
        let aside = view.game_line && self.settings.hide_for_game_lines;
        let room = (view.playing && view.subtitles && !aside).then(|| AT_ONCE.saturating_sub(want.len()));
        let lines = self.song.step(&self.settings, now, &self.songs, &view.radio, fresh, room);
        for line in lines {
            if let Some((name, artist)) = line.name {
                // At the side, away from what people say: on a card if there can
                // be one, or as a note.
                if self.song_told.replace(line.number) != Some(line.number) {
                    let on_card = self.show_card(&name, &artist);
                    log!("The song's name is up, {}: {}", if on_card { "on a card" } else { "as a note" }, line.text);
                    if !on_card {
                        self.notes.push(line.text);
                    }
                    self.song_name = Some((name, artist));
                }
                continue;
            }
            want.push(Want {
                key: (SONG, line.number),
                name: None,
                color: None,
                named: true,
                all: false,
                above: None,
                text: line.text,
                since: line.since,
                until: line.until,
            });
        }
        self.song.notes.drain(..).for_each(|note| log!("{note}"));
    }

    /// Adds what people around the player and the police radio say, if there's
    /// room next to the rest.
    fn follow_the_street(
        &mut self,
        now: Instant,
        view: &View,
        theirs: Vec<(u32, String)>,
        names: bool,
        want: &mut Vec<Want>,
    ) {
        if view.paused {
            return self.street.wait(now);
        }
        let words = &self.words[self.language].1;
        let (talk, news) = (&words.talk, self.ears.news());
        if !view.playing || !view.subtitles {
            return self.street.clear();
        }
        let screen = Screen {
            theirs: theirs.into_iter().map(|(_, line)| line).collect(),
            room: AT_ONCE.saturating_sub(want.len()),
            muffled: self.settings.headphones && view.radio.portable,
            aside: !self.settings.next_to_game_lines && self.director.game_talks(now),
        };
        let said = self.street.step(&self.settings, now, talk, &news, &screen, &self.game);
        want.extend(said.into_iter().map(|s| Want {
            key: (STREET | s.key.0, s.key.1),
            name: names.then(|| words.name(s.name)),
            color: Some(s.color),
            named: self.settings.name_colors,
            all: s.tint.is_some_and(|tint| tint <= self.settings.line_colors),
            above: None,
            text: s.text,
            since: s.since,
            until: s.until,
        }));
        self.street.notes.drain(..).for_each(|note| log!("{note}"));
        if self.settings.street {
            self.diary.street(now, self.ears, &self.street);
        }
    }
}

/// Writes down what changes, and only that. The parts about stations and
/// tracks are there to learn from: how the game describes what it plays.
#[derive(Default)]
struct Diary {
    options: Option<Option<Options>>,
    /// On, tuned to, and whether the player isn't the driver.
    station: Option<(bool, Option<u32>, bool, bool)>,
    /// Those that stand around: which, its station, whether it's on, and close.
    radios: HashSet<(usize, u32, bool, bool)>,
    paused: bool,
    /// Clip, station, and whether it was the player's.
    clips: HashSet<(u32, Option<u32>, bool)>,
    /// Length in hundredths, category and names of what the station plays.
    playing: Vec<Item>,
    /// Those that should be a clip of ours, which one, and since when.
    due: Vec<(Item, Vec<u32>, Instant)>,
    asked: Option<Instant>,
    /// Since when we wait for somebody in the street to say something, and
    /// whether that's over.
    silent: (Option<Instant>, bool),
    /// The game's own lines that are up, and how many there have been.
    theirs: Vec<(u32, String)>,
    count: u32,
    /// The same for those that it would like to have up for a video.
    wishes: Vec<u32>,
    wished: u32,
    /// How long it makes its lines wait.
    waits: Option<u32>,
    /// How many ms late lines were since the last time we summed that up, and
    /// which ones those are.
    late: [Vec<u32>; 4],
    counted: HashSet<(u32, u32)>,
    summed_up: Option<Instant>,
    colored: bool,
    looked: Option<Instant>,
}

type Item = (i64, u32, [u32; 2]);

/// Where a line is from.
#[derive(Clone, Copy)]
enum From {
    Radio,
    Video,
    Street,
    Police,
}

fn passed(since: &mut Option<Instant>, now: Instant, wait: Duration) -> bool {
    let passed = since.is_none_or(|t| now.saturating_duration_since(t) >= wait);
    if passed {
        *since = Some(now);
    }
    passed
}

fn formats(ears: &Ears) -> String {
    let formats: Vec<_> = ears.formats().iter().take(8).map(|(f, n)| format!("{f:02x}: {n}")).collect();
    format!("Packets by format: {}", formats.join(", "))
}

impl Diary {
    /// Whether it wants to know what the station plays: once a second and for
    /// every new clip.
    fn asks(&mut self, now: Instant, heard: &[Heard]) -> bool {
        let new = |h: &Heard| !self.clips.iter().any(|&(c, ..)| c == h.clip);
        heard.iter().any(new) || passed(&mut self.asked, now, Duration::from_secs(1))
    }

    fn tracks(&mut self, now: Instant, library: &Library, radio: &Radio) {
        self.asked = Some(now);
        let item = |t: &Track| ((t.seconds * 100.0).round() as i64, t.category, t.names);
        for track in radio.tracks.iter().filter(|t| !self.playing.contains(&item(t))) {
            let plays = |c: &Clip| radio.station.is_some_and(|s| Director::plays(library, s, c));
            let same = |c: &Clip| plays(c) && track.is(c).is_some();
            let clips: Vec<_> = (0..).zip(&library.clips).filter(|(_, c)| same(c)).map(|(i, _)| i).collect();
            let numbers: Vec<_> = clips.iter().map(|&i: &u32| library.clips[i as usize].number.to_string()).collect();
            let ours = if clips.is_empty() { String::new() } else { format!(", so clip {}", numbers.join(" or ")) };
            let (seconds, category, [a, b]) = (track.seconds, track.category, track.names);
            log!("The station plays {a:#010x} {b:#010x}, category {category}, {seconds:.2} s{ours}");
            if !clips.is_empty() {
                self.due.push((item(track), clips, now));
            }
        }
        self.playing = radio.tracks.iter().map(item).collect();
        self.due.retain(|(item, ..)| self.playing.contains(item));
    }

    /// Clips the game says it plays and that we don't recognise.
    fn unheard(&mut self, now: Instant, ears: &Ears, view: &View, heard: &[Heard]) {
        if !view.radio.on {
            self.due.clear();
        }
        self.due.retain_mut(|(_, clips, since)| {
            if view.paused {
                *since = now;
            }
            if heard.iter().any(|h| clips.contains(&h.clip)) {
                return false;
            }
            let waiting = now.saturating_duration_since(*since) < DEAF;
            if !waiting {
                let clip = ears.library.clips[clips[0] as usize].number;
                log!("Can't make out clip {clip}, though the game plays it. {}", formats(ears));
            }
            waiting
        });
    }

    /// Nobody in the street says anything that we recognise.
    fn street(&mut self, now: Instant, ears: &Ears, street: &Street) {
        let since = *self.silent.0.get_or_insert(now);
        if !self.silent.1 && now.saturating_duration_since(since) > SILENT {
            self.silent.1 = true;
            if street.heard() == 0 {
                log!("Haven't recognised anybody in the street yet. {}", formats(ears));
            }
        }
    }

    /// The game's own lines, to compare ours with.
    fn theirs(&mut self, up: &[(u32, String)]) {
        for (_, line) in up.iter().filter(|l| !l.1.is_empty() && !self.theirs.contains(l)) {
            self.count += 1;
            if self.count <= MOST {
                log!("The game's own: {}", bare(line));
            }
            if self.count == MOST {
                log!("The game's own: the log leaves them out from here on, to stay short");
            }
        }
        self.theirs = up.to_vec();
    }

    /// What the game has to say itself in a video, and whether it does.
    fn wishes(&mut self, playing: Option<&Playing>) {
        let wishes = playing.and_then(|p| p.wishes.as_deref()).unwrap_or_default();
        self.wishes.retain(|number| wishes.iter().any(|wish| wish.number == *number));
        for wish in wishes.iter().filter(|wish| wish.up || wish.ours || wish.ms >= SETTLED_MS) {
            if self.wishes.contains(&wish.number) {
                continue;
            }
            self.wishes.push(wish.number);
            self.wished += 1;
            if self.wished <= MOST {
                let who = match (wish.up, wish.ours) {
                    (true, _) => "the game shows this itself",
                    (_, true) => "in another language, so we show it in the game's place",
                    _ => "the game leaves this out, so we show it",
                };
                log!("TV, {who}: {}", wish.text);
            }
        }
    }

    fn waits(&mut self, game: &Game) {
        let ms = game.texts_wait();
        if self.waits.replace(ms) != Some(ms) {
            log!("The game makes its own subtitles wait for {ms} ms");
        }
    }

    fn went_up(&mut self, from: From, key: (u32, u32), late: u32) {
        // Some go up a second time.
        if self.counted.insert(key) {
            self.late[from as usize].push(late);
        }
    }

    /// How late lines have been lately.
    fn sum_up(&mut self, now: Instant) {
        let last = self.summed_up;
        if !passed(&mut self.summed_up, now, SUM_UP) {
            return;
        }
        if let Some(last) = last {
            log!("{}", cost::sum_up(now.saturating_duration_since(last)));
        }
        self.counted.clear();
        let topics = ["radio", "TV", "street", "police radio"].iter().zip(&mut self.late);
        let sums: Vec<_> = topics
            .filter(|(_, late)| !late.is_empty())
            .map(|(topic, late)| {
                let mut late = std::mem::take(late);
                late.sort_unstable();
                let within = |tenths: usize| late[(late.len() * tenths / 10).min(late.len() - 1)];
                format!("{topic} {} and {} ms ({} lines)", within(5), within(9), late.len())
            })
            .collect();
        if !sums.is_empty() {
            log!("How late lines were, half of them and nine in ten at most: {}", sums.join(", "));
        }
    }

    fn options(&mut self, options: Option<Options>) {
        if self.options != Some(options) {
            self.options = Some(options);
            match options {
                Some(o) => log!("The game's options: {o:?}"),
                None => log!("The game's options can't be read yet; going by SubtitlesPlus.ini alone"),
            }
        }
    }

    fn station_name(library: &Library, station: u32) -> String {
        match library.stations.iter().find(|(s, _)| *s == station) {
            _ if station == 0 => "a station we can't read".into(),
            Some((_, name)) => name.clone(),
            None => format!("a station we don't know ({station:#010x})"),
        }
    }

    /// The radios that stand around: once for each, and again when it comes
    /// close or goes over to something else.
    fn around(&mut self, library: &Library, all: &[Nearby]) {
        for r in all {
            if self.radios.len() < MOST as usize && self.radios.insert((r.id, r.name, r.on, r.meters < NEAR)) {
                let (name, on) = (Self::station_name(library, r.name), if r.on { "on" } else { "off" });
                log!("A radio (kind {}, {on}, loudness {:.2}) {:.1} m away, tuned to {name}", r.kind, r.loud, r.meters);
            }
        }
    }

    fn radio(&mut self, game: &Game, library: &Library, view: &View, heard: &[Heard]) {
        if self.paused != view.paused {
            self.paused = view.paused;
            log!("{} (flags {:?})", if view.paused { "Paused" } else { "Back in the game" }, game.pause_flags());
        }
        let Radio { on, station, riding, portable, away, tracks, .. } = &view.radio;
        let state = (*on, *station, *riding || *portable, away.is_some());
        if self.station != Some(state) {
            self.station = Some(state);
            let name = station.map_or("nothing".into(), |station| Self::station_name(library, station));
            let whose = match away {
                Some(meters) => format!(", {meters:.1} m away from you"),
                None if *portable => ", with headphones".into(),
                None if *riding => ", you aren't driving".into(),
                None => String::new(),
            };
            log!("Radio {}, tuned to {name}{whose}", if *on { "on" } else { "off" });
            self.clips.clear();
        }
        for h in heard {
            let clip = &library.clips[h.clip as usize];
            let ours = Director::ours(library, clip, &view.radio).is_some();
            if !self.clips.insert((h.clip, *station, ours)) {
                continue;
            }
            let game = match tracks.iter().find_map(|t| t.is(clip)) {
                _ if !*on => "the player's own radio is off",
                Some(Why::Hash) => "the game agrees, by name",
                Some(_) => "the game agrees, by length",
                None if tracks.is_empty() => "the game doesn't say what it plays",
                None => "the game says it plays something else",
            };
            let verdict = match clip.kind {
                _ if ours && away.is_some() => "On the radio close by",
                _ if ours => "Yours",
                _ if !*on => "A radio somewhere around",
                Kind::News | Kind::Advert => "Not sure it's yours",
                _ => "Someone else's",
            };
            let (number, at, title, seconds) = (clip.number, h.packet / 50, &clip.title, clip.seconds());
            log!("{verdict}: clip {number} at {at} s, {title} ({seconds:.2} s); {game}");
        }
    }

    /// The color table fills up while the game loads.
    fn colors(&mut self, game: &Game, now: Instant) {
        if self.colored || !passed(&mut self.looked, now, Duration::from_secs(5)) {
            return;
        }
        let table = game.colors();
        if table.is_empty() {
            return;
        }
        self.colored = true;
        let (chosen, grey) = paint::choose(&table);
        let used: Vec<_> = chosen.iter().map(|c| format!("{:08x} {:02x?}", c.hash, c.rgb)).collect();
        log!("{} text colors in the game, using {}", table.len(), used.join(", "));
        if chosen.is_empty() {
            log!("None of them look like the game's own speaker colors, so names stay white");
        }
        match grey {
            Some(c) => log!("What is said in Spanish is in {:08x} {:02x?}", c.hash, c.rgb),
            None => log!("None of them is grey, so what is said in Spanish is white"),
        }
        let mut stage = stage();
        (stage.palette, stage.grey) = (chosen, grey);
    }
}
