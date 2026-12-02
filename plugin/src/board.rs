//! The `board` entry: an openGrid board, Full, Lite or Heavy, of any shape made of tiles, with
//! connector slots on its edges, screw holes and cut corners.
//!
//! The dimensions follow openGrid by David D (CC BY 4.0) as the openGrid-Studio generator
//! (Apache 2.0) builds it: `og_openGridTileAp1` for the tile, `og_connector_cutout_delete_tool`
//! for the connector slots, `screw_hole_cut` for the holes.

use crate::{cmd, r4, Frame, WORLD};
use serde_json::{json, Map, Value};

/// Grid size (mm).
pub const TILE: f64 = 28.0;
/// Board thickness (mm).
pub const FULL_T: f64 = 6.8;
pub const LITE_T: f64 = 4.0;
/// A Heavy board is two Full boards back to back, 0.2 mm apart and filled in between.
pub const HEAVY_T: f64 = 2.0 * FULL_T + 0.2;
/// The solid back under a Lite board, for double-sided tape (mm).
pub const SOLID_BACK: f64 = 0.6;
/// The opening through a Full tile, from the back up: height, how far the wall reaches in from
/// the tile's edge, and how far the corner block reaches from the tile's corner, measured
/// square to its face (mm). Between two heights both change in a straight line.
const FULL: [(f64, f64, f64); 8] = [
    (0.0, 1.1, 4.17),
    (0.4, 1.5, 4.57),
    (1.4, 1.5, 5.57),
    (2.4, 0.8, 5.57),
    (4.4, 0.8, 5.57),
    (5.4, 1.5, 5.57),
    (6.4, 1.5, 4.57),
    (6.8, 1.1, 4.17),
];
/// Corners and edges are cut off this far from a grid node along each edge (mm).
pub const CORNER_CUT: f64 = 4.2;
/// Most tiles along a side.
pub const MAX_SIDE: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Full,
    Lite,
    Heavy,
}

impl Kind {
    pub fn thickness(self) -> f64 {
        match self {
            Kind::Full => FULL_T,
            Kind::Lite => LITE_T,
            Kind::Heavy => HEAVY_T,
        }
    }

    /// The opening's sections, from the back of the tile up.
    pub fn sections(self) -> Vec<(f64, f64, f64)> {
        match self {
            Kind::Full => FULL.to_vec(),
            // the top 4 mm of a Full tile: flat at the back, the same front
            Kind::Lite => {
                let cut = FULL_T - LITE_T;
                let mut s = vec![(0.0, 0.8, 5.57)];
                s.extend(FULL.iter().filter(|r| r.0 > cut + 1e-9).map(|&(z, w, c)| (r4(z - cut), w, c)));
                s
            }
            // a Full front on both faces, the straight middle of the opening longer
            Kind::Heavy => {
                let mut s = FULL[..4].to_vec();
                s.extend(FULL[4..].iter().map(|&(z, w, c)| (r4(z + HEAVY_T - FULL_T), w, c)));
                s
            }
        }
    }

    /// The heights of the middles of the connector slots: halfway through a Full board, 1 mm
    /// below the face of a Lite one (its slot then stays clear of the flat back), one in each
    /// half of a Heavy one.
    pub fn slot_heights(self) -> Vec<f64> {
        match self {
            Kind::Full => vec![FULL_T / 2.0],
            Kind::Lite => vec![r4(LITE_T - SLOT_H / 2.0 - 1.0)],
            Kind::Heavy => vec![FULL_T / 2.0, r4(HEAVY_T - FULL_T / 2.0)],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Full => "",
            Kind::Lite => "Lite ",
            Kind::Heavy => "Heavy ",
        }
    }
}

/// A countersunk screw: the shank's hole, the head, and how far the head sits below the face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screw {
    pub d: f64,
    pub head: f64,
    pub inset: f64,
}

