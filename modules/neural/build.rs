use std::{
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

const ENGINE: &str = "vendor/opendlss-nr";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=shim");
    println!("cargo:rerun-if-changed=vendor");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }

    compile_loader();
    compile_engine();
    embed_kernels();
}

/// The settings both halves share. Hidden symbols keep volk's `vk*` variables from shadowing the loader's functions.
fn compiler() -> cc::Build {
    let mut build = cc::Build::new();
    build
        .include("vendor/volk")
        .include("vendor/vulkan-headers")
        .define("VK_ENABLE_BETA_EXTENSIONS", None)
        .flag("-fvisibility=hidden")
        .warnings(false)
        .opt_level(2);
    build
}

fn compile_loader() {
    compiler().file("vendor/volk/volk.c").compile("silmaril_volk");
}

fn compile_engine() {
    let sources = ["kernels", "nr_graph", "nr_model", "reference", "vk_context"];

    compiler()
        .cpp(true)
        .std("c++20")
        .include(format!("{ENGINE}/src"))
        .files(sources.iter().map(|name| format!("{ENGINE}/src/{name}.cpp")))
        .file("shim/pass.cpp")
        .compile("silmaril_nr");
}

/// Writes the table of the SPIR-V modules and PTX kernels, so that nothing is looked up on disk at run time.
fn embed_kernels() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo")).join(ENGINE);
    let mut files = [files_in(&root.join("spirv")), files_in(&root.join("ptx"))].concat();
    files.sort();

    let mut table = String::from("&[\n");
    for file in files {
        let name = file.file_name().and_then(|name| name.to_str()).expect("vendored names are UTF-8");
        writeln!(table, "    (c{name:?}, include_bytes!({file:?})),").expect("writing to a string");
    }
    table.push_str("]\n");

    let destination = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo")).join("kernels.rs");
    fs::write(destination, table).expect("OUT_DIR is writable");
}

fn files_in(directory: &Path) -> Vec<PathBuf> {
    fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .map(|entry| entry.expect("readable entry").path())
        .collect()
}
