//! The sizes of the buffers a browser shares with its GPU process, as `/proc/<pid>/maps` lists them.
//!
//! The limit, on purpose: sizes only, never what is in them. No `mem`, `map_files`, file descriptor, `ptrace` or added
//! privilege. A command line is only tested for the type of the process, and neither kept nor logged.

use std::collections::{HashMap, HashSet};
use std::fs;

use crate::domain::video_buffer::readings;

/// What Chromium names its shared memory.
const REGION: &str = "/memfd:shared-memory-region";
/// Chromium turns at least that many buffers while a video plays. Fewer of a size are something else.
const FEWEST_BUFFERS: usize = 3;
/// It gives its own transfers sizes that are powers of two, where a few frames can fit as well: 640 by 272 takes 256 KB.
/// Small ones are never frames, and larger ones only in number.
const SMALLEST_POWER: u64 = 1 << 18;
const FEWEST_BUFFERS_OF_A_POWER: usize = 5;
/// Between the browser and its GPU process, 2 in practice.
const GENERATIONS: usize = 4;

/// The process that owns a window. It may be anything: only a Chromium one is ever known to play something.
pub struct Browser {
    process: u32,
    /// Looked for among all the processes, so kept.
    gpu_process: Option<u32>,
}

impl Browser {
    pub fn new(process: u32) -> Self {
        Self { process, gpu_process: None }
    }

    /// The videos it plays, each with the sizes it can have. Not for the thread that draws.
    pub fn playing(&mut self) -> Vec<Vec<(u32, u32)>> {
        self.gpu_process =
            self.gpu_process.filter(|process| is_gpu_process(*process)).or_else(|| gpu_process(self.process));
        let maps = self.gpu_process.and_then(|process| fs::read_to_string(format!("/proc/{process}/maps")).ok());

        let sizes = maps.map(|maps| buffer_sizes(&maps)).unwrap_or_default();
        sizes.into_iter().map(readings).filter(|readings| !readings.is_empty()).collect()
    }
}

/// Among the children of the browser, and theirs: it starts its processes through another one.
fn gpu_process(browser: u32) -> Option<u32> {
    let processes = fs::read_dir("/proc").ok()?.flatten();
    let processes = processes.filter_map(|entry| entry.file_name().to_str()?.parse().ok());
    let parents: HashMap<u32, u32> = processes.filter_map(|process| Some((process, parent(process)?))).collect();

    parents.keys().copied().find(|process| descends(*process, browser, &parents) && is_gpu_process(*process))
}

fn descends(process: u32, ancestor: u32, parents: &HashMap<u32, u32>) -> bool {
    let line = std::iter::successors(Some(process), |process| parents.get(process).copied());
    // The list is not taken at once: a reused number could make a loop.
    line.skip(1).take(GENERATIONS).any(|process| process == ancestor)
}

fn parent(process: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{process}/stat")).ok()?;
    // The name comes before, in brackets, and can hold anything.
    let (_, fields) = stat.rsplit_once(')')?;
    fields.split_whitespace().nth(1)?.parse().ok()
}

fn is_gpu_process(process: u32) -> bool {
    let command = fs::read(format!("/proc/{process}/cmdline")).unwrap_or_default();
    command.split(|byte| *byte == 0 || *byte == b' ').any(|argument| argument == b"--type=gpu-process")
}

/// The sizes that enough shared buffers have in common.
fn buffer_sizes(maps: &str) -> Vec<u64> {
    let mut buffers: HashMap<u64, HashSet<&str>> = HashMap::new();
    for (bytes, inode) in maps.lines().filter_map(shared_region) {
        buffers.entry(bytes).or_default().insert(inode);
    }

    let is_a_set = |(bytes, inodes): &(u64, HashSet<&str>)| inodes.len() >= fewest_buffers(*bytes);
    buffers.into_iter().filter(is_a_set).map(|(bytes, _)| bytes).collect()
}

fn fewest_buffers(bytes: u64) -> usize {
    match bytes.is_power_of_two() {
        true if bytes < SMALLEST_POWER => usize::MAX,
        true => FEWEST_BUFFERS_OF_A_POWER,
        false => FEWEST_BUFFERS,
    }
}

fn shared_region(line: &str) -> Option<(u64, &str)> {
    let mut fields = line.split_whitespace();
    let (start, end) = fields.next()?.split_once('-')?;
    let inode = fields.nth(3)?;
    let is_shared_memory = fields.next()?.starts_with(REGION);

    let address = |text| u64::from_str_radix(text, 16).ok();
    is_shared_memory.then_some((address(end)?.checked_sub(address(start)?)?, inode))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};

    use super::*;

    fn region(index: u64, bytes: u64, inode: u64, name: &str) -> String {
        let start = 0x7f00_0000_0000 + index * 0x1000_0000;
        format!("{start:x}-{:x} rw-s 00000000 00:01 {inode}    {name} (deleted)\n", start + bytes)
    }

    #[test]
    fn only_a_set_of_shared_buffers_is_a_video() {
        let mut maps = String::from("5581-5582 r-xp 00000000 fe:02 131 /opt/browser\nnonsense\n");
        for index in 0..5 {
            maps += &region(index, 3_112_960, 100 + index, REGION);
            maps += &region(10 + index, 618_496, 200, REGION);
            maps += &region(20 + index, 1_384_448, 300 + index, "/memfd:pulseaudio");
        }
        assert_eq!(buffer_sizes(&maps), [3_112_960], "one buffer mapped 5 times and other programs' do not count");

        let maps_with = |count, bytes| (0..count).map(|n| region(n, bytes, 100 + n, REGION)).collect::<String>();
        assert_eq!(buffer_sizes(&maps_with(4, 262_144)), [0; 0], "too few for a power of two");
        assert_eq!(buffer_sizes(&maps_with(5, 262_144)), [262_144]);
        assert_eq!(buffer_sizes(&maps_with(9, 131_072)), [0; 0], "too small for a video");
    }

    /// A process with a child, `kind` among the arguments of the child. Both end with the input of the first.
    fn process_with_child(kind: &str) -> (Child, u32) {
        let mut process = Command::new("sh")
            .args(["-c", r#"sh -c 'echo $$; read end' child "$KIND"; :"#])
            .env("KIND", kind)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("a shell");
        let mut child = String::new();
        BufReader::new(process.stdout.take().expect("piped")).read_line(&mut child).expect("a number");

        (process, child.trim().parse().expect("a number"))
    }

    #[test]
    fn only_the_gpu_process_that_the_browser_started_is_read() {
        let (mut browser, gpu) = process_with_child("--type=gpu-process");
        let (mut other, _) = process_with_child("--type=renderer");
        let this_test = std::process::id();

        assert_eq!(gpu_process(browser.id()), Some(gpu));
        assert_eq!(gpu_process(this_test), Some(gpu), "through another process");
        assert_eq!(gpu_process(other.id()), None);

        for process in [&mut browser, &mut other] {
            process.wait().expect("ended");
        }
        let loop_of_reused_numbers = HashMap::from([(30, 31), (31, 30)]);
        assert!(!descends(30, 10, &loop_of_reused_numbers));
    }
}
