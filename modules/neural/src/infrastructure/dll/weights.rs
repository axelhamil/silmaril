//! The tensor container of a weights resource.
//!
//! A `u32` magic, then for each tensor: a 12 byte header with the length of the name at +4, the name, a 28 byte header
//! with the size of the data at +16, the data, and a 16 byte trailer. The names read `block3.layer1.scale`.

use std::ops::Range;

use anyhow::{Context, bail, ensure};

const NAME_HEADER: usize = 12;
const DATA_HEADER: usize = 28;
const TRAILER: usize = 16;
/// What the two sizes that wrap the data add to it.
const SIZE_OVERHEAD: u64 = 40;
const MAX_NAME: usize = 256;
const MAX_INDEX: u32 = 1024;

#[derive(Debug)]
pub struct Tensor<'data> {
    pub name: &'data str,
    pub block: u32,
    pub layer: u32,
    pub parameter: &'data str,
    pub data: &'data [u8],
}

#[derive(Debug)]
pub struct Weights<'data> {
    pub tensors: Vec<Tensor<'data>>,
}

impl<'data> Weights<'data> {
    pub fn parse(resource: &'data [u8], magic: u32) -> anyhow::Result<Self> {
        let mut reader = Reader { bytes: resource, position: 0 };
        let found = reader.take(size_of::<u32>()).and_then(|bytes| u32_at(bytes, 0))?;
        ensure!(found == magic, "unknown weights format {found:#010x}, expected {magic:#010x}");

        let mut tensors = Vec::new();
        while reader.remaining() > TRAILER {
            let position = reader.position;
            tensors.push(Tensor::read(&mut reader).with_context(|| format!("tensor at byte {position}"))?);
        }

        ensure!(!tensors.is_empty(), "no tensor");
        Ok(Self { tensors })
    }

    pub fn block_count(&self) -> u32 {
        self.tensors.iter().map(|tensor| tensor.block + 1).max().unwrap_or(0)
    }
}

impl<'data> Tensor<'data> {
    fn read(reader: &mut Reader<'data>) -> anyhow::Result<Self> {
        let name_length = usize::try_from(u32_at(reader.take(NAME_HEADER)?, 4)?)?;
        ensure!(name_length <= MAX_NAME, "a name of {name_length} bytes");
        let name = std::str::from_utf8(reader.take(name_length)?).context("a name that is not text")?;
        let (block, layer, parameter) = split_name(name).with_context(|| format!("unexpected name {name:?}"))?;

        let header = reader.take(DATA_HEADER)?;
        let (outer, inner, size) = (u64_at(header, 0)?, u64_at(header, 8)?, u64_at(header, 16)?);
        if outer != inner || size.checked_add(SIZE_OVERHEAD) != Some(outer) {
            bail!("{name} has inconsistent sizes {outer}, {inner} and {size}");
        }
        let data = reader.take(usize::try_from(size)?).with_context(|| format!("data of {name}"))?;
        reader.take(TRAILER)?;

        Ok(Self { name, block, layer, parameter, data })
    }
}

fn split_name(name: &str) -> Option<(u32, u32, &str)> {
    let mut parts = name.splitn(3, '.');
    let block = index(parts.next()?.strip_prefix("block")?)?;
    let layer = index(parts.next()?.strip_prefix("layer")?)?;
    let parameter = parts.next()?;

    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.');
    (!parameter.is_empty() && parameter.bytes().all(is_plain)).then_some((block, layer, parameter))
}

fn index(digits: &str) -> Option<u32> {
    let is_number = digits.bytes().all(|byte| byte.is_ascii_digit());
    digits.parse().ok().filter(|&index| is_number && index < MAX_INDEX)
}

fn u32_at(bytes: &[u8], offset: usize) -> anyhow::Result<u32> {
    let field = bytes.get(offset..).and_then(|rest| rest.first_chunk()).context("truncated")?;
    Ok(u32::from_le_bytes(*field))
}

fn u64_at(bytes: &[u8], offset: usize) -> anyhow::Result<u64> {
    let field = bytes.get(offset..).and_then(|rest| rest.first_chunk()).context("truncated")?;
    Ok(u64::from_le_bytes(*field))
}

struct Reader<'data> {
    bytes: &'data [u8],
    position: usize,
}

impl<'data> Reader<'data> {
    fn remaining(&self) -> usize {
        self.bytes.len() - self.position
    }

    fn take(&mut self, length: usize) -> anyhow::Result<&'data [u8]> {
        let range = self.range(length).with_context(|| format!("{length} bytes needed, {} left", self.remaining()))?;
        self.position = range.end;
        Ok(&self.bytes[range])
    }

    fn range(&self, length: usize) -> Option<Range<usize>> {
        let end = self.position.checked_add(length)?;
        (end <= self.bytes.len()).then_some(self.position..end)
    }
}
