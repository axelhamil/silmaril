// RCAS and the film grain are WGSL ports of FSR 1, from ffx_fsr1.h (FidelityFX Super Resolution).
// Copyright (c) 2021 Advanced Micro Devices, Inc. MIT License, see THIRD_PARTY_NOTICES.md at the root of this crate.

const LOBE_LIMIT = 0.25 - 1.0 / 16.0;
const EPSILON = 1.0 / 32768.0;
const GLYPH = vec2f(6.0, 8.0);

fn fsr_luma(color: vec3f) -> f32 {
  return color.b * 0.5 + color.r * 0.5 + color.g;
}

fn noise_limit(b: f32, d: f32, e: f32, f: f32, h: f32) -> f32 {
  let highest = max(max(max(b, d), max(e, f)), h);
  let lowest = min(min(min(b, d), min(e, f)), h);
  let noise = saturate(abs(0.25 * (b + d + f + h) - e) / max(highest - lowest, EPSILON));
  return 1.0 - 0.5 * noise;
}

fn load_unit(at: vec2i) -> vec3f {
  return clamp(load(picture, at), vec3f(0.0), vec3f(1.0));
}

fn sharpen(at: vec2i) -> vec3f {
  let e = load_unit(at);
  let b = load_unit(at + vec2i(0, -1));
  let d = load_unit(at + vec2i(-1, 0));
  let f = load_unit(at + vec2i(1, 0));
  let h = load_unit(at + vec2i(0, 1));

  let lowest = min(min(b, d), min(f, h));
  let highest = max(max(b, d), max(f, h));
  let hit_min = min(lowest, e) / max(4.0 * highest, vec3f(EPSILON));
  let hit_max = (1.0 - max(highest, e)) / min(4.0 * lowest - 4.0, vec3f(-EPSILON));
  let limits = max(-hit_min, hit_max);

  let strongest = max(-LOBE_LIMIT, min(max(limits.r, max(limits.g, limits.b)), 0.0));
  let limit = noise_limit(fsr_luma(b), fsr_luma(d), fsr_luma(e), fsr_luma(f), fsr_luma(h));
  let lobe = strongest * min(params.sharpness, 1.0) * limit;
  let crisp = (lobe * (b + d + f + h) + e) / (4.0 * lobe + 1.0);
  // The limits of the filter hold up to 1. Above, what it changed is multiplied.
  let pushed = select(crisp, e + (crisp - e) * params.sharpness, params.sharpness > 1.0);
  let held = mix(pushed, clamp(pushed, min(lowest, e), max(highest, e)), params.sharpness_limit);
  return clamp(held, vec3f(0.0), vec3f(1.0));
}

fn warm(color: vec3f) -> vec3f {
  let tinted = color * (1.0 + params.warmth * vec3f(0.12, 0.02, -0.16));
  return tinted * dot(color, LUMA) / max(dot(tinted, LUMA), EPSILON);
}

fn lift_shadows(color: vec3f) -> vec3f {
  let depth = 1.0 - saturate(dot(color, LUMA));
  return color * (1.0 + params.shadows * depth * depth * depth);
}

fn apply_contrast(color: vec3f) -> vec3f {
  let steep = color * color * (3.0 - 2.0 * color);
  let soft = 0.25 + color * 0.5;
  return mix(color, select(soft, steep, params.contrast > 0.0), abs(params.contrast));
}

fn saturate_colors(color: vec3f) -> vec3f {
  let highest = max(color.r, max(color.g, color.b));
  let lowest = min(color.r, min(color.g, color.b));
  let dullness = 1.0 - (highest - lowest) / max(highest, EPSILON);
  let factor = (1.0 + params.saturation) * (1.0 + params.vibrance * dullness * dullness);
  return mix(vec3f(dot(color, LUMA)), color, factor);
}

fn grade(color: vec3f) -> vec3f {
  let lit = pow(color, vec3f(exp2(-params.brightness)));
  let toned = apply_contrast(clamp(lift_shadows(lit), vec3f(0.0), vec3f(1.0)));
  return clamp(saturate_colors(warm(toned)), vec3f(0.0), vec3f(1.0));
}

