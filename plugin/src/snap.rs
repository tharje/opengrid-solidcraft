//! The `snap` entry: openGrid snaps, the pieces that click into a board's openings and hold
//! what hangs on it. A bare snap is a base to model an accessory on; a mounting snap has a
//! countersunk screw hole, for screwing a Full board to the wall through it.
//!
//! The shape is openGrid's bare snap by David D (CC BY 4.0) with the dimensions of mitufy's
//! openGrid snap library (CC BY 4.0, `base_snap`): a 24.8 mm square with its corners cut, four
//! springy walls made by slits along the sides, a nub on each wall and a block in each corner
//! at the front. The front (z = thickness) is the face that ends flush with the board's face
//! and carries the accessory; the back goes into the board first.

use crate::board::{get_choice, Screw, SCREWS};
use crate::{cmd, r4};
use serde_json::{json, Map, Value};

pub const WIDTH: f64 = 24.8;
pub const FULL_T: f64 = 6.8;
pub const LITE_T: f64 = 3.4;
/// The corners are cut off this far along each side.
const CORNER: f64 = (2.7 + std::f64::consts::FRAC_1_SQRT_2) * std::f64::consts::SQRT_2;
/// The slits that make the springy walls: from the back up to 0.6 mm below the front, 0.6 wide,
/// 0.7 in from the side, as long as the side less 6.2 at each end; and a cut 0.4 high and 0.8
/// deep into the side, 0.8 below the front, that frees the wall from the front.
const SLIT_INSET: f64 = 6.2;
const SLIT_W: f64 = 0.6;
const SLIT_FROM_SIDE: f64 = 0.7;
const SLIT_BELOW_FRONT: f64 = 0.6;
const SIDE_CUT_H: f64 = 0.4;
const SIDE_CUT_DEPTH: f64 = 0.8;
const SIDE_CUT_BELOW_FRONT: f64 = 0.8;
/// A nub on each wall, 1.4 below the front: 0.4 out, 2 high (1.8 on a Lite snap), as wide as the
/// side less 7 at each end, narrowing by 2 at each end and sloping 35° up and down to its tip.
const NUB_BELOW_FRONT: f64 = 1.4;
const NUB_DEPTH: f64 = 0.4;
const NUB_INSET: f64 = 7.0;
const NUB_TAPER: f64 = 2.0;
const NUB_ANGLE_DEG: f64 = 35.0;
/// A block on each cut corner at the front: 1.5 high on the corner's face, 1.1 out, its ends
/// at 45° and its underside at 45°, its top flush with the front.
const CORNER_BLOCK_H: f64 = 1.5;
const CORNER_BLOCK_OUT: f64 = 1.1;
/// Grid spacing for several snaps.
const PITCH: f64 = 28.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Bare,
    Mounting,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub kind: Kind,
    pub lite: bool,
    pub screw: Screw,
    pub count: u32,
    pub origin: [f64; 2],
    pub name: String,
    /// Snaps on a picked face instead: how many along and across it, where they go, and the
    /// body they are joined to.
    pub on_face: Option<OnFace>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OnFace {
    pub grid: [u32; 2],
    /// Rigid row-major 3x4: from the snaps' own frame (front at z = 0, centred on the origin) to
    /// where they go, their backs standing out of the face.
    pub matrix: [f64; 12],
    pub join: Option<String>,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}

/// Snaps on a flat face with outward `normal`, whose outline passes through `points`: as many
/// as fit on the 28 mm grid (at least one), centred on it, their sides along the face's own
/// "up" (world Z, or world Y on a face that looks up or down).
pub fn place_on_face(normal: [f64; 3], points: &[[f64; 3]], thickness: f64) -> Result<([u32; 2], [f64; 12]), String> {
    if points.is_empty() || dot(normal, normal) < 0.5 {
        return Err("pick a flat face".into());
    }
    let n = unit(normal);
    let up = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let k = dot(up, n);
    let v = unit([up[0] - k * n[0], up[1] - k * n[1], up[2] - k * n[2]]);
    let u = cross(v, [-n[0], -n[1], -n[2]]);
    let span = |e: [f64; 3]| {
        let d: Vec<f64> = points.iter().map(|p| dot(*p, e)).collect();
        (d.iter().cloned().fold(f64::MAX, f64::min), d.iter().cloned().fold(f64::MIN, f64::max))
    };
    let ((u0, u1), (v0, v1)) = (span(u), span(v));
    let along = |len: f64| (((len - WIDTH) / PITCH + 1e-6).floor() as i64 + 1).max(1) as u32;
    let grid = [along(u1 - u0), along(v1 - v0)];
    let depth = dot(points[0], n);
    let (mu, mv) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
    let c: Vec<f64> = (0..3).map(|i| mu * u[i] + mv * v[i] + (depth + thickness) * n[i]).collect();
    // columns u, v, -n: the snaps' z runs into the face
    let m = [u[0], v[0], -n[0], c[0], u[1], v[1], -n[1], c[1], u[2], v[2], -n[2], c[2]];
    Ok((grid, m.map(r4)))
}

