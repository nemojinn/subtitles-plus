//! The fallback: a see-through window over the game, for setups without VISE.
//! It copies the look of the game's subtitles as well as Windows can.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{BOOL, w};

use crate::card::{self, Card, Letters, Style};
use crate::log::log;
use crate::paint;
use crate::vicehook::stage;

const TEXT: [u8; 3] = [0xe6, 0xe6, 0xe6];

/// How the lines look, and what they have to stay clear of.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// 1 to 3 and 0 to 2, as in the game's options.
    pub size: i32,
    pub background: i32,
    /// Which of the choices in the settings; 0 is like the game's.
    pub edge: i32,
    pub position: i32,
    /// The size of the game's own subtitles, and those that are up.
    pub theirs: (i32, Vec<String>),
}

static LOOK: Mutex<Look> = Mutex::new(Look { size: 1, background: 0, edge: 0, position: 0, theirs: (1, Vec::new()) });

pub fn look(look: Look) {
    *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = look;
}

/// The words of one of the game's lines, without its marks for colors and such.
fn plain(line: &str) -> String {
    line.replace("~n~", " ").split('~').step_by(2).collect()
}

/// A line as the window needs it: name, color of the name, what goes in grey
/// above the text, text, color of the text.
type Row = (String, [u8; 3], String, String, [u8; 3]);
/// A word, how far from the left it goes, and its color.
type Word = (i32, String, [u8; 3]);

struct Dc(HDC, Vec<HGDIOBJ>);

impl Drop for Dc {
    fn drop(&mut self) {
        // SAFETY: a DC and objects made by `Dc`'s owner, used nowhere else.
        unsafe {
            DeleteDC(self.0);
            self.1.iter().for_each(|&o| _ = DeleteObject(o));
        }
    }
}

