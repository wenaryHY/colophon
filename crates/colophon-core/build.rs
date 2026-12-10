use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

fn main() {
    let manifest_dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo must set CARGO_MANIFEST_DIR"),
    );
    let themes_dir = manifest_dir.join("../../themes");
    println!("cargo:rerun-if-changed={}", themes_dir.display());

    let manifest = generate_asset_manifest(&themes_dir);
    let manifest_json =
        serde_json::to_string_pretty(&manifest).expect("Failed to serialize asset manifest");

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo must set OUT_DIR"));

    let manifest_path = out_dir.join("asset-manifest.json");
    let mut file = fs::File::create(&manifest_path).expect("Failed to create asset-manifest.json");
    file.write_all(manifest_json.as_bytes())
        .expect("Failed to write asset-manifest.json");

    println!(
        "cargo:warning=Generated asset manifest: {} entries",
        manifest.len()
    );
}

fn generate_asset_manifest(themes_dir: &Path) -> HashMap<String, String> {
    let mut manifest = HashMap::new();

    if !themes_dir.exists() {
        println!("cargo:warning=themes directory not found, skipping asset manifest generation");
        return manifest;
    }

    for theme_entry in fs::read_dir(themes_dir).into_iter().flatten() {
        let theme_entry = match theme_entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        let theme_name = theme_entry.file_name();
        let theme_name_str = theme_name.to_string_lossy();
        let static_dir = theme_entry.path().join("static");

        if !static_dir.exists() || !static_dir.is_dir() {
            continue;
        }

        for entry in WalkDir::new(&static_dir)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
        {
            let file_path = entry.path();
            let content = match fs::read(file_path) {
                Ok(c) => c,
                Err(_) => continue,
            };

            let mut hasher = Sha256::new();
            hasher.update(&content);
            let hash = hasher.finalize();
            let hash_short = format!("{:x}", hash)[..8].to_string();

            let relative_path = match file_path.strip_prefix(&static_dir) {
                Ok(p) => p,
                Err(_) => continue,
            };

            let relative_path_str = relative_path
                .to_string_lossy()
                .replace('\\', "/")
                .to_string();

            let key = format!("{}/{}", theme_name_str, relative_path_str);
            let value = format!("{}?v={}", relative_path_str, hash_short);

            manifest.insert(key, value);
        }
    }

    manifest
}