impl Options {
    pub fn thickness(&self) -> f64 {
        if self.lite { LITE_T } else { FULL_T }
    }
}

pub fn parse(params: &Value) -> Result<Options, String> {
    let empty = Map::new();
    let p = params.as_object().unwrap_or(&empty);
    let kind = match get_choice(p, "snap", "Bare")?.to_ascii_lowercase() {
        s if s.starts_with("bare") => Kind::Bare,
        s if s.starts_with("mount") => Kind::Mounting,
        _ => return Err("snap must be \"Bare\" or \"Mounting\"".into()),
    };
    let lite = match get_choice(p, "board", "Full")?.to_ascii_lowercase() {
        s if s.starts_with("full") || s.starts_with("heavy") => false,
        s if s.starts_with("lite") => true,
        _ => return Err("board must be \"Full\" or \"Lite\"".into()),
    };
    let screw_name = get_choice(p, "screw", SCREWS[0].0)?;
    let screw = SCREWS.iter().find(|(n, _)| n.eq_ignore_ascii_case(screw_name.trim())).map(|s| s.1)
        .ok_or(format!("screw must be one of {}", SCREWS.iter().map(|s| format!("\"{}\"", s.0)).collect::<Vec<_>>().join(", ")))?;
    let count = match p.get("count") {
        None | Some(Value::Null) => 1,
        Some(v) => v.as_f64().filter(|n| n.fract() == 0.0 && (1.0..=50.0).contains(n)).map(|n| n as u32)
            .ok_or("count must be a whole number from 1 to 50")?,
    };
    let num = |key: &str| match p.get(key) {
        None | Some(Value::Null) => Ok(0.0),
        Some(v) => v.as_f64().filter(|n| n.is_finite()).ok_or(format!("{key} must be a number (mm)")),
    };
    let on_face = match p.get("on_face") {
        Some(f) if f.is_object() => {
            let g = |i: usize| f["grid"][i].as_u64().filter(|&n| (1..=40).contains(&n)).map(|n| n as u32);
            let m: Vec<f64> = f["matrix"].as_array().into_iter().flatten().filter_map(|v| v.as_f64()).collect();
            match (g(0), g(1), <[f64; 12]>::try_from(m)) {
                (Some(a), Some(b), Ok(matrix)) => Some(OnFace { grid: [a, b], matrix, join: f["join"].as_str().map(String::from) }),
                _ => return Err("on_face must have grid and matrix".into()),
            }
        }
        _ => None,
    };
    let kind = if on_face.is_some() { Kind::Bare } else { kind };
    let name = match get_choice(p, "title", "")?.trim() {
        "" => format!("openGrid {}{}snap", if kind == Kind::Mounting { "mounting " } else { "" }, if lite { "Lite " } else { "" }),
        s if s.chars().count() > 60 => return Err("title is too long (at most 60 characters)".into()),
        s => s.to_string(),
    };
    let o = Options { kind, lite, screw, count, origin: [num("position_x")?, num("position_y")?], name, on_face };
    if kind == Kind::Mounting && screw.inset + (screw.head - screw.d) / 2.0 > o.thickness() - 0.5 {
        return Err("This screw's head needs a Full snap".into());
    }
    Ok(o)
}

/// Where the snaps are built: rigid row-major 3x4, from the snaps' own coordinates (front at
/// z = thickness) to the world's. The world's own for snaps on their own, a face's for snaps on it.
#[derive(Debug, Clone, Copy)]
struct Frame([f64; 12]);

impl Frame {
    fn dir(&self, d: [f64; 3]) -> Value {
        let m = &self.0;
        json!((0..3).map(|i| r4(m[4 * i] * d[0] + m[4 * i + 1] * d[1] + m[4 * i + 2] * d[2])).collect::<Vec<_>>())
    }

    fn point(&self, p: [f64; 3]) -> Value {
        let m = &self.0;
        json!((0..3).map(|i| r4(m[4 * i] * p[0] + m[4 * i + 1] * p[1] + m[4 * i + 2] * p[2] + m[4 * i + 3])).collect::<Vec<_>>())
    }