struct Picture {
    dc: Dc,
    size: SIZE,
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Capital top to descender, measured in the game at 1080p: 22 and 30 px for
/// Small and Medium; Large follows the same steps.
fn letters(size: i32, height: i32) -> i32 {
    [22, 30, 38][(size - 1).clamp(0, 2) as usize] * height / 1080
}

/// Rows, wrapped into lines.
struct Text {
    dc: Dc,
    /// Each line's words and its width.
    lines: Vec<(Vec<Word>, i32)>,
    /// How high a line is.
    line: i32,
}

/// Wraps the rows for a game this many pixels wide, in letters this large.
fn wrap(rows: &[Row], width: i32, px: i32) -> Option<Text> {
    if rows.is_empty() || px < 6 {
        return None;
    }
    // SAFETY: GDI calls on objects created here and freed with `Dc`.
    unsafe {
        let mut dc = Dc(CreateCompatibleDC(std::ptr::null_mut()), Vec::new());
        let font = CreateFontW(
            -(px * 27 / 25),
            0,
            0,
            0,
            FW_MEDIUM as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            w!("Segoe UI"),
        );
        dc.1.push(font);
        SelectObject(dc.0, font);
        let measure = |s: &str| {
            let (t, mut size) = (utf16(s), SIZE::default());
            GetTextExtentPoint32W(dc.0, t.as_ptr(), t.len() as i32, &mut size);
            size
        };
        let (space, line) = (measure(" ").cx, measure("Ag").cy);
        let limit = width * 62 / 100;
        let mut lines: Vec<(Vec<Word>, i32)> = Vec::new();
        for (name, color, above, text, color_of_text) in rows {
            lines.push((Vec::new(), 0));
            let name = (!name.is_empty()).then(|| (format!("{name}:"), *color));
            let words = |text: &str, color| text.split_whitespace().map(|w| (w.to_owned(), color)).collect::<Vec<_>>();
            let between = (!above.is_empty() && !text.is_empty()).then(|| ("\n".to_owned(), TEXT));
            let above = words(above, paint::GREY);
            for (word, color) in name.into_iter().chain(above).chain(between).chain(words(text, *color_of_text)) {
                if word == "\n" {
                    lines.push((Vec::new(), 0));
                    continue;
                }
                let cx = measure(&word).cx;
                let mut at = lines.last_mut()?;
                if at.1 > 0 && at.1 + space + cx > limit {
                    lines.push((Vec::new(), 0));
                    at = lines.last_mut()?;
                }
                let x = if at.1 > 0 { at.1 + space } else { 0 };
                at.0.push((x, word, color));
                at.1 = x + cx;
            }
        }
        Some(Text { dc, lines, line })
    }
}

/// Draws the rows, centred and wrapped, for a game this many pixels large.
fn draw(rows: &[Row], width: i32, height: i32, look: &Look) -> Option<Picture> {
    let px = letters(look.size, height);
    let Text { mut dc, lines, line } = wrap(rows, width, px)?;
    // SAFETY: as in `wrap`.
    unsafe {
        let normal = (height / 720).clamp(1, 4);
        // How far the dark edge goes, and a shadow to the lower right.
        let (edge, shadow) = match look.edge {
            1 => (0, 0),
            2 => ((normal / 2).max(1), 0),
            3 => (normal * 2, 0),
            4 => (0, normal * 2),
            _ => (normal, 0),
        };
        // A thick edge is as dark as it gets, and a thin one lighter if there is
        // no room for less than a pixel.
        let dark = match look.edge {
            2 if normal == 1 => 120,
            3 | 4 => 255,
            _ => 200,
        };
        let pad = edge.max(shadow).max(normal) * 2 + if look.background > 0 { px / 3 } else { 0 };
        let size = SIZE { cx: lines.iter().map(|l| l.1).max()? + 2 * pad, cy: lines.len() as i32 * line + 2 * pad };
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size.cx,
            biHeight: -size.cy,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc.0, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            return None;
        }
        SelectObject(dc.0, bitmap);
        dc.1.push(bitmap);
        let (w, h) = (size.cx as usize, size.cy as usize);
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), w * h);
        SetBkMode(dc.0, TRANSPARENT as i32);
        let print = |white: bool| {
            for (i, (words, cx)) in lines.iter().enumerate() {
                for (x, word, [r, g, b]) in words {
                    let color =
                        if white { 0xff_ffff } else { u32::from(*r) | u32::from(*g) << 8 | u32::from(*b) << 16 };
                    SetTextColor(dc.0, color);
                    let t = utf16(word);
                    TextOutW(dc.0, (size.cx - cx) / 2 + x, pad + i as i32 * line, t.as_ptr(), t.len() as i32);
                }
            }
            GdiFlush();
        };
        // White first: how much of each pixel the letters cover.
        print(true);
        let cover: Vec<u8> = pixels.iter().map(|p| p[1]).collect();
        pixels.fill([0; 4]);
        print(false);
        let back = [0, 110, 235][look.background.clamp(0, 2) as usize];
        let (e, s) = (edge as usize, shadow as usize);
        for y in 0..h {
            for x in 0..w {
                let mut near = 0;
                for yy in y.saturating_sub(e)..(y + e + 1).min(h) {
                    for xx in x.saturating_sub(e)..(x + e + 1).min(w) {
                        near = near.max(cover[yy * w + xx]);
                    }
                }
                for by in 1..=s.min(y).min(x) {
                    near = near.max(cover[(y - by) * w + x - by]);
                }
                // A soft dark edge, then the letters over it.
                let shade = (u32::from(near) * dark / 255) as u8;
                pixels[y * w + x][3] = cover[y * w + x].max(shade).max(back);
            }
        }
        Some(Picture { dc, size })
    }
}

