//! Build script that embeds the Windows icon into the executable.
//!
//! On Windows targets it writes a one-line `.rc` file pointing at `assets/logo/cardinal.ico` and tries each
//! resource compiler in turn (`llvm-rc`/`rc` for MSVC, the `windres` family for GNU). The first that succeeds
//! links the compiled resource into the binaries. If none is installed the build still succeeds, with a warning
//! and no icon. Other targets do nothing.

// A build script that fails stops the build with its message, which is what a panic here does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

fn main() {
    println!("cargo:rerun-if-changed=assets/logo/cardinal.ico");
    println!("cargo:rerun-if-changed=build.rs");
    services();
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os != "windows" {
        return;
    }
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let ico = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"))
        .join("assets/logo/cardinal.ico");
    let rc = out.join("cardinal.rc");
    let ico_text = ico.display().to_string().replace('\\', "/");
    std::fs::write(&rc, format!("1 ICON \"{ico_text}\"\n")).expect("write .rc");
    let (tools, obj): (&[&str], _) = if env == "msvc" {
        (&["llvm-rc", "rc"], out.join("cardinal.res"))
    } else {
        (
            &["llvm-windres", "x86_64-w64-mingw32-windres", "windres"],
            out.join("cardinal-res.o"),
        )
    };
    for tool in tools {
        let args: Vec<String> = if tool.ends_with("rc") {
            vec![
                "/fo".into(),
                obj.display().to_string(),
                rc.display().to_string(),
            ]
        } else {
            vec![
                rc.display().to_string(),
                "-O".into(),
                "coff".into(),
                "-o".into(),
                obj.display().to_string(),
            ]
        };
        let ok = std::process::Command::new(tool)
            .args(&args)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            println!("cargo:rustc-link-arg-bins={}", obj.display());
            return;
        }
    }
    println!(
        "cargo:warning=no resource compiler (windres/rc) found: the executable will have no icon"
    );
}

/// Writes `service_icons.rs` into `OUT_DIR`: one `ServiceIcon` per entry of `assets/icons/manifest.json`, its SVG
/// embedded with `include_bytes!`.
fn services() {
    println!("cargo:rerun-if-changed=assets/icons");
    let root = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"))
        .join("assets/icons");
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
        let file = format!("/assets/icons/{}", field("file").replace('\\', "/"));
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
