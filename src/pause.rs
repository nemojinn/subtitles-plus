//! Our settings in the game's own pause menu, under VISE Plugins, and drawn by the
//! game like the rest of its settings. VISE 1.2 and later have the functions for
//! that. With anything older, there's the page in VISE's own menu (`menu`).

use std::ffi::{CStr, c_char, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

use crate::menu::{PAGE, Page, TITLE, Texts, step, value};
use crate::settings::Settings;

/// VISE's words for success, and for a version we don't know.
const OK: i32 = 0;
const INVALID_ARG: i32 = 1;
const ABI_MISMATCH: i32 = 2;
const MAJOR: u16 = 1;
/// The newest version of VISE's plugin functions that we know. A plugin that says
/// it's for a newer one than VISE has doesn't load.
const MINOR: u16 = 9;

#[repr(C)]
#[derive(Clone, Copy)]
struct Str {
    text: *const u8,
    len: usize,
}

const fn str(text: &'static str) -> Str {
    Str { text: text.as_ptr(), len: text.len() }
}

/// `vise_host_api_v1`, as far as we need it, from sdk/include/vise.h.
#[repr(C)]
pub struct Host {
    size: u32,
    major: u16,
    minor: u16,
    ctx: *mut c_void,
    _others: [usize; 21],
    register_pause_entry: Option<unsafe extern "C" fn(*mut c_void, *const Entry, *mut EntryHandle) -> i32>,
}

/// `vise_plugin_info_v1`.
#[repr(C)]
pub struct Info {
    size: u32,
    major: u16,
    minor: u16,
    name: Str,
    version: Str,
    author: Str,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct EntryHandle {
    id: u32,
    generation: u32,
}

/// `vise_pause_entry_desc_v1`, without the icon that later versions have at the end.
#[repr(C)]
struct Entry {
    size: u32,
    flags: u32,
    label: Str,
    on_select: extern "C" fn(*mut c_void, EntryHandle) -> i32,
    on_command: usize,
    user: *mut c_void,
}

/// It goes under VISE Plugins, and never into the pause menu's own list.
const AMONG_PLUGINS: u32 = 2;

/// The part of `vise_gameui_api_v1` with the settings pages, and where it is.
#[repr(C)]
#[derive(Clone, Copy)]
struct Api {
    /// Title.
    create: Option<unsafe extern "C" fn(*mut c_void, *const c_char, *mut u32) -> i32>,
    destroy: Option<unsafe extern "C" fn(*mut c_void, u32) -> i32>,
    /// Page, label.
    tab: Option<Add>,
    /// Tab, label.
    section: Option<Add>,
    /// Section, what it's like.
    row: Option<unsafe extern "C" fn(*mut c_void, u32, *const Desc, *mut u32) -> i32>,
    set_int: Option<unsafe extern "C" fn(*mut c_void, u32, i32) -> i32>,
    _set_float: usize,
    _set_range: usize,
    /// Row, its number, that as a float, whether it has changed.
    poll: Option<unsafe extern "C" fn(*mut c_void, u32, *mut i32, *mut f32, *mut i32) -> i32>,
    open: Option<unsafe extern "C" fn(*mut c_void, u32) -> i32>,
    is_open: Option<unsafe extern "C" fn(*mut c_void, u32, *mut i32) -> i32>,
}

type Add = unsafe extern "C" fn(*mut c_void, u32, *const c_char, *mut u32) -> i32;

const CTX_AT: usize = 16;
const API_AT: usize = 792;
const API_ENDS: usize = API_AT + size_of::<Api>();

/// `vise_gameui_settings_row_desc_v1`.
#[repr(C)]
struct Desc {
    size: u32,
    kind: u32,
    label: *const c_char,
    help: *const c_char,
    value: i32,
    least: i32,
    most: i32,
    step: i32,
    default: i32,
    _floats: [f32; 5],
    options: *const *const c_char,
    count: u32,
    flags: u32,
}

const SWITCH: u32 = 0;
const NUMBER: u32 = 1;
const LIST: u32 = 3;

/// VISE's plugin functions, or null as long as it hasn't called us.
struct Vise(*const Host);
// SAFETY: they can be called from any thread, and the lock keeps `shutdown` from
// coming in between.
unsafe impl Send for Vise {}
static HOST: Mutex<Vise> = Mutex::new(Vise(std::ptr::null()));
/// The page to open when somebody chooses us in the pause menu, and with what.
static PAGE_ID: AtomicU32 = AtomicU32::new(0);
static OPEN: AtomicUsize = AtomicUsize::new(0);
static CTX: AtomicUsize = AtomicUsize::new(0);

fn host() -> std::sync::MutexGuard<'static, Vise> {
    HOST.lock().unwrap_or_else(|e| e.into_inner())
}

/// VISE calls this once it has loaded us. All we do is remember what it gives us;
/// the worker does the rest.
///
/// # Safety
/// VISE's own table, and room for an answer.
#[cfg_attr(windows, unsafe(no_mangle))]
pub unsafe extern "C" fn vise_plugin_init(theirs: *const Host, info: *mut Info) -> i32 {
    // SAFETY: as VISE's header has it. Every version has at least this much.
    unsafe {
        if theirs.is_null() || info.is_null() {
            return INVALID_ARG;
        }
        if (*theirs).major != MAJOR {
            return ABI_MISMATCH;
        }
        info.write(Info {
            size: size_of::<Info>() as u32,
            major: MAJOR,
            minor: (*theirs).minor.min(MINOR),
            name: str("Subtitles Plus"),
            version: str(env!("CARGO_PKG_VERSION")),
            author: str("nemojinn"),
        });
        // One without the pause menu still loads us.
        if (*theirs).size as usize >= size_of::<Host>() {
            host().0 = theirs;
        }
    }
    OK
}

#[cfg_attr(windows, unsafe(no_mangle))]
pub extern "C" fn vise_plugin_shutdown(_: *const Host) {
    host().0 = std::ptr::null();
}

/// Somebody has chosen us in the pause menu. Runs on the game's thread.
extern "C" fn on_select(_: *mut c_void, _: EntryHandle) -> i32 {
    let (page, open) = (PAGE_ID.load(Relaxed), OPEN.load(Relaxed));
    if page != 0 && open != 0 {
        // SAFETY: what `Pause::build` has put there: VISE's function, and what
        // that wants.
        unsafe {
            let open: unsafe extern "C" fn(*mut c_void, u32) -> i32 = std::mem::transmute(open);
            open(CTX.load(Relaxed) as *mut c_void, page);
        }
    }
    // Ours in any case, or the game would open its own settings.
    1
}

/// VISE's functions for a page in the game's settings.
#[derive(Clone, Copy)]
pub struct Functions {
    ctx: *mut c_void,
    api: Api,
}

impl Functions {
    /// Out of a copy of VISE's table.
    fn read(table: &[u64; API_ENDS / 8]) -> Option<Self> {
        if (table[0] as u32 as usize) < API_ENDS || table[CTX_AT / 8] == 0 {
            return None;
        }
        // SAFETY: the table is that long, and has pointers or nulls there.
        let api = unsafe { table.as_ptr().add(API_AT / 8).cast::<Api>().read() };
        api.create.and(api.open).and(api.poll).and(api.is_open)?;
        Some(Self { ctx: table[CTX_AT / 8] as *mut c_void, api })
    }

    /// Those of the VISE that runs, once it has them.
    #[cfg(windows)]
    fn find() -> Option<Self> {
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        type Get = unsafe extern "C" fn(*mut c_void, u32) -> i32;
        let mut table = [0u64; API_ENDS / 8];
        // SAFETY: name and signature from VISE's documentation. It copies as
        // much as there's room for.
        let there = unsafe {
            let core = GetModuleHandleW(windows_sys::core::w!("vise_core.dll"));
            if core.is_null() {
                return None;
            }
            let get = GetProcAddress(core, c"vise_core_get_gameui_api".as_ptr().cast())?;
            let get: Get = std::mem::transmute(get);
            get(table.as_mut_ptr().cast(), size_of_val(&table) as u32) != 0
        };
        there.then(|| Self::read(&table)).flatten()
    }

    fn add(self, add: Option<Add>, to: u32, label: &CStr) -> Option<u32> {
        let mut id = 0;
        // SAFETY: VISE copies the text.
        (unsafe { add?(self.ctx, to, label.as_ptr(), &mut id) } == OK).then_some(id)
    }

    /// Puts up the whole page: its number, and that of each row, or 0 for one that
    /// VISE didn't take.
    fn build(self, settings: &Settings, texts: &Texts) -> Option<(u32, Vec<u32>)> {
        let mut page = 0;
        // SAFETY: as above.
        if unsafe { self.api.create?(self.ctx, TITLE.as_ptr(), &mut page) } != OK || page == 0 {
            return None;
        }
        let mut ids = Vec::new();
        for (tab, headings) in PAGE {
            let tab = self.add(self.api.tab, page, texts.heading(tab));
            for (heading, rows) in *headings {
                let section = tab.and_then(|tab| self.add(self.api.section, tab, texts.heading(heading)));
                ids.extend(
                    rows.iter().map(|row| section.and_then(|s| self.add_row(s, row, settings, texts)).unwrap_or(0)),
                );
            }
        }
        if ids.iter().all(|id| *id == 0) {
            self.destroy(page);
            return None;
        }
        Some((page, ids))
    }

    fn add_row(self, section: u32, row: &crate::menu::Row, settings: &Settings, texts: &Texts) -> Option<u32> {
        let (key, (label, help)) = (row.0, texts.row(row));
        let names: Vec<_> = texts.choices(key).unwrap_or_default().into_iter().map(CStr::as_ptr).collect();
        let range = Settings::range(key);
        let kind = if !names.is_empty() { LIST } else { range.as_ref().map_or(SWITCH, |_| NUMBER) };
        let (least, most) = range.map_or((0, 1.max(names.len() as i32 - 1)), |range| range.into_inner());
        let desc = Desc {
            size: size_of::<Desc>() as u32,
            kind,
            label: label.as_ptr(),
            help: help.as_ptr(),
            value: value(key, settings),
            least,
            most,
            step: step(key),
            default: value(key, &Settings::default()),
            _floats: [0.0; 5],
            options: if names.is_empty() { std::ptr::null() } else { names.as_ptr() },
            count: names.len() as u32,
            flags: 0,
        };
        let mut id = 0;
        // SAFETY: as above, and VISE copies the choices as well.
        (unsafe { self.api.row?(self.ctx, section, &desc, &mut id) } == OK).then_some(id)
    }

    fn destroy(self, page: u32) {
        if let Some(destroy) = self.api.destroy {
            // SAFETY: a page of ours.
            unsafe { destroy(self.ctx, page) };
        }
    }
}

/// The page in the pause menu.
pub struct Pause {
    vise: Functions,
    page: u32,
    rows: Vec<u32>,
}

pub enum Search {
    /// VISE hasn't got to it yet, or is older.
    Absent,
    /// It has all we need, but doesn't want ours.
    Refused(i32),
    /// The page is there, except for this many of its rows.
    Found(Pause, usize),
}

impl Pause {
    /// Puts the page up if VISE is there and can do that.
    #[cfg(windows)]
    pub fn find(settings: &Settings, texts: &Texts) -> Search {
        if host().0.is_null() {
            return Search::Absent;
        }
        Functions::find().map_or(Search::Absent, |vise| Self::put_up(vise, settings, texts))
    }

    fn put_up(vise: Functions, settings: &Settings, texts: &Texts) -> Search {
        let host = host();
        // SAFETY: VISE's own table, for as long as we hold the lock.
        let Some(theirs) = (unsafe { host.0.as_ref() }) else {
            return Search::Absent;
        };
        let (Some(register), Some(pause)) = (theirs.register_pause_entry, Self::new(vise, settings, texts)) else {
            return Search::Absent;
        };
        let mut entry = Entry {
            size: size_of::<Entry>() as u32,
            flags: AMONG_PLUGINS,
            label: str("Subtitles Plus"),
            on_select,
            on_command: 0,
            user: std::ptr::null_mut(),
        };
        // SAFETY: as VISE's header has it. It copies the entry.
        let register = |entry: &Entry| unsafe { register(theirs.ctx, entry, &mut EntryHandle::default()) };
        let mut answer = register(&entry);
        if answer != OK {
            // An older one may not know the flag, and has only one place for it anyway.
            entry.flags = 0;
            answer = register(&entry);
        }
        if answer != OK {
            pause.vise.destroy(pause.page);
            return Search::Refused(answer);
        }
        let missing = pause.rows.iter().filter(|id| **id == 0).count();
        Search::Found(pause, missing)
    }

    fn new(vise: Functions, settings: &Settings, texts: &Texts) -> Option<Self> {
        let (page, rows) = vise.build(settings, texts)?;
        OPEN.store(vise.api.open? as usize, Relaxed);
        CTX.store(vise.ctx as usize, Relaxed);
        PAGE_ID.store(page, Relaxed);
        Some(Self { vise, page, rows })
    }

    fn is_open(&self) -> bool {
        let mut open = 0;
        // SAFETY: a page of ours.
        self.vise.api.is_open.is_some_and(|is_open| unsafe { is_open(self.vise.ctx, self.page, &mut open) } == OK)
            && open != 0
    }

    /// Puts the page up again, in another language. False while somebody has it
    /// open.
    pub fn say(&mut self, settings: &Settings, texts: &Texts) -> bool {
        if self.is_open() {
            return false;
        }
        // The new one first: should VISE have no room for it, the old one stays.
        let old = self.page;
        if let Some(new) = Self::new(self.vise, settings, texts) {
            *self = new;
            self.vise.destroy(old);
        }
        true
    }
}

impl Page for Pause {
    fn read(&self, row: usize) -> Option<i32> {
        let id = self.rows[row];
        let (mut now, mut float, mut changed) = (0, 0.0, 0);
        // SAFETY: a row that VISE gave us.
        let answer = unsafe { self.vise.api.poll?(self.vise.ctx, id, &mut now, &mut float, &mut changed) };
        (id != 0 && answer == OK).then_some(now)
    }

    fn show(&self, row: usize, _: i32, new: i32) {
        if let (id @ 1.., Some(set)) = (self.rows[row], self.vise.api.set_int) {
            // SAFETY: as above.
            unsafe { set(self.vise.ctx, id, new) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{Own, PRESET, changes, follow, rows};
    use std::cell::RefCell;
    use std::mem::offset_of;

    /// A stand-in for VISE's pages: each row's label, kind, value and choices.
    #[derive(Default)]
    struct Theirs {
        pages: Vec<(u32, String)>,
        labels: Vec<String>,
        rows: Vec<(u32, String, i32, Vec<String>)>,
        next: u32,
        open: u32,
        entries: Vec<String>,
        refuse: bool,
    }
    thread_local! {
        static VISE: RefCell<Theirs> = RefCell::default();
    }
    fn text(text: *const c_char) -> String {
        unsafe { CStr::from_ptr(text) }.to_str().unwrap().into()
    }
    fn next(out: *mut u32, f: impl FnOnce(&mut Theirs, u32)) -> i32 {
        VISE.with_borrow_mut(|vise| {
            vise.next += 1;
            unsafe { *out = vise.next };
            let id = vise.next;
            f(vise, id);
        });
        OK
    }
    unsafe extern "C" fn create(_: *mut c_void, title: *const c_char, out: *mut u32) -> i32 {
        next(out, |vise, id| vise.pages.push((id, text(title))))
    }
    unsafe extern "C" fn destroy(_: *mut c_void, page: u32) -> i32 {
        VISE.with_borrow_mut(|vise| vise.pages.retain(|p| p.0 != page));
        OK
    }
    unsafe extern "C" fn add(_: *mut c_void, _: u32, label: *const c_char, out: *mut u32) -> i32 {
        next(out, |vise, _| vise.labels.push(text(label)))
    }
    unsafe extern "C" fn row(_: *mut c_void, _: u32, desc: *const Desc, out: *mut u32) -> i32 {
        let d = unsafe { &*desc };
        assert_eq!((d.size, d.kind == LIST, d.flags), (80, d.count > 0, 0));
        assert!((d.least..=d.most).contains(&d.value) && (d.least..=d.most).contains(&d.default));
        let options = (0..d.count as usize).map(|i| text(unsafe { *d.options.add(i) })).collect();
        next(out, |vise, id| vise.rows.push((id, text(d.label), d.value, options)))
    }
    unsafe extern "C" fn set_int(_: *mut c_void, row: u32, value: i32) -> i32 {
        VISE.with_borrow_mut(|vise| vise.rows.iter_mut().find(|r| r.0 == row).unwrap().2 = value);
        OK
    }
    unsafe extern "C" fn poll(_: *mut c_void, row: u32, value: *mut i32, _: *mut f32, _: *mut i32) -> i32 {
        VISE.with_borrow(|vise| unsafe { *value = vise.rows.iter().find(|r| r.0 == row).unwrap().2 });
        OK
    }
    unsafe extern "C" fn open(_: *mut c_void, page: u32) -> i32 {
        VISE.with_borrow_mut(|vise| vise.open = page);
        OK
    }
    unsafe extern "C" fn is_open(_: *mut c_void, page: u32, open: *mut i32) -> i32 {
        VISE.with_borrow(|vise| unsafe { *open = (vise.open == page).into() });
        OK
    }
    unsafe extern "C" fn register(_: *mut c_void, entry: *const Entry, out: *mut EntryHandle) -> i32 {
        let entry = unsafe { &*entry };
        assert_eq!(entry.size, 48);
        let label = unsafe { std::slice::from_raw_parts(entry.label.text, entry.label.len) };
        VISE.with_borrow_mut(|vise| {
            if vise.refuse {
                return 3;
            }
            vise.entries.push(String::from_utf8(label.into()).unwrap());
            unsafe { *out = EntryHandle { id: 1, generation: 1 } };
            OK
        })
    }

    fn table(size: usize) -> [u64; API_ENDS / 8] {
        let mut table = [0; API_ENDS / 8];
        (table[0], table[CTX_AT / 8]) = (size as u64, 1);
        let api = Api {
            create: Some(create),
            destroy: Some(destroy),
            tab: Some(add),
            section: Some(add),
            row: Some(row),
            set_int: Some(set_int),
            _set_float: 0,
            _set_range: 0,
            poll: Some(poll),
            open: Some(open),
            is_open: Some(is_open),
        };
        unsafe { table.as_mut_ptr().add(API_AT / 8).cast::<Api>().write(api) };
        table
    }

    #[test]
    fn everything_is_where_vise_has_it() {
        assert_eq!((offset_of!(Host, register_pause_entry), size_of::<Info>(), size_of::<Entry>()), (184, 56, 48));
        assert_eq!((API_ENDS, size_of::<Desc>(), offset_of!(Desc, options)), (880, 80, 64));
        assert_eq!((API_AT + offset_of!(Api, poll), API_AT + offset_of!(Api, open)), (856, 864));
    }

    #[test]
    fn sits_in_the_pause_menu() {
        let texts = Texts::read(":Look\tAspecto\nnews\tNoticias\tx\n");
        assert!(Functions::read(&table(792)).is_none());
        let vise = Functions::read(&table(904)).unwrap();
        let mut settings = Settings { news: false, ..Settings::default() };
        // VISE hasn't called us yet.
        assert!(matches!(Pause::put_up(vise, &settings, &texts), Search::Absent));
        let host = Host {
            size: 300,
            major: 1,
            minor: 10,
            ctx: std::ptr::null_mut(),
            _others: [0; 21],
            register_pause_entry: Some(register),
        };
        let mut info = std::mem::MaybeUninit::<Info>::uninit();
        assert_eq!(unsafe { vise_plugin_init(&Host { major: 2, ..host }, info.as_mut_ptr()) }, ABI_MISMATCH);
        assert_eq!(unsafe { vise_plugin_init(&host, info.as_mut_ptr()) }, OK);
        assert_eq!(unsafe { info.assume_init_ref() }.minor, 9);

        VISE.with_borrow_mut(|vise| vise.refuse = true);
        assert!(matches!(Pause::put_up(vise, &settings, &texts), Search::Refused(3)));
        VISE.with_borrow_mut(|vise| {
            assert!(vise.pages.is_empty());
            *vise = Theirs::default();
        });
        let Search::Found(mut pause, 0) = Pause::put_up(vise, &settings, &texts) else { panic!() };
        on_select(std::ptr::null_mut(), EntryHandle::default());
        VISE.with_borrow(|vise| {
            assert_eq!((&vise.entries[..], vise.open), (&["Subtitles Plus".to_string()][..], pause.page));
            assert!(vise.labels.contains(&"Aspecto".into()) && vise.labels.contains(&"Distance".into()));
            assert_eq!(vise.rows.len(), rows().count());
            assert!(vise.rows.iter().any(|r| r.1 == "Noticias" && r.2 == 0));
            assert!(vise.rows.iter().any(|r| r.1 == "Size" && r.3 == ["Auto", "Small", "Medium", "Large"]));
        });
        // Somebody chooses something there, and in the other menu.
        let mut own = Own::default();
        let at = |key: &str| rows().position(|row| row.0 == key).unwrap();
        assert!(changes(&pause, &mut settings, &mut own).is_empty());
        pause.show(at("news"), 0, 1);
        assert_eq!(changes(&pause, &mut settings, &mut own), ["news"]);
        assert_eq!(pause.read(at(PRESET)), Some(2));
        let before = settings;
        settings.tv_distance = 30;
        follow(&pause, &before, &settings);
        assert_eq!((pause.read(at("tv_distance")), pause.read(at(PRESET))), (Some(30), Some(0)));
        // Another language has to wait until it's closed.
        assert!(!pause.say(&settings, &Texts::default()));
        VISE.with_borrow_mut(|vise| (vise.open, vise.rows) = (0, Vec::new()));
        assert!(pause.say(&settings, &Texts::default()));
        VISE.with_borrow(|vise| {
            assert_eq!(vise.pages.len(), 1);
            assert!(vise.rows.iter().any(|r| r.1 == "News") && vise.entries.len() == 1);
        });
        assert_eq!(pause.read(at("tv_distance")), Some(30));
        vise_plugin_shutdown(&host);
    }
}
