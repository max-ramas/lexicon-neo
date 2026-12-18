//! Pseudographics for Lexicon-style tables with neighbor-aware joining.

/// Single-stroke box pieces (light).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxStroke {
    H,        // ─
    V,        // │
    Cross,    // ┼
    TeeN,     // ┴
    TeeS,     // ┬
    TeeE,     // ├
    TeeW,     // ┤
    CornerNW, // ┌
    CornerNE, // ┐
    CornerSW, // └
    CornerSE, // ┘
}

impl BoxStroke {
    pub fn ch(self) -> char {
        match self {
            Self::H => '─',
            Self::V => '│',
            Self::Cross => '┼',
            Self::TeeN => '┴',
            Self::TeeS => '┬',
            Self::TeeE => '├',
            Self::TeeW => '┤',
            Self::CornerNW => '┌',
            Self::CornerNE => '┐',
            Self::CornerSW => '└',
            Self::CornerSE => '┘',
        }
    }

    pub fn from_char(c: char) -> Option<Self> {
        Some(match c {
            '─' => Self::H,
            '│' => Self::V,
            '┼' => Self::Cross,
            '┴' => Self::TeeN,
            '┬' => Self::TeeS,
            '├' => Self::TeeE,
            '┤' => Self::TeeW,
            '┌' => Self::CornerNW,
            '┐' => Self::CornerNE,
            '└' => Self::CornerSW,
            '┘' => Self::CornerSE,
            _ => return None,
        })
    }
}

/// Given neighbors N/E/S/W connectivity, pick a glyph.
pub fn join(n: bool, e: bool, s: bool, w: bool) -> char {
    match (n, e, s, w) {
        (false, true, false, true) => BoxStroke::H.ch(),
        (true, false, true, false) => BoxStroke::V.ch(),
        (true, true, true, true) => BoxStroke::Cross.ch(),
        (true, true, false, true) => BoxStroke::TeeN.ch(),
        (false, true, true, true) => BoxStroke::TeeS.ch(),
        (true, true, true, false) => BoxStroke::TeeE.ch(),
        (true, false, true, true) => BoxStroke::TeeW.ch(),
        (false, true, true, false) => BoxStroke::CornerNW.ch(),
        (false, false, true, true) => BoxStroke::CornerNE.ch(),
        (true, true, false, false) => BoxStroke::CornerSW.ch(),
        (true, false, false, true) => BoxStroke::CornerSE.ch(),
        (true, false, false, false) | (false, false, true, false) => BoxStroke::V.ch(),
        (false, true, false, false) | (false, false, false, true) => BoxStroke::H.ch(),
        (false, false, false, false) => BoxStroke::Cross.ch(),
    }
}

fn stroke_dirs(c: char) -> Option<(bool, bool, bool, bool)> {
    let s = BoxStroke::from_char(c)?;
    Some(match s {
        BoxStroke::H => (false, true, false, true),
        BoxStroke::V => (true, false, true, false),
        BoxStroke::Cross => (true, true, true, true),
        BoxStroke::TeeN => (true, true, false, true),
        BoxStroke::TeeS => (false, true, true, true),
        BoxStroke::TeeE => (true, true, true, false),
        BoxStroke::TeeW => (true, false, true, true),
        BoxStroke::CornerNW => (false, true, true, false),
        BoxStroke::CornerNE => (false, false, true, true),
        BoxStroke::CornerSW => (true, true, false, false),
        BoxStroke::CornerSE => (true, false, false, true),
    })
}

/// The glyph `current` should become so that it also meets the neighbors that
/// point at it. Arms are only added; text is never turned into a line.
pub(crate) fn weld(
    current: char,
    n: Option<char>,
    e: Option<char>,
    s: Option<char>,
    w: Option<char>,
) -> Option<char> {
    let (cn, ce, cs, cw) = stroke_dirs(current)?;
    Some(join(
        cn || n.is_some_and(neighbor_connects_from_north),
        ce || e.is_some_and(neighbor_connects_from_east),
        cs || s.is_some_and(neighbor_connects_from_south),
        cw || w.is_some_and(neighbor_connects_from_west),
    ))
}

/// Does neighbor glyph connect toward us from that direction?
pub fn neighbor_connects_from_north(c: char) -> bool {
    stroke_dirs(c).map(|(_, _, s, _)| s).unwrap_or(false)
}
pub fn neighbor_connects_from_south(c: char) -> bool {
    stroke_dirs(c).map(|(n, _, _, _)| n).unwrap_or(false)
}
pub fn neighbor_connects_from_east(c: char) -> bool {
    stroke_dirs(c).map(|(_, _, _, w)| w).unwrap_or(false)
}
pub fn neighbor_connects_from_west(c: char) -> bool {
    stroke_dirs(c).map(|(_, e, _, _)| e).unwrap_or(false)
}