/// A line in white on black, for its letters alone. What is too long ends in
/// dots.
fn letters_of(text: &str, px: i32, bold: bool, widest: i32) -> Option<Letters> {
    // SAFETY: as in `wrap`.
    unsafe {
        let mut dc = Dc(CreateCompatibleDC(std::ptr::null_mut()), Vec::new());
        let (weight, face) = match bold {
            true => (FW_SEMIBOLD, w!("Segoe UI Semibold")),
            false => (FW_NORMAL, w!("Segoe UI")),
        };
        let (charset, quality) = (DEFAULT_CHARSET as u32, ANTIALIASED_QUALITY as u32);
        let font = CreateFontW(-px, 0, 0, 0, weight as i32, 0, 0, 0, charset, 0, 0, quality, 0, face);
        dc.1.push(font);
        SelectObject(dc.0, font);
        let measure = |s: &str| {
            let (t, mut size) = (utf16(s), SIZE::default());
            GetTextExtentPoint32W(dc.0, t.as_ptr(), t.len() as i32, &mut size);
            size
        };
        let mut shown = text.to_owned();
        let mut left: Vec<char> = text.chars().collect();
        while measure(&shown).cx > widest && left.pop().is_some() {
            shown = left.iter().collect::<String>().trim_end().to_owned() + "…";
        }
        let (size, mut metrics) = (measure(&shown), TEXTMETRICW::default());
        GetTextMetricsW(dc.0, &mut metrics);
        // Slanted ends may stick out.
        let (width, height) = (size.cx + px / 8, size.cy);
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc.0, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            return None;
        }
        SelectObject(dc.0, bitmap);
        dc.1.push(bitmap);
        SetBkMode(dc.0, TRANSPARENT as i32);
        SetTextColor(dc.0, 0xff_ffff);
        let t = utf16(&shown);
        TextOutW(dc.0, 0, 0, t.as_ptr(), t.len() as i32);
        GdiFlush();
        let pixels = std::slice::from_raw_parts(bits.cast::<[u8; 4]>(), (width * height) as usize);
        Some(Letters { width, height, base: metrics.tmAscent, cover: pixels.iter().map(|p| p[1]).collect() })
    }
}

/// The card for a song, as large as the game's window needs it.
pub fn card(style: Style, name: &str, artist: &str) -> Option<Card> {
    let mut r = RECT::default();
    // SAFETY: asks for the size of a window, in real pixels.
    unsafe {
        let before = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if let Some(game) = game_window(std::ptr::null_mut()) {
            GetClientRect(game, &mut r);
        }
        SetThreadDpiAwarenessContext(before);
    }
    card::paint((r.right, r.bottom), style, name, artist, letters_of)
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCHITTEST {
        return HTTRANSPARENT as LRESULT;
    }
    // SAFETY: the default handling of our own window's messages.
    unsafe { DefWindowProcW(window, message, wp, lp) }
}

/// The game's window: the largest one this process shows, ours aside.
fn game_window(ours: HWND) -> Option<HWND> {
    struct Best(HWND, i64, HWND);
    unsafe extern "system" fn each(window: HWND, best: LPARAM) -> BOOL {
        // SAFETY: `best` points at the `Best` below for the whole enumeration.
        unsafe {
            let best = &mut *(best as *mut Best);
            let (mut owner, mut r) = (0, RECT::default());
            GetWindowThreadProcessId(window, &mut owner);
            if owner == GetCurrentProcessId()
                && window != best.0
                && IsWindowVisible(window) != 0
                && GetClientRect(window, &mut r) != 0
            {
                let area = i64::from(r.right) * i64::from(r.bottom);
                if area > best.1 {
                    (best.1, best.2) = (area, window);
                }
            }
            1
        }
    }
    let mut best = Best(ours, 0, std::ptr::null_mut());
    // SAFETY: `each` only runs during this call.
    unsafe { EnumWindows(Some(each), &raw mut best as LPARAM) };
    (!best.2.is_null()).then_some(best.2)
}

