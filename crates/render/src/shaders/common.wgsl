struct Params {
  source_size: vec2f,
  work_size: vec2f,
  output_size: vec2f,
  rect_origin: vec2f,
  rect_size: vec2f,
  sharpness: f32,
  denoise: f32,
  deband: f32,
  grain: f32,
  intensity: f32,
  keep_colors: f32,
  split: f32,
  brightness: f32,
  contrast: f32,
  saturation: f32,
  vibrance: f32,
  warmth: f32,
  shadows: f32,
  // Whether the final draw does it, which saves a pass.
  sharpened: u32,
  graded: u32,
  seed: u32,
  divider: f32,
  linear_target: u32,
  neural_stride: u32,
  text_scale: f32,
  text_length: f32,
  stability: f32,
  low_light: f32,
  color_noise: f32,
  // Whether anything below asks for work on the change of the network.
  shaped: u32,
  lighten: f32,
  darken: f32,
  lightness: f32,
  chroma: f32,
  hue: f32,
  neutral_tint: f32,
  in_shadows: f32,
  in_midtones: f32,
  in_highlights: f32,
  broad: f32,
  medium: f32,
  fine: f32,
  radius: f32,
  max_lighten: f32,
  max_darken: f32,
  max_color: f32,
  compression: f32,
  dark_halo: f32,
  bright_halo: f32,
  automatic: f32,
  // Whether the source has black at 16 and white at 235.
  limited: u32,
  edge_smoothing: f32,
  edge_threshold: f32,
  sharpness_limit: f32,
  deband_range: f32,
  grain_size: f32,
  grain_color: f32,
  vignette: f32,
  local_texture: f32,
  clarity: f32,
  dehaze: f32,
  unused_1: f32,
  unused_2: f32,
  // 5x6 glyphs, one per u32.
  text: array<vec4u, 16>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var reference: texture_2d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;

const LUMA = vec3f(0.2126, 0.7152, 0.0722);

@vertex
fn fullscreen(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
  let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
  return vec4f(corner * 2.0 - 1.0, 0.0, 1.0);
}

fn load(image: texture_2d<f32>, at: vec2i) -> vec3f {
  let last = vec2i(textureDimensions(image)) - 1;
  return textureLoad(image, clamp(at, vec2i(0), last), 0).rgb;
}

fn hash(at: vec2u, seed: u32) -> f32 {
  var state = at.x * 1973u + at.y * 9277u + seed * 26699u;
  state = state * 747796405u + 2891336453u;
  let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
  return f32((word >> 22u) ^ word) / 4294967296.0;
}

// Average of the texels under one output pixel, each weighted by the surface it covers.
fn area(image: texture_2d<f32>, at: vec2f, output_size: vec2f) -> vec3f {
  let ratio = vec2f(textureDimensions(image)) / output_size;
  let low = at * ratio;
  let high = low + ratio;
  var sum = vec4f(0.0);

  for (var y = floor(low.y); y < high.y; y += 1.0) {
    let height = min(y + 1.0, high.y) - max(y, low.y);
    for (var x = floor(low.x); x < high.x; x += 1.0) {
      let weight = height * (min(x + 1.0, high.x) - max(x, low.x));
      sum += vec4f(load(image, vec2i(vec2f(x, y))), 1.0) * weight;
    }
  }
  return sum.rgb / sum.a;
}

fn resample(image: texture_2d<f32>, at: vec2f, output_size: vec2f) -> vec3f {
  let size = vec2f(textureDimensions(image));
  if (all(size == output_size)) {
    return load(image, vec2i(at));
  }
  if (any(size > output_size)) {
    return area(image, at, output_size);
  }
  return textureSampleLevel(image, linear_sampler, (at + 0.5) / output_size, 0.0).rgb;
}

fn to_srgb(color: vec3f) -> vec3f {
  return select(1.055 * pow(color, vec3f(1.0 / 2.4)) - 0.055, color * 12.92, color <= vec3f(0.0031308));
}

fn to_linear(color: vec3f) -> vec3f {
  return select(pow((color + 0.055) / 1.055, vec3f(2.4)), color / 12.92, color <= vec3f(0.04045));
}
