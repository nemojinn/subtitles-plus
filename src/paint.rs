//! Speaker colors. The game only takes the names of colors it knows, so the
//! ones we'd like are matched to the closest it has.

/// The two the game gives its own speakers in subtitles, then four more that
/// stay apart from them and from the white of the text.
pub const WANTED: [[u8; 3]; 6] = [
    [0xfe, 0xb3, 0x5d],
    [0x7f, 0xf5, 0xc2],
    [0x7a, 0xc3, 0xff],
    [0xff, 0x8f, 0xb8],
    [0xf4, 0xe2, 0x70],
    [0xc0, 0xa2, 0xff],
];

/// For what somebody says in another language.
pub const GREY: [u8; 3] = [0xa0, 0xa0, 0xa0];

/// Where red, green, blue and opacity can sit in a stored color.
const ORDERS: [[usize; 4]; 4] = [[0, 1, 2, 3], [2, 1, 0, 3], [3, 2, 1, 0], [1, 2, 3, 0]];
/// Further off than this isn't the same color any more.
const FAR: u32 = 60 * 60;

fn distance(a: [u8; 3], b: [u8; 3]) -> u32 {
    (0..3).map(|i| u32::from(a[i].abs_diff(b[i])).pow(2)).sum()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named {
    pub hash: u32,
    pub rgb: [u8; 3],
}

/// The game's color for each of `WANTED`, and its grey if it has one. Empty when
/// the table makes no sense, which is when everything stays white.
pub fn choose(table: &[(u32, [u8; 4])]) -> (Vec<Named>, Option<Named>) {
    let closest = |order: [usize; 4], want: [u8; 3]| {
        table
            .iter()
            .filter(|(hash, c)| *hash != 0 && c[order[3]] >= 0xc0)
            .map(|&(hash, c)| Named { hash, rgb: [c[order[0]], c[order[1]], c[order[2]]] })
            .min_by_key(|n| (distance(n.rgb, want), n.hash))
    };
    // The game's own two colors are in there, which gives the byte order away.
    let known = |order| {
        let pair = [closest(order, WANTED[0])?, closest(order, WANTED[1])?];
        Some((distance(pair[0].rgb, WANTED[0]) + distance(pair[1].rgb, WANTED[1]), order))
    };
    let Some((off, order)) = ORDERS.into_iter().filter_map(known).min() else {
        return (Vec::new(), None);
    };
    if off > FAR {
        return (Vec::new(), None);
    }
    let mut chosen: Vec<Named> = Vec::new();
    for want in WANTED {
        match closest(order, want) {
            Some(n) if distance(n.rgb, want) <= FAR && !chosen.contains(&n) => chosen.push(n),
            // Nothing close enough: reuse one of the first two.
            _ => chosen.push(chosen[chosen.len() % 2]),
        }
    }
    (chosen, closest(order, GREY).filter(|n| distance(n.rgb, GREY) <= FAR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_games_colors_in_any_byte_order() {
        let palette: [(u32, [u8; 4]); 6] = [
            (6, [0x9b, 0x9b, 0x9b, 255]),
            (1, [255, 255, 255, 255]),
            (2, [0xfe, 0xb3, 0x5c, 255]),
            (3, [0x7f, 0xf5, 0xc2, 255]),
            (4, [0x70, 0xc0, 0xfa, 255]),
            (5, [0x7f, 0xf5, 0xc2, 10]), // see-through
        ];
        for order in ORDERS {
            let stored = palette.map(|(h, c)| {
                let mut b = [0; 4];
                (0..4).for_each(|i| b[order[i]] = c[i]);
                (h, b)
            });
            let (got, grey) = choose(&stored);
            assert_eq!(got.iter().map(|n| n.hash).collect::<Vec<_>>(), [2, 3, 4, 3, 2, 3]);
            assert_eq!(got[2].rgb, [0x70, 0xc0, 0xfa]);
            assert_eq!(grey.map(|n| n.hash), Some(6));
        }
    }

    #[test]
    fn a_strange_table_means_no_colors() {
        assert!(choose(&[]).0.is_empty());
        assert!(choose(&[(1, [1, 2, 3, 255]), (2, [200, 0, 0, 255])]).0.is_empty());
    }
}