/// The screws the form offers, all with a 90° countersunk head 1 mm below the face.
pub const SCREWS: [(&str, Screw); 5] = [
    ("4 mm wood screw", Screw { d: 4.1, head: 7.2, inset: 1.0 }),
    ("3.5 mm wood screw", Screw { d: 3.6, head: 7.0, inset: 1.0 }),
    ("3 mm wood screw", Screw { d: 3.1, head: 6.0, inset: 1.0 }),
    ("M4 countersunk", Screw { d: 4.4, head: 8.4, inset: 1.0 }),
    ("M3 countersunk", Screw { d: 3.4, head: 6.4, inset: 1.0 }),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Holes {
    None,
    /// On every this many nodes, counted from the first inner one.
    Every(u32),
    /// One near each outer corner: the node across the corner tile.
    Corners,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Chamfers {
    None,
    /// The outer corners of the board.
    Corners,
    /// Also every edge node without a connector slot and every inner node without a screw hole.
    Everywhere,
}

/// The four sides of a board, for its connector slots: the side whose edge faces -Y (front),
/// +Y (back), -X (left) and +X (right).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Front,
    Back,
    Left,
    Right,
}

pub const SIDES: [Side; 4] = [Side::Front, Side::Back, Side::Left, Side::Right];

impl Side {
    /// Into the board, from an edge on this side.
    fn inward(self) -> [f64; 2] {
        match self {
            Side::Front => [0.0, 1.0],
            Side::Back => [0.0, -1.0],
            Side::Left => [1.0, 0.0],
            Side::Right => [-1.0, 0.0],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub nx: u32,
    pub ny: u32,
    pub kind: Kind,
    /// Tiles left out, as [column, row] counted from 1 at the front left.
    pub leave_out: Vec<[u32; 2]>,
    pub holes: Holes,
    pub screw: Screw,
    pub chamfers: Chamfers,
    /// Connector slots on the edges facing front, back, left and right.
    pub slots: [bool; 4],
    pub solid_back: bool,
    /// Outer corners left square: where the board meets others in a wall.
    pub keep_corners: Vec<(i64, i64)>,
    /// Edge nodes left without a slot: on a wall's own outer edge.
    pub no_slots: Vec<(i64, i64)>,
    pub origin: [f64; 2],
    /// Where the board is built: the world, or a picked face (see `Frame`).
    pub frame: [f64; 12],
    pub name: String,
}

impl Options {
    /// The board's thickness with its solid back.
    pub fn height(&self) -> f64 {
        self.kind.thickness() + self.back()
    }

    fn back(&self) -> f64 {
        if self.solid_back { SOLID_BACK } else { 0.0 }
    }

    /// Whether there is a tile at column `c`, row `r` (from 0).
    pub fn tile(&self, c: i64, r: i64) -> bool {
        c >= 0 && r >= 0 && c < self.nx as i64 && r < self.ny as i64 && !self.leave_out.contains(&[c as u32 + 1, r as u32 + 1])
    }

    /// What lies at grid node `i`, `j` (from the front left corner of the board).
    pub fn node(&self, i: i64, j: i64) -> Node {
        let (sw, se, nw, ne) = (self.tile(i - 1, j - 1), self.tile(i, j - 1), self.tile(i - 1, j), self.tile(i, j));
        match [sw, se, nw, ne].iter().filter(|&&t| t).count() {
            4 => Node::Full,
            3 => Node::Inner,
            1 => Node::Outer,
            2 if nw && ne => Node::Edge(Side::Front),
            2 if sw && se => Node::Edge(Side::Back),
            2 if se && ne => Node::Edge(Side::Left),
            2 if sw && nw => Node::Edge(Side::Right),
            2 => Node::Diagonal,
            _ => Node::None,
        }
    }

    fn nodes(&self) -> impl Iterator<Item = (i64, i64, Node)> + '_ {
        (0..=self.ny as i64).flat_map(move |j| (0..=self.nx as i64).map(move |i| (i, j, self.node(i, j))))
    }

    /// The nodes that get a screw hole: only where four tiles meet.
    pub fn hole_nodes(&self) -> Vec<(i64, i64)> {
        let mut v: Vec<(i64, i64)> = match self.holes {
            Holes::None => vec![],
            Holes::Every(n) => self.nodes().filter(|&(i, j, k)| k == Node::Full && (i - 1) % n as i64 == 0
                && (j - 1) % n as i64 == 0).map(|(i, j, _)| (i, j)).collect(),
            Holes::Corners => self.nodes().filter(|&(_, _, k)| k == Node::Outer).filter_map(|(i, j, _)| {
                // across the one tile at this corner
                let (di, dj) = if self.tile(i, j) { (1, 1) } else if self.tile(i - 1, j) { (-1, 1) }
                    else if self.tile(i, j - 1) { (1, -1) } else { (-1, -1) };
                Some((i + di, j + dj)).filter(|&(a, b)| self.node(a, b) == Node::Full)
            }).collect(),
        };
        v.sort();
        v.dedup();
        v
    }

    /// The edge nodes that get a connector slot, and the side of the board each is on.
    pub fn slot_nodes(&self) -> Vec<(i64, i64, Side)> {
        self.nodes().filter_map(|(i, j, k)| match k {
            Node::Edge(s) if self.slots[s as usize] && !self.no_slots.contains(&(i, j)) => Some((i, j, s)),
            _ => None,
        }).collect()
    }

    /// The nodes cut off at 45°: outer corners, and with `Everywhere` the edge nodes without a
    /// slot and the inner nodes without a hole.
    pub fn chamfer_nodes(&self) -> Vec<(i64, i64)> {
        let holes = self.hole_nodes();
        self.nodes().filter(|&(i, j, k)| match (self.chamfers, k) {
            (Chamfers::None, _) => false,
            (_, Node::Outer) => !self.keep_corners.contains(&(i, j)),
            (Chamfers::Everywhere, Node::Edge(s)) => !self.slots[s as usize] || self.no_slots.contains(&(i, j)),
            (Chamfers::Everywhere, Node::Full) => !holes.contains(&(i, j)),
            _ => false,
        }).map(|(i, j, _)| (i, j)).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Node {
    /// No tile touches it.
    None,
    /// The corner of one tile: an outer corner of the board.
    Outer,
    /// On a straight edge, between two tiles on the board's side given.
    Edge(Side),
    /// Two tiles touching only here.
    Diagonal,
    /// An inner corner, where three tiles meet.
    Inner,
    Full,
}

pub fn get_count(p: &Map<String, Value>, key: &str, default: u32, max: u32) -> Result<u32, String> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_f64().filter(|n| n.fract() == 0.0 && *n >= 1.0 && *n <= max as f64).map(|n| n as u32)
            .ok_or(format!("{key} must be a whole number from 1 to {max}")),
    }
}

pub fn get_b(p: &Map<String, Value>, key: &str, default: bool) -> Result<bool, String> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err(format!("{key} must be true or false")),
    }
}

