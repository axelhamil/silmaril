@fragment
fn to_source(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(resample(picture, floor(position.xy), params.source_size), 1.0);
}

@fragment
fn to_work(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(resample(picture, floor(position.xy), params.work_size), 1.0);
}

@fragment
fn to_screen(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(resample(picture, floor(position.xy), params.rect_size), 1.0);
}

@fragment
fn to_output(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(resample(picture, floor(position.xy), params.output_size), 1.0);
}
