/// What NVIDIA publishes, for the user to accept or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackageOffer {
    pub version: &'static str,
    pub url: &'static str,
    pub license_urls: &'static [&'static str],
    pub download_bytes: u64,
    pub disk_bytes: u64,
}

/// To show before asking for an agreement.
pub const LICENSE_NOTICE: &str = "RTX Video is software of NVIDIA, under NVIDIA's own licence and not the MIT one of \
                                  Silmaril, which is neither made nor endorsed by NVIDIA. Among other terms, you may \
                                  use it on NVIDIA hardware, and may not pass it on, take it apart, or publish \
                                  measurements of it. Read the licence first.";

const MEGABYTE: u64 = 1_000_000;

pub fn megabytes(bytes: u64) -> u64 {
    (bytes + MEGABYTE / 2) / MEGABYTE
}
