// The working picture as it is, for a target of 8 bits per channel.
@fragment
fn quantize(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(load(picture, vec2i(position.xy)), 1.0);
}
