use super::*;

const SECTION_ADDRESS: u32 = 0x1000;
const SECTION_OFFSET: u32 = 0x200;
const SMALL_MAGIC: u32 = 0x06c9_dfdf;

fn tensor(name: &str, data: &[u8]) -> Vec<u8> {
    let size = data.len() as u64;
    let mut bytes = vec![0; 4];
    bytes.extend((name.len() as u32).to_le_bytes());
    bytes.extend([0; 4]);
    bytes.extend(name.as_bytes());
    for field in [size + 40, size + 40, size] {
        bytes.extend(field.to_le_bytes());
    }
    bytes.extend([0; 4]);
    bytes.extend(data);
    bytes.extend([0; 16]);
    bytes
}

fn weights(tensors: &[Vec<u8>]) -> Vec<u8> {
    [SMALL_MAGIC.to_le_bytes().to_vec(), tensors.concat()].concat()
}

/// A resource directory with a single raw data entry: type, name, language, then its location and its name.
fn resource_section(name: &str, data: &[u8]) -> Vec<u8> {
    const SUBTABLE: u32 = 1 << 31;
    const DATA: u32 = 0x100;
    let table = |named: u16, id: u32, target: u32| {
        let mut bytes = vec![0; 12];
        bytes.extend(named.to_le_bytes());
        bytes.extend((1 - named).to_le_bytes());
        bytes.extend(id.to_le_bytes());
        bytes.extend(target.to_le_bytes());
        bytes
    };

    let mut section = table(0, 10, SUBTABLE | 24);
    section.extend(table(1, SUBTABLE | 88, SUBTABLE | 48));
    section.extend(table(0, 1033, 72));
    for field in [SECTION_ADDRESS + DATA, data.len() as u32, 0, 0] {
        section.extend(field.to_le_bytes());
    }
    section.extend((name.len() as u16).to_le_bytes());
    section.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
    section.resize(DATA as usize, 0);
    section.extend(data);
    section
}

/// The least a 64-bit PE needs to hold one section of resources.
fn dll(resource: &str, data: &[u8]) -> Vec<u8> {
    const PE: usize = 0x40;
    const OPTIONAL: usize = PE + 24;
    const SECTION: usize = OPTIONAL + 240;
    let section = resource_section(resource, data);
    let size = section.len() as u32;

    let mut file = vec![0; SECTION_OFFSET as usize];
    let mut put = |offset: usize, bytes: &[u8]| file[offset..offset + bytes.len()].copy_from_slice(bytes);
    put(0, b"MZ");
    put(0x3c, &(PE as u32).to_le_bytes());
    put(PE, b"PE\0\0");
    put(PE + 4, &0x8664_u16.to_le_bytes());
    put(PE + 6, &1_u16.to_le_bytes());
    put(PE + 20, &240_u16.to_le_bytes());
    put(OPTIONAL, &0x20b_u16.to_le_bytes());
    put(OPTIONAL + 108, &16_u32.to_le_bytes());
    put(OPTIONAL + 128, &SECTION_ADDRESS.to_le_bytes());
    put(OPTIONAL + 132, &size.to_le_bytes());
    put(SECTION, b".rsrc");
    for (index, field) in [size, SECTION_ADDRESS, size, SECTION_OFFSET].into_iter().enumerate() {
        put(SECTION + 8 + 4 * index, &field.to_le_bytes());
    }

    file.extend(section);
    file
}

fn sample() -> Vec<u8> {
    let tensors = [tensor("block0.layer0.layer", &[1, 2, 3]), tensor("block2.layer1.blend_scale", &[4; 20])];
    dll("WEIGHTS_CC_SMALL_FP8", &weights(&tensors))
}

