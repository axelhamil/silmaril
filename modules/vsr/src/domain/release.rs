/// What NVIDIA publishes, pinned: another version may change the interface or the look.
#[derive(Clone, Copy, Debug)]
pub struct Release {
    pub version: &'static str,
    /// On NVIDIA's own Python package index.
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    /// Once unpacked.
    pub unpacked_bytes: u64,
    pub license_urls: [&'static str; 2],
}

pub const RELEASE: Release = Release {
    version: "0.2.0.0",
    url: "https://pypi.nvidia.com/nvidia-vfx/nvidia_vfx-0.2.0.0-cp312-abi3-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl",
    sha256: "0252866a7b798a6f92c8543443d88f716e8c5bbc6a7ddd77a2754728dada9fa8",
    bytes: 443_100_523,
    unpacked_bytes: 607_865_334,
    license_urls: [
        "https://www.nvidia.com/en-us/agreements/enterprise-software/nvidia-software-license-agreement/",
        "https://www.nvidia.com/en-us/agreements/enterprise-software/product-specific-terms-for-ai-products/",
    ],
};
