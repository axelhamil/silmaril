//! How long the tensors of a network must be.
//!
//! The engine has its architecture written in its code. It reads some tensors, on the GPU, without a look at their
//! length: a short one, out of an altered DLL, could lose the device. Both networks have the same blocks in the same
//! order, only repeated more or less, and the lengths are those of NVIDIA's DLL.

use std::{collections::HashMap, iter};

use anyhow::{Context, ensure};
use silmaril_settings::Network;

/// The same block, several times in a row.
struct Run {
    small: usize,
    full: usize,
    /// In bytes, one tensor per layer.
    layers: &'static [usize],
}

const fn run(small: usize, full: usize, layers: &'static [usize]) -> Run {
    Run { small, full, layers }
}

const RUNS: [Run; 23] = [
    run(1, 1, &[21_696]),
    run(1, 3, &[20_672]),
    run(1, 1, &[22_720]),
    run(1, 3, &[61_760]),
    run(1, 1, &[69_936]),
    run(1, 5, &[197_184]),
    run(1, 1, &[229_936]),
    run(1, 7, &[689_232]),
    run(1, 1, &[820_288]),
    run(1, 7, &[524_288, 263_168, 917_568, 263_168]),
    run(1, 1, &[524_288, 263_168, 917_568, 263_168, 524_304]),
    run(8, 8, &[4_194_320, 4_196_352, 3_145_856, 2, 1_050_624]),
    run(1, 1, &[525_312]),
    run(2, 8, &[524_288, 263_168, 917_568, 263_168]),
    run(1, 1, &[820_784]),
    run(1, 7, &[689_232]),
    run(1, 1, &[230_176]),
    run(1, 5, &[197_184]),
    run(1, 1, &[70_048]),
    run(1, 3, &[61_760]),
    run(1, 1, &[22_784]),
    run(1, 3, &[20_672]),
    run(1, 1, &[21_808]),
];

/// Refuses a network with a tensor that is missing or too short. `tensors` holds their names and lengths.
pub fn check<'a>(
    network: Network,
    block_count: usize,
    tensors: impl Iterator<Item = (&'a str, usize)>,
) -> anyhow::Result<()> {
    // The engine takes its architecture from that number.
    let expected = blocks(network).count();
    ensure!(block_count == expected, "it has {block_count} blocks instead of {expected}");

    let mut lengths = HashMap::new();
    for (name, length) in tensors {
        let shortest = lengths.entry(name).or_insert(length);
        *shortest = length.min(*shortest);
    }

    for (name, needed) in needed(network) {
        let length = *lengths.get(name.as_str()).with_context(|| format!("{name} is missing"))?;
        ensure!(length >= needed, "{name} has {length} bytes instead of {needed}");
    }
    Ok(())
}

fn needed(network: Network) -> impl Iterator<Item = (String, usize)> {
    blocks(network).enumerate().flat_map(|(block, layers)| {
        let name = move |layer| format!("block{block}.layer{layer}.layer");
        layers.iter().enumerate().map(move |(layer, &length)| (name(layer), length))
    })
}

fn blocks(network: Network) -> impl Iterator<Item = &'static [usize]> {
    RUNS.iter().flat_map(move |run| {
        let times = match network {
            Network::Small => run.small,
            Network::Full => run.full,
        };
        iter::repeat_n(run.layers, times)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(network: Network, block_count: usize, tensors: &[(String, usize)]) -> Option<String> {
        let tensors = tensors.iter().map(|(name, length)| (name.as_str(), *length));
        check(network, block_count, tensors).err().map(|error| error.to_string())
    }

    #[test]
    fn a_tensor_missing_or_cut_anywhere_is_refused() {
        for (network, block_count, tensor_count) in [(Network::Small, 31, 76), (Network::Full, 71, 152)] {
            let sound: Vec<_> = needed(network).collect();
            assert_eq!(sound.len(), tensor_count, "as many as in the DLL of NVIDIA");
            assert_eq!(problem(network, block_count, &sound), None);
            assert!(problem(network, 50, &sound).is_some(), "another architecture");

            for index in 0..sound.len() {
                let mut cut = sound.clone();
                cut[index].1 -= 1;
                assert!(problem(network, block_count, &cut).is_some_and(|problem| problem.contains(&cut[index].0)));

                let mut missing = sound.clone();
                let (name, _) = missing.remove(index);
                assert_eq!(problem(network, block_count, &missing), Some(format!("{name} is missing")));
            }

            for place in [0, sound.len()] {
                let mut twice = sound.clone();
                twice.insert(place, ("block4.layer0.layer".to_owned(), 16));
                assert!(problem(network, block_count, &twice).is_some(), "hidden by a sound one");
            }
        }
    }
}