fn rows(now: Instant) -> Vec<Row> {
    let stage = stage();
    if !stage.window {
        return Vec::new();
    }
    let color = |i: Option<u8>| {
        let i = i.map(usize::from)?;
        stage.palette.get(i).map(|c| c.rgb).or(paint::WANTED.get(i).copied())
    };
    stage
        .wants()
        .iter()
        .filter(|w| w.until > now)
        .map(|w| {
            let name = w.name.clone().unwrap_or_default();
            let color = color(w.color).unwrap_or(TEXT);
            let [named, all] = [w.named, w.all].map(|has| if has { color } else { TEXT });
            (name, named, w.above.clone().unwrap_or_default(), w.text.clone(), all)
        })
        .collect()
}

/// Where the top of our lines goes, if they are this high together.
fn top(look: &Look, width: i32, height: i32, ours: i32) -> i32 {
    if look.position == 2 {
        return height * 7 / 100;
    }
    // Above what the game shows itself.
    let (size, texts) = &look.theirs;
    let rows: Vec<Row> = texts.iter().map(|text| (String::new(), TEXT, String::new(), plain(text), TEXT)).collect();
    let theirs = wrap(&rows, width, letters(*size, height)).map_or(0, |t| t.lines.len() as i32 * t.line + t.line / 2);
    let mut bottom = height * 9 / 100 + theirs;
    if look.position == 1 {
        bottom = bottom.max(height * 25 / 100);
    }
    (height - bottom - ours).max(0)
}

/// Shows the stage's lines over the game for good. `hidden` is asked every
/// frame, for the pause menu.
pub fn run(hidden: impl Fn() -> bool) {
    // SAFETY: an ordinary window that lives and dies on this thread.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            lpszClassName: w!("SubtitlesPlus"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("SubtitlesPlus"),
            w!("SubtitlesPlus"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if window.is_null() {
            log!("Couldn't create the subtitle window");
            return;
        }
        let mut drawn = None;
        let mut up = false;
        let mut game = None;
        let mut frame = 0u32;
        loop {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&message);
            }
            if frame.is_multiple_of(64) {
                game = game_window(window);
            }
            let rows = if hidden() { Vec::new() } else { rows(Instant::now()) };
            let look = LOOK.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let mut show = false;
            if let Some(game) = game.filter(|&g| !rows.is_empty() && GetForegroundWindow() == g && IsIconic(g) == 0) {
                let (mut r, mut corner) = (RECT::default(), POINT::default());
                GetClientRect(game, &mut r);
                ClientToScreen(game, &mut corner);
                let now = Some((rows, (corner.x, corner.y, r.right, r.bottom), look));
                show = now == drawn;
                if !show
                    && let Some((rows, _, look)) = &now
                    && let Some(p) = draw(rows, r.right, r.bottom, look)
                {
                    let at = POINT {
                        x: corner.x + (r.right - p.size.cx) / 2,
                        y: corner.y + top(look, r.right, r.bottom, p.size.cy),
                    };
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    let zero = POINT::default();
                    UpdateLayeredWindow(
                        window,
                        std::ptr::null_mut(),
                        &at,
                        &p.size,
                        p.dc.0,
                        &zero,
                        0,
                        &blend,
                        ULW_ALPHA,
                    );
                    drawn = now;
                    show = true;
                }
            }
            if show != up {
                up = show;
                ShowWindow(window, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
                if show {
                    SetWindowPos(window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
            frame = frame.wrapping_add(1);
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_clear_of_the_games_lines() {
        assert_eq!(plain("~HC_0x00000333~Zach:~s~ Turn~n~that off."), "Zach: Turn that off.");
        let look = |position, texts: &[&str]| {
            let theirs = (1, texts.iter().map(|&t| t.into()).collect());
            top(&Look { size: 1, background: 0, edge: 0, position, theirs }, 1920, 1080, 100)
        };
        let alone = look(0, &[]);
        assert_eq!(alone, 1080 - 97 - 100);
        let (one, two) = (look(0, &["Hi."]), look(0, &["Hi.", &"Hello there. ".repeat(20)]));
        assert!(two < one && one < alone - 25, "{two} {one}");
        assert_eq!((look(1, &["Hi."]), look(2, &["Hi."])), (1080 - 270 - 100, 75));
    }
}
