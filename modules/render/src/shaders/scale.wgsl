@fragment
fn to_source(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let color = resample(picture, floor(position.xy), params.source_size);
  if (params.limited != 0u) {
    return vec4f(saturate((color * 255.0 - 16.0) / 219.0), 1.0);
  }
  return vec4f(color, 1.0);
}

@fragment
fn to_work(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(resample(picture, floor(position.xy), params.work_size), 1.0);
}

@fragment
fn to_output(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(resample(picture, floor(position.xy), params.output_size), 1.0);
}