pub fn get_choice<'a>(p: &'a Map<String, Value>, key: &str, default: &'a str) -> Result<&'a str, String> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::String(s)) => Ok(s),
        _ => Err(format!("{key} must be text")),
    }
}

pub fn get_origin(p: &Map<String, Value>) -> Result<[f64; 2], String> {
    let num = |key: &str| match p.get(key) {
        None | Some(Value::Null) => Ok(0.0),
        Some(v) => v.as_f64().filter(|n| n.is_finite()).ok_or(format!("{key} must be a number (mm)")),
    };
    Ok([num("position_x")?, num("position_y")?])
}

/// Cells as "column-row" pairs from 1, e.g. "3-2, 3-3".
pub fn parse_cells(s: &str, nx: u32, ny: u32) -> Result<Vec<[u32; 2]>, String> {
    let mut v = vec![];
    for part in s.split([',', ';', ' ']).map(str::trim).filter(|p| !p.is_empty()) {
        let bad = || format!("leave_out: \"{part}\" is not a tile: give column-row, e.g. 3-2");
        let (c, r) = part.split_once(['-', 'x', '/']).ok_or_else(bad)?;
        let (c, r): (u32, u32) = (c.trim().parse().map_err(|_| bad())?, r.trim().parse().map_err(|_| bad())?);
        if c < 1 || r < 1 || c > nx || r > ny {
            return Err(format!("leave_out: tile {c}-{r} is not on a {nx}x{ny} board"));
        }
        if !v.contains(&[c, r]) {
            v.push([c, r]);
        }
    }
    Ok(v)
}

