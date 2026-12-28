// Contrast against what is around, without halos: the fast guided filter of He and Sun (2015), on the light of the
// picture made 4 times smaller. The veil of haze is found as by Tarel and Hautiere (2009).
@group(1) @binding(0) var narrow: texture_2d<f32>;

const REDUCTION = 4;

// How much a light may differ from those around and still be smoothed as detail.
const WIDE_EDGE = 0.01;
const NARROW_EDGE = 0.0025;

fn wide_reach() -> f32 {
  return 8.0 * f32(textureDimensions(picture).y * u32(REDUCTION)) / 1080.0;
}

fn narrow_reach() -> f32 {
  return max(wide_reach() * 0.15, 1.0);
}

// The light, its square and the darkest of the 3 colors.
@fragment
fn reduce_light(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let corner = vec2i(position.xy) * REDUCTION;
  var sum = vec3f(0.0);
  for (var y = 0; y < REDUCTION; y++) {
    for (var x = 0; x < REDUCTION; x++) {
      let color = load(picture, corner + vec2i(x, y));
      let light = dot(color, LUMA);
      sum += vec3f(light, light * light, min(color.r, min(color.g, color.b)));
    }
  }
  return vec4f(sum / f32(REDUCTION * REDUCTION), 1.0);
}

fn blur(at: vec2i, step: vec2i, reach: f32) -> vec3f {
  let whole = i32(ceil(reach));
  var sum = vec4f(0.0);
  for (var i = -whole; i <= whole; i++) {
    let weight = exp(-2.0 * f32(i * i) / (reach * reach));
    sum += vec4f(load(picture, at + i * step), 1.0) * weight;
  }
  return sum.rgb / sum.a;
}

// The line `slope * light + base` that fits the lights around best.
fn fit(means: vec3f, edge: f32) -> vec4f {
  let variance = max(means.y - means.x * means.x, 0.0);
  let slope = variance / (variance + edge);
  return vec4f(slope, means.x * (1.0 - slope), means.z, 1.0);
}

@fragment
fn wide_across(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(blur(vec2i(position.xy), vec2i(1, 0), wide_reach()), 1.0);
}

@fragment
fn wide_down(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(blur(vec2i(position.xy), vec2i(0, 1), wide_reach()), 1.0);
}

@fragment
fn wide_fit(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return fit(blur(vec2i(position.xy), vec2i(0, 1), wide_reach()), WIDE_EDGE);
}

@fragment
fn narrow_across(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(blur(vec2i(position.xy), vec2i(1, 0), narrow_reach()), 1.0);
}

@fragment
fn narrow_down(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(blur(vec2i(position.xy), vec2i(0, 1), narrow_reach()), 1.0);
}

@fragment
fn narrow_fit(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return fit(blur(vec2i(position.xy), vec2i(0, 1), narrow_reach()), NARROW_EDGE);
}

// Taking more than the detail away would draw it the other way round.
fn gain_of(amount: f32) -> f32 {
  return amount * select(1.5, 0.7, amount < 0.0);
}

fn clear_haze(color: vec3f, around: f32) -> vec3f {
  if (params.dehaze < 0.0) {
    return mix(color, vec3f(0.85), -0.6 * params.dehaze);
  }
  let veil = 0.8 * params.dehaze * min(around, min(color.r, min(color.g, color.b)));
  return (color - veil) / (1.0 - veil);
}

// `reference` holds the wide fit.
@fragment
fn local_contrast(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let place = position.xy / f32(REDUCTION) / vec2f(textureDimensions(narrow));
  let wide_fit = textureSampleLevel(reference, linear_sampler, place, 0.0).rgb;
  let narrow_fit = textureSampleLevel(narrow, linear_sampler, place, 0.0).rgb;
  let color = load(picture, vec2i(position.xy));
  let light = dot(color, LUMA);

  // Less at both ends, where there is no room left.
  let room = 4.0 * light * (1.0 - light);
  let shapes = light - (wide_fit.x * light + wide_fit.y);
  let detail = light - (narrow_fit.x * light + narrow_fit.y);
  let lit = saturate(light + shapes * gain_of(params.clarity) * sqrt(saturate(room)) + detail * gain_of(params.local_texture));
  let ratio = min(lit / max(light, 1e-4), 4.0);

  return vec4f(clamp(clear_haze(color * ratio, wide_fit.z), vec3f(0.0), vec3f(1.0)), 1.0);
}
