//! What the engine asks of a Vulkan device: whether a GPU can run it, and how to turn it on at device creation.

use std::{
    ffi::{CStr, c_void},
    mem::{offset_of, size_of},
    ptr,
};

use ash::vk;

const MINIMUM_API: u32 = vk::API_VERSION_1_3;
/// The kernels target `sm_89`, the RTX 40 generation.
const MINIMUM_COMPUTE_CAPABILITY: (u32, u32) = (8, 9);

// Newer than the headers ash 0.38 was generated from.
const SHADER_FLOAT8: vk::StructureType = vk::StructureType::from_raw(1_000_567_000);
const COOPERATIVE_MATRIX_2: vk::StructureType = vk::StructureType::from_raw(1_000_593_000);

const EXTENSIONS: &[&CStr] = &[
    ash::khr::cooperative_matrix::NAME,
    c"VK_NV_cooperative_matrix2",
    c"VK_EXT_shader_float8",
    ash::nv::cuda_kernel_launch::NAME,
    // Only its properties are read: the number of SMs sizes the dispatches.
    ash::nv::shader_sm_builtins::NAME,
];

/// Why a physical device cannot run the engine.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Unsupported {
    #[error("the neural engine only runs on Linux")]
    Platform,
    #[error("the GPU driver offers Vulkan {major}.{minor}, the neural engine needs 1.3")]
    ApiVersion { major: u32, minor: u32 },
    #[error("the GPU driver lacks {0}: an NVIDIA RTX 40 or newer with a recent driver is needed")]
    Extension(&'static str),
    #[error("the GPU lacks the Vulkan feature {0}: an NVIDIA RTX 40 or newer with a recent driver is needed")]
    Feature(&'static str),
    #[error("the GPU has CUDA compute capability {major}.{minor}, the neural engine needs 8.9 (RTX 40 or newer)")]
    ComputeCapability { major: u32, minor: u32 },
    #[error("the GPU driver could not be queried: {0}")]
    Query(vk::Result),
}

/// Device extensions the engine needs. A device lacking one cannot run it. Empty off Linux.
pub fn required_extensions() -> &'static [&'static CStr] {
    if crate::SUPPORTED { EXTENSIONS } else { &[] }
}

/// Tells whether a physical device can run the engine, and what is missing when it cannot.
///
/// # Safety
/// `physical_device` must belong to `instance`, created for Vulkan 1.1 or later.
pub unsafe fn check_device(instance: &ash::Instance, physical_device: vk::PhysicalDevice) -> Result<(), Unsupported> {
    if !crate::SUPPORTED {
        return Err(Unsupported::Platform);
    }

    // SAFETY: the caller vouches for both handles.
    unsafe {
        check_api_version(instance, physical_device)?;
        check_extensions(instance, physical_device)?;
        check_features(instance, physical_device)?;
        check_compute_capability(instance, physical_device)
    }
}

/// # Safety
/// As [`check_device`].
unsafe fn check_api_version(instance: &ash::Instance, device: vk::PhysicalDevice) -> Result<(), Unsupported> {
    // SAFETY: guaranteed by the caller.
    let version = unsafe { instance.get_physical_device_properties(device) }.api_version;
    if version >= MINIMUM_API {
        return Ok(());
    }

    Err(Unsupported::ApiVersion { major: vk::api_version_major(version), minor: vk::api_version_minor(version) })
}

/// # Safety
/// As [`check_device`].
unsafe fn check_extensions(instance: &ash::Instance, device: vk::PhysicalDevice) -> Result<(), Unsupported> {
    // SAFETY: guaranteed by the caller.
    let available = unsafe { instance.enumerate_device_extension_properties(device) }.map_err(Unsupported::Query)?;
    let is_available = |name: &CStr| available.iter().any(|extension| extension.extension_name_as_c_str() == Ok(name));

    match EXTENSIONS.iter().find(|name| !is_available(name)) {
        Some(missing) => Err(Unsupported::Extension(missing.to_str().unwrap_or("a required extension"))),
        None => Ok(()),
    }
}

