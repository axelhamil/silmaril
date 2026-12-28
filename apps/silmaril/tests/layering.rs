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
            "silmaril_platform::Session",
            "silmaril_render",
            "silmaril_neural",
            "silmaril_vsr",
            "wgpu::",
            "egui",
            "std::fs",
        ],
    ),
    (
        "application",
        &[
            "infrastructure",
            "presentation",
            "silmaril_platform::Session",
            "silmaril_render",
            "silmaril_neural",
            "silmaril_vsr",
            "wgpu::",
            "egui",
            "std::fs",
        ],
    ),
    ("infrastructure", &["presentation", "egui"]),
    (
        "presentation",
        &[
            "infrastructure",
            "silmaril_platform::Session",
            "silmaril_render",
            "silmaril_neural",
            "silmaril_vsr",
            "wgpu::",
        ],
    ),
];

fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).expect("a source folder").map(|entry| entry.expect("an entry").path());

    entries
        .flat_map(|path| if path.is_dir() { rust_files(&path) } else { vec![path] })
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect()
}

/// The code without its tests, which may reach for any adapter.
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

        for file in files {
            let code = shipped_code(&file);
            let found: Vec<_> = forbidden.iter().filter(|name| code.contains(**name)).collect();
            assert!(found.is_empty(), "{} names {found:?}", file.display());
        }
    }
}