/// Resolve glyph for a cell given optional neighbor chars (N,E,S,W).
pub fn join_from_neighbors(
    n: Option<char>,
    e: Option<char>,
    s: Option<char>,
    w: Option<char>,
) -> char {
    let nn = n.map(neighbor_connects_from_north).unwrap_or(false);
    let ee = e.map(neighbor_connects_from_east).unwrap_or(false);
    let ss = s.map(neighbor_connects_from_south).unwrap_or(false);
    let ww = w.map(neighbor_connects_from_west).unwrap_or(false);
    join(nn, ee, ss, ww)
}

/// After placing a stroke that implies connections, recompute the center glyph
/// forcing the stroke's own directions on.
pub fn join_with_stroke(
    stroke: BoxStroke,
    n: Option<char>,
    e: Option<char>,
    s: Option<char>,
    w: Option<char>,
) -> char {
    let (sn, se, ss, sw) = match stroke {
        BoxStroke::H => (false, true, false, true),
        BoxStroke::V => (true, false, true, false),
        BoxStroke::Cross => (true, true, true, true),
        BoxStroke::TeeN => (true, true, false, true),
        BoxStroke::TeeS => (false, true, true, true),
        BoxStroke::TeeE => (true, true, true, false),
        BoxStroke::TeeW => (true, false, true, true),
        BoxStroke::CornerNW => (false, true, true, false),
        BoxStroke::CornerNE => (false, false, true, true),
        BoxStroke::CornerSW => (true, true, false, false),
        BoxStroke::CornerSE => (true, false, false, true),
    };
    let nn = sn || n.map(neighbor_connects_from_north).unwrap_or(false);
    let ee = se || e.map(neighbor_connects_from_east).unwrap_or(false);
    let ss = ss || s.map(neighbor_connects_from_south).unwrap_or(false);
    let ww = sw || w.map(neighbor_connects_from_west).unwrap_or(false);
    join(nn, ee, ss, ww)
}

/// Which way a drawing step goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
}

/// What arrows do in box-drawing mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoxPen {
    /// Arrows move the cursor.
    #[default]
    Up,
    Single,
    Double,
    Eraser,
}

impl BoxPen {
    pub fn next(self) -> Self {
        match self {
            Self::Up => Self::Single,
            Self::Single => Self::Double,
            Self::Double => Self::Eraser,
            Self::Eraser => Self::Up,
        }
    }
}

// Arms of a glyph, as bits.
const N: u8 = 1;
const E: u8 = 2;
const S: u8 = 4;
const W: u8 = 8;
const VERTICAL: u8 = N | S;
const HORIZONTAL: u8 = E | W;

/// Glyphs indexed by arm bits, one set per (horizontal, vertical) weight.
const GLYPHS: [((u8, u8), &str); 4] = [
    ((1, 1), " │─└││┌├─┘─┴┐┤┬┼"),
    ((2, 2), " ║═╚║║╔╠═╝═╩╗╣╦╬"),
    ((2, 1), " │═╘││╒╞═╛═╧╕╡╤╪"),
    ((1, 2), " ║─╙║║╓╟─╜─╨╖╢╥╫"),
];

/// A drawn cell: its arms and the weight (1 single, 2 double) of each axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cell {
    arms: u8,
    horizontal: u8,
    vertical: u8,
}

impl Cell {
    pub(crate) fn decode(c: char) -> Option<Self> {
        // A straight line may be the end of one: both arms until neighbors say.
        let straight = match c {
            '─' => Some((HORIZONTAL, 1)),
            '═' => Some((HORIZONTAL, 2)),
            '│' => Some((VERTICAL, 1)),
            '║' => Some((VERTICAL, 2)),
            _ => None,
        };
        if let Some((arms, weight)) = straight {
            return Some(Self {
                arms,
                horizontal: weight,
                vertical: weight,
            });
        }
        if c == ' ' {
            return None;
        }
        GLYPHS.iter().find_map(|((horizontal, vertical), set)| {
            let arms = set.chars().position(|g| g == c)?;
            Some(Self {
                arms: arms as u8,
                horizontal: *horizontal,
                vertical: *vertical,
            })
        })
    }

    fn glyph(self) -> char {
        // An axis without arms does not choose the glyph set.
        let horizontal = if self.arms & HORIZONTAL == 0 {
            self.vertical
        } else {
            self.horizontal
        };
        let vertical = if self.arms & VERTICAL == 0 {
            horizontal
        } else {
            self.vertical
        };
        GLYPHS
            .iter()
            .find(|(weights, _)| *weights == (horizontal, vertical))
            .and_then(|(_, set)| set.chars().nth(usize::from(self.arms)))
            .unwrap_or(' ')
    }

