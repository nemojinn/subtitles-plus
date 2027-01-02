//! Our settings as a menu: what is on it, in which language, and its place in VISE's
//! own menu, under Extensions & Custom Menus. That menu is one of VISE's plugins, so
//! it's looked up while running, and the mod works without it. `pause` puts the same
//! rows into the game's pause menu.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

use crate::settings::{Choices, Settings};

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
pub const TITLE: &CStr = c"Subtitles Plus";
const ABOUT: &CStr = c"Which subtitles you get. Changes work right away and are saved in SubtitlesPlus.ini.";

/// The name of a setting in the file, its label and what it does. The menu cuts
/// labels at 80 bytes and the rest at 240.
pub type Row = (&'static str, &'static CStr, &'static CStr);

/// The tabs of the page, the headings in each, and the rows under those. VISE's own
/// menu has no tabs, so there it's all one list.
type Tab = (&'static CStr, &'static [(&'static CStr, &'static [Row])]);

pub const PAGE: &[Tab] = &[
    (
        c"Subtitles",
        &[
            (
                c"Quick setup",
                &[(
                    PRESET,
                    c"Preset",
                    c"Sets what gets subtitles, and from how far. Calm has no street, police radio, ads or jingles. Everything \
                      also shows what is farther away. Custom is your own.",
                )],
            ),
            (
                c"Language",
                &[
                    ("language", c"Subtitle language", c"What isn't translated yet stays in English."),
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
                    ("announcements", c"Announcements", c"What the speakers say on buses, trains and at the hospital."),
                    ("police_chases", c"Police chases", c"The police radio while it's about you: dispatch, helicopters and officers."),
                    ("police_chatter", c"Police chatter", c"The police radio while it's about other crimes in the city. Normal is off."),
                    (
                        "headphones",
                        c"Headphones block surroundings",
                        c"Nothing from people, announcements and TVs around you while you listen with headphones. Jason, Lucia and the \
                          police radio in your ears still show. Normal is on.",
                    ),
                    (
                        "other_radios",
                        c"Radios around you",
                        c"Radios that stand around, like the one in the house, while your own is off. Those of other cars never show.",
                    ),
                    ("song_names", c"Song names", c"The name of a song and who it's by, when it starts on the radio."),
                    (
                        "lyrics",
                        c"Your own lyrics",
                        c"Shows the words of a song from an .lrc file that you put into SubtitlesPlus\\lyrics. The mod comes with none.",
                    ),
                ],
            ),
        ],
    ),
    (
        c"Distance",
        &[
            (
                c"How close",
                &[
                    ("radio_distance", c"Radio distance, meters", c"How close a radio in the house has to be. Normal is 8."),
                    ("tv_distance", c"TV distance, meters", c"How close a TV has to be. Normal is 6."),
                    (
                        "street_distance",
                        c"Street distance, meters",
                        c"How close people have to be. Walls add to it. The police, Jason, Lucia and shouts count from twice as far. Normal is 12.",
                    ),
                    (
                        "conversation_distance",
                        c"Conversation distance, meters",
                        c"How close the rest of a conversation has to be, once a line of it was up. 0 is twice the street distance. Normal is 0.",
                    ),
                    (
                        "police_radio_distance",
                        c"Police radio distance, meters",
                        c"How close the radio of an officer or a police car has to be. 0 is the street distance. Normal is 4.",
                    ),
                ],
            ),
            (
                c"Priority",
                &[(
                    "street_priority",
                    c"Street priority",
                    c"When more people talk than there is room for. Conversation stays with the one you are following, Nearest \
                      goes to whoever is clearly closer. Police calls about you go first.",
                )],
            ),
            (
                c"Cutoff",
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
        ],
    ),
    (
        c"Look",
        &[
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
                c"Song name",
                &[
                    ("song_position", c"Song position", c"Where the name of a song comes up. Left is above the map. Normal is left."),
                    ("song_size", c"Song size", c"How large it is. Normal is medium."),
                    ("song_background", c"Song background", c"The box behind it. Light lets more of the game through. Normal is dark."),
                    ("song_seconds", c"Song time, seconds", c"How long it stays. Normal is 5."),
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
                    (
                        "line_colors",
                        c"Line colors",
                        c"Whole lines in the color of the speaker. The police are blue, Jason is orange, Lucia is green. Normal is off.",
                    ),
                ],
            ),
            (
                c"Game subtitles",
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
        ],
    ),
    (
        c"More",
        &[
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
        ],
    ),
];

/// The row that changes several settings at once. It isn't one itself, so the
/// file doesn't have it.
pub const PRESET: &str = "preset";
const PRESETS: Choices =
    &[("custom", c"Custom"), ("calm", c"Calm"), ("normal", c"Normal"), ("everything", c"Everything")];
/// What a preset says for each of its settings, in the order of `PRESETS`.
const OF_A_PRESET: [(&str, [i32; 3]); 17] = [
    ("podcasts", [1, 1, 1]),
    ("talk_shows", [1, 1, 1]),
    ("djs", [1, 1, 1]),
    ("jingles", [0, 1, 1]),
    ("news", [1, 1, 1]),
    ("ads", [0, 1, 1]),
    ("tv", [1, 1, 1]),
    ("phone_videos", [1, 1, 1]),
    ("street", [0, 1, 1]),
    ("announcements", [0, 1, 1]),
    ("police_chases", [0, 1, 1]),
    ("police_chatter", [0, 0, 1]),
    ("other_radios", [0, 1, 1]),
    ("song_names", [1, 1, 1]),
    ("radio_distance", [8, 8, 15]),
    ("tv_distance", [4, 6, 8]),
    ("street_distance", [12, 12, 20]),
];

/// The preset that these settings are, 0 if they aren't one.
fn preset(settings: &Settings) -> i32 {
    let is = |n: &usize| OF_A_PRESET.iter().all(|(key, values)| settings.get(key) == values[*n]);
    (0..3).find(is).map_or(0, |n| n as i32 + 1)
}

/// What a row shows.
pub fn value(key: &str, settings: &Settings) -> i32 {
    if key == PRESET { preset(settings) } else { settings.get(key) }
}

/// The settings that somebody has put together, before they chose a preset. So
/// going through those doesn't cost anything.
#[derive(Default)]
pub struct Own(Option<Settings>);

impl Own {
    fn choose(&mut self, which: i32, settings: &mut Settings) {
        let from = match usize::try_from(which - 1) {
            Err(_) => self.0.take(),
            Ok(n) => {
                if preset(settings) == 0 {
                    self.0 = Some(*settings);
                }
                OF_A_PRESET.iter().for_each(|(key, values)| settings.set(key, values[n]));
                None
            }
        };
        if let Some(own) = from {
            OF_A_PRESET.iter().for_each(|(key, _)| settings.set(key, own.get(key)));
        }
    }
}

/// The menu in another language, from a menu.txt. Whatever that doesn't have is in
/// English.
#[derive(Clone, Default, PartialEq)]
pub struct Texts(HashMap<String, (CString, CString)>);

impl Texts {
    /// Each line is a setting, a tab, its label, a tab and what it does; or
    /// "size=large" and what to call that; or ":Look" and what to call that
    /// heading.
    pub fn read(text: &str) -> Self {
        let line = |line: &str| {
            let mut parts = line.split('\t').map(str::trim);
            let key = parts.next()?.to_owned();
            let mut next = || CString::new(parts.next().unwrap_or_default()).unwrap_or_default();
            let (label, about) = (next(), next());
            (!label.is_empty()).then_some((key, (label, about)))
        };
        Self(text.trim_start_matches('\u{feff}').lines().filter(|l| !l.starts_with('#')).filter_map(line).collect())
    }

    pub fn heading<'a>(&'a self, english: &'a CStr) -> &'a CStr {
        let key = format!(":{}", english.to_str().unwrap_or_default());
        self.0.get(&key).map_or(english, |(label, _)| label)
    }

    /// The label of a row and what it does.
    pub fn row<'a>(&'a self, (key, label, about): &'a Row) -> (&'a CStr, &'a CStr) {
        let Some((ours, more)) = self.0.get(*key) else {
            return (label, about);
        };
        (ours, if more.is_empty() { about } else { more })
    }

    /// What a row's choices are called, `None` if it has none.
    pub fn choices<'a>(&'a self, key: &str) -> Option<Vec<&'a CStr>> {
        let name = |(value, english): &'a (&'static str, &'static CStr)| {
            self.0.get(&format!("{key}={value}")).map_or(*english, |(label, _)| label)
        };
        Some(choices(key)?.iter().map(name).collect())
    }
}

