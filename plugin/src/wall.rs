//! The `wall` entry: a wall or desk area filled with openGrid, split into boards that fit the
//! printer. The boards have connector slots only where they meet, and only the wall's own
//! corners are cut off. The connectors that join them can be made with them.
//!
//! The area is a width and height, or a flat face picked on a model, as Gridfinity's drawer
//! baseplate fills a drawer's floor: the boards lie on the face, together, centred on it, and the
//! tiles that don't fit on a face that isn't a rectangle are left out.

use crate::board::{self, get_b, get_choice, get_origin, Node, Options, TILE};
use crate::{connector, WORLD};
use serde_json::{json, Map, Value};

/// Space between the boards as they are laid out (mm); none on a face, where they go together.
pub const GAP: f64 = 5.0;
/// The largest wall, along each side (mm).
pub const MAX_WALL: f64 = 5000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    /// Tiles in each column of boards, from the left, and in each row, from the front.
    pub cols: Vec<u32>,
    pub rows: Vec<u32>,
    /// The whole wall as one board: its tiles, and those left out where a face has no room.
    pub whole: Options,
    /// The settings every board shares: kind, screw holes, cut corners, solid back.
    pub base: Options,
    pub connectors: bool,
    pub clearance: f64,
    pub origin: [f64; 2],
    /// Space between boards: GAP, or none on a face.
    pub gap: f64,
    pub frame: [f64; 12],
    pub name: String,
}

/// `n` tiles in pieces of at most `most`, as even as can be: the bigger ones first.
pub fn split(n: u32, most: u32) -> Vec<u32> {
    let k = n.div_ceil(most.max(1));
    (0..k).map(|i| n / k + u32::from(i < n % k)).collect()
}

fn mm(p: &Map<String, Value>, key: &str, default: f64, lo: f64, hi: f64) -> Result<f64, String> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_f64().filter(|n| (lo..=hi).contains(n)).ok_or(format!("{key} must be from {lo} to {hi} mm")),
    }
}

/// Whether point `p` is inside the outline (segments, holes included: even-odd).
fn inside(p: [f64; 2], outline: &[[[f64; 2]; 2]]) -> bool {
    let mut odd = false;
    for [a, b] in outline {
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            odd = !odd;
        }
    }
    odd
}

/// Whether segment `a`-`b` passes through the open rectangle `lo`-`hi`.
fn crosses(a: [f64; 2], b: [f64; 2], lo: [f64; 2], hi: [f64; 2]) -> bool {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let d = [b[0] - a[0], b[1] - a[1]];
    for k in 0..2 {
        if d[k].abs() < 1e-12 {
            if a[k] <= lo[k] || a[k] >= hi[k] {
                return false;
            }
        } else {
            let (mut u, mut v) = ((lo[k] - a[k]) / d[k], (hi[k] - a[k]) / d[k]);
            if u > v {
                std::mem::swap(&mut u, &mut v);
            }
            t0 = t0.max(u);
            t1 = t1.min(v);
        }
    }
    t0 < t1
}

/// The tiles, as [column, row] from 1, that don't lie wholly on the face's outline.
pub fn tiles_off(nx: u32, ny: u32, origin: [f64; 2], outline: &[[[f64; 2]; 2]]) -> Vec<[u32; 2]> {
    const E: f64 = 0.01;
    let mut v = vec![];
    for r in 0..ny {
        for c in 0..nx {
            let lo = [origin[0] + c as f64 * TILE, origin[1] + r as f64 * TILE];
            let hi = [lo[0] + TILE, lo[1] + TILE];
            let on = inside([lo[0] + TILE / 2.0, lo[1] + TILE / 2.0], outline)
                && !outline.iter().any(|[a, b]| crosses(*a, *b, [lo[0] + E, lo[1] + E], [hi[0] - E, hi[1] - E]));
            if !on {
                v.push([c + 1, r + 1]);
            }
        }
    }
    v
}

