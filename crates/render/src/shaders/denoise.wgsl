const RADIUS = 2;
const SPATIAL_FALLOFF = 0.18;

// Compression wrecks the chroma more than the luma, so the luma alone decides most of what counts as the same surface.
fn difference(a: vec3f, b: vec3f) -> f32 {
  let delta = a - b;
  let luma = dot(delta, LUMA);
  let chroma = delta - luma;
  return luma * luma + 0.15 * dot(chroma, chroma);
}

// The color around, wider than the light: compression keeps a quarter of it.
fn calm_chroma(at: vec2i, center: vec3f) -> vec3f {
  let range = 0.06 * params.color_noise;
  let falloff = 1.0 / (2.0 * range * range);
  var sum = vec4f(0.0);

  for (var y = -RADIUS; y <= RADIUS; y++) {
    for (var x = -RADIUS; x <= RADIUS; x++) {
      let color = load(picture, at + vec2i(x, y) * 2);
      let delta = color - center;
      let luma = dot(delta, LUMA);
      let chroma = delta - luma;
      let gap = luma * luma + 0.25 * dot(chroma, chroma);
      sum += vec4f(color - dot(color, LUMA), 1.0) * exp(-f32(x * x + y * y) * SPATIAL_FALLOFF - gap * falloff);
    }
  }
  return sum.rgb / sum.a;
}

// `strength` is how far apart two colors can be and still count as the same surface.
fn smooth_surface(at: vec2i, center: vec3f, strength: f32) -> vec3f {
  let range = 0.09 * strength;
  let range_falloff = 1.0 / (2.0 * range * range);
  var sum = vec4f(0.0);

  for (var y = -RADIUS; y <= RADIUS; y++) {
    for (var x = -RADIUS; x <= RADIUS; x++) {
      let color = load(picture, at + vec2i(x, y));
      let distance = f32(x * x + y * y) * SPATIAL_FALLOFF;
      sum += vec4f(color, 1.0) * exp(-distance - difference(color, center) * range_falloff);
    }
  }
  return sum.rgb / sum.a;
}

@fragment
fn denoise(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  let center = load(picture, at);
  var strength = params.denoise;
  if (params.low_light > 0.0) {
    strength += params.low_light * (1.0 - smoothstep(0.08, 0.45, dot(center, LUMA)));
  }

  var clean = center;
  if (strength > 0.0) {
    clean = smooth_surface(at, center, strength);
  }
  if (params.color_noise > 0.0) {
    clean = dot(clean, LUMA) + calm_chroma(at, center);
  }
  return vec4f(clean, 1.0);
}
