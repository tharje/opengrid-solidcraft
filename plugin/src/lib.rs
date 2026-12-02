//! openGrid plugin for SolidCraft: entry `board` builds an openGrid wall board (Full or Lite)
//! as ordinary, editable SolidCraft features made through the host's command API.
//!
//! The tile geometry follows openGrid by David D (CC BY 4.0), with the dimensions of the
//! openGrid-Studio generator's `og_openGridTileAp1` (Apache 2.0): a 28 mm grid, a 25 mm opening
//! that widens to 26.4 mm inside, 45° chamfers at the faces and a corner block in each corner.

use serde_json::{json, Value};

#[cfg(target_arch = "wasm32")]
mod bindings {
    wit_bindgen::generate!({ world: "command-dialog-plugin", path: "wit" });
}

pub mod board;
pub mod connector;
pub mod snap;
pub mod wall;

pub use board::{parse, Options, TILE};

pub fn r4(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

pub fn cmd(command: &str, params: Value) -> Value {
    json!({"command": command, "params": params})
}

pub fn sketch(out: &mut Vec<Value>, z: f64, name: &str, items: Vec<Value>) {
    out.push(cmd("sketch.create", json!({"plane": "XY", "offset": r4(z), "name": name})));
    out.extend(items);
    out.push(cmd("sketch.finish", json!({})));
}

/// Where a part is built: rigid row-major 3x4, from the part's own coordinates to the world's.
/// The world's own for a part on its own, a picked face's for parts on it.
#[derive(Debug, Clone, Copy)]
pub struct Frame(pub [f64; 12]);

impl Frame {
    pub fn dir(&self, d: [f64; 3]) -> Value {
        let m = &self.0;
        json!((0..3).map(|i| r4(m[4 * i] * d[0] + m[4 * i + 1] * d[1] + m[4 * i + 2] * d[2])).collect::<Vec<_>>())
    }

    pub fn point(&self, p: [f64; 3]) -> Value {
        let m = &self.0;
        json!((0..3).map(|i| r4(m[4 * i] * p[0] + m[4 * i + 1] * p[1] + m[4 * i + 2] * p[2] + m[4 * i + 3])).collect::<Vec<_>>())
    }

    /// A sketch whose plane passes through `origin` along `x` and `y` (the part's own coordinates).
    pub fn sketch(&self, out: &mut Vec<Value>, name: &str, origin: [f64; 3], x: [f64; 3], y: [f64; 3], items: Vec<Value>) {
        out.push(cmd("sketch.create", json!({"plane": {"origin": self.point(origin), "x_dir": self.dir(x), "y_dir": self.dir(y)}, "name": name})));
        out.extend(items);
        out.push(cmd("sketch.finish", json!({})));
    }

    /// A sketch across the part at height `z`, drawn in its own x and y.
    pub fn flat(&self, out: &mut Vec<Value>, name: &str, z: f64, items: Vec<Value>) {
        self.sketch(out, name, [0.0, 0.0, z], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], items);
    }

    /// A sketch on an upright plane through `at`, its x along `along`, its y up the part's z.
    pub fn upright(&self, out: &mut Vec<Value>, name: &str, at: [f64; 2], along: [f64; 2], items: Vec<Value>) {
        self.sketch(out, name, [at[0], at[1], 0.0], [along[0], along[1], 0.0], [0.0, 0.0, 1.0], items);
    }
}

pub const WORLD: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt();
    [a[0] / l, a[1] / l, a[2] / l]
}

/// The axes along a flat face with outward normal `n`, as the face is seen from outside: `v` its
/// "up" (world Z, or world Y on a face that looks up or down), `u` to the right.
pub fn face_axes(n: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let up = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let k = dot(up, n);
    let v = unit([up[0] - k * n[0], up[1] - k * n[1], up[2] - k * n[2]]);
    (cross(v, n), v)
}