fn grain_noise(at: vec2f, seed: u32) -> f32 {
  let cell = at / max(params.rect_size.y / 1080.0 * params.grain_size, 1.0);
  let origin = floor(cell);
  let part = cell - origin;
  let corner = vec2u(origin);
  let top = mix(hash(corner, seed), hash(corner + vec2u(1u, 0u), seed), part.x);
  let bottom = mix(hash(corner + vec2u(0u, 1u), seed), hash(corner + vec2u(1u, 1u), seed), part.x);
  return mix(top, bottom, part.y) * 2.0 - 1.0;
}

// Fades to nothing on black and white, so the grain never clips.
fn add_grain(color: vec3f, at: vec2f) -> vec3f {
  var noise = vec3f(grain_noise(at, params.seed));
  if (params.grain_color > 0.0) {
    let others = vec2f(grain_noise(at, params.seed + 7919u), grain_noise(at, params.seed + 15838u));
    noise = mix(noise, vec3f(noise.r, others), params.grain_color);
  }
  return color + noise * params.grain * 0.2 * min(1.0 - color, color);
}

// Nothing in the middle of the picture, and all of it in its corners.
fn add_vignette(color: vec3f, at: vec2f) -> vec3f {
  let from_center = (at + 0.5) / params.rect_size * 2.0 - 1.0;
  let edge = smoothstep(0.15, 1.0, dot(from_center, from_center) * 0.5);
  if (params.vignette > 0.0) {
    return color * (1.0 - 0.8 * params.vignette * edge);
  }
  return color - params.vignette * 0.5 * edge * (1.0 - color);
}

// The target has 8 bits: without this it would cut the smoothed gradients back into bands.
fn dither(color: vec3f, at: vec2f) -> vec3f {
  let pixel = vec2u(at);
  return color + (hash(pixel, 101u) - hash(pixel, 211u)) / 255.0;
}

fn result(at: vec2f) -> vec3f {
  var color = vec3f(0.0);
  if (params.sharpened != 0u) {
    color = sharpen(vec2i(at));
  } else {
    color = clamp(resample(picture, at, params.rect_size), vec3f(0.0), vec3f(1.0));
  }
  if (params.graded != 0u) {
    color = grade(color);
  }
  if (params.vignette != 0.0) {
    color = add_vignette(color, at);
  }
  if (params.grain > 0.0) {
    color = add_grain(color, at);
  }
  if (params.deband > 0.0) {
    color = dither(color, at);
  }
  return color;
}

fn compared(at: vec2f) -> vec3f {
  if (abs(at.x + 0.5 - params.split) < params.divider) {
    return vec3f(1.0);
  }
  if (at.x < params.split) {
    return resample(reference, at, params.rect_size);
  }
  return result(at);
}

fn glyph_covers(at: vec2f) -> bool {
  let cell = floor(at / GLYPH);
  let cell_at = vec2u(at - cell * GLYPH);
  if (cell_at.x >= 5u || cell_at.y < 1u || cell_at.y > 6u) {
    return false;
  }
  let index = u32(cell.x);
  let bits = params.text[index / 4u][index % 4u];
  return ((bits >> (29u - ((cell_at.y - 1u) * 5u + cell_at.x))) & 1u) == 1u;
}

fn with_text(color: vec3f, position: vec2f) -> vec3f {
  let at = floor(position / params.text_scale) - 4.0;
  if (any(at < vec2f(0.0)) || any(at >= vec2f(GLYPH.x * params.text_length, GLYPH.y))) {
    return color;
  }
  return select(color * 0.3, vec3f(1.0), glyph_covers(at));
}

@fragment
fn sharpness(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(sharpen(vec2i(position.xy)), 1.0);
}

@fragment
fn color(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(grade(load_unit(vec2i(position.xy))), 1.0);
}

@fragment
fn present(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = floor(position.xy) - params.rect_origin;
  var color = vec3f(0.0);
  if (all(at >= vec2f(0.0)) && all(at < params.rect_size)) {
    color = compared(at);
  }
  if (params.text_scale > 0.0) {
    color = with_text(color, floor(position.xy));
  }
  if (params.linear_target != 0u) {
    color = to_linear(clamp(color, vec3f(0.0), vec3f(1.0)));
  }
  return vec4f(color, 1.0);
}