/// # Safety
/// As [`check_device`], on a device that has every extension of [`EXTENSIONS`].
unsafe fn check_features(instance: &ash::Instance, device: vk::PhysicalDevice) -> Result<(), Unsupported> {
    let mut structs = FEATURE_STRUCTS.map(FeatureStruct::empty);
    let mut features = vk::PhysicalDeviceFeatures2::default();
    for block in &mut structs {
        block.next = features.p_next;
        features.p_next = ptr::from_mut(block).cast();
    }

    // SAFETY: the chain holds one live struct per known type, each at least as large as Vulkan expects.
    unsafe { instance.get_physical_device_features2(device, &mut features) };

    if features.features.shader_int16 == vk::FALSE {
        return Err(Unsupported::Feature("shaderInt16"));
    }

    let is_supported = |feature: &&Feature| {
        structs.iter().any(|block| block.kind == feature.kind && block.flags[feature.flag] == vk::TRUE)
    };
    match FEATURES.iter().find(|feature| !is_supported(feature)) {
        Some(missing) => Err(Unsupported::Feature(missing.name)),
        None => Ok(()),
    }
}

/// # Safety
/// As [`check_device`], on a device that has every extension of [`EXTENSIONS`].
unsafe fn check_compute_capability(instance: &ash::Instance, device: vk::PhysicalDevice) -> Result<(), Unsupported> {
    let mut cuda = vk::PhysicalDeviceCudaKernelLaunchPropertiesNV::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut cuda);
    // SAFETY: guaranteed by the caller.
    unsafe { instance.get_physical_device_properties2(device, &mut properties) };

    let (major, minor) = (cuda.compute_capability_major, cuda.compute_capability_minor);
    if (major, minor) < MINIMUM_COMPUTE_CAPABILITY {
        return Err(Unsupported::ComputeCapability { major, minor });
    }

    Ok(())
}

const MAX_FLAGS: usize = 7;
const STRUCT_COUNT: usize = 12;

/// Any of the feature structs: Vulkan lays them all out as a header followed by booleans. Room is left for the largest
/// one the engine uses.
#[repr(C)]
#[derive(Clone, Copy)]
struct FeatureStruct {
    kind: vk::StructureType,
    next: *mut c_void,
    flags: [vk::Bool32; MAX_FLAGS],
}

impl FeatureStruct {
    const fn empty(kind: vk::StructureType) -> Self {
        Self { kind, next: ptr::null_mut(), flags: [vk::FALSE; MAX_FLAGS] }
    }
}

const FEATURE_STRUCTS: [vk::StructureType; STRUCT_COUNT] = [
    vk::StructureType::PHYSICAL_DEVICE_16BIT_STORAGE_FEATURES,
    vk::StructureType::PHYSICAL_DEVICE_8BIT_STORAGE_FEATURES,
    vk::StructureType::PHYSICAL_DEVICE_SHADER_FLOAT16_INT8_FEATURES,
    vk::StructureType::PHYSICAL_DEVICE_VULKAN_MEMORY_MODEL_FEATURES,
    vk::StructureType::PHYSICAL_DEVICE_BUFFER_DEVICE_ADDRESS_FEATURES,
    vk::StructureType::PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_FEATURES,
    vk::StructureType::PHYSICAL_DEVICE_SYNCHRONIZATION_2_FEATURES,
    vk::StructureType::PHYSICAL_DEVICE_MAINTENANCE_4_FEATURES,
    vk::StructureType::PHYSICAL_DEVICE_COOPERATIVE_MATRIX_FEATURES_KHR,
    vk::StructureType::PHYSICAL_DEVICE_CUDA_KERNEL_LAUNCH_FEATURES_NV,
    COOPERATIVE_MATRIX_2,
    SHADER_FLOAT8,
];

/// One boolean the engine needs on.
struct Feature {
    name: &'static str,
    kind: vk::StructureType,
    flag: usize,
    /// Where the same boolean lives in the `VkPhysicalDeviceVulkanXXFeatures` that absorbed it.
    promoted: Option<(vk::StructureType, usize)>,
}

const HEADER: usize = size_of::<vk::BaseOutStructure>();

/// Index of a boolean from its offset in its struct.
const fn flag(offset: usize) -> usize {
    (offset - HEADER) / size_of::<vk::Bool32>()
}

