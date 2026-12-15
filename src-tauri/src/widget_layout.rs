//! Desktop widgets on a grid, like a phone's home screen. Every widget takes whole cells — small 1×1, battery
//! 2×1, to-do and notes 2×2 — so they always line up. Dropping a widget snaps it to the nearest free spot, and
//! edit mode offers six ready-made arrangements. Pure logic (CSS px, no Windows), tested below.

use serde::Serialize;

/// One cell, CSS px (a small widget).
pub const CELL: f64 = 149.0;
pub const GAP: f64 = 12.0;
pub const PITCH: f64 = CELL + GAP;
/// Free space around the grid.
pub const MARGIN: f64 = 20.0;
/// Room kept free at the bottom for the dock (66 tall, 12 from the edge) plus a gap.
pub const DOCK_RESERVE: f64 = 90.0;

/// The clock's ten styles (must match CLOCK_STYLES in src/lib/clock.ts): id and whether it is wide (2×1; the
/// rest are 1×1).
pub const CLOCK_STYLES: [(&str, bool); 10] = [
    ("glass-stack", false),
    ("lock", true),
    ("date-top", true),
    ("dark-glass", true),
    ("outline", true),
    ("white-stack", false),
    ("split", true),
    ("hands", false),
    ("words", true),
    ("seconds", true),
];
pub const DEFAULT_CLOCK_STYLE: &str = "lock";

pub fn clock_style_wide(style: &str) -> bool {
    CLOCK_STYLES.iter().any(|(id, wide)| *id == style && *wide)
}

/// The clock is the one widget whose size depends on a setting (its style). Set from the config.
static CLOCK_WIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_clock_wide(wide: bool) {
    CLOCK_WIDE.store(wide, std::sync::atomic::Ordering::SeqCst);
}

/// Cells a widget takes: (columns, rows).
pub fn span(kind: &str) -> (i32, i32) {
    match kind {
        "battery" => (2, 1),
        "todo" | "notes" => (2, 2),
        "clock" if CLOCK_WIDE.load(std::sync::atomic::Ordering::SeqCst) => (2, 1),
        _ => (1, 1),
    }
}

/// Card size in CSS px (must match WIDGET_SIZES in src/lib/widgets.ts).
pub fn size(kind: &str) -> (f64, f64) {
    let (c, r) = span(kind);
    (c as f64 * PITCH - GAP, r as f64 * PITCH - GAP)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Cell {
    pub c: i32,
    pub r: i32,
}

/// The cells of a monitor: as many as fit under the top bar and above the dock. The screen is rarely a whole
/// number of cells wide, so — like a wide phone — the left half of the grid is flush with the left edge and the
/// right half with the right edge; what is left over becomes a wider aisle in the middle (between columns
/// `split - 1` and `split`), which a 2-column widget never straddles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    /// x of column 0 (left half).
    pub left: f64,
    /// x the right half's columns count from: column `c` (≥ `split`) is at `right + c * PITCH`.
    pub right: f64,
    /// First column of the right half.
    pub split: i32,
    pub top: f64,
    pub cols: i32,
    pub rows: i32,
}

impl Grid {
    /// `mw`×`mh`: the monitor in CSS px; `top_bar`: the top bar's height.
    pub fn new(mw: f64, mh: f64, top_bar: f64) -> Grid {
        let top = top_bar + MARGIN;
        let cols = (((mw - 2.0 * MARGIN + GAP) / PITCH).floor() as i32).max(2);
        let rows = (((mh - DOCK_RESERVE - top + GAP) / PITCH).floor() as i32).max(2);
        let right = mw - MARGIN - (cols as f64 * PITCH - GAP);
        Grid { left: MARGIN, right, split: cols / 2, top, cols, rows }
    }

    /// x of column `c`.
    fn col_x(&self, c: i32) -> f64 {
        if c < self.split { self.left + c as f64 * PITCH } else { self.right + c as f64 * PITCH }
    }

    /// Top-left corner of `cell`, CSS px from the monitor's corner.
    pub fn origin(&self, cell: Cell) -> (f64, f64) {
        (self.col_x(cell.c), self.top + cell.r as f64 * PITCH)
    }

