//! Prints an entry's command list: `cargo run --example plan -- board '{"width": 2}'`.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let params: serde_json::Value = serde_json::from_str(a.get(2).map_or("{}", |s| s)).expect("params must be JSON");
    match opengrid::plan(a.get(1).map_or("board", |s| s), &params) {
        Ok((_, c)) => println!("{}", serde_json::json!({ "commands": c })),
        Err(e) => eprintln!("{e}"),
    }
}