pub fn parse(params: &Value) -> Result<Wall, String> {
    let empty = Map::new();
    let p = params.as_object().unwrap_or(&empty);
    // a picked face: its size and outline in its own frame, worked out by the plugin's host side
    let face = p.get("on_face").filter(|f| f.is_object());
    let (w, h) = match face {
        Some(f) => (f["size"][0].as_f64().ok_or("on_face needs size")?, f["size"][1].as_f64().ok_or("on_face needs size")?),
        None => (mm(p, "wall_width", 560.0, TILE, MAX_WALL)?, mm(p, "wall_height", 280.0, TILE, MAX_WALL)?),
    };
    let most = mm(p, "max_board", 252.0, TILE, 1000.0)?;
    // a hair under a whole tile still counts as one: 279.99 mm is 10 tiles
    let tiles = |v: f64| ((v + 1e-6) / TILE).floor() as u32;
    let (nx, ny) = (tiles(w), tiles(h));
    if nx == 0 || ny == 0 {
        return Err(format!("The face is {} x {} mm: a tile needs 28 x 28", crate::r4(w), crate::r4(h)));
    }
    let most = tiles(most).min(board::MAX_SIDE);
    // the board settings, with each board's size and sides set below
    let mut b = params.clone();
    if let Some(m) = b.as_object_mut() {
        for k in ["width", "height", "leave_out", "connectors", "title", "position_x", "position_y", "on_face", "face"] {
            m.remove(k);
        }
    }
    let base = board::parse(&b)?;
    let name = match get_choice(p, "title", "")?.trim() {
        "" => "openGrid wall".to_string(),
        s if s.chars().count() > 50 => return Err("title is too long (at most 50 characters)".into()),
        s => s.to_string(),
    };
    let clearance = connector::parse(&json!({"clearance": p.get("clearance").cloned().unwrap_or(Value::Null)}))?.clearance;
    let (origin, gap, frame, off) = match face {
        Some(f) => {
            let m: Vec<f64> = f["matrix"].as_array().into_iter().flatten().filter_map(|v| v.as_f64()).collect();
            let frame = <[f64; 12]>::try_from(m).map_err(|_| "on_face needs a matrix")?;
            let outline: Vec<[[f64; 2]; 2]> = f["outline"].as_array().into_iter().flatten().filter_map(|s| {
                let pt = |k: usize| Some([s[k][0].as_f64()?, s[k][1].as_f64()?]);
                Some([pt(0)?, pt(1)?])
            }).collect();
            // centred on the face, what is left over shared out on both sides
            let origin = [(w - nx as f64 * TILE) / 2.0, (h - ny as f64 * TILE) / 2.0];
            let off = if outline.is_empty() { vec![] } else { tiles_off(nx, ny, origin, &outline) };
            (origin, 0.0, frame, off)
        }
        None => (get_origin(p)?, GAP, WORLD, vec![]),
    };
    if off.len() as u32 == nx * ny {
        return Err("No whole tile fits on the face".into());
    }
    let whole = Options { nx, ny, leave_out: off, ..base.clone() };
    Ok(Wall { cols: split(nx, most), rows: split(ny, most), whole, base, connectors: get_b(p, "make_connectors", true)?,
        clearance, origin, gap, frame, name })
}

impl Wall {
    pub fn tiles(&self) -> [u32; 2] {
        [self.cols.iter().sum(), self.rows.iter().sum()]
    }