    /// The cell nearest to a widget whose corner is at (`x`, `y`), keeping it inside the grid.
    pub fn nearest(&self, kind: &str, x: f64, y: f64) -> Cell {
        let (sc, sr) = span(kind);
        let last = (self.cols - sc).max(0);
        let c = (0..=last).min_by(|a, b| (self.col_x(*a) - x).abs().total_cmp(&(self.col_x(*b) - x).abs())).unwrap_or(0);
        Cell { c, r: (((y - self.top) / PITCH).round() as i32).clamp(0, (self.rows - sr).max(0)) }
    }

    /// A widget at column `c`, `cols` wide, would sit across the middle aisle.
    pub fn straddles(&self, c: i32, cols: i32) -> bool {
        c < self.split && c + cols > self.split
    }
}

/// Which cells are taken.
pub struct Occupancy {
    g: Grid,
    taken: Vec<bool>,
}

impl Occupancy {
    pub fn new(g: Grid) -> Self {
        Self { g, taken: vec![false; (g.cols * g.rows) as usize] }
    }

    pub fn fits(&self, kind: &str, at: Cell) -> bool {
        let (sc, sr) = span(kind);
        if at.c < 0 || at.r < 0 || at.c + sc > self.g.cols || at.r + sr > self.g.rows || self.g.straddles(at.c, sc) {
            return false;
        }
        (0..sr).all(|dr| (0..sc).all(|dc| !self.taken[((at.r + dr) * self.g.cols + at.c + dc) as usize]))
    }

    pub fn take(&mut self, kind: &str, at: Cell) {
        let (sc, sr) = span(kind);
        for dr in 0..sr {
            for dc in 0..sc {
                let (c, r) = (at.c + dc, at.r + dr);
                if c >= 0 && r >= 0 && c < self.g.cols && r < self.g.rows {
                    self.taken[(r * self.g.cols + c) as usize] = true;
                }
            }
        }
    }

    /// The free spot for `kind` nearest to `want` (None when it fits nowhere).
    pub fn nearest_free(&self, kind: &str, want: Cell) -> Option<Cell> {
        let mut best = None;
        let mut best_d = i32::MAX;
        for r in 0..self.g.rows {
            for c in 0..self.g.cols {
                let at = Cell { c, r };
                let d = (c - want.c).pow(2) + (r - want.r).pow(2);
                if d < best_d && self.fits(kind, at) {
                    best_d = d;
                    best = Some(at);
                }
            }
        }
        best
    }
}

/// The six arrangements offered in edit mode: id and name.
pub const LAYOUTS: [(&str, &str); 6] = [
    ("derecha", "Columna derecha"),
    ("izquierda", "Columna izquierda"),
    ("bloque", "Bloque a la derecha"),
    ("arriba", "Fila superior"),
    ("abajo", "Fila inferior"),
    ("lados", "A los lados"),
];
pub const DEFAULT_LAYOUT: &str = "derecha";

/// A part of the grid widgets are packed into: columns `c0..=c1`, rows from the top or from the bottom,
/// columns left to right or right to left.
#[derive(Clone, Copy)]
struct Region {
    c0: i32,
    c1: i32,
    bottom_up: bool,
    right_to_left: bool,
}

/// Columns `width` wide, from the right edge (or the left), one after the other.
fn bands(g: Grid, width: i32, from_right: bool) -> Vec<Region> {
    let mut out = Vec::new();
    let mut b = 0;
    loop {
        let (c0, c1) = if from_right {
            let c1 = g.cols - 1 - b * width;
            (c1 - width + 1, c1)
        } else {
            let c0 = b * width;
            (c0, c0 + width - 1)
        };
        if c1 < 0 || c0 >= g.cols {
            break;
        }
        out.push(Region { c0: c0.max(0), c1: c1.min(g.cols - 1), bottom_up: false, right_to_left: false });
        b += 1;
    }
    out
}

