use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let mut licenses = Vec::new();
    for name in [
        "../LICENSE",
        "../THIRD_PARTY_NOTICES.md",
        "LICENSE-ShinkiEMU-MIT",
        "Cargo.lock",
        "AUDIT.md",
    ] {
        let path = root.join(name).canonicalize()?;
        println!("cargo:rerun-if-changed={}", path.display());
        licenses.push(serde_json::json!({
            "source": path,
            "dest": format!("licenses/{}", path.file_name().unwrap().to_string_lossy())
        }));
    }
    let report = serde_json::json!({
        "plugin_id": "yuka-rs",
        "target": env::var("TARGET")?,
        "artifact_kind": "rust-cdylib",
        "native_library": null,
        "resources": [],
        "licenses": licenses,
    });
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(
        out.join("core-build.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    Ok(())
}