fn choices(key: &str) -> Option<Choices> {
    if key == PRESET { Some(PRESETS) } else { Settings::choices(key) }
}

pub fn rows() -> impl Iterator<Item = &'static Row> {
    PAGE.iter().flat_map(|(_, headings)| headings.iter()).flat_map(|(_, rows)| rows.iter())
}

/// Every setting that the page has, by its name in the file.
pub fn keys() -> impl Iterator<Item = &'static str> {
    rows().map(|row| row.0).filter(|key| *key != PRESET)
}

/// How much a number changes with each press.
pub fn step(key: &str) -> i32 {
    if key.ends_with("_ms") { 100 } else { 1 }
}

/// A page with our rows, wherever it is.
pub trait Page {
    /// What a row says now, by its place in `rows`. `None` if it isn't there.
    fn read(&self, row: usize) -> Option<i32>;
    /// Has a row say something else, if it still says `old`.
    fn show(&self, row: usize, old: i32, new: i32);
}

/// Takes over what has been chosen on a page since the last time, and says which
/// settings are different now.
pub fn changes(page: &dyn Page, settings: &mut Settings, own: &mut Own) -> Vec<&'static str> {
    let before = *settings;
    let read: Vec<_> = (0..rows().count()).map(|row| page.read(row)).collect();
    let mut chosen = None;
    for ((key, ..), now) in rows().zip(&read) {
        match now {
            Some(now) if *now == value(key, &before) => {}
            Some(now) if *key == PRESET => chosen = Some(*now),
            Some(now) => settings.set(key, *now),
            None => {}
        }
    }
    if let Some(which) = chosen {
        own.choose(which, settings);
    }
    // One change can mean another: of the preset, or of all that is in it.
    for (row, ((key, ..), now)) in rows().zip(&read).enumerate() {
        if let Some(now) = now.filter(|now| *now != value(key, settings)) {
            page.show(row, now, value(key, settings));
        }
    }
    keys().filter(|key| settings.get(key) != before.get(key)).collect()
}

