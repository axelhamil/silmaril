#include "vk_context.h"

#include <algorithm>
#include <cstring>
#include <mutex>

namespace vk {

namespace {
constexpr VkDeviceSize kStagingBytes = 32ull << 20;  // 32 MiB staging window, held for the life of the context

std::mutex entryPointsMutex;
VkInstance entryPointsInstance = VK_NULL_HANDLE;
uint32_t entryPointsUsers = 0;
}  // namespace

EntryPoints::EntryPoints(VkInstance instance) {
  std::lock_guard<std::mutex> lock(entryPointsMutex);
  if (entryPointsUsers && entryPointsInstance != instance)
    throw std::runtime_error("another Vulkan instance is already running the engine");
  if (!entryPointsUsers) {
    if (volkInitialize() != VK_SUCCESS) throw std::runtime_error("the Vulkan loader is unavailable");
    volkLoadInstance(instance);
    entryPointsInstance = instance;
  }
  ++entryPointsUsers;
}

EntryPoints::~EntryPoints() {
  std::lock_guard<std::mutex> lock(entryPointsMutex);
  --entryPointsUsers;
}

Context::Context(VkInstance instance, VkPhysicalDevice physical, VkDevice device, uint32_t queueFamily, uint32_t queueIndex)
    : Context(instance) {
  physical_ = physical; device_ = device; queueFamily_ = queueFamily; queueIndex_ = queueIndex;
  VkPhysicalDeviceProperties2 properties{VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2};
  VkPhysicalDeviceSubgroupProperties subgroup{VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SUBGROUP_PROPERTIES};
  VkPhysicalDeviceShaderSMBuiltinsPropertiesNV smBuiltins{VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_SM_BUILTINS_PROPERTIES_NV};
  properties.pNext = &subgroup;
  subgroup.pNext = &smBuiltins;
  vkGetPhysicalDeviceProperties2(physical_, &properties);
  smCount_ = smBuiltins.shaderSMCount;
  deviceName_ = properties.properties.deviceName;
  timestampPeriod_ = properties.properties.limits.timestampPeriod;
  maxSharedMemory_ = properties.properties.limits.maxComputeSharedMemorySize;
  vkGetPhysicalDeviceMemoryProperties(physical_, &memoryProperties_);
  initCommon();
}

void Context::initCommon() {
  vkGetDeviceQueue(device_, queueFamily_, queueIndex_, &queue_);

  VkCommandPoolCreateInfo poolInfo{VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO};
  poolInfo.flags = VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT;
  poolInfo.queueFamilyIndex = queueFamily_;
  VK_CHECK(vkCreateCommandPool(device_, &poolInfo, nullptr, &commandPool_));

  VkDescriptorSetLayoutBinding bindings[kGenericBindings];
  for (uint32_t index = 0; index < kGenericBindings; ++index) {
    bindings[index] = {index, VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 1, VK_SHADER_STAGE_COMPUTE_BIT, nullptr};
  }
  VkDescriptorSetLayoutCreateInfo layoutInfo{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO};
  layoutInfo.bindingCount = kGenericBindings;
  layoutInfo.pBindings = bindings;
  VK_CHECK(vkCreateDescriptorSetLayout(device_, &layoutInfo, nullptr, &setLayout_));

  VkPushConstantRange pushRange{VK_SHADER_STAGE_COMPUTE_BIT, 0, kPushConstantBytes};
  VkPipelineLayoutCreateInfo pipelineLayoutInfo{VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO};
  pipelineLayoutInfo.setLayoutCount = 1;
  pipelineLayoutInfo.pSetLayouts = &setLayout_;
  pipelineLayoutInfo.pushConstantRangeCount = 1;
  pipelineLayoutInfo.pPushConstantRanges = &pushRange;
  VK_CHECK(vkCreatePipelineLayout(device_, &pipelineLayoutInfo, nullptr, &pipelineLayout_));

  VkDescriptorPoolSize poolSize{VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 8192 * kGenericBindings};
  VkDescriptorPoolCreateInfo descriptorPoolInfo{VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO};
  descriptorPoolInfo.maxSets = 8192;
  descriptorPoolInfo.poolSizeCount = 1;
  descriptorPoolInfo.pPoolSizes = &poolSize;
  for (VkDescriptorPool& pool : descriptorPools_) VK_CHECK(vkCreateDescriptorPool(device_, &descriptorPoolInfo, nullptr, &pool));
  descriptorPool_ = descriptorPools_[0];

  dummy_ = createBuffer(256, false, "dummy binding");
  fillZero(dummy_);
  staging_ = createBuffer(kStagingBytes, true, "staging");
}

Context::~Context() {
  if (!device_) return;
  // Not vkDeviceWaitIdle: the other queues of the adopted device belong to other threads.
  if (queue_) vkQueueWaitIdle(queue_);
  for (VkShaderModule module : modules_) vkDestroyShaderModule(device_, module, nullptr);
  destroyBuffer(dummy_);
  destroyBuffer(staging_);
  for (VkDescriptorPool pool : descriptorPools_) vkDestroyDescriptorPool(device_, pool, nullptr);
  vkDestroyPipelineLayout(device_, pipelineLayout_, nullptr);
  vkDestroyDescriptorSetLayout(device_, setLayout_, nullptr);
  vkDestroyCommandPool(device_, commandPool_, nullptr);
}

uint32_t Context::findMemoryType(uint32_t typeBits, VkMemoryPropertyFlags required) {
  for (uint32_t index = 0; index < memoryProperties_.memoryTypeCount; ++index) {
    if ((typeBits & (1u << index)) &&
        (memoryProperties_.memoryTypes[index].propertyFlags & required) == required)
      return index;
  }
  throw std::runtime_error("no suitable memory type");
}

Buffer Context::createBuffer(VkDeviceSize size, bool hostVisible, const char* label, VkBufferUsageFlags extra) {
  Buffer result = describeBuffer(size, hostVisible, label, extra);
  try {
    bindMemory(result);
    if (hostVisible) VK_CHECK(vkMapMemory(device_, result.memory, 0, VK_WHOLE_SIZE, 0, &result.mapped));
  } catch (...) {
    destroyBuffer(result);
    throw;
  }
  return result;
}

Buffer Context::createBufferOnUse(VkDeviceSize size, const char* label, const void* contents, VkDeviceSize contentBytes) {
  Buffer result = describeBuffer(size, false, label, 0);
  result.contents = contents;
  result.contentBytes = contentBytes;
  return result;
}

void Context::ensureMemory(const Buffer& buffer) {
  if (buffer.memory || buffer.isForeign) return;
  if (buffer.host) {   // not zeroed: the memory may be in use, and whoever is lent it writes before reading
    ensureMemory(*buffer.host);
    VK_CHECK(vkBindBufferMemory(device_, buffer.buffer, buffer.host->memory, buffer.hostOffset));
    buffer.memory = buffer.host->memory;
    return;
  }
  bindMemory(buffer);
  fillZero(buffer);
  if (buffer.contents) upload(buffer, buffer.contents, buffer.contentBytes);
}

Buffer Context::describeBuffer(VkDeviceSize size, bool hostVisible, const char* label, VkBufferUsageFlags extra) {
  Buffer result;
  result.size = std::max<VkDeviceSize>(size, 16);
  result.hostVisible = hostVisible;
  result.label = label;
  VkBufferCreateInfo info{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO};
  info.size = result.size;
  info.usage = VK_BUFFER_USAGE_STORAGE_BUFFER_BIT | VK_BUFFER_USAGE_TRANSFER_SRC_BIT |
               VK_BUFFER_USAGE_TRANSFER_DST_BIT | VK_BUFFER_USAGE_SHADER_DEVICE_ADDRESS_BIT | extra;
  info.sharingMode = VK_SHARING_MODE_EXCLUSIVE;
  VK_CHECK(vkCreateBuffer(device_, &info, nullptr, &result.buffer));
  return result;
}

void Context::bindMemory(const Buffer& buffer) {
  VkMemoryRequirements requirements;
  vkGetBufferMemoryRequirements(device_, buffer.buffer, &requirements);
  VkMemoryAllocateFlagsInfo allocateFlags{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_FLAGS_INFO};
  allocateFlags.flags = VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_BIT;
  VkMemoryAllocateInfo allocateInfo{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO};
  allocateInfo.pNext = &allocateFlags;
  allocateInfo.allocationSize = requirements.size;
  allocateInfo.memoryTypeIndex = findMemoryType(
      requirements.memoryTypeBits,
      buffer.hostVisible ? (VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)
                         : VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT);
  VK_CHECK(vkAllocateMemory(device_, &allocateInfo, nullptr, &buffer.memory));
  VK_CHECK(vkBindBufferMemory(device_, buffer.buffer, buffer.memory, 0));
}

void Context::destroyBuffer(Buffer& buffer) {
  if (buffer.mapped) vkUnmapMemory(device_, buffer.memory);
  if (buffer.buffer) vkDestroyBuffer(device_, buffer.buffer, nullptr);
  if (buffer.memory && !buffer.host) vkFreeMemory(device_, buffer.memory, nullptr);
  buffer = Buffer{};
}

void Context::upload(const Buffer& target, const void* data, VkDeviceSize size, VkDeviceSize offset) {
  if (offset + size > target.size) throw std::runtime_error(std::string("upload overflows ") + target.label);
  const uint8_t* bytes = static_cast<const uint8_t*>(data);
  VkDeviceSize done = 0;
  while (done < size) {
    VkDeviceSize chunk = std::min(size - done, staging_.size);
    memcpy(staging_.mapped, bytes + done, chunk);
    VkCommandBuffer commands = beginCommands();
    VkBufferCopy region{0, offset + done, chunk};
    vkCmdCopyBuffer(commands, staging_.buffer, target.buffer, 1, &region);
    endAndSubmit(commands, true);
    done += chunk;
  }
}

void Context::fillZero(const Buffer& target) {
  VkCommandBuffer commands = beginCommands();
  vkCmdFillBuffer(commands, target.buffer, 0, VK_WHOLE_SIZE, 0);
  endAndSubmit(commands, true);
}

std::vector<uint8_t> Context::download(const Buffer& source, VkDeviceSize size, VkDeviceSize offset) {
  if (offset + size > source.size) throw std::runtime_error(std::string("download overflows ") + source.label);
  std::vector<uint8_t> result(size);
  VkDeviceSize done = 0;
  while (done < size) {
    VkDeviceSize chunk = std::min(size - done, staging_.size);
    VkCommandBuffer commands = beginCommands();
    VkBufferCopy region{offset + done, 0, chunk};
    vkCmdCopyBuffer(commands, source.buffer, staging_.buffer, 1, &region);
    endAndSubmit(commands, true);
    memcpy(result.data() + done, staging_.mapped, chunk);
    done += chunk;
  }
  return result;
}

VkShaderModule Context::loadShaderModule(const void* spirv, size_t size) {
  std::vector<uint32_t> words((size + 3) / 4);   // the embedded bytes carry no alignment
  memcpy(words.data(), spirv, size);
  VkShaderModuleCreateInfo info{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO};
  info.codeSize = size;
  info.pCode = words.data();
  VkShaderModule module;
  VK_CHECK(vkCreateShaderModule(device_, &info, nullptr, &module));
  modules_.push_back(module);
  return module;
}

Pipeline Context::createComputePipeline(VkShaderModule module, const SpecConstants& constants,
                                        const char* label, uint32_t requiredSubgroupSize) {
  VkSpecializationInfo specialization{};
  specialization.mapEntryCount = (uint32_t)constants.entries.size();
  specialization.pMapEntries = constants.entries.data();
  specialization.dataSize = constants.data.size() * 4;
  specialization.pData = constants.data.data();
  VkPipelineShaderStageRequiredSubgroupSizeCreateInfo subgroupInfo{
      VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_REQUIRED_SUBGROUP_SIZE_CREATE_INFO};
  subgroupInfo.requiredSubgroupSize = requiredSubgroupSize;
  VkPipelineShaderStageCreateInfo stage{VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO};
  stage.pNext = requiredSubgroupSize ? &subgroupInfo : nullptr;
  stage.flags = requiredSubgroupSize ? VK_PIPELINE_SHADER_STAGE_CREATE_REQUIRE_FULL_SUBGROUPS_BIT : 0;
  stage.stage = VK_SHADER_STAGE_COMPUTE_BIT;
  stage.module = module;
  stage.pName = "main";
  stage.pSpecializationInfo = constants.entries.empty() ? nullptr : &specialization;
  VkComputePipelineCreateInfo info{VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO};
  info.stage = stage;
  info.layout = pipelineLayout_;
  if (captureStatistics_)
    info.flags |= VK_PIPELINE_CREATE_CAPTURE_STATISTICS_BIT_KHR | VK_PIPELINE_CREATE_CAPTURE_INTERNAL_REPRESENTATIONS_BIT_KHR;
  Pipeline result;
  result.label = label;
  VK_CHECK(vkCreateComputePipelines(device_, VK_NULL_HANDLE, 1, &info, nullptr, &result.pipeline));
  return result;
}

std::string Context::pipelineStatistics(const Pipeline& pipeline, bool includeInternal) {
  std::string report;
  VkPipelineInfoKHR pipelineInfo{VK_STRUCTURE_TYPE_PIPELINE_INFO_KHR};
  pipelineInfo.pipeline = pipeline.pipeline;
  uint32_t executableCount = 0;
  if (vkGetPipelineExecutablePropertiesKHR(device_, &pipelineInfo, &executableCount, nullptr) != VK_SUCCESS) return "n/a";
  std::vector<VkPipelineExecutablePropertiesKHR> executables(executableCount,
                                                             {VK_STRUCTURE_TYPE_PIPELINE_EXECUTABLE_PROPERTIES_KHR});
  vkGetPipelineExecutablePropertiesKHR(device_, &pipelineInfo, &executableCount, executables.data());
  for (uint32_t e = 0; e < executableCount; ++e) {
    report += std::string(executables[e].name) + " (" + executables[e].description + ") subgroup " +
              std::to_string(executables[e].subgroupSize) + "\n";
    VkPipelineExecutableInfoKHR executableInfo{VK_STRUCTURE_TYPE_PIPELINE_EXECUTABLE_INFO_KHR};
    executableInfo.pipeline = pipeline.pipeline;
    executableInfo.executableIndex = e;
    uint32_t statisticCount = 0;
    vkGetPipelineExecutableStatisticsKHR(device_, &executableInfo, &statisticCount, nullptr);
    std::vector<VkPipelineExecutableStatisticKHR> statistics(statisticCount,
                                                             {VK_STRUCTURE_TYPE_PIPELINE_EXECUTABLE_STATISTIC_KHR});
    vkGetPipelineExecutableStatisticsKHR(device_, &executableInfo, &statisticCount, statistics.data());
    for (const auto& statistic : statistics) {
      report += "  " + std::string(statistic.name) + " = ";
      switch (statistic.format) {
        case VK_PIPELINE_EXECUTABLE_STATISTIC_FORMAT_BOOL32_KHR: report += statistic.value.b32 ? "true" : "false"; break;
        case VK_PIPELINE_EXECUTABLE_STATISTIC_FORMAT_INT64_KHR: report += std::to_string(statistic.value.i64); break;
        case VK_PIPELINE_EXECUTABLE_STATISTIC_FORMAT_UINT64_KHR: report += std::to_string(statistic.value.u64); break;
        case VK_PIPELINE_EXECUTABLE_STATISTIC_FORMAT_FLOAT64_KHR: report += std::to_string(statistic.value.f64); break;
        default: break;
      }
      report += "  (" + std::string(statistic.description) + ")\n";
    }
    if (includeInternal) {
      uint32_t irCount = 0;
      vkGetPipelineExecutableInternalRepresentationsKHR(device_, &executableInfo, &irCount, nullptr);
      std::vector<VkPipelineExecutableInternalRepresentationKHR> irs(
          irCount, {VK_STRUCTURE_TYPE_PIPELINE_EXECUTABLE_INTERNAL_REPRESENTATION_KHR});
      vkGetPipelineExecutableInternalRepresentationsKHR(device_, &executableInfo, &irCount, irs.data());
      std::vector<std::vector<char>> storage(irCount);
      for (uint32_t i = 0; i < irCount; ++i) { storage[i].resize(irs[i].dataSize + 1); irs[i].pData = storage[i].data(); }
      vkGetPipelineExecutableInternalRepresentationsKHR(device_, &executableInfo, &irCount, irs.data());
      for (uint32_t i = 0; i < irCount; ++i) {
        report += "  --- " + std::string(irs[i].name) + " (" + irs[i].description + ", " + std::to_string(irs[i].dataSize) +
                  " bytes, text=" + (irs[i].isText ? "yes" : "no") + ")\n";
        if (irs[i].isText) report += std::string(storage[i].data(), irs[i].dataSize) + "\n";
      }
    }
  }
  return report;
}

void Context::destroyPipeline(Pipeline& pipeline) {
  if (pipeline.pipeline) vkDestroyPipeline(device_, pipeline.pipeline, nullptr);
  pipeline = Pipeline{};
}

VkDescriptorSet Context::allocateSet(const Buffer* const bindings[kGenericBindings],
                                     const VkDeviceSize offsets[kGenericBindings],
                                     const VkDeviceSize ranges[kGenericBindings]) {
  VkDescriptorSetAllocateInfo allocateInfo{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO};
  allocateInfo.descriptorPool = descriptorPool_;
  allocateInfo.descriptorSetCount = 1;
  allocateInfo.pSetLayouts = &setLayout_;
  VkDescriptorSet set;
  VK_CHECK(vkAllocateDescriptorSets(device_, &allocateInfo, &set));
  VkDescriptorBufferInfo infos[kGenericBindings];
  VkWriteDescriptorSet writes[kGenericBindings];
  for (uint32_t index = 0; index < kGenericBindings; ++index) {
    const Buffer* buffer = bindings[index] ? bindings[index] : &dummy_;
    ensureMemory(*buffer);
    infos[index] = {buffer->buffer, offsets ? offsets[index] : 0,
                    ranges && ranges[index] ? ranges[index] : VK_WHOLE_SIZE};
    writes[index] = {VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET};
    writes[index].dstSet = set;
    writes[index].dstBinding = index;
    writes[index].descriptorCount = 1;
    writes[index].descriptorType = VK_DESCRIPTOR_TYPE_STORAGE_BUFFER;
    writes[index].pBufferInfo = &infos[index];
  }
  vkUpdateDescriptorSets(device_, kGenericBindings, writes, 0, nullptr);
  return set;
}

// Two pools in rotation: a frame's sets stay valid while the next frame is recorded (the caller waits for the
// frame before the previous one, as the demo's two frames in flight do).
void Context::resetDescriptorPool() { resetDescriptorPool((uint32_t)((descriptorPoolIndex_ + 1) % descriptorPools_.size())); }

void Context::resetDescriptorPool(uint32_t slot) {
  descriptorPoolIndex_ = slot % descriptorPools_.size();
  descriptorPool_ = descriptorPools_[descriptorPoolIndex_];
  VK_CHECK(vkResetDescriptorPool(device_, descriptorPool_, 0));
}

VkCommandBuffer Context::beginCommands() {
  VkCommandBufferAllocateInfo allocateInfo{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO};
  allocateInfo.commandPool = commandPool_;
  allocateInfo.level = VK_COMMAND_BUFFER_LEVEL_PRIMARY;
  allocateInfo.commandBufferCount = 1;
  VkCommandBuffer commands;
  VK_CHECK(vkAllocateCommandBuffers(device_, &allocateInfo, &commands));
  VkCommandBufferBeginInfo beginInfo{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
  beginInfo.flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
  VK_CHECK(vkBeginCommandBuffer(commands, &beginInfo));
  return commands;
}

void Context::endAndSubmit(VkCommandBuffer commands, bool wait) {
  VK_CHECK(vkEndCommandBuffer(commands));
  VkSubmitInfo submit{VK_STRUCTURE_TYPE_SUBMIT_INFO};
  submit.commandBufferCount = 1;
  submit.pCommandBuffers = &commands;
  VK_CHECK(vkQueueSubmit(queue_, 1, &submit, VK_NULL_HANDLE));
  if (wait) {
    VK_CHECK(vkQueueWaitIdle(queue_));
    vkFreeCommandBuffers(device_, commandPool_, 1, &commands);
  }
}

void Context::computeBarrier(VkCommandBuffer commands) {
  // Compute -> compute only. Including the transfer stages here made NVIDIA flush
  // caches between every dispatch (tens of microseconds per barrier once L2 is dirty).
  VkMemoryBarrier2 barrier{VK_STRUCTURE_TYPE_MEMORY_BARRIER_2};
  barrier.srcStageMask = VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT;
  barrier.srcAccessMask = VK_ACCESS_2_SHADER_STORAGE_WRITE_BIT;
  barrier.dstStageMask = VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT;
  barrier.dstAccessMask = VK_ACCESS_2_SHADER_STORAGE_READ_BIT | VK_ACCESS_2_SHADER_STORAGE_WRITE_BIT;
  VkDependencyInfo dependency{VK_STRUCTURE_TYPE_DEPENDENCY_INFO};
  dependency.memoryBarrierCount = 1;
  dependency.pMemoryBarriers = &barrier;
  vkCmdPipelineBarrier2(commands, &dependency);
}

// Captures and uploads only.
void Context::transferBarrier(VkCommandBuffer commands) {
  VkMemoryBarrier2 barrier{VK_STRUCTURE_TYPE_MEMORY_BARRIER_2};
  barrier.srcStageMask = VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT | VK_PIPELINE_STAGE_2_TRANSFER_BIT;
  barrier.srcAccessMask = VK_ACCESS_2_SHADER_STORAGE_WRITE_BIT | VK_ACCESS_2_TRANSFER_WRITE_BIT;
  barrier.dstStageMask = VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT | VK_PIPELINE_STAGE_2_TRANSFER_BIT;
  barrier.dstAccessMask = VK_ACCESS_2_SHADER_STORAGE_READ_BIT | VK_ACCESS_2_SHADER_STORAGE_WRITE_BIT |
                          VK_ACCESS_2_TRANSFER_READ_BIT | VK_ACCESS_2_TRANSFER_WRITE_BIT;
  VkDependencyInfo dependency{VK_STRUCTURE_TYPE_DEPENDENCY_INFO};
  dependency.memoryBarrierCount = 1;
  dependency.pMemoryBarriers = &barrier;
  vkCmdPipelineBarrier2(commands, &dependency);
}

VkQueryPool Context::createTimestampPool(uint32_t count) {
  VkQueryPoolCreateInfo info{VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO};
  info.queryType = VK_QUERY_TYPE_TIMESTAMP;
  info.queryCount = count;
  VkQueryPool pool;
  VK_CHECK(vkCreateQueryPool(device_, &info, nullptr, &pool));   // reset from a command buffer before use
  return pool;
}

std::vector<double> Context::readTimestampsMs(VkQueryPool pool, uint32_t count) {
  std::vector<uint64_t> ticks(count);
  VK_CHECK(vkGetQueryPoolResults(device_, pool, 0, count, ticks.size() * 8, ticks.data(), 8,
                                 VK_QUERY_RESULT_64_BIT | VK_QUERY_RESULT_WAIT_BIT));
  std::vector<double> result(count);
  for (uint32_t index = 0; index < count; ++index) result[index] = ticks[index] * (double)timestampPeriod_ * 1e-6;
  return result;
}

}  // namespace vk

namespace vk {

VkDeviceAddress Context::deviceAddress(const Buffer& buffer) {
  ensureMemory(buffer);
  VkBufferDeviceAddressInfo info{VK_STRUCTURE_TYPE_BUFFER_DEVICE_ADDRESS_INFO};
  info.buffer = buffer.buffer;
  return vkGetBufferDeviceAddress(device_, &info);
}

VkCudaModuleNV Context::createCudaModule(const std::string& ptx) {
  VkCudaModuleCreateInfoNV info{VK_STRUCTURE_TYPE_CUDA_MODULE_CREATE_INFO_NV};
  info.dataSize = ptx.size() + 1;
  info.pData = ptx.c_str();
  VkCudaModuleNV module = VK_NULL_HANDLE;
  VK_CHECK(vkCreateCudaModuleNV(device_, &info, nullptr, &module));
  return module;
}

VkCudaFunctionNV Context::createCudaFunction(VkCudaModuleNV module, const char* name) {
  VkCudaFunctionCreateInfoNV info{VK_STRUCTURE_TYPE_CUDA_FUNCTION_CREATE_INFO_NV};
  info.module = module;
  info.pName = name;
  VkCudaFunctionNV function = VK_NULL_HANDLE;
  VK_CHECK(vkCreateCudaFunctionNV(device_, &info, nullptr, &function));
  return function;
}

void Context::destroyCudaFunction(VkCudaFunctionNV function) {
  if (function) vkDestroyCudaFunctionNV(device_, function, nullptr);
}

void Context::destroyCudaModule(VkCudaModuleNV module) {
  if (module) vkDestroyCudaModuleNV(device_, module, nullptr);
}

void Context::cudaLaunch(VkCommandBuffer commands, VkCudaFunctionNV function, uint32_t gridX, uint32_t gridY, uint32_t gridZ,
                         uint32_t blockX, uint32_t sharedBytes, const void* const* params, size_t paramCount) {
  VkCudaLaunchInfoNV info{VK_STRUCTURE_TYPE_CUDA_LAUNCH_INFO_NV};
  info.function = function;
  info.gridDimX = gridX; info.gridDimY = gridY; info.gridDimZ = gridZ;
  info.blockDimX = blockX; info.blockDimY = 1; info.blockDimZ = 1;
  info.sharedMemBytes = sharedBytes;
  info.paramCount = paramCount;
  info.pParams = params;
  vkCmdCudaLaunchKernelNV(commands, &info);
}

}  // namespace vk
