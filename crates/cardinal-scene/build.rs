//! Build script that writes `service_icons.rs` into `OUT_DIR`: one `ServiceIcon` per entry of the app's
//! `assets/icons/manifest.json`, its SVG embedded with `include_bytes!`.

// A build script that fails stops the build with its message, which is what a panic here does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../cardinal/assets/icons");
    let root = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"))
        .join("../cardinal/assets/icons");
    let text = std::fs::read_to_string(root.join("manifest.json")).expect("read the icon manifest");
    let list: Vec<serde_json::Value> =
        serde_json::from_str(&text).expect("parse the icon manifest");
    let mut out = String::from("&[\n");
    for v in &list {
        let field = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let color = v["color"]
            .as_str()
            .map_or_else(|| "None".to_string(), |c| format!("Some({c:?})"));
        // Relative to the manifest at compile time, so a target dir shared by several checkouts never points into
        // one that was removed.
        let file = format!(
            "/../cardinal/assets/icons/{}",
            field("file").replace('\\', "/")
        );
        out.push_str(&format!(
            "    ServiceIcon {{ id: {:?}, set: {:?}, label: {:?}, category: {:?}, color: {color}, svg: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {file:?})) }},\n",
            field("id"),
            field("set"),
            field("label"),
            field("category"),
        ));
    }
    out.push(']');
    let dest = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"))
        .join("service_icons.rs");
    std::fs::write(dest, out).expect("write the icon table");
}