macro_rules! feature {
    ($name:literal, $kind:ident, $struct:ident.$field:ident) => {
        Feature {
            name: $name,
            kind: vk::StructureType::$kind,
            flag: flag(offset_of!(vk::$struct, $field)),
            promoted: None,
        }
    };
    ($name:literal, $kind:ident, $struct:ident.$field:ident, $core_kind:ident, $core:ident) => {
        Feature {
            promoted: Some((vk::StructureType::$core_kind, flag(offset_of!(vk::$core, $field)))),
            ..feature!($name, $kind, $struct.$field)
        }
    };
    ($name:literal, $kind:expr, $flag:literal) => {
        Feature { name: $name, kind: $kind, flag: $flag, promoted: None }
    };
}

/// Every boolean but `shaderInt16`, which lives in the core struct.
#[rustfmt::skip]
const FEATURES: &[Feature] = &[
    feature!("storageBuffer16BitAccess", PHYSICAL_DEVICE_16BIT_STORAGE_FEATURES, PhysicalDevice16BitStorageFeatures.storage_buffer16_bit_access, PHYSICAL_DEVICE_VULKAN_1_1_FEATURES, PhysicalDeviceVulkan11Features),
    feature!("storageBuffer8BitAccess", PHYSICAL_DEVICE_8BIT_STORAGE_FEATURES, PhysicalDevice8BitStorageFeatures.storage_buffer8_bit_access, PHYSICAL_DEVICE_VULKAN_1_2_FEATURES, PhysicalDeviceVulkan12Features),
    feature!("shaderFloat16", PHYSICAL_DEVICE_SHADER_FLOAT16_INT8_FEATURES, PhysicalDeviceShaderFloat16Int8Features.shader_float16, PHYSICAL_DEVICE_VULKAN_1_2_FEATURES, PhysicalDeviceVulkan12Features),
    feature!("shaderInt8", PHYSICAL_DEVICE_SHADER_FLOAT16_INT8_FEATURES, PhysicalDeviceShaderFloat16Int8Features.shader_int8, PHYSICAL_DEVICE_VULKAN_1_2_FEATURES, PhysicalDeviceVulkan12Features),
    feature!("vulkanMemoryModel", PHYSICAL_DEVICE_VULKAN_MEMORY_MODEL_FEATURES, PhysicalDeviceVulkanMemoryModelFeatures.vulkan_memory_model, PHYSICAL_DEVICE_VULKAN_1_2_FEATURES, PhysicalDeviceVulkan12Features),
    feature!("bufferDeviceAddress", PHYSICAL_DEVICE_BUFFER_DEVICE_ADDRESS_FEATURES, PhysicalDeviceBufferDeviceAddressFeatures.buffer_device_address, PHYSICAL_DEVICE_VULKAN_1_2_FEATURES, PhysicalDeviceVulkan12Features),
    feature!("subgroupSizeControl", PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_FEATURES, PhysicalDeviceSubgroupSizeControlFeatures.subgroup_size_control, PHYSICAL_DEVICE_VULKAN_1_3_FEATURES, PhysicalDeviceVulkan13Features),
    feature!("computeFullSubgroups", PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_FEATURES, PhysicalDeviceSubgroupSizeControlFeatures.compute_full_subgroups, PHYSICAL_DEVICE_VULKAN_1_3_FEATURES, PhysicalDeviceVulkan13Features),
    feature!("synchronization2", PHYSICAL_DEVICE_SYNCHRONIZATION_2_FEATURES, PhysicalDeviceSynchronization2Features.synchronization2, PHYSICAL_DEVICE_VULKAN_1_3_FEATURES, PhysicalDeviceVulkan13Features),
    feature!("maintenance4", PHYSICAL_DEVICE_MAINTENANCE_4_FEATURES, PhysicalDeviceMaintenance4Features.maintenance4, PHYSICAL_DEVICE_VULKAN_1_3_FEATURES, PhysicalDeviceVulkan13Features),
    feature!("cooperativeMatrix", PHYSICAL_DEVICE_COOPERATIVE_MATRIX_FEATURES_KHR, PhysicalDeviceCooperativeMatrixFeaturesKHR.cooperative_matrix),
    feature!("cudaKernelLaunchFeatures", PHYSICAL_DEVICE_CUDA_KERNEL_LAUNCH_FEATURES_NV, PhysicalDeviceCudaKernelLaunchFeaturesNV.cuda_kernel_launch_features),
    feature!("cooperativeMatrixWorkgroupScope", COOPERATIVE_MATRIX_2, 0),
    feature!("cooperativeMatrixFlexibleDimensions", COOPERATIVE_MATRIX_2, 1),
    feature!("cooperativeMatrixConversions", COOPERATIVE_MATRIX_2, 3),
    feature!("cooperativeMatrixPerElementOperations", COOPERATIVE_MATRIX_2, 4),
    feature!("cooperativeMatrixTensorAddressing", COOPERATIVE_MATRIX_2, 5),
    feature!("shaderFloat8", SHADER_FLOAT8, 0),
    feature!("shaderFloat8CooperativeMatrix", SHADER_FLOAT8, 1),
];

