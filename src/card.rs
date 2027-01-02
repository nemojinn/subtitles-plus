//! The card with the name of a song, which slides in at the left of the screen.
//! It's a picture of ours that ViceHook shows.

use std::time::Duration;

/// How long the card takes to come and to go, out of the time it's up.
const COMES: Duration = Duration::from_millis(350);
const GOES: Duration = Duration::from_millis(450);
/// ViceHook paints anew whenever something moves, so it does in this many steps.
const STEPS: f32 = 12.0;
/// Where it is, as a share of the screen: how far from the sides, from the top
/// and from the bottom, and the bottom of one at the side, which keeps clear of
/// the map. And how far it slides, in widths of the screen.
const SIDE: f32 = 0.0155;
const TOP: f32 = 0.03;
const BOTTOM: f32 = 0.95;
const ABOVE_MAP: f32 = 0.70;
const SLIDES: f32 = 0.012;

/// Sizes in pixels, for a screen of 1080.
const HEIGHT: f32 = 68.0;
const ROUND: f32 = 14.0;
const PAD: f32 = 11.0;
const ICON: f32 = HEIGHT - 2.0 * PAD;
const GAP: f32 = 14.0;
const END: f32 = 22.0;
const WIDEST_TEXT: f32 = 430.0;
/// The name and who it's by: the size of the letters, and how far down they stand.
const NAME: (f32, f32) = (24.0, 31.0);
const ARTIST: (f32, f32) = (19.0, 54.0);

type Color = [f32; 3];
const BACK: Color = [0.055, 0.06, 0.085];
/// How much of the game each background covers.
const BACK_COVERS: [f32; 3] = [0.86, 0.5, 0.0];
/// The sizes there are, next to the one in the middle.
const SIZES: [f32; 3] = [0.8, 1.0, 1.3];
const WHITE: Color = [0.97, 0.97, 0.98];
const GREY: Color = [0.72, 0.73, 0.78];
/// The icon goes from the one to the other, like a sunset.
const ICON_COLORS: [Color; 2] = [[1.0, 0.32, 0.60], [1.0, 0.63, 0.25]];

/// What the settings say about it: which of their choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub position: i32,
    pub size: i32,
    pub background: i32,
}

/// A picture, each pixel as 0xAARRGGBB with the colors times the opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
    /// The screen it's made for.
    pub screen: (i32, i32),
    /// Where it goes, the one in `Style`.
    pub position: i32,
}

/// How much of each pixel the letters of a line cover, in rows.
pub struct Letters {
    pub width: i32,
    pub height: i32,
    /// How far down the line is that they stand on.
    pub base: i32,
    pub cover: Vec<u8>,
}

/// Where the card goes now, as shares of the screen: left, top, width, height
/// and opacity. `None` once its time is up.
pub fn place(card: &Card, age: Duration, up: Duration) -> Option<[f32; 5]> {
    let left = up.checked_sub(age).filter(|left| !left.is_zero())?;
    let share = |of: Duration, whole: Duration| (of.as_secs_f32() / whole.as_secs_f32()).min(1.0);
    let step = |x: f32| (x * STEPS).ceil() / STEPS;
    let (come, go) = (step(share(age, COMES)), step(share(left, GOES)));
    // Fast at first, then slower.
    let away = (1.0 - come).powi(3) + (1.0 - go).powi(3);
    let (wide, high) = (card.screen.0 as f32, card.screen.1 as f32);
    let (w, h) = (card.width as f32 / wide, card.height as f32 / high);
    let away = away * SLIDES;
    let (left, right) = (SIDE - away, 1.0 - SIDE - w + away);
    let (x, y) = match card.position {
        1 => (left, TOP),
        // That one comes from above.
        2 => ((1.0 - w) / 2.0, TOP - away),
        3 => (right, TOP),
        4 => (right, ABOVE_MAP - h),
        5 => (right, BOTTOM - h),
        _ => (left, ABOVE_MAP - h),
    };
    Some([x, y, w, h, come.min(go)])
}

