// C interface of the engine. No exception crosses it: a failure is a status and a message.
#pragma once
#include <stddef.h>
#include <stdint.h>

extern "C" {

struct SilmarilPass;

struct SilmarilAsset {
  const char* name;
  const uint8_t* data;
  size_t size;
};

struct SilmarilPassInfo {
  void* instance;
  void* physicalDevice;
  void* device;
  uint32_t queueFamily;
  uint32_t queueIndex;
  const SilmarilAsset* assets;   // must outlive the pass
  size_t assetCount;
  const char* modelDirectory;
  uint32_t width;
  uint32_t height;
};

struct SilmarilPassLayout {
  uint64_t input;
  uint64_t output;
  uint32_t fullWidth;
  uint32_t fullHeight;
  float blendScale;
};

struct SilmarilFrame {
  float localTone;
  float localStructure;
  float skinStructure;
  float style;
  uint32_t seed;
  uint64_t history;   // a VkBuffer, or 0
};

struct SilmarilFrameReport {
  double gpuMilliseconds;
  // Counter waits that gave up. The frame was then computed again with barriers, which the pass keeps from now on.
  uint32_t timedOutWaits;
};

struct SilmarilError {
  char message[512];
};

SilmarilPass* silmaril_pass_create(const SilmarilPassInfo* info, SilmarilPassLayout* layout, SilmarilError* error) noexcept;
bool silmaril_pass_run(SilmarilPass* pass, const SilmarilFrame* frame, SilmarilFrameReport* report,
                       SilmarilError* error) noexcept;
void silmaril_pass_destroy(SilmarilPass* pass) noexcept;
}