/// Where widgets go first, for `layout`.
fn regions(layout: &str, g: Grid) -> Vec<Region> {
    let whole = |bottom_up| Region { c0: 0, c1: g.cols - 1, bottom_up, right_to_left: true };
    match layout {
        "izquierda" => bands(g, 2, false),
        "bloque" => bands(g, 4, true),
        "arriba" => vec![whole(false)],
        "abajo" => vec![whole(true)],
        // A los lados: the right column, then the left one, then inwards (`arrange` balances the two sides).
        "lados" => {
            let (right, left) = (bands(g, 2, true), bands(g, 2, false));
            right.into_iter().zip(left).flat_map(|(r, l)| [r, l]).collect()
        }
        _ => bands(g, 2, true),
    }
}

/// First spot where `kind` fits in `region`.
fn first_fit(occ: &Occupancy, kind: &str, region: Region, g: Grid) -> Option<Cell> {
    let rows: Vec<i32> = if region.bottom_up { (0..g.rows).rev().collect() } else { (0..g.rows).collect() };
    let cols: Vec<i32> = if region.right_to_left { (region.c0..=region.c1).rev().collect() } else { (region.c0..=region.c1).collect() };
    let (sc, _) = span(kind);
    for &r in &rows {
        for &c in &cols {
            let at = Cell { c, r };
            if c + sc - 1 <= region.c1 && occ.fits(kind, at) {
                return Some(at);
            }
        }
    }
    None
}

/// Where a widget that has no place yet goes (turned on, or moved off a smaller screen): the first free spot
/// in `layout`'s order, else anywhere free, else the top-left cell.
pub fn place_new(layout: &str, kind: &str, occ: &Occupancy, g: Grid) -> Cell {
    regions(layout, g)
        .into_iter()
        .find_map(|region| first_fit(occ, kind, region, g))
        .or_else(|| occ.nearest_free(kind, Cell { c: g.cols - 1, r: 0 }))
        .unwrap_or(Cell { c: 0, r: 0 })
}