/// Whether a point is in a box from 0, 0 with round corners.
fn in_box(x: f32, y: f32, [w, h]: [f32; 2], round: f32) -> bool {
    let over = |at: f32, size: f32| (round - at).max(at - (size - round)).max(0.0);
    let inside = (0.0..w).contains(&x) && (0.0..h).contains(&y);
    inside && over(x, w).hypot(over(y, h)) <= round
}

/// Whether a point of the icon, from 0 to 1, is on its two notes.
fn on_notes(x: f32, y: f32) -> bool {
    let head = |cx: f32, cy: f32| {
        let (dx, dy) = (x - cx, y - cy);
        // A bit tilted.
        let (a, b) = (dx * 0.94 - dy * 0.34, dx * 0.34 + dy * 0.94);
        (a / 0.115).hypot(b / 0.085) <= 1.0
    };
    let beam = 0.285 - (x - 0.375) * 0.22;
    let stem = |from: f32, to: f32| (from..from + 0.052).contains(&x) && (beam..to).contains(&y);
    let between = (0.375..0.755).contains(&x) && (beam..beam + 0.115).contains(&y);
    head(0.315, 0.715) || head(0.643, 0.643) || stem(0.375, 0.70) || stem(0.703, 0.63) || between
}

/// Draws the card for a screen this large. `write` draws a line in letters this
/// many pixels high, bold or not, and leaves off what goes on for longer than
/// so many pixels.
pub fn paint(
    screen: (i32, i32),
    style: Style,
    name: &str,
    artist: &str,
    write: impl Fn(&str, i32, bool, i32) -> Option<Letters>,
) -> Option<Card> {
    let of = |all: [f32; 3], which: i32| all[which.clamp(0, 2) as usize];
    let (back_covers, scale) = (of(BACK_COVERS, style.background), screen.1 as f32 / 1080.0);
    if !(0.4..8.0).contains(&scale) || screen.0 < screen.1 / 2 {
        return None;
    }
    let scale = scale * of(SIZES, style.size);
    let bare = back_covers == 0.0;
    let px = |size: f32| (size * scale).round() as i32;
    let line = |text: &str, (size, _): (f32, f32), bold| write(text, px(size), bold, px(WIDEST_TEXT));
    let lines = [(line(name, NAME, true)?, NAME.1, WHITE), (line(artist, ARTIST, false)?, ARTIST.1, GREY)];
    let before = PAD + ICON + GAP;
    let text = lines.iter().map(|l| l.0.width).max()?;
    let (width, height) = (px(before) + text + px(END), px(HEIGHT));
    let size = [width as f32 / scale, height as f32 / scale];
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            // Sixteen points of each pixel, for smooth edges.
            let share = |inside: &dyn Fn(f32, f32) -> bool| {
                let points = (0..16).filter(|i| {
                    let [dx, dy] = [i % 4, i / 4].map(|i| (i as f32 + 0.5) / 4.0);
                    inside((x as f32 + dx) / scale, (y as f32 + dy) / scale)
                });
                points.count() as f32 / 16.0
            };
            let whole = share(&|x, y| in_box(x, y, size, ROUND));
            let (mut color, covers) = (BACK, whole * back_covers);
            let mut covers = covers;
            let mut over = |with: Color, by: f32| {
                color = std::array::from_fn(|i| color[i] + (with[i] - color[i]) * by);
                covers += (whole - covers).max(0.0) * by;
            };
            // A faint edge, so that it stands out at night.
            let edge = if bare { 0.0 } else { 0.10 };
            over(WHITE, edge * (whole - share(&|x, y| in_box(x - 1.0, y - 1.0, size.map(|s| s - 2.0), ROUND - 1.0))));
            let (ix, iy) = (x as f32 / scale - PAD, y as f32 / scale - PAD);
            if (-1.0..ICON + 1.0).contains(&ix) {
                let down = ((ix + iy) / (2.0 * ICON)).clamp(0.0, 1.0);
                let [from, to] = ICON_COLORS;
                let icon = share(&|x, y| in_box(x - PAD, y - PAD, [ICON; 2], ROUND - 4.0));
                over(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * down), icon);
                over([1.0; 3], share(&|x, y| on_notes((x - PAD) / ICON, (y - PAD) / ICON)));
            }
            for (letters, base, with) in &lines {
                let (lx, ly) = (x - px(before), y - px(*base) + letters.base);
                let cover = |lx: i32, ly: i32| {
                    let inside = (0..letters.width).contains(&lx) && (0..letters.height).contains(&ly);
                    if inside { f32::from(letters.cover[(ly * letters.width + lx) as usize]) / 255.0 } else { 0.0 }
                };
                if bare {
                    let near = |d: i32| (-1..=1).flat_map(move |i| (-1..=1).map(move |j| (d + i, d + j)));
                    let dark = near(1).map(|(dx, dy)| cover(lx - dx, ly - dy)).fold(0.0, f32::max);
                    over(BACK, 0.85 * dark);
                }
                over(*with, cover(lx, ly));
            }
            let byte = |c: f32| (c * 255.0).round().clamp(0.0, 255.0) as u32;
            let [r, g, b] = color.map(|c| byte(c * covers));
            pixels.push(byte(covers) << 24 | r << 16 | g << 8 | b);
        }
    }
    Some(Card { width, height, pixels, screen, position: style.position })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Letters as solid blocks, half as wide as they are high.
    fn write(text: &str, px: i32, _: bool, widest: i32) -> Option<Letters> {
        let width = (text.chars().count() as i32 * px / 2).min(widest);
        Some(Letters { width, height: px, base: px, cover: vec![255; (width * px) as usize] })
    }

    const STYLE: Style = Style { position: 0, size: 1, background: 0 };

    #[test]
    fn is_as_wide_as_it_has_to_be() {
        let card = |screen, name| paint(screen, STYLE, name, "Dee", write).unwrap();
        let name = "Long ".repeat(50);
        let (short, long) = (card((1920, 1080), "Song"), card((1920, 1080), &name));
        assert_eq!((short.width, short.height), (71 + 48 + 22, 68));
        assert_eq!(long.width, 71 + 430 + 22);
        assert_eq!(card((3840, 2160), "Song").height, 136);
        assert!(paint((0, 0), STYLE, "Song", "Dee", write).is_none());
        for card in [short, long] {
            assert_eq!(card.pixels.len(), (card.width * card.height) as usize);
            // See-through at the corner, and no color above the opacity.
            assert_eq!(card.pixels[0], 0);
            let fine = |p: &u32| p.to_le_bytes()[..3].iter().all(|c| *c <= (p >> 24) as u8);
            assert!(card.pixels.iter().all(fine));
        }
    }

    #[test]
    fn comes_and_goes() {
        let card = paint((1920, 1080), STYLE, "Song", "Dee", write).unwrap();
        let up = Duration::from_secs(6);
        let at = |ms| place(&card, Duration::from_millis(ms), up);
        let (first, middle, last) = (at(20).unwrap(), at(3000).unwrap(), at(5980).unwrap());
        assert!(first[0] < middle[0] && first[4] < 0.2);
        assert_eq!((middle[0], middle[4]), (SIDE, 1.0));
        assert!((middle[1] + middle[3] - ABOVE_MAP).abs() < 0.001);
        assert!(last[0] < middle[0] && last[4] < 0.2);
        assert_eq!(at(6000), None);
        // It moves in a few steps only.
        let steps: std::collections::HashSet<_> = (0..400).filter_map(at).map(|p| p.map(f32::to_bits)).collect();
        assert!(steps.len() <= 13, "{}", steps.len());
    }

    #[test]
    fn goes_where_the_settings_say() {
        for (size, high) in [(0, 54), (1, 68), (2, 88)] {
            for background in 0..3 {
                for position in 0..6 {
                    let style = Style { position, size, background };
                    let card = paint((1920, 1080), style, "Song", "Dee", write).unwrap();
                    assert_eq!(card.height, high);
                    let back = card.pixels[(card.width * 3 + card.width / 2) as usize] >> 24;
                    assert_eq!(back, [219, 128, 0][background as usize], "{style:?}");
                    let up = Duration::from_secs(5);
                    for ms in [1, 100, 2500, 4900] {
                        let [x, y, w, h, _] = place(&card, Duration::from_millis(ms), up).unwrap();
                        assert!(x > 0.0 && y > 0.0 && x + w < 1.0 && y + h < 1.0, "{style:?}");
                    }
                }
            }
        }
    }
}