/// Goes along with settings that came from elsewhere. `before` is what they
/// were: a row that somebody has changed since then stays that way.
pub fn follow(page: &dyn Page, before: &Settings, settings: &Settings) {
    for (row, (key, ..)) in rows().enumerate() {
        let (old, new) = (value(key, before), value(key, settings));
        if old != new && page.read(row) == Some(old) {
            page.show(row, old, new);
        }
    }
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

/// Puts the page up, in the place of the one that is there already.
///
/// # Safety
/// `theirs` is null or a table from `vise_menu_get_ext_v1`.
unsafe fn put_up(theirs: *const Table, settings: &Settings, texts: &Texts) -> Option<(Menu, usize)> {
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
    let about = texts.0.get("about").map_or(ABOUT, |(text, _)| text);
    // SAFETY: as in every call below, the menu copies the text, and what it
    // gives back to us stays for as long as the game runs.
    if unsafe { submenu(page, TITLE.as_ptr(), about.as_ptr(), &mut handle) } != OK {
        return None;
    }
    let chosen: Vec<_> = rows().map(|row| AtomicI32::new(value(row.0, settings))).collect();
    let mut menu = Menu { chosen: Box::leak(chosen.into_boxed_slice()), rows: Vec::new() };
    let mut chosen = menu.chosen.iter();
    let mut missing = 0;
    for (heading, rows) in PAGE.iter().flat_map(|(_, headings)| headings.iter()) {
        if let Some(header) = table.register_header {
            unsafe { header(page, texts.heading(heading).as_ptr(), &mut handle) };
        }
        for row in *rows {
            let user = std::ptr::from_ref(chosen.next()?).cast_mut().cast();
            let (key, (label, about)) = (row.0, texts.row(row));
            let (label, about, value) = (label.as_ptr(), about.as_ptr(), value(key, settings));
            handle = 0;
            if let Some(names) = texts.choices(key) {
                let names: Vec<_> = names.into_iter().map(CStr::as_ptr).collect();
                let (count, names, out) = (names.len() as u32, names.as_ptr(), &mut handle);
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
pub fn find(settings: &Settings, texts: &Texts) -> Search {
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
            put_up(std::mem::transmute::<unsafe extern "system" fn() -> isize, Get>(get)(), settings, texts)
        })
    };
    page.map_or(Search::Refused, |(menu, missing)| Search::Found(menu, missing))
}

impl Page for Menu {
    fn read(&self, row: usize) -> Option<i32> {
        Some(self.chosen[row].load(Relaxed))
    }

    fn show(&self, row: usize, old: i32, new: i32) {
        if self.chosen[row].compare_exchange(old, new, Relaxed, Relaxed).is_err() {
            return;
        }
        if let (row @ 1.., Some(set)) = self.rows[row] {
            // SAFETY: a row that the menu gave us. If the page has been put up
            // again since, it doesn't know it, and says so.
            unsafe { set(row, new) };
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
        assert!([c"Grande", c"Everything", c"Italian", c"Translation only", c"Large", c"Dark", c"Shadow", c"Top", c"Nearest", c"Bottom right", c"None", c"Police and main characters"].contains(&last));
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
                let choice = Settings::choices(key).map(|all| all[default as usize].0);
                assert!(
                    normal == default.to_string()
                        || Some(normal) == choice
                        || normal == ["off", "on"][default.clamp(0, 1) as usize],
                    "{key}"
                );
            }
        }
    }

    #[test]
    fn changes_reach_the_settings() {
        let mut settings = Settings { news: false, tv_distance: 20, ..Settings::default() };
        let mut own = Own::default();
        let (menu, missing) = unsafe { put_up(&table(), &settings, &Texts::default()) }.unwrap();
        assert_eq!(missing, 0);
        assert!(changes(&menu, &mut settings, &mut own).is_empty());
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
        assert_eq!(changes(&menu, &mut settings, &mut own), ["language", "news", "street_distance"]);
        assert_eq!(settings, Settings { language: 3, tv_distance: 20, street_distance: 25, ..Settings::default() });
        assert!(changes(&menu, &mut settings, &mut own).is_empty());
        // The file says something else, while a row changes in the menu.
        let before = settings;
        settings = Settings { tv: false, tv_distance: 30, size: 2, ..settings };
        let (call, user) = row("DJs").call.unwrap();
        call(user as *mut c_void, 0);
        follow(&menu, &before, &settings);
        assert_eq!(changes(&menu, &mut settings, &mut own), ["djs"]);
        assert_eq!((settings.tv, settings.tv_distance, settings.size, settings.djs), (false, 30, 2, false));
        // The rows show it, too.
        let at = |label: &str| up.iter().position(|row| row.label == label).unwrap() as Handle + 1;
        assert_eq!(SET.take(), [('t', at("TV"), 0), ('i', at("TV distance, meters"), 30), ('l', at("Size"), 2)]);
    }

    #[test]
    fn older_menus_get_what_they_know() {
        let old = Table { size: std::mem::offset_of!(Table, _is_menu_open) as u32, _minor: 0, ..table() };
        let (_, missing) = unsafe { put_up(&old, &Settings::default(), &Texts::default()) }.unwrap();
        let up = UP.take();
        assert_eq!((up.len(), missing), (1 + rows().count() - 24, 24)); // no headings, numbers or lists
        assert!(up.iter().all(|row| row.range.is_none()));
        let refused = |table: *const Table| unsafe { put_up(table, &Settings::default(), &Texts::default()) }.is_none();
        assert!(refused(std::ptr::null()));
        assert!(refused(&Table { major: 2, ..table() }));
        assert!(refused(&Table { size: 8, ..table() }));
        assert!(refused(&Table { register_submenu: Some(no_submenu), ..table() }));
        assert!(UP.take().is_empty());
    }

    /// Rows without a menu around them.
    struct Plain(Vec<std::cell::Cell<i32>>);
    impl Plain {
        fn new(settings: &Settings) -> Self {
            Self(rows().map(|row| value(row.0, settings).into()).collect())
        }
        fn press(&self, key: &str, value: i32) {
            self.0[rows().position(|row| row.0 == key).unwrap()].set(value);
        }
        fn says(&self, key: &str) -> i32 {
            self.0[rows().position(|row| row.0 == key).unwrap()].get()
        }
    }
    impl Page for Plain {
        fn read(&self, row: usize) -> Option<i32> {
            Some(self.0[row].get())
        }
        fn show(&self, row: usize, _: i32, new: i32) {
            self.0[row].set(new);
        }
    }

    #[test]
    fn presets_change_what_is_in_them() {
        let mut settings = Settings { size: 2, ..Settings::default() };
        let mut own = Own::default();
        let page = Plain::new(&settings);
        assert_eq!(page.says(PRESET), 2);
        page.press(PRESET, 1);
        let calm = ["jingles", "ads", "street", "announcements", "police_chases", "other_radios", "tv_distance"];
        assert_eq!(changes(&page, &mut settings, &mut own), calm);
        assert_eq!((page.says("street"), page.says("tv"), settings.size), (0, 1, 2));
        // One of them is different, so it's nobody's preset any more.
        page.press("tv", 0);
        assert_eq!(changes(&page, &mut settings, &mut own), ["tv"]);
        assert_eq!(page.says(PRESET), 0);
        // Through all of them and back.
        page.press(PRESET, 3);
        assert_eq!(changes(&page, &mut settings, &mut own).len(), 11);
        assert_eq!((page.says("tv"), page.says("street_distance"), settings.street_distance), (1, 20, 20));
        page.press(PRESET, 0);
        assert_eq!(changes(&page, &mut settings, &mut own).len(), 11);
        assert_eq!((settings.tv, settings.street, settings.street_distance, page.says(PRESET)), (false, false, 12, 0));
        // There is nothing to go back to.
        page.press(PRESET, 2);
        changes(&page, &mut settings, &mut own);
        own = Own::default();
        page.press(PRESET, 0);
        assert!(changes(&page, &mut settings, &mut own).is_empty());
        assert_eq!(page.says(PRESET), 2);
        // Another page goes along.
        let other = Plain::new(&settings);
        let before = settings;
        page.press("news", 0);
        changes(&page, &mut settings, &mut own);
        follow(&other, &before, &settings);
        assert_eq!((other.says("news"), other.says(PRESET)), (0, 0));
        assert!(changes(&other, &mut settings, &mut own).is_empty());
    }

    /// Every translation of the menu has all of it, and VISE cuts none of it.
    #[test]
    fn the_translations_are_whole() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let mut keys: Vec<String> = vec!["about".into()];
        for (tab, headings) in PAGE {
            for heading in std::iter::once(tab).chain(headings.iter().map(|(heading, _)| heading)) {
                keys.push(format!(":{}", heading.to_str().unwrap()));
            }
        }
        for (key, ..) in rows() {
            keys.push(key.to_string());
            keys.extend(choices(key).into_iter().flatten().map(|(value, _)| format!("{key}={value}")));
        }
        let mut found = 0;
        for (code, _) in &crate::language::CHOICES[2..] {
            let Ok(text) = std::fs::read_to_string(data.join(code).join("menu.txt")) else { continue };
            found += 1;
            let texts = Texts::read(&text);
            for key in &keys {
                let (label, about) = texts.0.get(key).unwrap_or_else(|| panic!("{code}: {key}"));
                let row = rows().any(|row| row.0 == key);
                let most = if key == "about" { 240 } else { 80 };
                assert!(label.count_bytes() <= most, "{code}, {key}: {}", label.count_bytes());
                assert!(
                    about.count_bytes() <= 240 && about.is_empty() != row,
                    "{code}, {key}: {}",
                    about.count_bytes()
                );
            }
            for key in texts.0.keys() {
                assert!(keys.contains(key), "{code}: {key}");
            }
        }
        assert!(found > 0);
    }

    #[test]
    fn says_it_in_another_language() {
        let texts = Texts::read(
            "# x\n:Language\tIdioma\nnews\tNoticias\tLas de la radio.\nsize=large\tGrande\nads\tAnuncios\n",
        );
        let row = |key: &str| texts.row(rows().find(|row| row.0 == key).unwrap());
        assert_eq!((texts.heading(c"Language"), texts.heading(c"Look")), (c"Idioma", c"Look"));
        assert_eq!(row("news"), (c"Noticias", c"Las de la radio."));
        assert_eq!((row("ads").0, row("ads").1.to_bytes().starts_with(b"Ads on")), (c"Anuncios", true));
        assert_eq!(texts.choices("size").unwrap().last(), Some(&c"Grande"));
        assert_eq!((texts.choices("news"), texts.choices(PRESET).unwrap().len()), (None, 4));
        unsafe { put_up(&table(), &Settings::default(), &texts) }.unwrap();
        assert!(UP.take().iter().any(|row| row.label == "Noticias"));
    }
}
