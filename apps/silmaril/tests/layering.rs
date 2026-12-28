//! Dependencies point inwards: presentation and infrastructure, then application, then domain.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// What the files of each layer may not name.
const FORBIDDEN: [(&str, &[&str]); 4] = [
    (
        "domain",
        &[
            "application",
            "infrastructure",
            "presentation",
            "silmaril_neural",
            "silmaril_platform",
            "silmaril_render",
            "silmaril_vsr",
            "wgpu::",
            "egui",
            "std::fs",
        ],
    ),
    ("application", &["infrastructure", "presentation", "silmaril_render", "wgpu::", "egui", "std::fs"]),
    ("infrastructure", &["presentation", "egui"]),
    ("presentation", &["infrastructure", "silmaril_render", "wgpu::"]),
];

/// What the modules offer to `infrastructure` and `main.rs` alone. The other layers take their domain types, ports and
/// use cases.
const ADAPTERS: [&str; 8] = [
    "TomlSettings",
    "TomlPresets",
    "SystemWindows",
    "Session::open",
    "ModelFolder",
    "NeuralPass",
    "PackageFolder",
    "SuperResolution",
];

fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).expect("a source folder").map(|entry| entry.expect("an entry").path());

    entries
        .flat_map(|path| if path.is_dir() { rust_files(&path) } else { vec![path] })
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect()
}

/// Whole files of tests, which may reach for any adapter.
fn is_test(path: &Path) -> bool {
    path.file_stem().is_some_and(|name| name == "tests" || name == "doubles")
}

/// The code without its tests.
fn shipped_code(path: &Path) -> String {
    let text = fs::read_to_string(path).expect("a readable file");
    let code = text.split("#[cfg(test)]\nmod tests {").next().unwrap_or_default();

    code.lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

#[test]
fn no_layer_knows_the_ones_around_it() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

    for (layer, forbidden) in FORBIDDEN {
        let files = rust_files(&source.join(layer));
        assert!(!files.is_empty(), "{layer} has no file");

        let adapters: &[&str] = if layer == "infrastructure" { &[] } else { &ADAPTERS };
        for file in files.iter().filter(|file| !is_test(file)) {
            let code = shipped_code(file);
            let found: Vec<_> = forbidden.iter().chain(adapters).filter(|name| code.contains(**name)).collect();
            assert!(found.is_empty(), "{} names {found:?}", file.display());
        }
    }
}