pub fn parse(params: &Value) -> Result<Options, String> {
    let empty = Map::new();
    let p = params.as_object().unwrap_or(&empty);
    let nx = get_count(p, "width", 4, MAX_SIDE)?;
    let ny = get_count(p, "height", 4, MAX_SIDE)?;
    let kind = match get_choice(p, "board", "Full")?.to_ascii_lowercase() {
        s if s.starts_with("full") => Kind::Full,
        s if s.starts_with("lite") => Kind::Lite,
        s if s.starts_with("heavy") => Kind::Heavy,
        _ => return Err("board must be \"Full\", \"Lite\" or \"Heavy\"".into()),
    };
    let holes = match get_choice(p, "screw_holes", "None")?.to_ascii_lowercase() {
        s if s.starts_with("none") => Holes::None,
        s if s.starts_with("every node") => Holes::Every(1),
        s if s.starts_with("every 2") => Holes::Every(2),
        s if s.starts_with("every 3") => Holes::Every(3),
        s if s.starts_with("corner") => Holes::Corners,
        _ => return Err("screw_holes must be \"None\", \"Corners\", \"Every node\", \"Every 2nd node\" or \"Every 3rd node\"".into()),
    };
    let screw_name = get_choice(p, "screw", SCREWS[0].0)?;
    let screw = SCREWS.iter().find(|(n, _)| n.eq_ignore_ascii_case(screw_name.trim())).map(|s| s.1)
        .ok_or(format!("screw must be one of {}", SCREWS.iter().map(|s| format!("\"{}\"", s.0)).collect::<Vec<_>>().join(", ")))?;
    // `corner_chamfers` is the older switch, from 0.3
    let old = match get_b(p, "corner_chamfers", true)? { true => "Corners", false => "None" };
    let chamfers = match get_choice(p, "chamfers", old)?.to_ascii_lowercase() {
        s if s.starts_with("corner") => Chamfers::Corners,
        s if s.starts_with("every") => Chamfers::Everywhere,
        s if s.starts_with("none") => Chamfers::None,
        _ => return Err("chamfers must be \"Corners\", \"Everywhere\" or \"None\"".into()),
    };
    let slots = match get_choice(p, "connectors", "All sides")?.to_ascii_lowercase() {
        s if s.starts_with("all") => [true; 4],
        s if s.starts_with("none") => [false; 4],
        s if s.starts_with("left") => [false, false, true, true],
        s if s.starts_with("front") => [true, true, false, false],
        _ => return Err("connectors must be \"All sides\", \"Left and right\", \"Front and back\" or \"None\"".into()),
    };
    let solid_back = get_b(p, "solid_back", false)?;
    if solid_back && kind != Kind::Lite {
        return Err("A solid back is for Lite boards, which are stuck or screwed flat to the wall".into());
    }
    let leave_out = parse_cells(get_choice(p, "leave_out", "")?, nx, ny)?;
    let name = match get_choice(p, "title", "")?.trim() {
        "" => format!("openGrid {}{nx}x{ny}", kind.label()),
        s if s.chars().count() > 60 => return Err("title is too long (at most 60 characters)".into()),
        s => s.to_string(),
    };
    let o = Options { nx, ny, kind, leave_out, holes, screw, chamfers, slots, solid_back, keep_corners: vec![], no_slots: vec![],
        origin: get_origin(p)?, frame: WORLD, name };
    check(&o)?;
    Ok(o)
}

/// What a board can't be: tiles touching only at a corner, or in pieces.
pub fn check(o: &Options) -> Result<(), String> {
    let tiles: Vec<(i64, i64)> = (0..o.ny as i64).flat_map(|r| (0..o.nx as i64).map(move |c| (c, r)))
        .filter(|&(c, r)| o.tile(c, r)).collect();
    if tiles.is_empty() {
        return Err("leave_out leaves no tile".into());
    }
    if let Some((i, j, _)) = o.nodes().find(|n| n.2 == Node::Diagonal) {
        return Err(format!("leave_out: two tiles would touch only at a corner (at the corner of tile {}-{})", i.max(1), j.max(1)));
    }
    let mut seen = vec![tiles[0]];
    let mut todo = vec![tiles[0]];
    while let Some((c, r)) = todo.pop() {
        for n in [(c + 1, r), (c - 1, r), (c, r + 1), (c, r - 1)] {
            if o.tile(n.0, n.1) && !seen.contains(&n) {
                seen.push(n);
                todo.push(n);
            }
        }
    }
    if seen.len() < tiles.len() {
        return Err("leave_out cuts the board in pieces: make each piece a board of its own".into());
    }
    let s = o.screw;
    if o.holes != Holes::None && s.inset + (s.head - s.d) / 2.0 > o.kind.thickness() - 0.5 {
        return Err(format!("A {} needs a thicker board than {} mm", SCREWS.iter().find(|x| x.1 == s).map_or("screw", |x| x.0), o.kind.thickness()));
    }
    Ok(())
}

