//! The `connector` entry: the small pegs that join two boards edge to edge. Each half is the
//! connector slot of `board::slot_profile` made smaller by the clearance: a round head, and a
//! waist where the two halves meet that is narrower than the head, so the peg clicks past the
//! slot's neck and holds.

use crate::{cmd, r4, Frame, WORLD};
use serde_json::{json, Map, Value};

/// The slot the peg goes in (see `board::slot_profile`): head radius, how far in its centre
/// is, the circle that shapes its neck and the fillet where the neck meets the head.
const R: f64 = 2.6;
const SEP: f64 = 2.5;
const SHOULDER: f64 = 0.5;
const SHOULDER_Y: f64 = R - SHOULDER;
/// A peg is this much thinner than the slot (2.4 mm), so it slides in.
pub const PEG_T: f64 = 2.0;
/// Pegs per row when several are made, and their spacing (mm).
const PER_ROW: u32 = 10;
const GAP: f64 = 4.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub count: u32,
    /// How much smaller than the slot the peg is on every side (mm).
    pub clearance: f64,
    pub origin: [f64; 2],
    /// Where they are built (see `Frame`).
    pub frame: [f64; 12],
    pub name: String,
}

pub fn parse(params: &Value) -> Result<Options, String> {
    let empty = Map::new();
    let p = params.as_object().unwrap_or(&empty);
    let count = match p.get("count") {
        None | Some(Value::Null) => 4,
        Some(v) => v.as_f64().filter(|n| n.fract() == 0.0 && (1.0..=100.0).contains(n)).map(|n| n as u32)
            .ok_or("count must be a whole number from 1 to 100")?,
    };
    let clearance = match p.get("clearance") {
        None | Some(Value::Null) => 0.1,
        Some(v) => v.as_f64().filter(|n| (0.0..=0.4).contains(n)).ok_or("clearance must be from 0 to 0.4 mm")?,
    };
    let num = |key: &str| match p.get(key) {
        None | Some(Value::Null) => Ok(0.0),
        Some(v) => v.as_f64().filter(|n| n.is_finite()).ok_or(format!("{key} must be a number (mm)")),
    };
    let name = match p.get("title").and_then(|v| v.as_str()).unwrap_or("").trim() {
        "" => format!("openGrid connector{}", if count > 1 { format!("s x{count}") } else { String::new() }),
        s if s.chars().count() > 60 => return Err("title is too long (at most 60 characters)".into()),
        s => s.to_string(),
    };
    Ok(Options { count, clearance, origin: [num("position_x")?, num("position_y")?], frame: WORLD, name })
}

/// The outline of one peg centred on `c`, along X: lines and three-point arcs.
pub fn peg_profile(c: f64) -> Vec<Vec<[f64; 2]>> {
    let blend = (125.0f64 / 16.0).sqrt();
    let blend_c = [0.0, R + SEP];
    let shoulder_x = ((blend + SHOULDER).powi(2) - (SEP + SHOULDER).powi(2)).sqrt();
    let (rb, rs, rh) = (blend + c, SHOULDER - c, R - c);
    // where the neck's circle meets the shoulder's: on the line between their centres
    let (dx, dy) = (shoulder_x - blend_c[0], SHOULDER_Y - blend_c[1]);
    let d = dx.hypot(dy);
    let meet = [blend_c[0] + dx / d * rb, blend_c[1] + dy / d * rb];
    let on = |cx: f64, cy: f64, r: f64, a: f64| [cx + r * a.cos(), cy + r * a.sin()];
    let ang = |cx: f64, cy: f64, p: [f64; 2]| (p[1] - cy).atan2(p[0] - cx);
    let waist = [0.0, blend_c[1] - rb];
    let a0 = ang(blend_c[0], blend_c[1], waist);
    let a1 = ang(blend_c[0], blend_c[1], meet);
    let s0 = ang(shoulder_x, SHOULDER_Y, meet);
    let top = [shoulder_x, SHOULDER_Y + rs];
    // the upper right quarter, from the waist out to the tip of the head
    let quarter = vec![
        vec![waist, on(blend_c[0], blend_c[1], rb, (a0 + a1) / 2.0), meet],
        vec![meet, on(shoulder_x, SHOULDER_Y, rs, (s0 + std::f64::consts::FRAC_PI_2) / 2.0), top],
        vec![top, [SEP, rh]],
        vec![[SEP, rh], on(SEP, 0.0, rh, std::f64::consts::FRAC_PI_4), [SEP + rh, 0.0]],
    ];
    let flip_y = |p: &[f64; 2]| [p[0], -p[1]];
    let flip_x = |p: &[f64; 2]| [-p[0], p[1]];
    let mut right = quarter.clone();
    right.extend(quarter.iter().rev().map(|s| s.iter().rev().map(flip_y).collect::<Vec<_>>()));
    let mut all = right.clone();
    all.extend(right.iter().map(|s| s.iter().map(|p| flip_x(&flip_y(p))).collect::<Vec<_>>()));
    all
}

