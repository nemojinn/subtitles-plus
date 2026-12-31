//! Subtitles Plus's page in VISE's own menu, under Extensions & Custom Menus: a row
//! for each setting. That menu is one of VISE's plugins, so it's looked up while
//! running, and the mod works without it.

use std::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

use crate::settings::Settings;

type Handle = u64;
type Text = *const c_char;
/// Gets back what was given along with it, and the new value.
type OnChange = extern "C" fn(*mut c_void, i32);

/// The first half of `vise_menu_ext_v1`, from sdk/examples/custom_menu_plugin.cpp
/// in VISE's repository. New versions add to the end, and `size` says how much
/// is there.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Table {
    size: u32,
    major: u16,
    _minor: u16,
    /// Page, title, description.
    register_submenu: Option<unsafe extern "C" fn(Text, Text, Text, *mut Handle) -> i32>,
    _unregister_submenu: usize,
    _register_action: usize,
    /// Page, label, description, value.
    register_toggle: Option<unsafe extern "C" fn(Text, Text, Text, i32, OnChange, *mut c_void, *mut Handle) -> i32>,
    _unregister_item: usize,
    /// Row, value. So are the two at the end.
    set_toggle: Option<SetValue>,
    _is_menu_open: usize,
    /// Page, label, description, value, least, most, step.
    register_int: Option<RegisterInt>,
    _register_float: usize,
    /// Page, label, description, choices, how many, which.
    register_list: Option<RegisterList>,
    /// Page, label.
    register_header: Option<unsafe extern "C" fn(Text, Text, *mut Handle) -> i32>,
    set_int: Option<SetValue>,
    _set_float: usize,
    set_list: Option<SetValue>,
}

type SetValue = unsafe extern "C" fn(Handle, i32) -> i32;

type RegisterInt =
    unsafe extern "C" fn(Text, Text, Text, i32, i32, i32, i32, OnChange, *mut c_void, *mut Handle) -> i32;

type RegisterList =
    unsafe extern "C" fn(Text, Text, Text, *const Text, u32, i32, OnChange, *mut c_void, *mut Handle) -> i32;

const MAJOR: u16 = 1;
/// The menu's word for success.
const OK: i32 = 0;

const ID: &CStr = c"subtitles-plus";
const TITLE: &CStr = c"Subtitles Plus";
const ABOUT: &CStr = c"Which subtitles you get. Changes work right away and are saved in SubtitlesPlus.ini.";