/// The feature structs handed to `vkCreateDevice`, which must return before this is dropped.
pub struct DeviceFeatures {
    core: vk::PhysicalDeviceFeatures,
    structs: [FeatureStruct; STRUCT_COUNT],
}

impl Default for DeviceFeatures {
    fn default() -> Self {
        Self { core: vk::PhysicalDeviceFeatures::default(), structs: FEATURE_STRUCTS.map(FeatureStruct::empty) }
    }
}

impl DeviceFeatures {
    /// Turns the engine's features on in `info` and turns none off. Vulkan refuses the same struct twice in a chain, so
    /// a feature whose struct `info` already carries, on its own or as `VkPhysicalDeviceVulkanXXFeatures`, is switched on
    /// in place; the others are added. Call it last, once nobody else will add a struct. Off Linux, `info` is untouched.
    ///
    /// # Safety
    /// The structs chained to `info` must be live and writable, as they are when added through `push_next`.
    pub unsafe fn enable<'a>(&'a mut self, mut info: vk::DeviceCreateInfo<'a>) -> vk::DeviceCreateInfo<'a> {
        if !crate::SUPPORTED {
            return info;
        }

        *self = Self::default();
        // SAFETY: the caller vouches for the chain, and `self` is borrowed for as long as `info` lives.
        unsafe {
            self.enable_int16(&mut info);
            self.enable_chained(&mut info);
        }

        info
    }

    /// # Safety
    /// As [`Self::enable`].
    unsafe fn enable_int16(&mut self, info: &mut vk::DeviceCreateInfo<'_>) {
        // SAFETY: guaranteed by the caller.
        let chained = unsafe { find(info.p_next, vk::StructureType::PHYSICAL_DEVICE_FEATURES_2) };
        if let Some(features) = chained {
            // SAFETY: the structure type tells what the pointer is.
            unsafe { (*features.cast::<vk::PhysicalDeviceFeatures2>()).features.shader_int16 = vk::TRUE };
            return;
        }

        // SAFETY: null or valid, says Vulkan.
        self.core = unsafe { info.p_enabled_features.as_ref() }.copied().unwrap_or_default();
        self.core.shader_int16 = vk::TRUE;
        info.p_enabled_features = &self.core;
    }

    /// # Safety
    /// As [`Self::enable`].
    unsafe fn enable_chained(&mut self, info: &mut vk::DeviceCreateInfo<'_>) {
        let theirs = info.p_next;

        for feature in FEATURES {
            // SAFETY: guaranteed by the caller.
            if unsafe { switch_on(theirs, feature) } {
                continue;
            }
            for block in self.structs.iter_mut().filter(|block| block.kind == feature.kind) {
                block.flags[feature.flag] = vk::TRUE;
            }
        }

        for block in self.structs.iter_mut().filter(|block| block.flags.contains(&vk::TRUE)) {
            block.next = info.p_next.cast_mut();
            info.p_next = ptr::from_mut(block).cast();
        }
    }
}