/// Arrange `kinds` (in gallery order) with `layout`. When small widgets leave the free cells too scattered for a
/// big one (small screens), it packs again starting with the biggest, like a phone does.
pub fn arrange(layout: &str, kinds: &[&'static str], g: Grid) -> Vec<(&'static str, Cell)> {
    let (out, all_fit) = pack(layout, kinds, g);
    if all_fit {
        return out;
    }
    let mut big_first = kinds.to_vec();
    big_first.sort_by_key(|k| {
        let (c, r) = span(k);
        -(c * r)
    });
    let (packed, _) = pack(layout, &big_first, g);
    kinds.iter().filter_map(|k| packed.iter().find(|(p, _)| p == k).copied()).collect()
}

/// `arrange` in the given order; also says whether every widget found a free spot.
fn pack(layout: &str, kinds: &[&'static str], g: Grid) -> (Vec<(&'static str, Cell)>, bool) {
    let mut occ = Occupancy::new(g);
    let mut out = Vec::new();
    let mut all_fit = true;
    if layout == "lados" {
        // Each widget goes to the side that has less so far, so both sides weigh the same.
        let (right, left) = (bands(g, 2, true), bands(g, 2, false));
        let mut weight = [0i32; 2];
        for &kind in kinds {
            let (sc, sr) = span(kind);
            let side = if weight[1] < weight[0] { 1 } else { 0 };
            let order: Vec<Region> = if side == 0 { right.iter().chain(&left).copied().collect() } else { left.iter().chain(&right).copied().collect() };
            let at = order.into_iter().find_map(|reg| first_fit(&occ, kind, reg, g)).unwrap_or_else(|| place_new(layout, kind, &occ, g));
            let landed = if at.c * 2 + sc > g.cols { 0 } else { 1 };
            weight[landed] += sc * sr;
            all_fit &= occ.fits(kind, at);
            occ.take(kind, at);
            out.push((kind, at));
        }
        return (out, all_fit);
    }
    for &kind in kinds {
        let at = place_new(layout, kind, &occ, g);
        all_fit &= occ.fits(kind, at);
        occ.take(kind, at);
        out.push((kind, at));
    }
    (out, all_fit)
}

/// Where the widgets are: those with a saved spot keep it (snapped to the grid) unless it is taken or off the
/// grid; the rest are placed with `layout`. `saved` gives a widget's corner in CSS px.
pub fn resolve(layout: &str, kinds: &[&'static str], saved: impl Fn(&str) -> Option<(f64, f64)>, g: Grid) -> Vec<(&'static str, Cell)> {
    let mut occ = Occupancy::new(g);
    let mut placed: Vec<(&'static str, Cell)> = Vec::new();
    let mut later = Vec::new();
    for &kind in kinds {
        match saved(kind).map(|(x, y)| g.nearest(kind, x, y)) {
            Some(at) if occ.fits(kind, at) => {
                occ.take(kind, at);
                placed.push((kind, at));
            }
            _ => later.push(kind),
        }
    }
    for kind in later {
        let at = place_new(layout, kind, &occ, g);
        occ.take(kind, at);
        placed.push((kind, at));
    }
    KINDS_ORDER.iter().filter_map(|k| placed.iter().find(|(p, _)| p == k).copied()).collect()
}

/// Gallery order, to return results in a stable order.
const KINDS_ORDER: [&str; 9] = ["clock", "battery", "sound", "brightness", "internet", "weather", "timer", "todo", "notes"];

/// Where `kind` lands when dropped with its corner at (`x`, `y`): the nearest cell if it is free, else the
/// nearest free spot. `others`: where the other widgets are.
pub fn drop_at(kind: &str, x: f64, y: f64, others: &[(&str, Cell)], g: Grid) -> Cell {
    let mut occ = Occupancy::new(g);
    for (k, at) in others {
        occ.take(k, *at);
    }
    let want = g.nearest(kind, x, y);
    if occ.fits(kind, want) {
        return want;
    }
    occ.nearest_free(kind, want).unwrap_or(want)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 9] = KINDS_ORDER;
    /// 1920×1080 at 125 %, 1920×1080 at 100 %, 1280×720, 1366×768 (CSS px).
    const SCREENS: [(f64, f64); 4] = [(1536.0, 864.0), (1920.0, 1080.0), (1280.0, 720.0), (1366.0, 768.0)];

    fn grid(mw: f64, mh: f64) -> Grid {
        Grid::new(mw, mh, 34.0)
    }

    fn no_overlap_inside(list: &[(&str, Cell)], g: Grid, what: &str) {
        let mut occ = Occupancy::new(g);
        for (k, at) in list {
            assert!(occ.fits(k, *at), "{what}: {k} en {at:?} se sale o se superpone (grid {}x{})", g.cols, g.rows);
            occ.take(k, *at);
        }
    }

    #[test]
    fn el_reloj_cambia_de_tamano_segun_el_estilo() {
        // Same ten styles as src/lib/clock.ts: three 1×1, seven 2×1.
        assert_eq!(CLOCK_STYLES.len(), 10);
        let narrow: Vec<&str> = CLOCK_STYLES.iter().filter(|(_, w)| !w).map(|(id, _)| *id).collect();
        assert_eq!(narrow, ["glass-stack", "white-stack", "hands"]);
        assert!(clock_style_wide(DEFAULT_CLOCK_STYLE));
        assert!(!clock_style_wide("desconocido"));
    }

    #[test]
    fn tamanos_en_celdas() {
        assert_eq!(size("sound"), (149.0, 149.0));
        assert_eq!(size("battery"), (310.0, 149.0));
        assert_eq!(size("todo"), (310.0, 310.0));
    }

    #[test]
    fn la_cuadricula_cabe_entre_la_barra_y_el_dock() {
        for (mw, mh) in SCREENS {
            let g = grid(mw, mh);
            let (right, bottom) = g.origin(Cell { c: g.cols - 1, r: g.rows - 1 });
            assert_eq!(right + CELL, mw - MARGIN, "pegada al borde derecho en {mw}x{mh}");
            assert_eq!(g.origin(Cell { c: 0, r: 0 }).0, MARGIN, "pegada al borde izquierdo en {mw}x{mh}");
            assert!(bottom + CELL <= mh - DOCK_RESERVE, "no tapa el dock en {mw}x{mh}");
            assert!(g.top == 34.0 + MARGIN);
            // Columns never overlap: the aisle in the middle is at least a normal gap.
            for c in 1..g.cols {
                let step = g.origin(Cell { c, r: 0 }).0 - g.origin(Cell { c: c - 1, r: 0 }).0;
                assert!(step >= PITCH, "columna {c} en {mw}x{mh}");
            }
        }
    }

    #[test]
    fn las_seis_distribuciones_sin_superponerse() {
        for (mw, mh) in SCREENS {
            let g = grid(mw, mh);
            for (id, _) in LAYOUTS {
                no_overlap_inside(&arrange(id, &ALL, g), g, &format!("{id} en {mw}x{mh}"));
            }
        }
    }

    #[test]
    fn ningun_widget_ancho_cruza_el_pasillo_del_centro() {
        for (mw, mh) in SCREENS {
            let g = grid(mw, mh);
            for (id, _) in LAYOUTS {
                for (k, at) in arrange(id, &ALL, g) {
                    assert!(!g.straddles(at.c, span(k).0), "{id}: {k} cruza el centro en {mw}x{mh}");
                }
            }
        }
    }

    #[test]
    fn las_distribuciones_son_distintas() {
        let g = grid(1536.0, 864.0);
        let all: Vec<_> = LAYOUTS.iter().map(|(id, _)| arrange(id, &ALL, g)).collect();
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                assert_ne!(all[i], all[j], "{} y {} quedan iguales", LAYOUTS[i].0, LAYOUTS[j].0);
            }
        }
    }

    #[test]
    fn columna_derecha_como_antes() {
        let g = grid(1536.0, 864.0); // 9×4
        // Without the clock (the widgets as they were before it existed).
        let l = arrange("derecha", &ALL[1..], g);
        let at = |k| l.iter().find(|(x, _)| *x == k).unwrap().1;
        assert_eq!(at("battery"), Cell { c: 7, r: 0 });
        assert_eq!(at("sound"), Cell { c: 7, r: 1 });
        assert_eq!(at("brightness"), Cell { c: 8, r: 1 });
        assert_eq!(at("timer"), Cell { c: 7, r: 3 });
        // To-do no longer fits in the right column: next column, at the top.
        assert_eq!(at("todo"), Cell { c: 5, r: 0 });
        assert_eq!(at("notes"), Cell { c: 5, r: 2 });
    }

    #[test]
    fn al_soltar_se_cuadra_en_la_celda_mas_cercana() {
        let g = grid(1536.0, 864.0);
        let (x, y) = g.origin(Cell { c: 3, r: 1 });
        // A little off the cell: it snaps onto it.
        assert_eq!(drop_at("sound", x + 40.0, y - 50.0, &[], g), Cell { c: 3, r: 1 });
        // Dropped half off the screen: it stays inside.
        assert_eq!(drop_at("todo", 5000.0, -300.0, &[], g), Cell { c: g.cols - 2, r: 0 });
    }

    #[test]
    fn al_soltar_sobre_otro_busca_el_hueco_libre_mas_cercano() {
        let g = grid(1536.0, 864.0);
        let others = [("todo", Cell { c: 3, r: 1 })]; // takes 3..4 × 1..2
        let (x, y) = g.origin(Cell { c: 4, r: 2 });
        let at = drop_at("sound", x, y, &others, g);
        let mut occ = Occupancy::new(g);
        occ.take("todo", Cell { c: 3, r: 1 });
        assert!(occ.fits("sound", at), "quedó encima de tareas: {at:?}");
        assert!((at.c - 4).abs() + (at.r - 2).abs() <= 2, "muy lejos de donde se soltó: {at:?}");
    }

    #[test]
    fn lo_guardado_se_respeta_y_lo_nuevo_busca_hueco() {
        let g = grid(1536.0, 864.0);
        let (x, y) = g.origin(Cell { c: 0, r: 0 });
        let l = resolve("derecha", &["sound", "timer"], |k| (k == "sound").then_some((x + 3.0, y + 5.0)), g);
        assert_eq!(l[0], ("sound", Cell { c: 0, r: 0 }));
        assert_eq!(l[1], ("timer", Cell { c: 7, r: 0 }));
        // Two saved on the same spot: the second one moves.
        let l = resolve("derecha", &["sound", "timer"], |_| Some((x, y)), g);
        no_overlap_inside(&l, g, "repetidos");
    }
}