/// How far the rows of `count` connectors reach along Y (mm).
pub fn depth(count: u32) -> f64 {
    let rows = count.div_ceil(PER_ROW) as f64;
    rows * 2.0 * R + (rows - 1.0) * GAP
}

pub fn commands(o: &Options) -> Vec<Value> {
    let mut out = vec![];
    let [x0, y0] = o.origin;
    let len = 2.0 * (SEP + R);
    let (cx, cy) = (x0 + len / 2.0, y0 + R);
    let items = peg_profile(o.clearance).iter().map(|s| {
        let w = |p: &[f64; 2]| json!([r4(cx + p[0]), r4(cy + p[1])]);
        match s.len() {
            2 => cmd("sketch.line", json!({"points": [w(&s[0]), w(&s[1])]})),
            _ => cmd("sketch.arc.three_point", json!({"start": w(&s[0]), "through": w(&s[1]), "end": w(&s[2])})),
        }
    }).collect();
    let b = o.name.as_str();
    let f = Frame(o.frame);
    f.flat(&mut out, b, 0.0, items);
    out.push(cmd("solid.extrude", json!({"sketch": b, "distance": PEG_T, "operation": "new", "body_name": b})));
    let (cols, rows) = (o.count.min(PER_ROW), o.count.div_ceil(PER_ROW));
    if o.count > 1 {
        let mut p = json!({"bodies": [b], "dir1": f.dir([1.0, 0.0, 0.0]), "count1": cols, "spacing1": r4(len + GAP), "save": "pegs"});
        if rows > 1 {
            p["dir2"] = f.dir([0.0, 1.0, 0.0]);
            p["count2"] = json!(rows);
            p["spacing2"] = json!(r4(2.0 * R + GAP));
        }
        out.push(cmd("solid.pattern.rectangular", p));
        // a last row that isn't full: the copies past the count go again
        let extra = cols * rows - o.count;
        if extra > 0 {
            // copies come column by column, the first column's from the second row up
            let gone: Vec<String> = (0..cols).flat_map(|c| (0..rows).map(move |r| (c, r)))
                .filter(|&(c, r)| r == rows - 1 && c >= cols - extra)
                .map(|(c, r)| format!("@pegs:{}", c * rows + r - 1)).collect();
            out.push(cmd("solid.remove", json!({"bodies": gone})));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peg_outline_is_closed_and_smaller_than_the_slot() {
        let p = peg_profile(0.1);
        for (a, b) in p.iter().zip(p.iter().cycle().skip(1)) {
            let (e, s) = (a.last().unwrap(), b[0]);
            assert!((e[0] - s[0]).abs() < 1e-9 && (e[1] - s[1]).abs() < 1e-9, "{a:?} {b:?}");
        }
        let (xs, ys): (Vec<f64>, Vec<f64>) = p.iter().flatten().map(|q| (q[0], q[1])).unzip();
        assert!((xs.iter().cloned().fold(0.0, f64::max) - 5.0).abs() < 1e-9);
        assert!((ys.iter().cloned().fold(0.0, f64::max) - 2.5).abs() < 1e-9);
    }

    #[test]
    fn rows_of_ten() {
        let c = commands(&parse(&json!({"count": 13})).unwrap());
        let pat = c.iter().find(|v| v["command"] == "solid.pattern.rectangular").unwrap();
        assert_eq!((pat["params"]["count1"].as_u64(), pat["params"]["count2"].as_u64()), (Some(10), Some(2)));
        let gone = &c.last().unwrap()["params"]["bodies"];
        assert_eq!(gone.as_array().unwrap().len(), 7);
        assert_eq!(parse(&json!({"count": 1})).unwrap().name, "openGrid connector");
        assert_eq!((depth(1), depth(13)), (5.2, 14.4));
        assert!(!commands(&parse(&json!({"count": 1})).unwrap()).iter().any(|v| v["command"] == "solid.pattern.rectangular"));
    }
}
