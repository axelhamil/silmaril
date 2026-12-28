//! The parameters PipeWire negotiates with, in their binary form: each value has a size, a type and 8 byte alignment.

const ID: u32 = 3;
const INT: u32 = 4;
const LONG: u32 = 5;
const RECTANGLE: u32 = 10;
const FRACTION: u32 = 11;
const OBJECT: u32 = 15;
const CHOICE: u32 = 19;

const FORMAT_OBJECT: u32 = 0x40003;
const BUFFERS_OBJECT: u32 = 0x40004;
const META_OBJECT: u32 = 0x40005;

const ENUM_FORMAT: u32 = 3;
pub const FORMAT: u32 = 4;
const BUFFERS: u32 = 5;
const META: u32 = 6;

const MEDIA_TYPE: u32 = 1;
const VIDEO: u32 = 2;
const MEDIA_SUBTYPE: u32 = 2;
const RAW: u32 = 1;
const VIDEO_FORMAT: u32 = 0x20001;
const VIDEO_MODIFIER: u32 = 0x20002;
const VIDEO_SIZE: u32 = 0x20003;
const VIDEO_RATE: u32 = 0x20004;
const VIDEO_MAX_RATE: u32 = 0x20005;

/// Pixel formats, in the order of the bytes. X is a byte without a meaning.
pub const RGBX: u32 = 7;
pub const BGRX: u32 = 8;
pub const RGBA: u32 = 11;
pub const BGRA: u32 = 12;

const BUFFERS_BLOCKS: u32 = 2;
const BUFFERS_DATA_KINDS: u32 = 6;
const META_KIND: u32 = 1;
const META_SIZE: u32 = 2;

const MANDATORY: u32 = 1 << 3;
const DONT_FIXATE: u32 = 1 << 4;

pub const MEM_PTR: u32 = 1;
pub const MEM_FD: u32 = 2;
pub const DMABUF: u32 = 3;
pub const VIDEO_CROP: u32 = 2;
const REGION_SIZE: i32 = 16;

const LARGEST: (u32, u32) = (16384, 16384);
/// Faster than any screen: the compositor stays the one that decides.
const FASTEST: (u32, u32) = (1000, 1);

/// Aligned as PipeWire reads it.
pub type Pod = Vec<u64>;

#[derive(Clone, Copy)]
enum Choice {
    Range = 1,
    Enum = 3,
    Flags = 4,
}

enum Value {
    One(u32, Vec<u8>),
    Choice(Choice, u32, Vec<Vec<u8>>),
}

struct Property {
    key: u32,
    flags: u32,
    value: Value,
}

/// What the two sides agreed on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Agreed {
    pub format: u32,
    pub width: u32,
    pub height: u32,
    /// `None` when the images come through memory.
    pub modifier: Option<u64>,
}

/// One pixel format, shared on the graphics card with one of `modifiers`, or through memory when there is none.
pub fn offer(format: u32, modifiers: &[u64]) -> Pod {
    let mut properties = vec![
        plain(MEDIA_TYPE, id(VIDEO)),
        plain(MEDIA_SUBTYPE, id(RAW)),
        plain(VIDEO_FORMAT, id(format)),
        plain(VIDEO_SIZE, range(RECTANGLE, [(1920, 1080), (1, 1), LARGEST].map(pair))),
        plain(VIDEO_RATE, range(FRACTION, [(0, 1), (0, 1), FASTEST].map(pair))),
        plain(VIDEO_MAX_RATE, range(FRACTION, [FASTEST, (1, 1), FASTEST].map(pair))),
    ];

    if let Some(first) = modifiers.first() {
        let values = std::iter::once(first).chain(modifiers).map(|modifier| modifier.to_ne_bytes().to_vec());
        let value = Value::Choice(Choice::Enum, LONG, values.collect());
        properties.insert(3, Property { key: VIDEO_MODIFIER, flags: MANDATORY | DONT_FIXATE, value });
    }
    object(FORMAT_OBJECT, ENUM_FORMAT, &properties)
}

pub fn buffers(shared: bool) -> Pod {
    let kinds = if shared { 1 << DMABUF } else { (1 << MEM_FD) | (1 << MEM_PTR) };
    let kinds = Value::Choice(Choice::Flags, INT, vec![int(kinds)]);

    object(BUFFERS_OBJECT, BUFFERS, &[plain(BUFFERS_BLOCKS, one(INT, int(1))), plain(BUFFERS_DATA_KINDS, kinds)])
}

/// Which part of the image is the window, for the compositors whose images are larger.
pub fn crop() -> Pod {
    object(META_OBJECT, META, &[plain(META_KIND, id(VIDEO_CROP)), plain(META_SIZE, one(INT, int(REGION_SIZE)))])
}