/// The name of a setting in the file, its label and what it does. The menu cuts
/// labels at 80 bytes and the rest at 240.
type Row = (&'static str, &'static CStr, &'static CStr);

const PAGE: &[(&CStr, &[Row])] = &[
    (
        c"Language",
        &[
            ("language", c"Subtitle language", c"What isn't translated yet stays in English, like most of the street talk."),
            (
                "foreign_languages",
                c"Foreign languages",
                c"What to show when somebody speaks another language. Both has the original in grey and the translation \
                  underneath. For now this works for Spanish on the radio and TV.",
            ),
        ],
    ),
    (
        c"What gets subtitles",
        &[
            ("podcasts", c"Podcasts", c"All 20 podcast episodes."),
            ("talk_shows", c"Talk shows", c"Talk shows and phone-ins on the radio."),
            ("djs", c"DJs", c"DJs and hosts, between songs and over them."),
            ("jingles", c"Station jingles", c"The short clips that tell you which station it is."),
            (
                "news",
                c"News",
                c"The news on the radio. It shows only when the game confirms that it comes from the radio you listen to.",
            ),
            (
                "ads",
                c"Ads",
                c"Ads on the radio. They show only when the game confirms that they come from the radio you listen to.",
            ),
            ("tv", c"TV", c"TVs and other screens that talk, in the house or in a bar."),
            ("phone_videos", c"Phone videos", c"The videos on your phone."),
            (
                "street",
                c"People in the street",
                c"What people around you say: passers-by, clerks, gangs, the police, and Jason and Lucia themselves.",
            ),
            ("police_radio", c"Police radio", c"Dispatch, police helicopters, and officers who call in."),
            (
                "other_radios",
                c"Radios around you",
                c"Radios that stand around, like the one in the house, while your own is off. Those of other cars never show.",
            ),
        ],
    ),
    (
        c"How close",
        &[
            ("radio_distance", c"Radio distance, meters", c"How close a radio in the house has to be. Normal is 8."),
            ("tv_distance", c"TV distance, meters", c"How close a TV has to be. Normal is 4."),
            (
                "street_distance",
                c"Street distance, meters",
                c"How close people have to be. The police, Jason, Lucia and shouts count from twice as far. Normal is 4.",
            ),
        ],
    ),
    (
        c"How soon they go when you walk away",
        &[
            (
                "tv_cutoff",
                c"TV cutoff, meters",
                c"A TV this far away loses its subtitle. 0 is a little farther than where it comes up. Normal is 0.",
            ),
            (
                "street_cutoff",
                c"Street cutoff, meters",
                c"The same for people. 0 is a little farther than where the subtitle comes up. Normal is 0.",
            ),
            (
                "shout_cutoff",
                c"Shout cutoff, meters",
                c"The same for shouts, and for what the police, Jason and Lucia say. Normal is 0.",
            ),
            (
                "police_radio_cutoff",
                c"Police radio cutoff, meters",
                c"The same for the radios of officers and police cars. Normal is 0.",
            ),
        ],
    ),
    (
        c"Look of these subtitles",
        &[
            (
                "size",
                c"Size",
                c"Auto is the size in the game's settings. With anything but Auto in this part, the mod draws its \
                  subtitles itself, which needs the game borderless or in a window.",
            ),
            ("background", c"Background", c"The box behind the text. Auto is what the game's settings say."),
            ("edge", c"Edge", c"The dark edge around the letters. Auto is like the game's."),
            (
                "position",
                c"Position",
                c"Auto is at the bottom, above the game's own line. Higher is a quarter up the screen.",
            ),
        ],
    ),
    (
        c"Names",
        &[
            (
                "names",
                c"Speaker names",
                c"Who is talking. The Speaker Name option in the game's own settings has to be on too.",
            ),
            ("name_colors", c"Name colors", c"A color per person. When this is off, names are white."),
        ],
    ),
    (
        c"While the game has a subtitle up",
        &[
            (
                "hide_for_game_lines",
                c"Radio and TV step aside",
                c"No lines from the radio and TV while the game shows a line of its own. Normal is on.",
            ),
            (
                "next_to_game_lines",
                c"Street lines next to it",
                c"People and the police radio can have a line next to the game's. When this is off, they step aside \
                  too. Normal is on.",
            ),
        ],
    ),
    (
        c"Timing",
        &[
            (
                "delay_ms",
                c"Radio delay, ms",
                c"Lines from the radio come too early? Go up. Too late? Go below zero. 1000 is one second.",
            ),
            ("tv_delay_ms", c"TV and phone delay, ms", c"The same for TVs and the videos on your phone."),
        ],
    ),
    (
        c"Notifications",
        &[(
            "warn_if_off",
            c"Subtitles off warning",
            c"Nothing shows while Subtitles are off or mission-only in the game's settings. The mod says so when you \
              start to play. Normal is on.",
        ),
            ("note_at_start", c"Startup notification", c"A note that the mod runs, when you start to play. Normal is on."),
            (
                "check_for_updates",
                c"Update notification",
                c"Asks GitHub once per start, and never downloads anything. When this is off, the mod doesn't go \
                  online. Counts from the next start. Normal is on.",
            ),
        ],
    ),
];

fn rows() -> impl Iterator<Item = &'static Row> {
    PAGE.iter().flat_map(|(_, rows)| rows.iter())
}

/// Every setting that the page has, by its name in the file.
pub fn keys() -> impl Iterator<Item = &'static str> {
    rows().map(|row| row.0)
}

/// How much a number changes with each press.
fn step(key: &str) -> i32 {
    if key.ends_with("_ms") { 100 } else { 1 }
}

/// Runs on the menu's own thread, so all it does is leave the value for ours.
extern "C" fn on_change(chosen: *mut c_void, value: i32) {
    // SAFETY: one of the values of a `Menu`, and those are there for good.
    unsafe { &*chosen.cast::<AtomicI32>() }.store(value, Relaxed);
}

/// The page, and what is chosen on it: a value for each of its rows.
pub struct Menu {
    chosen: &'static [AtomicI32],
    /// The menu's own number for each row, 0 if it didn't take that one, and
    /// what changes the value that the row shows.
    rows: Vec<(Handle, Option<SetValue>)>,
}