/// Turns a feature on in the struct of the chain that carries it, if any.
///
/// # Safety
/// The structs chained from `chain` must be live and writable.
unsafe fn switch_on(chain: *const c_void, feature: &Feature) -> bool {
    let candidates = [Some((feature.kind, feature.flag)), feature.promoted];
    for (kind, flag) in candidates.into_iter().flatten() {
        // SAFETY: guaranteed by the caller.
        let Some(found) = (unsafe { find(chain, kind) }) else { continue };

        // SAFETY: a struct of this type holds a boolean at this index after its header.
        unsafe { found.byte_add(HEADER).cast::<vk::Bool32>().add(flag).write(vk::TRUE) };
        return true;
    }

    false
}

/// Finds a struct in a chain by its type.
///
/// # Safety
/// The structs chained from `chain` must be live.
unsafe fn find(chain: *const c_void, kind: vk::StructureType) -> Option<*mut c_void> {
    let mut current = chain.cast_mut().cast::<vk::BaseOutStructure>();
    while !current.is_null() {
        // SAFETY: guaranteed by the caller, every chained struct starting with this header.
        let header = unsafe { &*current };
        if header.s_type == kind {
            return Some(current.cast());
        }
        current = header.p_next.cast();
    }

    None
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    fn kinds(info: &vk::DeviceCreateInfo<'_>) -> Vec<vk::StructureType> {
        let mut kinds = Vec::new();
        let mut current = info.p_next.cast::<vk::BaseInStructure>();
        // SAFETY: the tests only chain live structs.
        while let Some(header) = unsafe { current.as_ref() } {
            kinds.push(header.s_type);
            current = header.p_next;
        }
        kinds
    }

    #[test]
    fn a_struct_already_chained_is_completed_and_never_repeated() {
        let core = vk::PhysicalDeviceFeatures::default().independent_blend(true);
        let mut storage = vk::PhysicalDevice16BitStorageFeatures::default().storage_push_constant16(true);
        let mut subgroups = vk::PhysicalDeviceSubgroupSizeControlFeatures::default();
        let info =
            vk::DeviceCreateInfo::default().enabled_features(&core).push_next(&mut storage).push_next(&mut subgroups);

        let mut ours = DeviceFeatures::default();
        // SAFETY: everything chained is a live local.
        let info = unsafe { ours.enable(info) };

        let mut found = kinds(&info);
        assert_eq!(found.len(), STRUCT_COUNT);
        found.sort();
        found.dedup();
        assert_eq!(found.len(), STRUCT_COUNT);

        // SAFETY: set by `enable` to a struct that is still alive.
        let enabled = unsafe { &*info.p_enabled_features };
        assert_eq!((enabled.independent_blend, enabled.shader_int16), (vk::TRUE, vk::TRUE));
        assert_eq!((storage.storage_buffer16_bit_access, storage.storage_push_constant16), (vk::TRUE, vk::TRUE));
        assert_eq!((subgroups.subgroup_size_control, subgroups.compute_full_subgroups), (vk::TRUE, vk::TRUE));
    }

    #[test]
    fn a_promoted_struct_takes_the_features_it_absorbed() {
        let mut features = vk::PhysicalDeviceFeatures2::default();
        let mut vulkan12 = vk::PhysicalDeviceVulkan12Features::default().timeline_semaphore(true);
        let info = vk::DeviceCreateInfo::default().push_next(&mut vulkan12).push_next(&mut features);

        let mut ours = DeviceFeatures::default();
        // SAFETY: everything chained is a live local.
        let info = unsafe { ours.enable(info) };

        let found = kinds(&info);
        assert!(!found.contains(&vk::StructureType::PHYSICAL_DEVICE_SHADER_FLOAT16_INT8_FEATURES));
        assert!(!found.contains(&vk::StructureType::PHYSICAL_DEVICE_BUFFER_DEVICE_ADDRESS_FEATURES));
        assert!(info.p_enabled_features.is_null());
        assert_eq!(features.features.shader_int16, vk::TRUE);
        assert_eq!((vulkan12.shader_float16, vulkan12.shader_int8), (vk::TRUE, vk::TRUE));
        assert_eq!((vulkan12.buffer_device_address, vulkan12.vulkan_memory_model), (vk::TRUE, vk::TRUE));
        assert_eq!(vulkan12.timeline_semaphore, vk::TRUE);
    }
}
