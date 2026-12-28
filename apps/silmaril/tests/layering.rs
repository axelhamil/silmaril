//! In every crate, dependencies point inwards: presentation and infrastructure, then application, then domain.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

/// What the files of each layer may not name, as a path or in a `use`.
const FORBIDDEN: [(&str, &[&str]); 4] = [
    (
        "domain",
        &[
            "application",
            "infrastructure",
            "presentation",
            "wgpu",
            "ash",
            "egui",
            "fs",
            "atomic_file",
            "net",
            "http",
            "ureq",
            "thread",
        ],
    ),
    ("application", &["infrastructure", "presentation", "wgpu", "ash", "egui", "fs"]),
    ("infrastructure", &["presentation", "egui"]),
    ("presentation", &["infrastructure", "silmaril_render", "wgpu"]),
];

/// Modules the layers of the app leave to its `infrastructure` and `main.rs`.
const APP_ONLY: [(&str, &[&str]); 2] = [
    ("domain", &["silmaril_neural", "silmaril_platform", "silmaril_render", "silmaril_vsr"]),
    ("application", &["silmaril_render"]),
];

/// What only `infrastructure` and `main.rs` may build or hold.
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

/// Known breaks, to remove with the split of `render`.
const EXCEPTIONS: [(&str, &str); 3] = [
    // `plan` asks the wgpu adapter whether the grade has anything to do.
    ("modules/render/src/domain/plan.rs", "infrastructure"),
    ("modules/render/src/domain/plan.rs", "wgpu"),
    // The `.cube` reader opens its file itself.
    ("modules/render/src/domain/grade/cube.rs", "fs"),
];

fn entries(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder).expect("a folder").map(|entry| entry.expect("an entry").path()).collect()
}

fn rust_files(folder: &Path) -> Vec<PathBuf> {
    entries(folder)
        .into_iter()
        .flat_map(|path| if path.is_dir() { rust_files(&path) } else { vec![path] })
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect()
}

/// Whether the line names `name` as a segment of a path, or anywhere in a `use`.
fn names(line: &str, name: &str, in_use: bool) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';

    line.match_indices(name).any(|(start, _)| {
        let (before, after) = (&line[..start], &line[start + name.len()..]);
        let is_whole = !before.ends_with(is_word) && !after.starts_with(is_word);

        is_whole && (in_use || before.ends_with("::") || after.starts_with("::"))
    })
}

/// Whether the line pulls in a file of another crate with `#[path]` or an `include`.
fn leaves_crate(line: &str, file: &Path, root: &Path) -> bool {
    if !line.contains("#[path") && !line.contains("include") {
        return false;
    }

    let Some(target) = line.split('"').nth(1) else { return false };
    let mut resolved = file.parent().expect("a folder").to_path_buf();
    for part in Path::new(target).components() {
        match part {
            Component::ParentDir => _ = resolved.pop(),
            part => resolved.push(part),
        }
    }

    !resolved.starts_with(root)
}

#[test]
fn every_crate_keeps_its_layers_apart() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("the workspace");
    let crates = ["apps", "modules", "packages"].into_iter().flat_map(|group| entries(&workspace.join(group)));
    let (mut broken, mut excused, mut layers_seen) = (Vec::new(), Vec::new(), Vec::new());

    for root in crates {
        let source = root.join("src");

        for file in rust_files(&source) {
            if file.file_stem().is_some_and(|name| name == "tests" || name == "doubles") {
                continue;
            }

            let shown = file.strip_prefix(workspace).expect("in the workspace").display().to_string();
            let inside = file.strip_prefix(&source).expect("in the sources");
            let layer = FORBIDDEN.iter().find(|(layer, _)| inside.starts_with(layer));
            let text = fs::read_to_string(&file).expect("a readable file");
            let code = text.split("#[cfg(test)]\nmod tests {").next().unwrap_or_default();
            let mut in_use = false;

            for (number, line) in code.lines().enumerate().map(|(index, line)| (index + 1, line.trim())) {
                if line.starts_with("//") {
                    continue;
                }

                if leaves_crate(line, &file, &root) {
                    broken.push(format!("{shown}:{number}: a crate reaches another only through its `lib.rs`"));
                }

                let is_opening = FORBIDDEN.iter().any(|(layer, _)| line.starts_with(&format!("pub mod {layer}")));
                if inside == Path::new("lib.rs") && is_opening {
                    broken.push(format!("{shown}:{number}: `lib.rs` keeps the layers private"));
                }

                let Some((layer, forbidden)) = layer else { continue };
                layers_seen.push(*layer);
                in_use |=
                    line.starts_with("use ") || line.starts_with("pub use ") || line.starts_with("pub(crate) use ");

                let app_only = APP_ONLY.iter().filter(|(name, _)| name == layer && root.ends_with("apps/silmaril"));
                let segments = forbidden.iter().chain(app_only.flat_map(|(_, list)| *list));
                let adapters: &[&str] = if *layer == "infrastructure" { &[] } else { &ADAPTERS };
                let found = segments
                    .filter(|name| names(line, name, in_use))
                    .chain(adapters.iter().filter(|adapter| line.contains(**adapter)));

                for name in found {
                    match EXCEPTIONS.iter().find(|exception| **exception == (shown.as_str(), *name)) {
                        Some(exception) => excused.push(*exception),
                        None => broken.push(format!("{shown}:{number}: `{layer}` may not name `{name}`")),
                    }
                }

                in_use &= !line.contains(';');
            }
        }
    }

    for (layer, _) in FORBIDDEN {
        assert!(layers_seen.contains(&layer), "no file read in any `{layer}`");
    }
    for exception in EXCEPTIONS {
        assert!(excused.contains(&exception), "{exception:?} is no longer broken: remove it from EXCEPTIONS");
    }
    assert!(broken.is_empty(), "\n{}", broken.join("\n"));
}