pub enum Search {
    /// VISE's menu isn't loaded, or not yet.
    Absent,
    /// It is, but it doesn't take a page like ours.
    Refused,
    /// The page is there, except for this many of its rows.
    Found(Menu, usize),
}

/// Puts the page up.
///
/// # Safety
/// `theirs` is null or a table from `vise_menu_get_ext_v1`.
unsafe fn put_up(theirs: *const Table, settings: &Settings) -> Option<(Menu, usize)> {
    // SAFETY: every version of the table begins with its size and version, and
    // has as much as it says. What it doesn't have is 0 in our copy.
    let table = unsafe {
        if theirs.is_null() || (*theirs).major != MAJOR {
            return None;
        }
        let mut table: Table = std::mem::zeroed();
        let size = ((*theirs).size as usize).min(size_of::<Table>());
        std::ptr::copy_nonoverlapping(theirs.cast::<u8>(), (&raw mut table).cast(), size);
        table
    };
    let (submenu, toggle) = (table.register_submenu?, table.register_toggle?);
    let page = ID.as_ptr();
    let mut handle = 0;
    // SAFETY: as in every call below, the menu copies the text, and what it
    // gives back to us stays for as long as the game runs.
    if unsafe { submenu(page, TITLE.as_ptr(), ABOUT.as_ptr(), &mut handle) } != OK {
        return None;
    }
    let chosen: Vec<_> = keys().map(|key| AtomicI32::new(settings.get(key))).collect();
    let mut menu = Menu { chosen: Box::leak(chosen.into_boxed_slice()), rows: Vec::new() };
    let mut chosen = menu.chosen.iter();
    let mut missing = 0;
    for (heading, rows) in PAGE {
        if let Some(header) = table.register_header {
            unsafe { header(page, heading.as_ptr(), &mut handle) };
        }
        for (key, label, about) in *rows {
            let user = std::ptr::from_ref(chosen.next()?).cast_mut().cast();
            let (label, about, value) = (label.as_ptr(), about.as_ptr(), settings.get(key));
            handle = 0;
            if let Some(all) = Settings::choices(key) {
                let names: Vec<_> = all.iter().map(|(_, name)| name.as_ptr()).collect();
                let (names, count, out) = (names.as_ptr(), all.len() as u32, &mut handle);
                let put =
                    |list: RegisterList| unsafe { list(page, label, about, names, count, value, on_change, user, out) };
                missing += usize::from(table.register_list.map(put) != Some(OK));
                menu.rows.push((handle, table.set_list));
                continue;
            }
            let there = match (Settings::range(key), table.register_int) {
                (None, _) => unsafe { toggle(page, label, about, value, on_change, user, &mut handle) == OK },
                (Some(range), Some(int)) => {
                    let (least, most) = range.into_inner();
                    let out = &mut handle;
                    unsafe { int(page, label, about, value, least, most, step(key), on_change, user, out) == OK }
                }
                (Some(_), None) => false,
            };
            missing += usize::from(!there);
            menu.rows.push((handle, if Settings::range(key).is_some() { table.set_int } else { table.set_toggle }));
        }
    }
    Some((menu, missing))
}

/// Looks for VISE's menu, and puts the page up if it's there.
#[cfg(windows)]
pub fn find(settings: &Settings) -> Search {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    // SAFETY: name and signature from VISE's published header.
    let page = unsafe {
        let menu = GetModuleHandleW(windows_sys::core::w!("vise-menu.asi"));
        if menu.is_null() {
            return Search::Absent;
        }
        let get = GetProcAddress(menu, c"vise_menu_get_ext_v1".as_ptr().cast());
        get.and_then(|get| {
            type Get = unsafe extern "C" fn() -> *const Table;
            put_up(std::mem::transmute::<unsafe extern "system" fn() -> isize, Get>(get)(), settings)
        })
    };
    page.map_or(Search::Refused, |(menu, missing)| Search::Found(menu, missing))
}

