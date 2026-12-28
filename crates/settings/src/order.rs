//! The order the picture goes through the blocks that can change place.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A treatment that can go before or after the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Block {
    /// Smoothing of the stairs of slanted edges.
    Edges,
    /// The lines of animation.
    Restore,
    /// DLSS 5.
    Neural,
    Deband,
    /// Takes the picture from the size of the source to that of the output.
    Upscale,
    Sharpness,
    Color,
}

impl Block {
    /// In the default order.
    pub const ALL: [Self; 7] =
        [Self::Edges, Self::Restore, Self::Neural, Self::Deband, Self::Upscale, Self::Sharpness, Self::Color];

    /// As written in the settings file and on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Edges => "edges",
            Self::Restore => "restore",
            Self::Neural => "neural",
            Self::Deband => "deband",
            Self::Upscale => "upscale",
            Self::Sharpness => "sharpness",
            Self::Color => "color",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        // What the block was called while it also removed noise.
        if name == "denoise" {
            return Some(Self::Edges);
        }
        Self::ALL.into_iter().find(|block| block.name() == name)
    }
}

/// Every [`Block`], once each, in the order they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order([Block; Block::ALL.len()]);

impl Default for Order {
    fn default() -> Self {
        Self(Block::ALL)
    }
}

impl Order {
    /// Keeps the order of `blocks`. A repeated one counts once, and a missing one goes back after all those it follows
    /// by default: a list written before a block existed still loads, and sharpness never slips before DLSS 5.
    pub fn repaired(blocks: impl IntoIterator<Item = Block>) -> Self {
        let mut order: Vec<Block> = Vec::with_capacity(Block::ALL.len());
        for block in blocks {
            if !order.contains(&block) {
                order.push(block);
            }
        }

        for (index, block) in Block::ALL.into_iter().enumerate() {
            if order.contains(&block) {
                continue;
            }
            let last_before = order.iter().rposition(|other| Block::ALL[..index].contains(other));
            order.insert(last_before.map_or(0, |last| last + 1), block);
        }

        order.try_into().map(Self).unwrap_or_default()
    }

    pub fn blocks(self) -> impl DoubleEndedIterator<Item = Block> + ExactSizeIterator {
        self.0.into_iter()
    }

    pub fn position(self, block: Block) -> usize {
        self.0.iter().position(|other| *other == block).unwrap_or(0)
    }

    pub fn is_before(self, first: Block, second: Block) -> bool {
        self.position(first) < self.position(second)
    }

    /// Takes `block` out and puts it back so that it ends at `position`. Past the end, it goes last.
    pub fn move_to(&mut self, block: Block, position: usize) {
        let (from, to) = (self.position(block), position.min(self.0.len() - 1));

        if from < to {
            self.0[from..=to].rotate_left(1);
        } else {
            self.0[to..=from].rotate_right(1);
        }
    }
}

impl Serialize for Order {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Order {
    /// An unknown name is dropped, not refused: it may come from a newer version.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let names = Vec::<String>::deserialize(deserializer)?;
        Ok(Self::repaired(names.iter().filter_map(|name| Block::named(name))))
    }
}

#[cfg(test)]
mod tests {
    use serde::de::{IntoDeserializer, value::Error};

    use super::*;

    fn read(names: &[&str]) -> Vec<&'static str> {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        let order: Result<Order, Error> = Order::deserialize(names.into_deserializer());
        names_of(order.expect("a list of names always loads"))
    }

    fn names_of(order: Order) -> Vec<&'static str> {
        order.blocks().map(Block::name).collect()
    }

    #[test]
    fn a_complete_order_is_kept() {
        let order = ["upscale", "color", "neural", "restore", "deband", "sharpness", "edges"];

        assert_eq!(read(&order), order);
    }

    #[test]
    fn a_missing_block_goes_back_to_its_default_place() {
        assert_eq!(read(&[]), names_of(Order::default()));
        assert_eq!(
            read(&["upscale", "neural", "color"]),
            ["edges", "restore", "upscale", "neural", "deband", "sharpness", "color"]
        );
        assert_eq!(
            read(&["edges", "deband", "upscale", "neural"]),
            ["edges", "restore", "deband", "upscale", "neural", "sharpness", "color"]
        );
    }

    #[test]
    fn unknown_and_repeated_blocks_are_dropped() {
        assert_eq!(
            read(&["denoise", "upscale", "sepia", "neural", "upscale", "deband", "sharpness", "color"]),
            ["edges", "restore", "upscale", "neural", "deband", "sharpness", "color"]
        );
    }

    #[test]
    fn a_moved_block_ends_where_it_is_dropped() {
        let mut order = Order::default();

        order.move_to(Block::Neural, 4);
        assert_eq!(names_of(order), ["edges", "restore", "deband", "upscale", "neural", "sharpness", "color"]);

        order.move_to(Block::Color, 0);
        assert_eq!(names_of(order), ["color", "edges", "restore", "deband", "upscale", "neural", "sharpness"]);

        order.move_to(Block::Edges, 99);
        assert_eq!(names_of(order), ["color", "restore", "deband", "upscale", "neural", "sharpness", "edges"]);
    }

    /// The command line, the settings file and the socket must write the same word.
    #[test]
    fn a_block_has_the_same_name_everywhere() {
        for block in Block::ALL {
            let read: Result<Block, Error> = Block::deserialize(block.name().into_deserializer());
            assert_eq!(read, Ok(block));
        }
    }
}