    /// Each board, laid out where it goes on the wall, `gap` between them: its tiles left out
    /// where the face has no room, slots only where it meets another board, and only the wall's
    /// own corners cut. A board with no tile left isn't made.
    pub fn boards(&self) -> Result<Vec<Options>, String> {
        let (nc, nr) = (self.cols.len(), self.rows.len());
        let mut v = vec![];
        for r in 0..nr {
            for c in 0..nc {
                let (nx, ny) = (self.cols[c], self.rows[r]);
                let (c0, r0) = (self.cols[..c].iter().sum::<u32>(), self.rows[..r].iter().sum::<u32>());
                let x = self.origin[0] + c0 as f64 * TILE + c as f64 * self.gap;
                let y = self.origin[1] + r0 as f64 * TILE + r as f64 * self.gap;
                let leave_out: Vec<[u32; 2]> = self.whole.leave_out.iter().filter(|t| t[0] > c0 && t[0] <= c0 + nx && t[1] > r0 && t[1] <= r0 + ny)
                    .map(|t| [t[0] - c0, t[1] - r0]).collect();
                if leave_out.len() as u32 == nx * ny {
                    continue;
                }
                let mut o = Options { nx, ny, slots: [true; 4], leave_out, origin: [x, y], frame: self.frame,
                    name: format!("{} {}-{}", self.name, c + 1, r + 1), ..self.base.clone() };
                // what each of its nodes is on the whole wall
                let whole = |i: i64, j: i64| self.whole.node(i + c0 as i64, j + r0 as i64);
                let nodes: Vec<(i64, i64)> = (0..=ny as i64).flat_map(|j| (0..=nx as i64).map(move |i| (i, j))).collect();
                o.keep_corners = nodes.iter().filter(|&&(i, j)| o.node(i, j) == Node::Outer && whole(i, j) != Node::Outer).cloned().collect();
                o.no_slots = nodes.iter().filter(|&&(i, j)| matches!(o.node(i, j), Node::Edge(_)) && whole(i, j) != Node::Full).cloned().collect();
                board::check(&o).map_err(|e| format!("Board {}-{}: {}. Try another Largest board", c + 1, r + 1,
                    e.trim_start_matches("leave_out").trim_start_matches(": ")))?;
                v.push(o);
            }
        }
        Ok(v)
    }

    /// How many connectors join the boards: one for each slot pair along the seams.
    pub fn connector_count(&self) -> u32 {
        self.boards().map_or(0, |b| b.iter().map(|o| o.slot_nodes().len() as u32).sum::<u32>() / 2)
    }

    /// What the form says under the wall's height: the tiles, the boards and the connectors.
    pub fn summary(&self) -> String {
        let [nx, ny] = self.tiles();
        let boards = match self.boards() {
            Ok(b) => b.len(),
            Err(e) => return e,
        };
        let n = self.connector_count();
        let off = self.whole.leave_out.len();
        format!("{nx} x {ny} tiles ({} x {} mm){} in {boards} board{}, {n} connector{}", nx * 28, ny * 28,
            if off > 0 { format!(", {off} left out") } else { String::new() },
            if boards == 1 { "" } else { "s" }, if n == 1 { "" } else { "s" })
    }
}

pub fn commands(w: &Wall) -> Result<Vec<Value>, String> {
    let mut out: Vec<Value> = w.boards()?.iter().flat_map(board::commands).collect();
    let n = w.connector_count();
    if w.connectors && n > 0 {
        // in rows in front of the wall (on a face: below it, on the face's plane)
        let c = connector::Options { count: n, clearance: w.clearance, origin: [w.origin[0], w.origin[1] - 2.0 * GAP - connector::depth(n)],
            frame: w.frame, name: format!("{} connectors", w.name) };
        out.extend(connector::commands(&c));
    }
    Ok(out)
}

