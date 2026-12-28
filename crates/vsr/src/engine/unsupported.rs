//! Stands in for the engine where it does not exist: an effect can never be built.

use std::convert::Infallible;

use anyhow::bail;

use crate::{Level, Package, PictureBuffer, VulkanDevice};

pub struct Effect(Infallible);

impl Effect {
    /// # Safety
    /// None is needed: nothing is dereferenced.
    pub unsafe fn new(_: VulkanDevice, _: &Package, _: (u32, u32), _: (u32, u32), _: Level) -> anyhow::Result<Self> {
        bail!("RTX Video needs Linux on a 64-bit PC and an NVIDIA RTX card")
    }

    pub fn input(&self) -> PictureBuffer {
        match self.0 {}
    }

    pub fn output(&self) -> PictureBuffer {
        match self.0 {}
    }

    pub fn free_memory(&self) -> anyhow::Result<u64> {
        match self.0 {}
    }

    pub fn run(&mut self) -> anyhow::Result<()> {
        match self.0 {}
    }
}