/// Points along an edge: a line's ends, or an arc or circle through `mid` in 16 pieces. `plane` is
/// the normal of the face it bounds, for a circle whose three points don't fix its plane.
pub fn edge_points(start: [f64; 3], mid: Option<[f64; 3]>, end: [f64; 3], plane: [f64; 3]) -> Vec<[f64; 3]> {
    let Some(m) = mid else { return vec![start, end] };
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let closed = dot(sub(start, end), sub(start, end)) < 1e-12;
    // the circle's centre, and its plane's axes
    let (c, r) = if closed {
        let c = [(start[0] + m[0]) / 2.0, (start[1] + m[1]) / 2.0, (start[2] + m[2]) / 2.0];
        (c, dot(sub(start, c), sub(start, c)).sqrt())
    } else {
        let (a, b) = (sub(m, start), sub(end, start));
        let ab = cross(a, b);
        let l2 = dot(ab, ab);
        if l2 < 1e-12 {
            return vec![start, end];
        }
        let t = cross(ab, a);
        let s = cross(b, ab);
        let k = |x: [f64; 3], f: f64| [x[0] * f, x[1] * f, x[2] * f];
        let o = [k(t, dot(b, b) / (2.0 * l2)), k(s, dot(a, a) / (2.0 * l2))];
        let c = [start[0] + o[0][0] + o[1][0], start[1] + o[0][1] + o[1][1], start[2] + o[0][2] + o[1][2]];
        (c, dot(sub(start, c), sub(start, c)).sqrt())
    };
    let e1 = unit(sub(start, c));
    let turn = cross(sub(start, c), sub(m, c));
    let nrm = if dot(turn, turn) > 1e-12 { unit(turn) } else { unit(plane) };
    let e2 = cross(nrm, e1);
    let ang = |p: [f64; 3]| { let d = sub(p, c); let a = dot(d, e2).atan2(dot(d, e1)); if a < 0.0 { a + std::f64::consts::TAU } else { a } };
    let sweep = if closed { std::f64::consts::TAU } else { ang(end) };
    (0..=16).map(|i| {
        let a = sweep * i as f64 / 16.0;
        [c[0] + r * (a.cos() * e1[0] + a.sin() * e2[0]), c[1] + r * (a.cos() * e1[1] + a.sin() * e2[1]), c[2] + r * (a.cos() * e1[2] + a.sin() * e2[2])]
    }).collect()
}