pub fn dialog(values: &Value) -> Value {
    json!({"wall_height": {"hint": parse(values).map_or_else(|e| e, |w| w.summary())}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Side;

    #[test]
    fn even_pieces() {
        assert_eq!(split(20, 9), vec![7, 7, 6]);
        assert_eq!(split(9, 9), vec![9]);
        assert_eq!(split(10, 9), vec![5, 5]);
        assert_eq!(split(1, 9), vec![1]);
    }

    #[test]
    fn a_wall_of_boards() {
        let w = parse(&json!({"wall_width": 1000, "wall_height": 500, "max_board": 256})).unwrap();
        assert_eq!((w.cols.clone(), w.rows.clone()), (vec![9, 9, 9, 8], vec![9, 8]));
        assert_eq!(w.tiles(), [35, 17]);
        // 3 upright seams of 8 + 7 slots, 1 level one of 8 + 8 + 8 + 7
        assert_eq!(w.connector_count(), 3 * 15 + 31);
        assert_eq!(w.summary(), "35 x 17 tiles (980 x 476 mm) in 8 boards, 76 connectors");
        let b = w.boards().unwrap();
        assert_eq!(b.len(), 8);
        assert_eq!(b[0].name.as_str(), "openGrid wall 1-1");
        let sides = |o: &Options| { let mut v: Vec<Side> = o.slot_nodes().iter().map(|s| s.2).collect(); v.dedup(); v.sort_by_key(|s| *s as u8); v.dedup(); v };
        assert_eq!(sides(&b[5]), vec![Side::Front, Side::Left, Side::Right]);
        assert_eq!(b[1].origin, [9.0 * 28.0 + GAP, 0.0]);
        // only the wall's own corners are cut
        assert_eq!(b[0].chamfer_nodes(), vec![(0, 0)]);
        assert_eq!(b[7].chamfer_nodes(), vec![(8, 8)]);
        assert!(b[1].chamfer_nodes().is_empty());
        assert!(b[0].slot_nodes().iter().all(|s| s.2 == Side::Back || s.2 == Side::Right));
        let c = commands(&w).unwrap();
        assert!(c.iter().any(|v| v["params"]["body_name"] == "openGrid wall connectors"));
    }

    /// A picked face, 300 x 150 mm, as the host side hands it over: its frame, size and outline.
    fn face(outline: Value) -> Value {
        json!({"matrix": [1, 0, 0, 10, 0, 1, 0, 20, 0, 0, 1, 5], "size": [300, 150], "outline": outline})
    }

    #[test]
    fn a_face_filled() {
        let rect = json!([[[0, 0], [300, 0]], [[300, 0], [300, 150]], [[300, 150], [0, 150]], [[0, 150], [0, 0]]]);
        let w = parse(&json!({"on_face": face(rect), "max_board": 140})).unwrap();
        // 10 x 5 tiles, centred: 10 mm over across, 5 mm up
        assert_eq!((w.tiles(), w.origin, w.gap), ([10, 5], [10.0, 5.0], 0.0));
        let b = w.boards().unwrap();
        assert_eq!((b.len(), b[1].origin, b[1].frame[3]), (2, [150.0, 5.0], 10.0));
        assert_eq!(w.connector_count(), 4);
        // an L: the top right 100 x 75 mm is not on the face
        let l = json!([[[0, 0], [300, 0]], [[300, 0], [300, 75]], [[300, 75], [200, 75]], [[200, 75], [200, 150]],
            [[200, 150], [0, 150]], [[0, 150], [0, 0]]]);
        let w = parse(&json!({"on_face": face(l), "max_board": 140})).unwrap();
        // tiles 7..10 in rows 3..5 reach past x = 200 or y = 75
        assert!(w.whole.leave_out.contains(&[7, 3]) && w.whole.leave_out.contains(&[10, 5]) && !w.whole.leave_out.contains(&[6, 5]));
        assert_eq!(w.whole.leave_out.len(), 12);
        assert!(w.summary().contains("12 left out"), "{}", w.summary());
        let b = w.boards().unwrap();
        // the inner corner of the L is no corner of the wall, and the L's own corners are cut
        assert!(b[1].chamfer_nodes().contains(&(5, 2)));
        assert!(!b[0].chamfer_nodes().contains(&(5, 0)));
        // a hole in the face: the tiles over it go
        let hole = json!([[[0, 0], [300, 0]], [[300, 0], [300, 150]], [[300, 150], [0, 150]], [[0, 150], [0, 0]],
            [[140, 60], [160, 60]], [[160, 60], [160, 80]], [[160, 80], [140, 80]], [[140, 80], [140, 60]]]);
        let w = parse(&json!({"on_face": face(hole), "max_board": 300})).unwrap();
        assert_eq!(w.whole.leave_out, vec![[5, 2], [6, 2], [5, 3], [6, 3]]);
        assert!(parse(&json!({"on_face": {"matrix": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0], "size": [20, 100], "outline": []}})).is_err());
    }

    #[test]
    fn one_board_has_no_connectors() {
        let w = parse(&json!({"wall_width": 200, "wall_height": 100, "board": "Lite", "screw_holes": "Every 2nd node"})).unwrap();
        assert_eq!(w.connector_count(), 0);
        assert!(w.boards().unwrap()[0].slot_nodes().is_empty());
        assert!(!commands(&w).unwrap().iter().any(|v| v["params"]["body_name"].as_str().is_some_and(|n| n.contains("connector"))));
        assert!(parse(&json!({"wall_width": 10})).is_err());
        assert!(parse(&json!({"board": "Full", "solid_back": true})).is_err());
    }
}
