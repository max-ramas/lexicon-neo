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
}