/// The connector slot as openGrid-Studio's `buildConnectorCut` draws it, in a frame with the
/// edge of the board along y = 0 and x pointing into the board: a 2.6 mm round head 2.5 mm in,
/// a neck that narrows a little behind the edge, and its mouth reaching 0.5 mm out past the
/// edge so the cut doesn't end on the board's face. Each piece is a line or an arc through three
/// points.
pub fn slot_profile() -> Vec<Vec<[f64; 2]>> {
    const R: f64 = 2.6;
    const SEP: f64 = 2.5;
    const NOSE: f64 = 0.25;
    const SHOULDER: f64 = 0.5;
    const OUT: f64 = 0.5;
    let blend = (125.0f64 / 16.0).sqrt();
    let meet = |a: [f64; 2], ra: f64, b: [f64; 2], rb: f64| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let d = dx.hypot(dy);
        let along = (ra * ra - rb * rb + d * d) / (2.0 * d);
        let h = (ra * ra - along * along).max(0.0).sqrt();
        let (mx, my) = (a[0] + along * dx / d, a[1] + along * dy / d);
        let (p, q) = ([mx - dy * h / d, my + dx * h / d], [mx + dy * h / d, my - dx * h / d]);
        if p[1] > q[1] { p } else { q }
    };
    let mid = |c: [f64; 2], r: f64, p: [f64; 2], q: [f64; 2]| {
        let (a0, a1) = ((p[1] - c[1]).atan2(p[0] - c[0]), (q[1] - c[1]).atan2(q[0] - c[0]));
        let pi = std::f64::consts::PI;
        let d = (a1 - a0 + pi).rem_euclid(2.0 * pi) - pi;
        [c[0] + r * (a0 + d / 2.0).cos(), c[1] + r * (a0 + d / 2.0).sin()]
    };
    let blend_c = [0.0, R + SEP];
    let shoulder_x = ((blend + SHOULDER).powi(2) - (SEP + SHOULDER).powi(2)).sqrt();
    let shoulder_c = [shoulder_x, R - SHOULDER];
    let side = R + SEP - ((blend - NOSE).powi(2) - NOSE * NOSE).sqrt();
    let nose_c = [NOSE, side];
    let nose_end = meet(nose_c, NOSE, blend_c, blend);
    let shoulder_start = meet(blend_c, blend, shoulder_c, SHOULDER);
    let upper = vec![
        vec![[0.0, side], mid(nose_c, NOSE, [0.0, side], nose_end), nose_end],
        vec![nose_end, mid(blend_c, blend, nose_end, shoulder_start), shoulder_start],
        vec![shoulder_start, mid(shoulder_c, SHOULDER, shoulder_start, [shoulder_x, R]), [shoulder_x, R]],
        vec![[shoulder_x, R], [SEP, R]],
    ];
    let flip = |p: &[f64; 2]| [p[0], -p[1]];
    let mut v = upper.clone();
    v.push(vec![[SEP, R], [SEP + R, 0.0], [SEP, -R]]);
    v.extend(upper.iter().rev().map(|s| s.iter().rev().map(flip).collect()));
    v.push(vec![[0.0, -side], [-OUT, -side]]);
    v.push(vec![[-OUT, -side], [-OUT, side]]);
    v.push(vec![[-OUT, side], [0.0, side]]);
    v
}

/// Depth of a connector slot into the board, and its height (mm).
pub const SLOT_DEPTH: f64 = 5.1;
pub const SLOT_H: f64 = 2.4;

/// Sketch commands for the slot at `at` on the edge of `side`.
fn slot_items(at: [f64; 2], side: Side) -> Vec<Value> {
    let [ix, iy] = side.inward();
    let (lx, ly) = (-iy, ix);
    let w = |p: &[f64; 2]| json!([r4(at[0] + p[0] * ix + p[1] * lx), r4(at[1] + p[0] * iy + p[1] * ly)]);
    slot_profile().iter().map(|s| match s.len() {
        2 => cmd("sketch.line", json!({"points": [w(&s[0]), w(&s[1])]})),
        _ => cmd("sketch.arc.three_point", json!({"start": w(&s[0]), "through": w(&s[1]), "end": w(&s[2])})),
    }).collect()
}

/// The opening of the tile whose corner is at `o`, at one height: a square `w` in from each
/// edge with its corners cut where the corner blocks stand, `c` from the tile's corners.
fn opening(o: [f64; 2], w: f64, c: f64) -> Value {
    let s = c * std::f64::consts::SQRT_2;
    let p = [(w, s - w), (s - w, w), (TILE - s + w, w), (TILE - w, s - w), (TILE - w, TILE - s + w),
        (TILE - s + w, TILE - w), (s - w, TILE - w), (w, TILE - s + w)];
    let pts: Vec<Value> = p.iter().map(|(x, y)| json!([r4(o[0] + x), r4(o[1] + y)])).collect();
    cmd("sketch.line", json!({"points": pts, "closed": true}))
}

