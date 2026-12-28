#include "pass.h"

#include <cstddef>
#include <cstdio>
#include <memory>

#include "assets.h"
#include "kernels.h"
#include "nr_graph.h"
#include "nr_model.h"
#include "numeric.h"
#include "reference.h"
#include "vk_context.h"

namespace {

constexpr uint32_t kNetworkSets = 0, kPreprocessSets = 1;   // descriptor pools: recorded once, recorded every frame
constexpr uint32_t kTimestamps = 2;
constexpr uint64_t kFrameTimeoutNs = 5'000'000'000;
constexpr uint32_t kChannels = 4;

static_assert(sizeof(SilmarilAsset) == sizeof(nr::Asset) && offsetof(SilmarilAsset, size) == offsetof(nr::Asset, size));

void fullBarrier(VkCommandBuffer commands) {
  VkMemoryBarrier2 barrier{VK_STRUCTURE_TYPE_MEMORY_BARRIER_2};
  barrier.srcStageMask = VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT;
  barrier.srcAccessMask = VK_ACCESS_2_MEMORY_WRITE_BIT;
  barrier.dstStageMask = VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT;
  barrier.dstAccessMask = VK_ACCESS_2_MEMORY_READ_BIT | VK_ACCESS_2_MEMORY_WRITE_BIT;
  VkDependencyInfo dependency{VK_STRUCTURE_TYPE_DEPENDENCY_INFO};
  dependency.memoryBarrierCount = 1;
  dependency.pMemoryBarriers = &barrier;
  vkCmdPipelineBarrier2(commands, &dependency);
}

class Commands {
 public:
  Commands(vk::Context& context) : context_(context), buffer_(context.beginCommands()) { VK_CHECK(vkEndCommandBuffer(buffer_)); }

  // The pool's reset flag makes a begin discard what the buffer held.
  VkCommandBuffer begin(VkCommandBufferUsageFlags usage) {
    VkCommandBufferBeginInfo info{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
    info.flags = usage;
    VK_CHECK(vkBeginCommandBuffer(buffer_, &info));
    return buffer_;
  }
  void end() { VK_CHECK(vkEndCommandBuffer(buffer_)); }
  VkCommandBuffer get() const { return buffer_; }

 private:
  vk::Context& context_;
  VkCommandBuffer buffer_;
};

}  // namespace

struct SilmarilPass {
 public:
  explicit SilmarilPass(const SilmarilPassInfo& info)
      : context_((VkInstance)info.instance, (VkPhysicalDevice)info.physicalDevice, (VkDevice)info.device,
                 info.queueFamily, info.queueIndex),
        assets_(reinterpret_cast<const nr::Asset*>(info.assets), info.assetCount),
        geometry_(nr::Geometry::fromValid(info.width, info.height)),
        model_(context_, info.modelDirectory, false),
        kernels_(context_, assets_),
        preprocess_(context_),
        network_(context_) {}

  ~SilmarilPass() {
    vkQueueWaitIdle(context_.queue());   // a frame that timed out may still be running
    if (fence_) vkDestroyFence(context_.device(), fence_, nullptr);
    if (timestamps_) vkDestroyQueryPool(context_.device(), timestamps_, nullptr);
    context_.destroyBuffer(input_);
  }

  // Outside the constructor so that a failure half way runs the destructor.
  void prepare() {
    kernels_.setSiluTable(ref::siluTable());
    input_ = context_.createBuffer((VkDeviceSize)geometry_.validWidth * geometry_.validHeight * kChannels * sizeof(float), false, "proxy");
    context_.fillZero(input_);
    timestamps_ = context_.createTimestampPool(kTimestamps);
    VkFenceCreateInfo fenceInfo{VK_STRUCTURE_TYPE_FENCE_CREATE_INFO};
    VK_CHECK(vkCreateFence(context_.device(), &fenceInfo, nullptr, &fence_));

    graph_ = std::make_unique<nr::Graph>(context_, model_, kernels_, geometry_, nr::Graph::Options{});
    features_ = graph_->allocate("input features", geometry_.fullWidth * geometry_.fullHeight, 16, nr::Format::F32);
    recordNetwork();
    run(SilmarilFrame{1.0f, 1.0f, -1.0f, 0.0f, 0, 0});
  }

  SilmarilFrameReport run(const SilmarilFrame& frame) {
    SilmarilFrameReport report{};
    submit(frame);
    report.timedOutWaits = kernels_.chainTimeouts().waits;
    if (report.timedOutWaits) {
      abandonChaining();
      submit(frame);
    }

    const std::vector<double> stamps = context_.readTimestampsMs(timestamps_, kTimestamps);
    report.gpuMilliseconds = stamps[1] - stamps[0];
    return report;
  }