fn failure(dll: &[u8]) -> String {
    format!("{:#}", parse(dll).expect_err("the file is not sound"))
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = Path::new(env!("OUT_DIR")).join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("writable");
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn an_import_writes_what_the_engine_loads_and_replaces_the_previous_one() {
    let folder = Folder::new("silmaril-import");
    let root = folder.0.join("models");
    let dll = sample();
    let networks = parse(&dll).expect("a sound file");
    assert!(find(&root, Network::Small).is_none());

    write(&networks, &root).expect("writable");
    let imported = write(&networks, &root).expect("writable, again");

    assert_eq!(imported.iter().map(|model| model.network).collect::<Vec<_>>(), [Network::Small]);
    let model = find(&root, Network::Small).expect("just imported");
    assert!(find(&root, Network::Full).is_none());
    assert_eq!(fs::read_dir(&root).expect("readable").count(), 1);

    let blob = fs::read(model.directory.join("model/s.bin")).expect("written");
    assert_eq!(blob, [&[1, 2, 3][..], &[0; 13], &[4; 20], &[0; 12]].concat());
    let manifest = fs::read_to_string(model.directory.join("manifest.json")).expect("written");
    assert_eq!(
        manifest,
        concat!(
            r#"{"totals": {"blockCount": 3}, "#,
            r#""stages": [{"id": "s", "file": "s.bin", "packedByteLength": 48, "sha256": ""}], "tensors": ["#,
            r#"{"name": "block0.layer0.layer", "block": 0, "layer": 0, "parameter": "layer", "#,
            r#""stage": "s", "stageOffset": 0, "byteLength": 3}, "#,
            r#"{"name": "block2.layer1.blend_scale", "block": 2, "layer": 1, "parameter": "blend_scale", "#,
            r#""stage": "s", "stageOffset": 16, "byteLength": 20}]}"#
        )
    );
}

#[test]
fn a_network_with_short_tensors_is_neither_imported_nor_loaded() {
    let folder = Folder::new("silmaril-altered");
    let (source, root) = (folder.0.join("nvngx_dlssnr.dll"), folder.0.join("models"));
    let altered = sample();
    fs::write(&source, &altered).expect("writable");

    let refusal = import(&source, &root).expect_err("its tensors are short");
    assert!(format!("{refusal:#}").contains("the small network was altered"));
    assert!(!root.exists());

    let networks = parse(&altered).expect("well formed");
    let [model] = write(&networks, &root).expect("writable").try_into().expect("one network");
    let refusal = model.check().expect_err("its tensors are short");
    assert!(refusal.to_string().contains("import nvngx_dlssnr.dll again"));

    fs::write(model.directory.join("model/s.bin"), [0; 35]).expect("writable");
    let refusal = model.check().expect_err("its weights are cut");
    assert!(format!("{refusal:#}").contains("holds 35 bytes instead of 36"), "{refusal:#}");
}

#[test]
fn a_file_cut_anywhere_is_refused() {
    let sound = sample();
    for length in 0..sound.len() {
        assert!(parse(&sound[..length]).is_err(), "accepted when cut at {length}");
    }
}

#[test]
fn a_corrupted_byte_never_panics() {
    let sound = sample();
    for position in 0..sound.len() {
        for value in [0x00, 0x7f, 0x80, 0xff] {
            let mut corrupted = sound.clone();
            corrupted[position] = value;
            let _ = parse(&corrupted);
        }
    }
}

#[test]
fn a_refusal_says_what_is_wrong() {
    let huge = {
        let mut bytes = tensor("block0.layer0.layer", &[0; 4]);
        let sizes = 12 + "block0.layer0.layer".len();
        for (index, field) in [u64::MAX, u64::MAX, u64::MAX - 40].into_iter().enumerate() {
            bytes[sizes + 8 * index..][..8].copy_from_slice(&field.to_le_bytes());
        }
        bytes
    };
    let small = |tensors: &[Vec<u8>]| dll("WEIGHTS_CC_SMALL_FP8", &weights(tensors));

    assert!(failure(b"not a DLL").contains("not a 64-bit Windows DLL"));
    assert!(failure(&dll("ICON", &[])).contains("no DLSS 5 network"));
    assert!(failure(&dll("WEIGHTS_HT", &weights(&[]))).contains("unknown weights format"));
    assert!(failure(&small(&[huge])).contains("bytes needed"));
    assert!(failure(&small(&[tensor("block0.layer0.\"", &[0; 4])])).contains("unexpected name"));
}
