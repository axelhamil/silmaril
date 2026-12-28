// Silmaril addition: the SPIR-V modules and PTX kernels, embedded in the binary by the caller.
#pragma once
#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <string>
#include <string_view>

namespace nr {

struct Asset {
  const char* name;
  const uint8_t* data;
  size_t size;
};

class Assets {
 public:
  Assets(const Asset* entries, size_t count) : entries_(entries), count_(count) {}

  const Asset* find(std::string_view name) const {
    for (size_t index = 0; index < count_; ++index)
      if (name == entries_[index].name) return &entries_[index];
    return nullptr;
  }

  const Asset& get(const std::string& name) const {
    const Asset* asset = find(name);
    if (!asset) throw std::runtime_error("missing embedded kernel " + name);
    return *asset;
  }

 private:
  const Asset* entries_;
  size_t count_;
};

}  // namespace nr
