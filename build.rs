#[path = "build/nautilus_version.rs"]
mod nautilus_version;

use std::path::Path;

fn main() -> Result<(), String> {
    let debugger_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let capitus_root = debugger_root.join("../capitus");

    for root in [debugger_root, capitus_root.as_path()] {
        for name in ["Cargo.toml", "Cargo.lock"] {
            println!("cargo::rerun-if-changed={}", root.join(name).display());
        }
    }

    nautilus_version::check(debugger_root, &capitus_root)?;
    tauri_build::build();
    Ok(())
}
