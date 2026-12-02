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
            Ok((w.name.clone(), wall::commands(&w)))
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
            if let Some(face) = params.get("face").and_then(|f| f.get(0)).filter(|_| entry == "snap").cloned() {
                let on = snap_face(&face, &params).map_err(|e| invalid(format!("Face: {e}")))?;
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

    /// The snaps' grid and placement for a picked face, and the body to join them to.
    fn snap_face(face: &Value, params: &Value) -> Result<Value, String> {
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
        let points: Vec<[f64; 3]> = edges["edges"].as_array().into_iter().flatten()
            .filter(|e| e["name"].as_str().unwrap_or_default().split('|').any(|n| n == name))
            .flat_map(|e| ["start", "mid", "end"].into_iter().filter_map(|k| v3(&e[k])).collect::<Vec<_>>()).collect();
        let o = snap::parse(params)?;
        let (grid, matrix) = snap::place_on_face(normal, &points, o.thickness())?;
        let join = params.get("join").and_then(|v| v.as_bool()).unwrap_or(true);
        Ok(json!({"grid": grid, "matrix": matrix, "join": if join { json!(body) } else { Value::Null }}))
    }

    impl DialogGuest for OpenGrid {
        fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
            let values: Value = serde_json::from_str(&values).unwrap_or(Value::Null);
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
    fn names() {
        assert_eq!(free_name("openGrid 4x4", &["openGrid 4x4".into()]), Some("openGrid 4x4 (2)".into()));
        assert_eq!(free_name("openGrid 4x4", &["Other".into()]), None);
    }
}
