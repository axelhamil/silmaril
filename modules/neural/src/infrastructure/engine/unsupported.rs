//! Stands in for the engine where it does not exist: a pass can never be built.

use std::{convert::Infallible, time::Duration};

use ash::vk;

use crate::{Conditioning, Unsupported, VulkanHandles, model::Model};

pub struct Pass(Infallible);

impl Pass {
    /// # Safety
    /// None is needed: nothing is dereferenced.
    pub unsafe fn new(_: VulkanHandles, _: &Model, _: u32, _: u32) -> anyhow::Result<Self> {
        Err(Unsupported::Platform.into())
    }

    pub fn input(&self) -> vk::Buffer {
        match self.0 {}
    }

    pub fn history(&self) -> vk::Buffer {
        match self.0 {}
    }

    pub fn output(&self) -> vk::Buffer {
        match self.0 {}
    }

    pub fn full_size(&self) -> (u32, u32) {
        match self.0 {}
    }

    pub fn blend_scale(&self) -> f32 {
        match self.0 {}
    }

    /// # Safety
    /// None is needed: a pass cannot exist.
    pub unsafe fn run(&mut self, _: &Conditioning, _: u32) -> anyhow::Result<Duration> {
        match self.0 {}
    }
}