    fn arm(direction: Direction) -> u8 {
        match direction {
            Direction::Up => N,
            Direction::Right => E,
            Direction::Down => S,
            Direction::Left => W,
        }
    }

    pub(crate) fn has_arm(self, direction: Direction) -> bool {
        self.arms & Self::arm(direction) != 0
    }

    /// The glyph for a cell holding `current` after a stroke of `weight` leaves
    /// it towards `direction`. `linked` tells which neighbors reach back.
    pub(crate) fn stroke(
        current: Option<char>,
        direction: Direction,
        weight: u8,
        linked: impl Fn(Direction) -> bool,
    ) -> char {
        let mut cell = current.and_then(Self::decode).unwrap_or(Self {
            arms: 0,
            horizontal: weight,
            vertical: weight,
        });
        if matches!(current, Some('─' | '═' | '│' | '║')) {
            for d in [
                Direction::Up,
                Direction::Right,
                Direction::Down,
                Direction::Left,
            ] {
                if !linked(d) {
                    cell.arms &= !Self::arm(d);
                }
            }
        }
        let arm = Self::arm(direction);
        cell.arms |= arm;
        if arm & HORIZONTAL != 0 {
            cell.horizontal = weight;
        } else {
            cell.vertical = weight;
        }
        cell.glyph()
    }
}

impl Direction {
    pub(crate) fn opposite(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Right => Self::Left,
            Self::Down => Self::Up,
            Self::Left => Self::Right,
        }
    }

    /// The screen cell one step away; `None` past the top or left edge.
    pub(crate) fn step(self, line: usize, cell: usize) -> Option<(usize, usize)> {
        Some(match self {
            Self::Up => (line.checked_sub(1)?, cell),
            Self::Right => (line, cell + 1),
            Self::Down => (line + 1, cell),
            Self::Left => (line, cell.checked_sub(1)?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_cross_and_corners() {
        assert_eq!(join(true, true, true, true), '┼');
        assert_eq!(join(false, true, true, false), '┌');
        assert_eq!(join(false, true, false, true), '─');
    }

    #[test]
    fn neighbors_weld_tee() {
        // east and west horizontals, south vertical → ┬
        assert_eq!(
            join_from_neighbors(None, Some('─'), Some('│'), Some('─')),
            '┬'
        );
    }

    #[test]
    fn stroke_forces_arms() {
        assert_eq!(
            join_with_stroke(BoxStroke::H, Some('│'), None, Some('│'), None),
            '┼'
        );
    }

    use crate::Document;

    fn draw(doc: &mut Document, direction: Direction, steps: usize, double: bool) {
        for _ in 0..steps {
            doc.draw_box_line(direction, double);
        }
    }

    fn rectangle(double: bool) -> String {
        let mut doc = Document::new();
        draw(&mut doc, Direction::Right, 3, double);
        draw(&mut doc, Direction::Down, 2, double);
        draw(&mut doc, Direction::Left, 3, double);
        draw(&mut doc, Direction::Up, 2, double);
        doc.to_string_doc()
    }

    #[test]
    fn arrows_draw_closed_rectangles() {
        assert_eq!(rectangle(false), "┌──┐\n│  │\n└──┘");
        assert_eq!(rectangle(true), "╔══╗\n║  ║\n╚══╝");
    }

    #[test]
    fn crossing_joins_lines_of_both_weights() {
        for (double, expected) in [(false, "──┼──"), (true, "══╪══")] {
            let mut doc = Document::from_text("  │\n  │\n  │");
            doc.set_line_char_col(1, 0);
            draw(&mut doc, Direction::Right, 4, double);
            assert_eq!(doc.to_string_doc(), format!("  │\n{expected}\n  │"));
        }
    }

    #[test]
    fn stopping_on_a_line_makes_a_tee() {
        let mut doc = Document::from_text("  │\n  │\n  │");
        doc.set_line_char_col(1, 0);
        draw(&mut doc, Direction::Right, 2, false);
        assert_eq!(doc.to_string_doc(), "  │\n──┤\n  │");
    }

    #[test]
    fn drawing_keeps_the_screen_column_and_undoes_by_step() {
        let mut doc = Document::from_text("ab\n✅z");
        doc.set_line_char_col(0, 1);
        doc.draw_box_line(Direction::Down, false);
        // Half of a wide char becomes a blank, so `z` does not move.
        assert_eq!(doc.to_string_doc(), "a│\n │z");
        assert_eq!(doc.cursor_line_char_col(), (1, 1));
        doc.undo();
        assert_eq!(doc.to_string_doc(), "ab\n✅z");
        doc.set_line_char_col(0, 0);
        assert!(!doc.draw_box_line(Direction::Up, false));
        assert!(!doc.draw_box_line(Direction::Left, false));
        doc.erase_box_cell(Direction::Right);
        assert_eq!(doc.to_string_doc(), " b\n✅z");
    }
}