  SilmarilPassLayout layout() const {
    return {(uint64_t)input_.buffer, (uint64_t)graph_->head().buffer.buffer,
            geometry_.fullWidth, geometry_.fullHeight, blendScale()};
  }

 private:
  float blendScale() const {
    const nr::Tensor& scale = model_.tensor(nr::Topology::forBlockCount(model_.blockCount()).post, 0, "blend_scale");
    return num::f16ToF32(nr::auxHalf(scale, 0, 0));
  }

  // Nothing in the network depends on the frame, so it is recorded once and submitted again and again.
  void recordNetwork() {
    context_.resetDescriptorPool(kNetworkSets);
    VkCommandBuffer commands = network_.begin(0);
    graph_->record(commands, *features_);
    vkCmdWriteTimestamp(commands, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, timestamps_, 1);
    fullBarrier(commands);
    network_.end();
  }

  void recordPreprocess(const SilmarilFrame& frame) {
    context_.resetDescriptorPool(kPreprocessSets);
    VkCommandBuffer commands = preprocess_.begin(VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT);
    vkCmdResetQueryPool(commands, timestamps_, 0, kTimestamps);
    fullBarrier(commands);
    vkCmdWriteTimestamp(commands, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, timestamps_, 0);

    const uint32_t width = geometry_.validWidth, height = geometry_.validHeight;
    const nr::Kernels::PreprocessArgs args{geometry_.fullWidth, geometry_.fullHeight, width, height, width, height, frame.seed, true,
                                           frame.localTone, frame.localStructure, frame.skinStructure, frame.style};
    vk::Buffer history = input_;   // the shader puts the input in the place of a missing history anyway
    if (frame.history) {
      history = vk::Buffer{};
      history.buffer = (VkBuffer)frame.history;
      history.size = input_.size;
      history.isForeign = true;
    }
    kernels_.preprocessFromProxy(commands, input_, history, *features_, args);
    preprocess_.end();
  }

  void submit(const SilmarilFrame& frame) {
    if (stuck_) throw std::runtime_error("an earlier frame never completed");
    recordPreprocess(frame);
    const VkCommandBuffer commands[] = {preprocess_.get(), network_.get()};
    VkSubmitInfo info{VK_STRUCTURE_TYPE_SUBMIT_INFO};
    info.commandBufferCount = 2;
    info.pCommandBuffers = commands;
    VK_CHECK(vkQueueSubmit(context_.queue(), 1, &info, fence_));
    stuck_ = true;
    VK_CHECK(vkWaitForFences(context_.device(), 1, &fence_, VK_TRUE, kFrameTimeoutNs));
    stuck_ = false;
    VK_CHECK(vkResetFences(context_.device(), 1, &fence_));
  }

  // The graph keeps its buffers: the caller holds on to the output.
  void abandonChaining() {
    graph_->disableChaining();
    kernels_.resetChainTimeouts();
    recordNetwork();
  }

  vk::Context context_;
  nr::Assets assets_;
  nr::Geometry geometry_;
  nr::Model model_;
  nr::Kernels kernels_;
  std::unique_ptr<nr::Graph> graph_;
  nr::Activation* features_ = nullptr;
  vk::Buffer input_;
  Commands preprocess_, network_;
  VkQueryPool timestamps_ = VK_NULL_HANDLE;
  VkFence fence_ = VK_NULL_HANDLE;
  bool stuck_ = false;   // a submission is still pending, so its command buffers and fence cannot be used again
};

namespace {

void describe(SilmarilError* error, const char* message) { snprintf(error->message, sizeof(error->message), "%s", message); }

template <typename Body>
bool guarded(SilmarilError* error, Body&& body) noexcept {
  try {
    body();
    return true;
  } catch (const std::exception& exception) {
    describe(error, exception.what());
  } catch (...) {
    describe(error, "unknown C++ exception");
  }
  return false;
}

}  // namespace

SilmarilPass* silmaril_pass_create(const SilmarilPassInfo* info, SilmarilPassLayout* layout, SilmarilError* error) noexcept {
  std::unique_ptr<SilmarilPass> pass;
  const bool ready = guarded(error, [&] {
    pass = std::make_unique<SilmarilPass>(*info);
    pass->prepare();
    *layout = pass->layout();
  });
  return ready ? pass.release() : nullptr;
}

bool silmaril_pass_run(SilmarilPass* pass, const SilmarilFrame* frame, SilmarilFrameReport* report,
                       SilmarilError* error) noexcept {
  return guarded(error, [&] { *report = pass->run(*frame); });
}

void silmaril_pass_destroy(SilmarilPass* pass) noexcept { delete pass; }
