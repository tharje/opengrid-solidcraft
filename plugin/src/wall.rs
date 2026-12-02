//! The `wall` entry: a wall or desk area filled with openGrid, split into boards that fit the
//! printer. The boards have connector slots only where they meet, and only the wall's own
//! corners are cut off. The connectors that join them can be made with them.

use crate::board::{self, get_b, get_choice, get_origin, Options, TILE};
use crate::connector;
use serde_json::{json, Map, Value};

/// Space between the boards as they are laid out (mm).
pub const GAP: f64 = 5.0;
/// The largest wall, along each side (mm).
pub const MAX_WALL: f64 = 5000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    /// Tiles in each column of boards, from the left, and in each row, from the front.
    pub cols: Vec<u32>,
    pub rows: Vec<u32>,
    /// The settings every board shares: kind, screw holes, cut corners, solid back.
    pub base: Options,
    pub connectors: bool,
    pub clearance: f64,
    pub origin: [f64; 2],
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

pub fn parse(params: &Value) -> Result<Wall, String> {
    let empty = Map::new();
    let p = params.as_object().unwrap_or(&empty);
    let (w, h) = (mm(p, "wall_width", 560.0, TILE, MAX_WALL)?, mm(p, "wall_height", 280.0, TILE, MAX_WALL)?);
    let most = mm(p, "max_board", 252.0, TILE, 1000.0)?;
    // a hair under a whole tile still counts as one: 279.99 mm is 10 tiles
    let tiles = |v: f64| ((v + 1e-6) / TILE).floor() as u32;
    let most = tiles(most).min(board::MAX_SIDE);
    // the board settings, with each board's size and sides set below
    let mut b = params.clone();
    if let Some(m) = b.as_object_mut() {
        for k in ["width", "height", "leave_out", "connectors", "title", "position_x", "position_y"] {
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
    Ok(Wall { cols: split(tiles(w), most), rows: split(tiles(h), most), base, connectors: get_b(p, "make_connectors", true)?,
        clearance, origin: get_origin(p)?, name })
}

impl Wall {
    pub fn tiles(&self) -> [u32; 2] {
        [self.cols.iter().sum(), self.rows.iter().sum()]
    }

    /// How many connectors join the boards: one for each slot pair along the seams.
    pub fn connector_count(&self) -> u32 {
        let (nc, nr) = (self.cols.len() as u32, self.rows.len() as u32);
        (nc - 1) * self.rows.iter().map(|r| r - 1).sum::<u32>() + (nr - 1) * self.cols.iter().map(|c| c - 1).sum::<u32>()
    }

    /// Each board, laid out where it goes on the wall with `GAP` between them.
    pub fn boards(&self) -> Vec<Options> {
        let (nc, nr) = (self.cols.len(), self.rows.len());
        let mut v = vec![];
        for r in 0..nr {
            for c in 0..nc {
                let (nx, ny) = (self.cols[c], self.rows[r]);
                let x = self.origin[0] + self.cols[..c].iter().sum::<u32>() as f64 * TILE + c as f64 * GAP;
                let y = self.origin[1] + self.rows[..r].iter().sum::<u32>() as f64 * TILE + r as f64 * GAP;
                // front, back, left, right: a slot where another board is
                let slots = [r > 0, r + 1 < nr, c > 0, c + 1 < nc];
                let corners = [((0, 0), c == 0 && r == 0), ((nx as i64, 0), c + 1 == nc && r == 0),
                    ((0, ny as i64), c == 0 && r + 1 == nr), ((nx as i64, ny as i64), c + 1 == nc && r + 1 == nr)];
                v.push(Options { nx, ny, slots, keep_corners: corners.iter().filter(|k| !k.1).map(|k| k.0).collect(),
                    origin: [x, y], name: format!("{} {}-{}", self.name, c + 1, r + 1), leave_out: vec![], ..self.base.clone() });
            }
        }
        v
    }

    /// What the form says under the wall's height: the tiles, the boards and the connectors.
    pub fn summary(&self) -> String {
        let [nx, ny] = self.tiles();
        let n = self.connector_count();
        format!("{nx} x {ny} tiles ({} x {} mm) in {} x {} boards, {n} connector{}", nx * 28, ny * 28,
            self.cols.len(), self.rows.len(), if n == 1 { "" } else { "s" })
    }
}

pub fn commands(w: &Wall) -> Vec<Value> {
    let mut out: Vec<Value> = w.boards().iter().flat_map(board::commands).collect();
    let n = w.connector_count();
    if w.connectors && n > 0 {
        // in rows in front of the wall
        let c = connector::Options { count: n, clearance: w.clearance, origin: [w.origin[0], w.origin[1] - 2.0 * GAP - connector::depth(n)],
            name: format!("{} connectors", w.name) };
        out.extend(connector::commands(&c));
    }
    out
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
        assert_eq!(w.summary(), "35 x 17 tiles (980 x 476 mm) in 4 x 2 boards, 76 connectors");
        let b = w.boards();
        assert_eq!(b.len(), 8);
        assert_eq!((b[0].name.as_str(), b[0].slots), ("openGrid wall 1-1", [false, true, false, true]));
        assert_eq!(b[5].slots, [true, false, true, true]);
        assert_eq!(b[1].origin, [9.0 * 28.0 + GAP, 0.0]);
        // only the wall's own corners are cut
        assert_eq!(b[0].chamfer_nodes(), vec![(0, 0)]);
        assert_eq!(b[7].chamfer_nodes(), vec![(8, 8)]);
        assert!(b[1].chamfer_nodes().is_empty());
        assert!(b[0].slot_nodes().iter().all(|s| s.2 == Side::Back || s.2 == Side::Right));
        let c = commands(&w);
        assert!(c.iter().any(|v| v["params"]["body_name"] == "openGrid wall connectors"));
    }

    #[test]
    fn one_board_has_no_connectors() {
        let w = parse(&json!({"wall_width": 200, "wall_height": 100, "board": "Lite", "screw_holes": "Every 2nd node"})).unwrap();
        assert_eq!(w.connector_count(), 0);
        assert_eq!(w.boards()[0].slots, [false; 4]);
        assert!(!commands(&w).iter().any(|v| v["params"]["body_name"].as_str().is_some_and(|n| n.contains("connector"))));
        assert!(parse(&json!({"wall_width": 10})).is_err());
        assert!(parse(&json!({"board": "Full", "solid_back": true})).is_err());
    }
}