    /// A sketch whose plane passes through `origin` along `x` and `y` (the snaps' own coordinates).
    fn sketch(&self, out: &mut Vec<Value>, name: &str, origin: [f64; 3], x: [f64; 3], y: [f64; 3], items: Vec<Value>) {
        out.push(cmd("sketch.create", json!({"plane": {"origin": self.point(origin), "x_dir": self.dir(x), "y_dir": self.dir(y)}, "name": name})));
        out.extend(items);
        out.push(cmd("sketch.finish", json!({})));
    }

    /// A sketch across the snap at height `z`, drawn in the snaps' own x and y.
    fn flat(&self, out: &mut Vec<Value>, name: &str, z: f64, items: Vec<Value>) {
        self.sketch(out, name, [0.0, 0.0, z], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], items);
    }

    /// A sketch on an upright plane through `at`, its x along `along`, its y up the snap.
    fn upright(&self, out: &mut Vec<Value>, name: &str, at: [f64; 2], along: [f64; 2], items: Vec<Value>) {
        self.sketch(out, name, [at[0], at[1], 0.0], [along[0], along[1], 0.0], [0.0, 0.0, 1.0], items);
    }
}

const WORLD: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn rect(u0: f64, v0: f64, u1: f64, v1: f64) -> Value {
    cmd("sketch.line", json!({"points": [[r4(u0), r4(v0)], [r4(u1), r4(v0)], [r4(u1), r4(v1)], [r4(u0), r4(v1)]], "closed": true}))
}

