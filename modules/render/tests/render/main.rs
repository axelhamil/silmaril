//! What must hold whatever the look of the filters. Skipped on a machine without a GPU.
//!
//! One binary for all of them: the lock that keeps a network alone on the driver (`support::gpu`) only holds within a
//! process.

#[path = "../support/mod.rs"]
mod support;

mod blocks;
mod detail;
mod frame;
mod gpu;
mod grade;
mod network;
mod stability;
mod upscalers;