impl Menu {
    /// Takes over what has been chosen since the last time, and says which
    /// settings are different now.
    pub fn changes(&self, settings: &mut Settings) -> Vec<&'static str> {
        let mut changed = Vec::new();
        for (key, chosen) in keys().zip(self.chosen) {
            let before = settings.get(key);
            settings.set(key, chosen.load(Relaxed));
            if settings.get(key) != before {
                changed.push(key);
            }
        }
        changed
    }

    /// Goes along with settings that came from the file. `before` is what they
    /// were: a row that somebody has changed since then stays that way.
    pub fn follow(&self, before: &Settings, settings: &Settings) {
        for ((key, chosen), &(row, set)) in keys().zip(self.chosen).zip(&self.rows) {
            let (old, new) = (before.get(key), settings.get(key));
            if old == new || chosen.compare_exchange(old, new, Relaxed, Relaxed).is_err() {
                continue;
            }
            if let Some(set) = set.filter(|_| row != 0) {
                // SAFETY: a row that the menu gave us, and it's there for good.
                unsafe { set(row, new) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A row that has been put up: page, what it says, its value, how far that
    /// goes and in what steps, and what to call when it changes.
    struct Up {
        page: String,
        label: String,
        value: i32,
        range: Option<(i32, i32, i32)>,
        call: Option<(OnChange, usize)>,
    }
    thread_local! {
        static UP: RefCell<Vec<Up>> = const { RefCell::new(Vec::new()) };
        static SET: RefCell<Vec<(char, Handle, i32)>> = const { RefCell::new(Vec::new()) };
    }

    /// Which kind of row now shows this.
    fn set(kind: char, row: Handle, value: i32) -> i32 {
        SET.with_borrow_mut(|set| set.push((kind, row, value)));
        OK
    }
    unsafe extern "C" fn set_toggle(row: Handle, value: i32) -> i32 {
        set('t', row, value)
    }
    unsafe extern "C" fn set_int(row: Handle, value: i32) -> i32 {
        set('i', row, value)
    }
    unsafe extern "C" fn set_list(row: Handle, value: i32) -> i32 {
        set('l', row, value)
    }

    fn put(
        page: Text,
        label: Text,
        value: i32,
        range: Option<(i32, i32, i32)>,
        call: Option<(OnChange, usize)>,
        out: *mut Handle,
    ) -> i32 {
        let text = |t: Text| unsafe { CStr::from_ptr(t) }.to_str().unwrap().to_owned();
        UP.with_borrow_mut(|up| {
            up.push(Up { page: text(page), label: text(label), value, range, call });
            unsafe { *out = up.len() as Handle };
        });
        OK
    }
    unsafe extern "C" fn submenu(page: Text, title: Text, _: Text, out: *mut Handle) -> i32 {
        put(page, title, 0, None, None, out)
    }
    unsafe extern "C" fn no_submenu(_: Text, _: Text, _: Text, _: *mut Handle) -> i32 {
        5
    }
    unsafe extern "C" fn header(page: Text, label: Text, out: *mut Handle) -> i32 {
        put(page, label, 0, None, None, out)
    }
    unsafe extern "C" fn toggle(p: Text, l: Text, _: Text, v: i32, f: OnChange, u: *mut c_void, o: *mut Handle) -> i32 {
        put(p, l, v, None, Some((f, u as usize)), o)
    }
    #[rustfmt::skip]
    unsafe extern "C" fn int(
        p: Text, l: Text, _: Text, v: i32, least: i32, most: i32, step: i32, f: OnChange, u: *mut c_void, o: *mut Handle,
    ) -> i32 {
        put(p, l, v, Some((least, most, step)), Some((f, u as usize)), o)
    }

    #[rustfmt::skip]
    unsafe extern "C" fn list(
        p: Text, l: Text, _: Text, all: *const Text, n: u32, v: i32, f: OnChange, u: *mut c_void, o: *mut Handle,
    ) -> i32 {
        let last = unsafe { CStr::from_ptr(*all.add(n as usize - 1)) };
        assert!([c"Portuguese", c"Translation only", c"Large", c"Dark", c"Shadow", c"Top"].contains(&last));
        put(p, l, v, Some((0, n as i32 - 1, 1)), Some((f, u as usize)), o)
    }

    fn table() -> Table {
        Table {
            size: size_of::<Table>() as u32 + 64, // there's more to it
            major: 1,
            _minor: 2,
            register_submenu: Some(submenu),
            _unregister_submenu: 0,
            _register_action: 0,
            register_toggle: Some(toggle),
            _unregister_item: 0,
            set_toggle: Some(set_toggle),
            _is_menu_open: 0,
            register_int: Some(int),
            _register_float: 0,
            register_list: Some(list),
            register_header: Some(header),
            set_int: Some(set_int),
            _set_float: 0,
            set_list: Some(set_list),
        }
    }

    #[test]
    fn has_a_row_for_every_setting() {
        assert!(crate::settings::KEYS.into_iter().filter(|k| *k != "draw").eq(keys()));
        for (key, label, about) in rows() {
            let (label, about) = (label.to_str().unwrap(), about.to_str().unwrap());
            assert!((1..=80).contains(&label.len()) && (1..=240).contains(&about.len()), "{key}");
            assert!(label.chars().chain(about.chars()).all(|c| c.is_ascii() && !c.is_control()), "{key}");
            assert!(!about.contains("  "), "{key}");
            // The normal value is right, if the row has it.
            if let Some((_, normal)) = about.split_once("Normal is ") {
                let default = Settings::default().get(key);
                let normal = normal.trim_end_matches('.');
                assert!(normal == default.to_string() || normal == "on" && default == 1, "{key}");
            }
        }
    }

    #[test]
    fn changes_reach_the_settings() {
        let mut settings = Settings { news: false, tv_distance: 20, ..Settings::default() };
        let (menu, missing) = unsafe { put_up(&table(), &settings) }.unwrap();
        assert_eq!(missing, 0);
        assert!(menu.changes(&mut settings).is_empty());
        let up = UP.take();
        assert!(up.iter().all(|row| row.page == "subtitles-plus"));
        let row = |label: &str| up.iter().find(|row| row.label == label).unwrap();
        assert_eq!((row("News").value, row("Ads").value), (0, 1));
        assert_eq!((row("TV distance, meters").value, row("TV distance, meters").range), (20, Some((1, 100, 1))));
        assert_eq!(row("Radio delay, ms").range, Some((-5000, 5000, 100)));
        assert!(up.len() > keys().count() + 1 && up[1].call.is_none()); // the title and headings
        // They come from another thread.
        std::thread::scope(|s| {
            for (label, value) in
                [("News", 1), ("Subtitle language", 3), ("Street distance, meters", 25), ("Ads", 0), ("Ads", 1)]
            {
                let (call, user) = row(label).call.unwrap();
                s.spawn(move || call(user as *mut c_void, value)).join().unwrap();
            }
        });
        assert_eq!(menu.changes(&mut settings), ["language", "news", "street_distance"]);
        assert_eq!(settings, Settings { language: 3, tv_distance: 20, street_distance: 25, ..Settings::default() });
        assert!(menu.changes(&mut settings).is_empty());
        // The file says something else, while a row changes in the menu.
        let before = settings;
        settings = Settings { tv: false, tv_distance: 30, size: 2, ..settings };
        let (call, user) = row("DJs").call.unwrap();
        call(user as *mut c_void, 0);
        menu.follow(&before, &settings);
        assert_eq!(menu.changes(&mut settings), ["djs"]);
        assert_eq!((settings.tv, settings.tv_distance, settings.size, settings.djs), (false, 30, 2, false));
        // The rows show it, too.
        let at = |label: &str| up.iter().position(|row| row.label == label).unwrap() as Handle + 1;
        assert_eq!(SET.take(), [('t', at("TV"), 0), ('i', at("TV distance, meters"), 30), ('l', at("Size"), 2)]);
    }

    #[test]
    fn older_menus_get_what_they_know() {
        let old = Table { size: std::mem::offset_of!(Table, _is_menu_open) as u32, _minor: 0, ..table() };
        let (_, missing) = unsafe { put_up(&old, &Settings::default()) }.unwrap();
        let up = UP.take();
        assert_eq!((up.len(), missing), (1 + keys().count() - 15, 15)); // no headings, numbers or lists
        assert!(up.iter().all(|row| row.range.is_none()));
        let refused = |table: *const Table| unsafe { put_up(table, &Settings::default()) }.is_none();
        assert!(refused(std::ptr::null()));
        assert!(refused(&Table { major: 2, ..table() }));
        assert!(refused(&Table { size: 8, ..table() }));
        assert!(refused(&Table { register_submenu: Some(no_submenu), ..table() }));
        assert!(UP.take().is_empty());
    }
}