pub fn commands(o: &Options) -> Vec<Value> {
    let mut out = vec![];
    let b = o.name.as_str();
    let n = |s: &str| format!("{b} {s}");
    let t = o.thickness();
    let h = WIDTH / 2.0;
    // on a face: the first snap at the corner of a grid centred on the origin
    let origin = match &o.on_face {
        Some(f) => [-((f.grid[0] - 1) as f64) * PITCH / 2.0 - h, -((f.grid[1] - 1) as f64) * PITCH / 2.0 - h],
        None => o.origin,
    };
    let [cx, cy] = [origin[0] + h, origin[1] + h];
    let f = Frame(o.on_face.as_ref().map_or(WORLD, |f| f.matrix));
    let at = |x: f64, y: f64| json!([r4(cx + x), r4(cy + y)]);

    // the body: a square with its corners cut
    let k = CORNER;
    let outline = [(-h + k, -h), (h - k, -h), (h, -h + k), (h, h - k), (h - k, h), (-h + k, h), (-h, h - k), (-h, -h + k)];
    f.flat(&mut out, &n("Outline"), 0.0, vec![cmd("sketch.line", json!({"points": outline.iter().map(|&(x, y)| at(x, y)).collect::<Vec<_>>(), "closed": true}))]);
    out.push(cmd("solid.extrude", json!({"sketch": n("Outline"), "distance": t, "operation": "new", "body_name": b})));

    // the slits up from the back, one along each side
    let half_len = h - SLIT_INSET - SLIT_W / 2.0;
    let mid = h - SLIT_FROM_SIDE - SLIT_W / 2.0;
    let slits: Vec<Value> = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].iter().map(|&(ax, ay): &(f64, f64)| {
        let (px, py) = (ax * mid, ay * mid);
        let (dx, dy) = (ay.abs() * half_len, ax.abs() * half_len);
        cmd("sketch.slot.center_to_center", json!({"p0": at(px - dx, py - dy), "p1": at(px + dx, py + dy), "width": SLIT_W}))
    }).collect();
    f.flat(&mut out, &n("Slits"), 0.0, slits);
    out.push(cmd("solid.extrude", json!({"sketch": n("Slits"), "distance": r4(t - SLIT_BELOW_FRONT), "operation": "cut", "targets": [b]})));
    // the cuts into the sides that free the walls from the front
    let l = h - SLIT_INSET;
    let cuts = vec![
        cmd("sketch.line", json!({"points": [at(-l, -h - 1.0), at(l, -h - 1.0), at(l, -h + SIDE_CUT_DEPTH), at(-l, -h + SIDE_CUT_DEPTH)], "closed": true})),
        cmd("sketch.line", json!({"points": [at(-l, h - SIDE_CUT_DEPTH), at(l, h - SIDE_CUT_DEPTH), at(l, h + 1.0), at(-l, h + 1.0)], "closed": true})),
        cmd("sketch.line", json!({"points": [at(-h - 1.0, -l), at(-h + SIDE_CUT_DEPTH, -l), at(-h + SIDE_CUT_DEPTH, l), at(-h - 1.0, l)], "closed": true})),
        cmd("sketch.line", json!({"points": [at(h - SIDE_CUT_DEPTH, -l), at(h + 1.0, -l), at(h + 1.0, l), at(h - SIDE_CUT_DEPTH, l)], "closed": true})),
    ];
    f.flat(&mut out, &n("Side cuts"), t - SIDE_CUT_BELOW_FRONT - SIDE_CUT_H, cuts);
    out.push(cmd("solid.extrude", json!({"sketch": n("Side cuts"), "distance": SIDE_CUT_H, "operation": "cut", "targets": [b]})));

    // one nub, on the +X side, and one corner block, on the +X+Y corner: copied round the snap
    let nub_h = if o.lite { 1.8 } else { 2.0 };
    let nub_top = t - NUB_BELOW_FRONT;
    let nub_w = WIDTH / 2.0 - NUB_INSET;
    let slope = NUB_DEPTH / NUB_ANGLE_DEG.to_radians().tan();
    let nub = n("Nub");
    f.upright(&mut out, &n("Nub base"), [cx + h, cy], [0.0, 1.0], vec![rect(-nub_w, nub_top - nub_h, nub_w, nub_top)]);
    f.upright(&mut out, &n("Nub tip"), [cx + h + NUB_DEPTH, cy], [0.0, 1.0],
        vec![rect(-nub_w + NUB_TAPER, nub_top - nub_h + slope, nub_w - NUB_TAPER, nub_top - slope)]);
    out.push(cmd("solid.loft", json!({"sections": [{"sketch": n("Nub base")}, {"sketch": n("Nub tip")}], "operation": "new", "body_name": nub})));
    let s2 = std::f64::consts::FRAC_1_SQRT_2;
    let face_mid = h - k / 2.0;
    let face_len = k * std::f64::consts::SQRT_2 / 2.0;
    let block = n("Corner block");
    let along = [s2, -s2];
    f.upright(&mut out, &n("Corner block base"), [cx + face_mid, cy + face_mid], along,
        vec![rect(-face_len, t - CORNER_BLOCK_H, face_len, t)]);
    let o2 = CORNER_BLOCK_OUT * s2;
    f.upright(&mut out, &n("Corner block tip"), [cx + face_mid + o2, cy + face_mid + o2], along,
        vec![rect(-face_len + CORNER_BLOCK_OUT, t - CORNER_BLOCK_H + CORNER_BLOCK_OUT, face_len - CORNER_BLOCK_OUT, t)]);
    out.push(cmd("solid.loft", json!({"sections": [{"sketch": n("Corner block base")}, {"sketch": n("Corner block tip")}], "operation": "new", "body_name": block})));
    out.push(cmd("solid.pattern.circular", json!({"bodies": [nub, block], "axis": {"origin": f.point([cx, cy, 0.0]), "dir": f.dir([0.0, 0.0, 1.0])},
        "count": 4, "save": "round"})));
    out.push(cmd("solid.combine", json!({"target": b, "tools": [nub, block, "@round:*"], "operation": "join"})));

    if o.kind == Kind::Mounting {
        let s = o.screw;
        let hole = n("Screw hole");
        let c = [r4(cx), r4(cy)];
        out.push(cmd("solid.cylinder", json!({"diameter": s.head, "height": s.inset, "base": [c[0], c[1], r4(t - s.inset)], "operation": "new", "body_name": hole})));
        out.push(cmd("solid.cone", json!({"diameter": s.head, "top_diameter": s.d, "height": -r4((s.head - s.d) / 2.0),
            "base": [c[0], c[1], r4(t - s.inset)], "operation": "join", "targets": [hole]})));
        out.push(cmd("solid.cylinder", json!({"diameter": s.d, "height": t, "base": [c[0], c[1], 0.0], "operation": "join", "targets": [hole]})));
        out.push(cmd("solid.combine", json!({"target": b, "tools": [hole], "operation": "cut"})));
    }

    if let Some(face) = &o.on_face {
        let mut all = vec![json!(b)];
        if face.grid[0] * face.grid[1] > 1 {
            let mut p = json!({"bodies": [b], "save": "snaps"});
            let dirs: Vec<([f64; 3], u32)> = [([1.0, 0.0, 0.0], face.grid[0]), ([0.0, 1.0, 0.0], face.grid[1])].into_iter().filter(|d| d.1 > 1).collect();
            for (i, (d, count)) in dirs.iter().enumerate() {
                let k = i + 1;
                p[format!("dir{k}")] = f.dir(*d);
                p[format!("count{k}")] = json!(count);
                p[format!("spacing{k}")] = json!(PITCH);
            }
            out.push(cmd("solid.pattern.rectangular", p));
            all.push(json!("@snaps:*"));
        }
        if let Some(target) = &face.join {
            out.push(cmd("solid.combine", json!({"target": target, "tools": all, "operation": "join"})));
        }
        return out;
    }
    if o.count > 1 {
        let cols = o.count.min(10);
        let rows = o.count.div_ceil(10);
        let mut p = json!({"bodies": [b], "dir1": [1, 0, 0], "count1": cols, "spacing1": PITCH, "save": "snaps"});
        if rows > 1 {
            p["dir2"] = json!([0, 1, 0]);
            p["count2"] = json!(rows);
            p["spacing2"] = json!(PITCH);
        }
        out.push(cmd("solid.pattern.rectangular", p));
        let extra = cols * rows - o.count;
        if extra > 0 {
            let gone: Vec<String> = (cols - extra..cols).map(|c| format!("@snaps:{}", c * rows + rows - 1 - 1)).collect();
            out.push(cmd("solid.remove", json!({"bodies": gone})));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_limits() {
        assert_eq!(parse(&json!({})).unwrap().name, "openGrid snap");
        assert_eq!(parse(&json!({"snap": "Mounting", "board": "Lite", "screw": "3 mm wood screw"})).unwrap().name, "openGrid mounting Lite snap");
        assert!(parse(&json!({"snap": "Mounting", "board": "Lite", "screw": "M4 countersunk"})).is_err());
        assert!(parse(&json!({"snap": "Hook"})).is_err());
        assert!((CORNER - 4.8184).abs() < 1e-4);
    }

    #[test]
    fn snaps_on_a_face() {
        // the back of a 100 x 60 x 40 box at x = 0, looking towards -X
        let pts = [[0.0, 0.0, 0.0], [0.0, 60.0, 0.0], [0.0, 60.0, 40.0], [0.0, 0.0, 40.0]];
        let (grid, m) = place_on_face([-1.0, 0.0, 0.0], &pts, FULL_T).unwrap();
        // 60 mm takes two snaps, 40 mm one
        assert_eq!(grid, [2, 1]);
        // the snaps' z (into the board) runs to +X, into the box; their backs stand out to -X
        assert_eq!([m[2], m[6], m[10]], [1.0, 0.0, 0.0]);
        assert_eq!([m[3], m[7], m[11]], [-6.8, 30.0, 20.0]);
        // up stays up
        assert_eq!([m[1], m[5], m[9]], [0.0, 0.0, 1.0]);
        let (grid, _) = place_on_face([0.0, 0.0, -1.0], &[[0.0, 0.0, 0.0], [20.0, 10.0, 0.0]], FULL_T).unwrap();
        assert_eq!(grid, [1, 1]);
        let o = parse(&json!({"snap": "Mounting", "on_face": {"grid": [2, 1], "matrix": m, "join": "Box"}})).unwrap();
        assert_eq!(o.kind, Kind::Bare);
        let c = commands(&o);
        // drawn where they go: the outline's sketch in the face's frame, its normal into the box
        assert_eq!(c[0]["params"]["plane"], json!({"origin": [-6.8, 30.0, 20.0], "x_dir": [0.0, 1.0, 0.0], "y_dir": [0.0, 0.0, 1.0]}));
        let pat = c.iter().find(|v| v["command"] == "solid.pattern.rectangular").unwrap();
        assert_eq!((pat["params"]["dir1"].clone(), pat["params"]["count1"].as_u64()), (json!([0.0, 1.0, 0.0]), Some(2)));
        assert_eq!(c.last().unwrap()["params"]["tools"], json!(["openGrid snap", "@snaps:*"]));
        assert_eq!(c.last().unwrap()["params"]["target"], "Box");
        let first = &c[1]["params"]["points"][0];
        assert_eq!(first, &json!([-21.5816, -12.4]));
    }

    #[test]
    fn rows_of_snaps() {
        let c = commands(&parse(&json!({"count": 12})).unwrap());
        let gone = &c.last().unwrap()["params"]["bodies"];
        // 10 x 2 copies column by column; the last row's columns 3..10 go
        assert_eq!(gone.as_array().unwrap().len(), 8);
        assert_eq!(gone[0], "@snaps:4");
    }
}