/// The same tool at several places on the grid: built once at the first, copied to every
/// place of the rectangle they span with one pattern, and the copies not wanted removed. The
/// names of the tools, in the order of `at`.
fn tools_at(out: &mut Vec<Value>, f: &Frame, name: &str, at: &[(i64, i64)], make: impl FnOnce(&mut Vec<Value>, (i64, i64))) -> Vec<String> {
    if at.is_empty() {
        return vec![];
    }
    let (i0, i1) = (at.iter().map(|a| a.0).min().unwrap(), at.iter().map(|a| a.0).max().unwrap());
    let (j0, j1) = (at.iter().map(|a| a.1).min().unwrap(), at.iter().map(|a| a.1).max().unwrap());
    make(out, (i0, j0));
    let (n1, n2) = ((i1 - i0 + 1) as usize, (j1 - j0 + 1) as usize);
    let key = format!("{name}#");
    // a pattern's copies come column by column: (0, 1), (0, 2), ..., (1, 0), (1, 1), ...
    let place = |i: i64, j: i64| -> String {
        let k = (i - i0) as usize * n2 + (j - j0) as usize;
        if k == 0 { name.to_string() } else { format!("@{key}:{}", k - 1) }
    };
    if n1 * n2 > 1 {
        let mut p = json!({"bodies": [name], "save": key});
        if n1 > 1 {
            p["dir1"] = f.dir([1.0, 0.0, 0.0]);
            p["count1"] = json!(n1);
            p["spacing1"] = json!(TILE);
        }
        if n2 > 1 {
            let (d, c, s) = if n1 > 1 { ("dir2", "count2", "spacing2") } else { ("dir1", "count1", "spacing1") };
            p[d] = f.dir([0.0, 1.0, 0.0]);
            p[c] = json!(n2);
            p[s] = json!(TILE);
        }
        out.push(cmd("solid.pattern.rectangular", p));
    }
    let unwanted: Vec<String> = (i0..=i1).flat_map(|i| (j0..=j1).map(move |j| (i, j)))
        .filter(|ij| !at.contains(ij)).map(|(i, j)| place(i, j)).collect();
    if !unwanted.is_empty() {
        out.push(cmd("solid.remove", json!({"bodies": unwanted})));
    }
    at.iter().map(|&(i, j)| place(i, j)).collect()
}