/// A picked flat face, given its outward normal and its edges as runs of points: the frame that
/// lies on it (its x and y along the face, `face_axes`, its z out of it, its origin at the lower
/// left corner of the face's extent), the face's size, and its outline in that frame.
pub fn face_frame(normal: [f64; 3], edges: &[Vec<[f64; 3]>]) -> Result<([f64; 12], [f64; 2], Vec<[[f64; 2]; 2]>), String> {
    let pts: Vec<[f64; 3]> = edges.iter().flatten().cloned().collect();
    if pts.is_empty() || dot(normal, normal) < 0.5 {
        return Err("pick a flat face".into());
    }
    let n = unit(normal);
    let (u, v) = face_axes(n);
    let uv = |p: &[f64; 3]| [dot(*p, u), dot(*p, v)];
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in &pts {
        let q = uv(p);
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let d = dot(pts[0], n);
    let t: Vec<f64> = (0..3).map(|i| lo[0] * u[i] + lo[1] * v[i] + d * n[i]).collect();
    let m = [u[0], v[0], n[0], t[0], u[1], v[1], n[1], t[1], u[2], v[2], n[2], t[2]].map(r4);
    let local = |p: &[f64; 3]| { let q = uv(p); [r4(q[0] - lo[0]), r4(q[1] - lo[1])] };
    let outline = edges.iter().flat_map(|e| e.windows(2).map(|w| [local(&w[0]), local(&w[1])]).collect::<Vec<_>>()).collect();
    Ok((m, [r4(hi[0] - lo[0]), r4(hi[1] - lo[1])], outline))
}

/// Host calls for a command list: each command, and a progress and a cancel check every 16,
/// and the look at the design's bodies first.
pub fn calls(c: &[Value]) -> usize {
    1 + c.len() + 2 * c.len().div_ceil(16)
}

/// The command list for an entry and the body it makes, or what is wrong with the input.
pub fn plan(entry: &str, params: &Value) -> Result<(String, Vec<Value>), String> {
    match entry {
        "board" => {
            let o = parse(params)?;
            Ok((o.name.clone(), board::commands(&o)))
        }
        "connector" => {
            let o = connector::parse(params)?;
            Ok((o.name.clone(), connector::commands(&o)))
        }
        "wall" => {
            let w = wall::parse(params)?;
            Ok((w.name.clone(), wall::commands(&w)?))
        }
        "snap" => {
            let o = snap::parse(params)?;
            Ok((o.name.clone(), snap::commands(&o)))
        }
        other => Err(format!("unknown entry `{other}` (use `board`, `wall`, `connector` or `snap`)")),
    }
}

/// What a dialog's live preview builds: the board without its screw holes and connector
/// slots, which take the longest and can't be seen from above anyway.
pub fn preview_params(params: &Value) -> Value {
    let mut p = params.clone();
    if let Some(m) = p.as_object_mut() {
        m.insert("screw_holes".into(), json!("None"));
        m.insert("connectors".into(), json!("None"));
    }
    p
}

/// The hints a form shows under a field as it is filled in: a board's outside size, a wall's
/// tiles, boards and connectors, or what is wrong.
pub fn dialog(entry: &str, values: &Value) -> Value {
    match entry {
        "board" => {
            let hint = parse(values).map_or_else(|e| e, |o| {
                let mm = |v: f64| format!("{}", r4(v));
                format!("Outside: {} x {} x {} mm", mm(o.nx as f64 * TILE), mm(o.ny as f64 * TILE), mm(o.height()))
            });
            json!({"height": {"hint": hint}})
        }
        "wall" => wall::dialog(values),
        _ => json!({}),
    }
}

/// A name for a new body called `name` that no body in the design has, nor its parts:
/// `name` itself if it is free, else `name (2)`, `name (3)`, ...
pub fn free_name(name: &str, existing: &[String]) -> Option<String> {
    let taken = |n: &str| existing.iter().any(|e| e.eq_ignore_ascii_case(n)
        || e.to_lowercase().starts_with(&format!("{} ", n.to_lowercase())));
    if !taken(name) {
        return None;
    }
    (2..).map(|k| format!("{name} ({k})")).find(|n| !taken(n))
}

/// Turns the plan's commands into the ones SolidCraft runs, using what earlier ones reported:
/// `@pattern` becomes `sketch.pattern.rectangular` over the curves drawn since the sketch began,
/// `@rows:*` in a body list the bodies a body pattern made and saved as `rows`, and body and sketch names
/// the ones SolidCraft actually gave.
#[derive(Default)]
pub struct Runner {
    drawn: Vec<Value>,
    /// The bodies each body pattern made, by the name the plan saved them under: `@rows:*` is
    /// all of them, `@rows:2` the third.
    saved: std::collections::HashMap<String, Vec<Value>>,
    /// Each body the plan asked for, and the bodies SolidCraft made for it: an extrude of
    /// separate profiles makes one body each.
    bodies: std::collections::HashMap<String, Vec<Value>>,
    sketches: std::collections::HashMap<String, Value>,
    /// Every sketch and feature the run made, in order, for the folder they go in.
    pub features: Vec<Value>,
}

impl Runner {
    /// The bodies a name in the plan stands for.
    fn resolve(&self, s: &str) -> Vec<Value> {
        if let Some((key, which)) = s.strip_prefix('@').and_then(|r| r.split_once(':')) {
            let list = self.saved.get(key).cloned().unwrap_or_default();
            return match which.parse::<usize>() {
                Ok(i) => list.get(i).cloned().into_iter().collect(),
                Err(_) => list,
            };
        }
        self.bodies.get(s).cloned().unwrap_or_else(|| vec![json!(s)])
    }

    pub fn prepare(&self, c: &Value) -> (String, Value) {
        let name = c["command"].as_str().unwrap_or_default();
        if name == "@pattern" {
            return ("sketch.pattern.rectangular".into(), pattern_args(&c["params"], &self.drawn));
        }
        let mut p = c["params"].clone();
        for key in ["targets", "bodies", "tools"] {
            if let Some(Value::Array(list)) = p.get(key) {
                let mut out = Vec::new();
                for v in list {
                    match v.as_str() {
                        Some(s) => out.extend(self.resolve(s)),
                        None => out.push(v.clone()),
                    }
                }
                p[key] = json!(out);
            }
        }
        if let Some(s) = p.get("target").and_then(|v| v.as_str()) {
            p["target"] = self.resolve(s).into_iter().next().unwrap_or(json!(s));
        }
        if let Some(m) = p.as_object_mut() {
            m.remove("save");
        }
        if let Some(id) = p.get("sketch").and_then(|v| v.as_str()).and_then(|s| self.sketches.get(s)) {
            p["sketch"] = id.clone();
        }
        if let Some(Value::Array(list)) = p.get_mut("sections") {
            for s in list {
                if let Some(id) = s.get("sketch").and_then(|v| v.as_str()).and_then(|n| self.sketches.get(n)) {
                    s["sketch"] = id.clone();
                }
            }
        }
        (name.to_string(), p)
    }

    pub fn record(&mut self, c: &Value, reply: &Value) {
        let name = c["command"].as_str().unwrap_or_default();
        let reply = reply.get("result").filter(|r| r.is_object()).unwrap_or(reply);
        let made = if name == "sketch.create" { reply.get("sketch") } else { reply.get("feature") };
        if let Some(id) = made.filter(|id| id.is_number()) {
            self.features.push(id.clone());
        }
        match name {
            "@pattern" => self.drawn.clear(),
            "sketch.create" => {
                self.drawn.clear();
                if let (Some(n), Some(id)) = (c["params"]["name"].as_str(), reply.get("sketch")) {
                    self.sketches.insert(n.to_string(), id.clone());
                }
            }
            "sketch.finish" => {}
            n if n.starts_with("sketch.") => {
                if let Some(Value::Array(ids)) = reply.pointer("/created/curves") {
                    self.drawn.extend(ids.iter().cloned());
                }
            }
            _ => {}
        }
        if let Some(Value::Array(made)) = reply.get("created_bodies") {
            if let Some(key) = c["params"]["save"].as_str() {
                self.saved.insert(key.to_string(), made.clone());
            }
            if let Some(asked) = c["params"]["body_name"].as_str().filter(|_| !made.is_empty()) {
                self.bodies.insert(asked.to_string(), made.clone());
            }
        }
    }
}

/// `sketch.pattern.rectangular`'s arguments for an `@pattern` step over the curves `ids`.
pub fn pattern_args(p: &Value, ids: &[Value]) -> Value {
    let (n1, n2) = (p["count"].as_u64().unwrap_or(1), p["count2"].as_u64().unwrap_or(1));
    if n1 == 1 {
        json!({"entities": ids, "count": n2, "spacing": p["spacing2"], "dir": [0, 1]})
    } else if n2 == 1 {
        json!({"entities": ids, "count": n1, "spacing": p["spacing"]})
    } else {
        json!({"entities": ids, "count": n1, "spacing": p["spacing"], "count2": n2, "spacing2": p["spacing2"]})
    }
}

#[cfg(target_arch = "wasm32")]
mod guest {
    use super::*;
    use bindings::craft::plugin::commands;
    use bindings::craft::plugin::control;
    use bindings::craft::plugin::types::{FieldFailure, PluginError};
    use bindings::exports::craft::plugin::dialog_provider::Guest as DialogGuest;
    use bindings::exports::craft::plugin::entry::Guest;

    struct OpenGrid;

    impl Guest for OpenGrid {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value = serde_json::from_str(if params.trim().is_empty() { "{}" } else { &params })
                .map_err(|e| PluginError::InvalidInput(FieldFailure { field: "params".into(), reason: e.to_string() }))?;
            let invalid = |reason| PluginError::InvalidInput(FieldFailure { field: entry.clone(), reason });
            let mut params = params;
            if entry == "board" {
                let preview: Value = commands::run("plugin.preview", "{}").ok().and_then(|r| serde_json::from_str(&r).ok()).unwrap_or(Value::Null);
                if preview.get("result").unwrap_or(&preview)["preview"] == true {
                    params = preview_params(&params);
                }
            }
            // snaps on a picked face: where they go, worked out from the face
            if let Some(face) = params.get("face").and_then(|f| f.get(0)).cloned() {
                let on = match entry.as_str() {
                    "snap" => snap_face(&face, &params),
                    "wall" => wall_face(&face),
                    _ => Ok(Value::Null),
                }.map_err(|e| invalid(format!("Face: {e}")))?;
                params["on_face"] = on;
            }
            let (mut body, mut cmds) = plan(&entry, &params).map_err(invalid)?;
            // A body named like one already in the design would get an automatic name that
            // SolidCraft doesn't keep when it rebuilds: give it a free name of its own instead.
            let list: Value = serde_json::from_str(&commands::run("model.body_features", &json!({}).to_string())?).unwrap_or(Value::Null);
            let list = list.get("result").unwrap_or(&list);
            let existing: Vec<String> = list["bodies"].as_array().into_iter().flatten()
                .filter_map(|b| b["body"].as_str().map(String::from)).collect();
            if let Some(free) = free_name(&body, &existing) {
                let mut p = params.clone();
                p["title"] = json!(free);
                (body, cmds) = plan(&entry, &p).map_err(invalid)?;
            }
            let total = cmds.len();
            let mut run = Runner::default();
            for (i, c) in cmds.iter().enumerate() {
                // progress and cancel checks are host calls too, and a run may make only 256
                // (a wall is a long job, with room for many more)
                if i % 16 == 0 {
                    if control::cancelled() {
                        return Err(PluginError::Cancelled);
                    }
                    control::progress(i as f32 / total as f32, &format!("openGrid: step {} of {total}", i + 1));
                }
                let (name, args) = run.prepare(c);
                let reply = commands::run(&name, &args.to_string())?;
                run.record(c, &serde_json::from_str(&reply).unwrap_or(Value::Null));
            }
            // One folder in the timeline, named like the board, holds everything the run made.
            // The board is finished by now, so a folder that can't be made doesn't fail the run.
            if !run.features.is_empty() {
                let _ = commands::run("timeline.group", &json!({"name": body, "features": run.features}).to_string());
            }
            Ok(json!({"body": body, "commands": total}).to_string())
        }
    }

    fn host(c: &str, a: Value) -> Result<Value, String> {
        let r: Value = serde_json::from_str(&commands::run(c, &a.to_string()).map_err(|e| format!("{c}: {e:?}"))?).unwrap_or(Value::Null);
        Ok(r.get("result").cloned().unwrap_or(r))
    }

    /// A picked face: its body, its outward normal, and its edges as runs of points.
    #[allow(clippy::type_complexity)]
    fn picked_face(face: &Value) -> Result<(String, [f64; 3], Vec<Vec<[f64; 3]>>), String> {
        let body = face["body"].as_str().ok_or("pick a face")?;
        let index = face["index"].as_u64().ok_or("pick a face")?;
        let faces = host("model.faces", json!({"body": body}))?;
        let f = faces["faces"].as_array().into_iter().flatten().find(|f| f["index"].as_u64() == Some(index)).ok_or("that face is gone")?;
        if f["surface_type"] != "plane" {
            return Err("pick a flat face".into());
        }
        let v3 = |v: &Value| -> Option<[f64; 3]> { Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]) };
        let normal = v3(&f["plane_normal"]).ok_or("pick a flat face")?;
        let name = f["name"].as_str().unwrap_or_default().to_string();
        let edges = host("model.edges", json!({"body": body}))?;
        let runs = edges["edges"].as_array().into_iter().flatten()
            .filter(|e| e["name"].as_str().unwrap_or_default().split('|').any(|n| n == name))
            .filter_map(|e| Some(edge_points(v3(&e["start"])?, v3(&e["mid"]), v3(&e["end"])?, normal))).collect();
        Ok((body.to_string(), normal, runs))
    }

    /// The snaps' grid and placement for a picked face, and the body to join them to.
    fn snap_face(face: &Value, params: &Value) -> Result<Value, String> {
        let (body, normal, runs) = picked_face(face)?;
        let points: Vec<[f64; 3]> = runs.into_iter().flatten().collect();
        let o = snap::parse(params)?;
        let (grid, matrix) = snap::place_on_face(normal, &points, o.thickness())?;
        let join = params.get("join").and_then(|v| v.as_bool()).unwrap_or(true);
        Ok(json!({"grid": grid, "matrix": matrix, "join": if join { json!(body) } else { Value::Null }}))
    }

    /// A wall on a picked face: the face's frame, size and outline.
    fn wall_face(face: &Value) -> Result<Value, String> {
        let (_, normal, runs) = picked_face(face)?;
        let (matrix, size, outline) = face_frame(normal, &runs)?;
        Ok(json!({"matrix": matrix, "size": size, "outline": outline}))
    }

    impl DialogGuest for OpenGrid {
        fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
            let mut values: Value = serde_json::from_str(&values).unwrap_or(Value::Null);
            // a picked face sets the wall's size: worked out here too, best effort
            if entry == "wall" {
                if let Some(on) = values.get("face").and_then(|f| f.get(0)).cloned().and_then(|f| wall_face(&f).ok()) {
                    values["on_face"] = on;
                }
            }
            Ok(dialog(&entry, &values).to_string())
        }
    }

    bindings::export!(OpenGrid with_types_in bindings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runner_collects_what_goes_in_the_folder() {
        let mut run = Runner::default();
        run.record(&json!({"command": "sketch.create", "params": {"name": "S"}}), &json!({"sketch": 1}));
        run.record(&json!({"command": "sketch.line", "params": {}}), &json!({"created": {"curves": ["l1"]}}));
        run.record(&json!({"command": "solid.loft", "params": {}}), &json!({"result": {"feature": 2}}));
        assert_eq!(run.features, vec![json!(1), json!(2)]);
    }

    #[test]
    fn runner_uses_every_body_an_extrude_made() {
        let mut r = Runner::default();
        let make = cmd("solid.extrude", json!({"body_name": "B Corners", "operation": "new"}));
        r.record(&make, &json!({"created_bodies": ["B Corners", "B Corners (2)"]}));
        let pat = cmd("solid.pattern.rectangular", json!({"bodies": ["B"], "save": "rows"}));
        r.record(&pat, &json!({"created_bodies": ["B (2)", "B (3)"]}));
        let (_, p) = r.prepare(&cmd("solid.combine", json!({"target": "B", "tools": ["@rows:*", "B Corners"]})));
        assert_eq!(p["tools"], json!(["B (2)", "B (3)", "B Corners", "B Corners (2)"]));
        assert_eq!(p["target"], json!("B"));
        let (_, p) = r.prepare(&cmd("solid.combine", json!({"target": "@rows:1", "tools": ["B Corners"]})));
        assert_eq!(p["target"], json!("B (3)"));
        let (_, p) = r.prepare(&pat);
        assert!(p.get("save").is_none());
    }

    #[test]
    fn dialog_hints() {
        assert_eq!(dialog("board", &json!({"width": 2, "height": 3, "board": "Lite", "solid_back": true})),
            json!({"height": {"hint": "Outside: 56 x 84 x 4.6 mm"}}));
        assert!(dialog("board", &json!({"leave_out": "9-9"}))["height"]["hint"].as_str().unwrap().contains("not on"));
        assert!(dialog("wall", &json!({"wall_width": 300}))["wall_height"]["hint"].as_str().unwrap().starts_with("10 x 10 tiles"));
        let p = preview_params(&json!({"screw_holes": "Every node", "width": 3}));
        assert_eq!((p["screw_holes"].as_str(), p["connectors"].as_str(), p["width"].as_u64()), (Some("None"), Some("None"), Some(3)));
    }

    #[test]
    fn faces_and_edges() {
        // a quarter circle in the XY plane, and a full one
        let q = edge_points([10.0, 0.0, 0.0], Some([7.0710678, 7.0710678, 0.0]), [0.0, 10.0, 0.0], [0.0, 0.0, 1.0]);
        assert_eq!(q.len(), 17);
        assert!((q[8][0] - 7.0710678).abs() < 1e-6 && (q[16][1] - 10.0).abs() < 1e-9);
        let c = edge_points([10.0, 0.0, 0.0], Some([-10.0, 0.0, 0.0]), [10.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        assert!((c[8][0] + 10.0).abs() < 1e-9);
        // the front of a box, at y = 0, looking towards -Y: x runs right along +X, z up
        let e = vec![vec![[0.0, 0.0, 0.0], [100.0, 0.0, 0.0]], vec![[100.0, 0.0, 0.0], [100.0, 0.0, 60.0]],
            vec![[100.0, 0.0, 60.0], [0.0, 0.0, 60.0]], vec![[0.0, 0.0, 60.0], [0.0, 0.0, 0.0]]];
        let (m, size, outline) = face_frame([0.0, -1.0, 0.0], &e).unwrap();
        assert_eq!(size, [100.0, 60.0]);
        assert_eq!(m, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(outline[1], [[100.0, 0.0], [100.0, 60.0]]);
    }

    #[test]
    fn names() {
        assert_eq!(free_name("openGrid 4x4", &["openGrid 4x4".into()]), Some("openGrid 4x4 (2)".into()));
        assert_eq!(free_name("openGrid 4x4", &["Other".into()]), None);
    }
}
