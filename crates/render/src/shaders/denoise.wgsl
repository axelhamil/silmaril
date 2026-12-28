const RADIUS = 2;
const SPATIAL_FALLOFF = 0.18;

// Compression wrecks the chroma more than the luma, so the luma alone decides most of what counts as the same surface.
fn difference(a: vec3f, b: vec3f) -> f32 {
  let delta = a - b;
  let luma = dot(delta, LUMA);
  let chroma = delta - luma;
  return luma * luma + 0.15 * dot(chroma, chroma);
}

@fragment
fn denoise(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  let center = load(picture, at);
  let range = 0.09 * params.denoise;
  let range_falloff = 1.0 / (2.0 * range * range);
  var sum = vec4f(0.0);

  for (var y = -RADIUS; y <= RADIUS; y++) {
    for (var x = -RADIUS; x <= RADIUS; x++) {
      let color = load(picture, at + vec2i(x, y));
      let distance = f32(x * x + y * y) * SPATIAL_FALLOFF;
      sum += vec4f(color, 1.0) * exp(-distance - difference(color, center) * range_falloff);
    }
  }
  return vec4f(sum.rgb / sum.a, 1.0);
}