/// One tile is built and copied into a row, and the row into the others; the rows are joined
/// into the board. Then everything cut away (tiles left out, screw holes, cut corners, connector
/// slots) is made as tools, each built once and copied, and cut from the board at once.
pub fn commands(o: &Options) -> Vec<Value> {
    let mut out = vec![];
    let b = o.name.as_str();
    let n = |s: &str| format!("{b} {s}");
    let [x0, y0] = o.origin;
    let (back, h) = (o.back(), o.height());
    let sec = o.kind.sections();
    let node_xy = |i: i64, j: i64| [x0 + i as f64 * TILE, y0 + j as f64 * TILE];

    let f = Frame(o.frame);
    let square = |x: f64, y: f64| cmd("sketch.line", json!({"points": [[r4(x), r4(y)], [r4(x + TILE), r4(y)],
        [r4(x + TILE), r4(y + TILE)], [r4(x), r4(y + TILE)]], "closed": true}));
    f.flat(&mut out, &n("Tile"), 0.0, vec![square(x0, y0)]);
    out.push(cmd("solid.extrude", json!({"sketch": n("Tile"), "distance": r4(h), "operation": "new", "body_name": b})));
    for (i, &(z, w, c)) in sec.iter().enumerate() {
        f.flat(&mut out, &n(&format!("Opening {}", i + 1)), back + z, vec![opening([x0, y0], w, c)]);
    }
    for i in 0..sec.len() - 1 {
        out.push(cmd("solid.loft", json!({"sections": [{"sketch": n(&format!("Opening {}", i + 1))},
            {"sketch": n(&format!("Opening {}", i + 2))}], "operation": "cut", "targets": [b]})));
    }
    let copies = |body: &str, dir: [f64; 3], count: u32, save: &str| cmd("solid.pattern.rectangular",
        json!({"bodies": [body], "dir1": f.dir(dir), "count1": count, "spacing1": TILE, "save": save}));
    if o.nx > 1 {
        out.push(copies(b, [1.0, 0.0, 0.0], o.nx, "tiles"));
        out.push(cmd("solid.combine", json!({"target": b, "tools": ["@tiles:*"], "operation": "join"})));
    }
    if o.ny > 1 {
        out.push(copies(b, [0.0, 1.0, 0.0], o.ny, "rows"));
        out.push(cmd("solid.combine", json!({"target": b, "tools": ["@rows:*"], "operation": "join"})));
    }

    let mut tools = vec![];
    let cells: Vec<(i64, i64)> = o.leave_out.iter().map(|c| (c[0] as i64 - 1, c[1] as i64 - 1)).collect();
    let gone = n("Tiles left out");
    tools.extend(tools_at(&mut out, &f, &gone, &cells, |out, (c, r)| {
        let [x, y] = node_xy(c, r);
        f.flat(out, &gone, 0.0, vec![square(x, y)]);
        out.push(cmd("solid.extrude", json!({"sketch": gone, "distance": r4(h), "operation": "new", "body_name": gone})));
    }));

    let s = o.screw;
    let hole = n("Screw holes");
    let up = f.dir([0.0, 0.0, 1.0]);
    tools.extend(tools_at(&mut out, &f, &hole, &o.hole_nodes(), |out, (i, j)| {
        let [x, y] = node_xy(i, j);
        // the head sits `inset` below the face, on a 90° countersink down to the shank
        let head = f.point([x, y, h - s.inset]);
        out.push(cmd("solid.cylinder", json!({"diameter": s.head, "height": s.inset, "base": head, "axis": up,
            "operation": "new", "body_name": hole})));
        out.push(cmd("solid.cone", json!({"diameter": s.head, "top_diameter": s.d, "height": -r4((s.head - s.d) / 2.0),
            "base": head, "axis": up, "operation": "join", "targets": [hole]})));
        out.push(cmd("solid.cylinder", json!({"diameter": s.d, "height": r4(h), "base": f.point([x, y, 0.0]), "axis": up,
            "operation": "join", "targets": [hole]})));
    }));

    let corner = n("Cut corners");
    tools.extend(tools_at(&mut out, &f, &corner, &o.chamfer_nodes(), |out, (i, j)| {
        let [x, y] = node_xy(i, j);
        let k = CORNER_CUT;
        f.flat(out, &corner, 0.0, vec![cmd("sketch.line", json!({"points": [[r4(x - k), r4(y)], [r4(x), r4(y - k)],
            [r4(x + k), r4(y)], [r4(x), r4(y + k)]], "closed": true}))]);
        out.push(cmd("solid.extrude", json!({"sketch": corner, "distance": r4(h), "operation": "new", "body_name": corner})));
    }));

    let slots = o.slot_nodes();
    for side in SIDES {
        let at: Vec<(i64, i64)> = slots.iter().filter(|s| s.2 == side).map(|s| (s.0, s.1)).collect();
        let name = n(&format!("Connector slots {}", ["front", "back", "left", "right"][side as usize]));
        tools.extend(tools_at(&mut out, &f, &name, &at, |out, (i, j)| {
            for (k, z) in o.kind.slot_heights().into_iter().enumerate() {
                let sk = if k == 0 { name.clone() } else { format!("{name} {}", k + 1) };
                f.flat(out, &sk, back + z, slot_items(node_xy(i, j), side));
                let op = if k == 0 { json!({"operation": "new", "body_name": name}) } else { json!({"operation": "join", "targets": [name]}) };
                let mut p = json!({"sketch": sk, "distance": SLOT_H, "direction": "symmetric"});
                p.as_object_mut().unwrap().extend(op.as_object().unwrap().clone());
                out.push(cmd("solid.extrude", p));
            }
        }));
    }

    if !tools.is_empty() {
        out.push(cmd("solid.combine", json!({"target": b, "tools": tools, "operation": "cut"})));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calls;

    fn o(p: Value) -> Options {
        parse(&p).unwrap()
    }

    #[test]
    fn defaults_and_names() {
        let d = o(json!({}));
        assert_eq!((d.nx, d.ny, d.kind, d.holes, d.chamfers, d.slots, d.solid_back), (4, 4, Kind::Full, Holes::None, Chamfers::Corners, [true; 4], false));
        assert_eq!(d.name, "openGrid 4x4");
        assert_eq!(o(json!({"board": "Lite", "width": 3, "height": 2})).name, "openGrid Lite 3x2");
        assert_eq!(o(json!({"board": "Heavy"})).name, "openGrid Heavy 4x4");
        // 0.3's switch for the corners still works
        assert_eq!(o(json!({"corner_chamfers": false})).chamfers, Chamfers::None);
        assert_eq!(o(json!({"screw": "M3 countersunk"})).screw, SCREWS[4].1);
        for bad in [json!({"width": 0}), json!({"width": 2.5}), json!({"board": "Thin"}), json!({"screw": "nail"}),
            json!({"solid_back": true}), json!({"leave_out": "5-1"}), json!({"leave_out": "x"}), json!({"connectors": "Up"})] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
        assert!(parse(&json!({"board": "Lite", "solid_back": true})).is_ok());
    }

    #[test]
    fn heavy_and_lite_sections() {
        let s = Kind::Lite.sections();
        assert_eq!((s[0], *s.last().unwrap(), s.len()), ((0.0, 0.8, 5.57), (4.0, 1.1, 4.17), 5));
        // the cut at 2.8 mm falls inside the straight middle of the Full opening
        assert_eq!(s[1], (1.6, 0.8, 5.57));
        let h = Kind::Heavy.sections();
        assert_eq!((h.len(), h[3], h[4], *h.last().unwrap()), (8, (2.4, 0.8, 5.57), (11.4, 0.8, 5.57), (13.8, 1.1, 4.17)));
        assert_eq!(Kind::Heavy.slot_heights(), vec![3.4, 10.4]);
        assert_eq!(Kind::Lite.slot_heights(), vec![1.8]);
    }

    #[test]
    fn shapes() {
        // an L: the back right 2x2 left out
        let l = o(json!({"leave_out": "3-3, 4-3, 3-4, 4-4"}));
        assert_eq!(l.node(2, 2), Node::Inner);
        assert_eq!((l.node(4, 2), l.node(2, 4)), (Node::Outer, Node::Outer));
        assert_eq!((l.node(3, 2), l.node(2, 3)), (Node::Edge(Side::Back), Node::Edge(Side::Right)));
        assert_eq!(l.node(4, 4), Node::None);
        let e = parse(&json!({"width": 2, "height": 2, "leave_out": "1-2, 2-1"})).unwrap_err();
        assert!(e.contains("only at a corner"), "{e}");
        let e = parse(&json!({"width": 3, "height": 1, "leave_out": "2-1"})).unwrap_err();
        assert!(e.contains("in pieces"), "{e}");
        assert!(parse(&json!({"width": 1, "height": 1, "leave_out": "1-1"})).unwrap_err().contains("no tile"));
    }

    #[test]
    fn holes_slots_and_corners() {
        let b = o(json!({"width": 4, "height": 4, "screw_holes": "Every 2nd node"}));
        assert_eq!(b.hole_nodes(), vec![(1, 1), (1, 3), (3, 1), (3, 3)]);
        let c = o(json!({"width": 4, "height": 3, "screw_holes": "Corners"}));
        assert_eq!(c.hole_nodes(), vec![(1, 1), (1, 2), (3, 1), (3, 2)]);
        // only where four tiles meet
        let l = o(json!({"leave_out": "3-3, 4-3, 3-4, 4-4", "screw_holes": "Every node"}));
        assert!(!l.hole_nodes().contains(&(2, 2)) && l.hole_nodes().contains(&(1, 3)));
        assert_eq!(l.hole_nodes().len(), 5);
        assert_eq!(b.slot_nodes().len(), 12);
        assert_eq!(o(json!({"connectors": "Left and right"})).slot_nodes().iter().filter(|s| s.2 == Side::Left).count(), 3);
        assert!(o(json!({"connectors": "None"})).slot_nodes().is_empty());
        assert_eq!(b.chamfer_nodes(), vec![(0, 0), (4, 0), (0, 4), (4, 4)]);
        // everywhere: the 9 inner nodes but the 4 holes, and no notch where there are slots
        assert_eq!(o(json!({"chamfers": "Everywhere", "screw_holes": "Every 2nd node"})).chamfer_nodes().len(), 4 + 5);
        assert_eq!(o(json!({"chamfers": "Everywhere", "connectors": "None"})).chamfer_nodes().len(), 4 + 9 + 12);
        assert!(o(json!({"chamfers": "None"})).chamfer_nodes().is_empty());
    }

    #[test]
    fn tools_are_built_once_and_copied() {
        let mut out = vec![];
        let names = tools_at(&mut out, &Frame(WORLD), "T", &[(1, 1), (3, 1), (1, 3)], |out, _| out.push(cmd("solid.box", json!({}))));
        // a 3x3 pattern; copies column by column: (1,2) (1,3) (2,1) (2,2) (2,3) (3,1) (3,2) (3,3)
        assert_eq!(names, vec!["T", "@T#:5", "@T#:1"]);
        assert_eq!(out[1]["params"]["count1"], 3);
        assert_eq!(out[1]["params"]["count2"], 3);
        assert_eq!(out[2]["params"]["bodies"].as_array().unwrap().len(), 6);
        // along Y only: one direction
        let mut out = vec![];
        assert_eq!(tools_at(&mut out, &Frame(WORLD), "T", &[(0, 1), (0, 2)], |_, _| {}), vec!["T", "@T#:0"]);
        assert_eq!(out[0]["params"]["dir1"], json!([0.0, 1.0, 0.0]));
    }

    #[test]
    fn slot_profile_is_closed() {
        let p = slot_profile();
        for (a, b) in p.iter().zip(p.iter().cycle().skip(1)) {
            let (e, s) = (a.last().unwrap(), b[0]);
            assert!((e[0] - s[0]).abs() < 1e-9 && (e[1] - s[1]).abs() < 1e-9, "{a:?} {b:?}");
        }
        let deepest = p.iter().flatten().map(|q| q[0]).fold(0.0, f64::max);
        assert!((deepest - SLOT_DEPTH).abs() < 1e-9);
    }

    #[test]
    fn biggest_boards_stay_within_the_call_limit() {
        for p in [json!({"width": 20, "height": 20, "screw_holes": "Every node", "chamfers": "Everywhere", "connectors": "None"}),
            json!({"width": 20, "height": 20, "board": "Heavy", "screw_holes": "Every node",
                "leave_out": "1-1, 2-1, 20-20, 19-20, 10-10, 10-11, 11-10"})] {
            let c = commands(&o(p));
            assert!(calls(&c) <= 256, "{}", calls(&c));
        }
    }
}