/// Reads a `Format` parameter. `None` when it is not one.
pub fn agreed(bytes: &[u8]) -> Option<Agreed> {
    let mut agreed = Agreed::default();
    let mut rest = bytes.get(16..)?;

    while rest.len() >= 16 {
        let key = word(rest, 0)?;
        let size = word(rest, 8)? as usize;
        let kind = word(rest, 12)?;
        let body = rest.get(16..16 + size)?;
        let value = if kind == CHOICE { body.get(16..)? } else { body };

        match key {
            VIDEO_FORMAT => agreed.format = word(value, 0)?,
            VIDEO_SIZE => (agreed.width, agreed.height) = (word(value, 0)?, word(value, 4)?),
            VIDEO_MODIFIER => agreed.modifier = Some(u64::from_ne_bytes(value.get(..8)?.try_into().ok()?)),
            _ => {}
        }
        rest = rest.get(16 + size.next_multiple_of(8)..).unwrap_or_default();
    }
    (agreed.width > 0 && agreed.height > 0).then_some(agreed)
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_ne_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn plain(key: u32, value: Value) -> Property {
    Property { key, flags: 0, value }
}

fn one(kind: u32, bytes: Vec<u8>) -> Value {
    Value::One(kind, bytes)
}

fn id(value: u32) -> Value {
    one(ID, value.to_ne_bytes().to_vec())
}

fn int(value: i32) -> Vec<u8> {
    value.to_ne_bytes().to_vec()
}

fn pair((first, second): (u32, u32)) -> Vec<u8> {
    [first.to_ne_bytes(), second.to_ne_bytes()].concat()
}

/// Default, smallest, largest.
fn range(kind: u32, values: [Vec<u8>; 3]) -> Value {
    Value::Choice(Choice::Range, kind, values.into())
}

fn object(kind: u32, id: u32, properties: &[Property]) -> Pod {
    let mut body = [kind.to_ne_bytes(), id.to_ne_bytes()].concat();
    for property in properties {
        body.extend(pair((property.key, property.flags)));
        match &property.value {
            Value::One(kind, bytes) => push(&mut body, *kind, bytes),
            Value::Choice(choice, kind, values) => {
                let size = values.first().map_or(0, Vec::len) as u32;
                let head = [pair((*choice as u32, 0)), pair((size, *kind))].concat();
                push(&mut body, CHOICE, &[head, values.concat()].concat());
            }
        }
    }

    let mut bytes = Vec::new();
    push(&mut bytes, OBJECT, &body);
    bytes.as_chunks().0.iter().map(|chunk| u64::from_ne_bytes(*chunk)).collect()
}

fn push(into: &mut Vec<u8>, kind: u32, body: &[u8]) {
    into.extend(pair((body.len() as u32, kind)));
    into.extend(body);
    into.resize(into.len().next_multiple_of(8), 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What PipeWire 1.6 handed to this program once the format was agreed, one property per line.
    #[rustfmt::skip]
    const AGREED: [u32; 82] = [
        320, 15, 0x40003, 4,
        1, 0, 20, 19, 0, 0, 4, 3, 2, 0,
        2, 0, 20, 19, 0, 0, 4, 3, 1, 0,
        0x20001, 0, 20, 19, 0, 0, 4, 3, 8, 0,
        0x20002, 8, 40, 19, 0, 0, 8, 5, 0x0060_6014, 0x0300_0000, 0x0060_6014, 0x0300_0000, 0x0060_6014, 0x0300_0000,
        0x20003, 0, 24, 19, 0, 0, 8, 10, 1280, 536,
        0x20004, 0, 24, 19, 0, 0, 8, 11, 0, 1,
        0x20005, 0, 40, 19, 0, 0, 8, 11, 60, 1, 1, 1, 60, 1,
    ];
    const END_OF_SIZE: usize = 232;

    #[test]
    fn an_agreement_is_read_and_a_cut_one_refused() {
        let real: Vec<u8> = AGREED.iter().flat_map(|word| word.to_ne_bytes()).collect();
        let modifier = Some(0x0300_0000_0060_6014);
        assert_eq!(agreed(&real), Some(Agreed { format: BGRX, width: 1280, height: 536, modifier }));

        for length in 0..END_OF_SIZE {
            assert_eq!(agreed(&real[..length]), None, "{length} bytes");
        }

        let offered: Vec<u8> =
            offer(BGRX, &[0x0300_0000_0060_6014]).iter().flat_map(|word| word.to_ne_bytes()).collect();
        assert_eq!(agreed(&offered), Some(Agreed { format: BGRX, width: 1920, height: 1080, modifier }));
    }
}
