// The color block in one pass: a matrix on linear colors, a curve for each channel, the hues, the saturation, a look.
//
// `to_hsy`, `from_hsy` and `turn_hues` are ports of the video style of RGB_TO_HSY and GradingHueCurve of OpenColorIO:
// https://github.com/AcademySoftwareFoundation/OpenColorIO/tree/592a122b37467c3376f2387fbbdbe7b571fad39f
// SPDX-License-Identifier: BSD-3-Clause. Copyright Contributors to the OpenColorIO Project.
//
// `saturate_dull` is a port of Vibrance.fx of SweetFX:
// https://github.com/CeeJayDK/SweetFX/blob/93ddf39b357f5da534ed6d34ba4ec8cc7dcfa361/Shaders/SweetFX/Vibrance.fx
// Copyright (c) 2014 CeeJayDK. MIT License. Both licences are in THIRD_PARTY_NOTICES.md at the root of this crate.

struct Grade {
  // Rows of the matrix of the light, on linear colors, then of the turn of the hues, on colors as they are written.
  light: array<vec4f, 3>,
  turn: array<vec4f, 3>,
  // Of the look, from what comes in to its place in the table.
  lut_low: vec4f,
  lut_scale: vec4f,
  saturation: f32,
  vibrance: f32,
  has_hues: u32,
  lut_strength: f32,
  // Along each side of its table. 0 without a look.
  lut_size: u32,
  lut_input: u32,
  unused_1: u32,
  unused_2: u32,
  // Red, green and blue on their own, then the light.
  curves: array<vec4f, 1024>,
  // Around the circle: how far the hue moves, then the gains of the saturation and of the light.
  hues: array<vec4f, 360>,
}

@group(1) @binding(0) var<storage, read> look: Grade;
@group(1) @binding(1) var<storage, read> lut: array<vec4f>;

fn through(rows: array<vec4f, 3>, color: vec3f) -> vec3f {
  return vec3f(dot(rows[0].rgb, color), dot(rows[1].rgb, color), dot(rows[2].rgb, color));
}

fn curve(value: f32, channel: u32) -> f32 {
  let place = saturate(value) * 1023.0;
  let low = u32(place);
  return mix(look.curves[low][channel], look.curves[min(low + 1u, 1023u)][channel], fract(place));
}

fn hue_at(hue: f32) -> vec3f {
  let place = fract(hue) * 360.0;
  let low = u32(place) % 360u;
  return mix(look.hues[low].xyz, look.hues[(low + 1u) % 360u].xyz, fract(place));
}

fn to_hsy(color: vec3f) -> vec3f {
  let lowest = min(min(color.r, color.g), color.b);
  let highest = max(max(color.r, color.g), color.b);
  let luma = dot(color, LUMA);
  let distances = abs(color - luma);
  let sat = (distances.r + distances.g + distances.b) * 1.25;

  // Magenta rather than red is at 0.
  var hue = 0.0;
  let delta = highest - lowest;
  if (delta > 0.0) {
    if (color.r == highest) {
      hue = 1.0 + (color.g - color.b) / delta;
    } else if (color.g == highest) {
      hue = 3.0 + (color.b - color.r) / delta;
    } else {
      hue = 5.0 + (color.r - color.g) / delta;
    }
  }
  return vec3f(hue / 6.0, sat, luma);
}

fn from_hsy(hsy: vec3f) -> vec3f {
  let luma = hsy.z;
  let shifted = hsy.x - 1.0 / 6.0 + select(0.0, 0.5, luma < 0.0);
  let hue = fract(shifted) * 6.0;
  var color = saturate(vec3f(abs(hue - 3.0) - 1.0, 2.0 - abs(hue - 2.0), 2.0 - abs(hue - 4.0)));
  color *= luma / dot(color, LUMA);

  let distances = abs(color - luma);
  let current = (distances.r + distances.g + distances.b) * 1.25;
  return luma + hsy.y / max(1e-10, current) * (color - luma);
}

// HUE_SAT, HUE_LUM and HUE_HUE, then LUM_LUM.
fn turn_hues(color: vec3f) -> vec3f {
  var hsy = to_hsy(color);
  let asked = hue_at(hsy.x);
  hsy.x += asked.x;
  hsy.y *= max(0.0, asked.y);
  hsy.z = curve(hsy.z, 3u);
  hsy.z *= 1.0 - (1.0 - max(0.0, asked.z)) * min(hsy.y, 1.0);
  return from_hsy(hsy);
}

fn saturate_dull(color: vec3f) -> vec3f {
  let luma = dot(vec3f(0.212656, 0.715158, 0.072186), color);
  let saturation = max(color.r, max(color.g, color.b)) - min(color.r, min(color.g, color.b));
  return mix(vec3f(luma), color, 1.0 + look.vibrance * (1.0 - sign(look.vibrance) * saturation));
}

// Published curves: Cineon by Kodak, and PQ, SMPTE ST 2084, with white at 203 nits as in ITU-R BT.2408.
fn encode(color: vec3f) -> vec3f {
  if (look.lut_input == 1u) {
    // Cineon, with white at 685 and black at 95.
    let offset = 0.0107977516;
    return saturate((685.0 + 300.0 * log2(max(to_linear(color) * (1.0 - offset) + offset, vec3f(1e-6))) / 3.3219281) / 1023.0);
  }
  if (look.lut_input == 2u) {
    let light = pow(to_linear(color) * 0.0203, vec3f(0.1593017578));
    return pow((0.8359375 + 18.8515625 * light) / (1.0 + 18.6875 * light), vec3f(78.84375));
  }
  return color;
}

fn lut_at(at: vec3u) -> vec3f {
  return lut[at.x + look.lut_size * (at.y + look.lut_size * at.z)].rgb;
}

// Tetrahedral, as the tools that make these files do.
fn apply_lut(color: vec3f) -> vec3f {
  let last = f32(look.lut_size - 1u);
  let place = saturate((encode(color) - look.lut_low.rgb) * look.lut_scale.rgb) * last;
  let low = min(vec3u(place), vec3u(look.lut_size - 2u));
  let part = place - vec3f(low);

  // From the largest part to the smallest: each step goes one side further.
  let first = vec3u(
    u32(part.r >= part.g && part.r >= part.b),
    u32(part.g > part.r && part.g >= part.b),
    u32(part.b > part.r && part.b > part.g),
  );
  let third = vec3u(
    u32(part.r < part.g && part.r < part.b),
    u32(part.g <= part.r && part.g < part.b),
    u32(part.b <= part.r && part.b <= part.g),
  );
  let highest = max(part.r, max(part.g, part.b));
  let lowest = min(part.r, min(part.g, part.b));
  let middle = part.r + part.g + part.b - highest - lowest;
  return lut_at(low) * (1.0 - highest) + lut_at(low + first) * (highest - middle)
    + lut_at(low + vec3u(1u) - third) * (middle - lowest) + lut_at(low + vec3u(1u)) * lowest;
}

@fragment
fn color(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let source = clamp(load(picture, vec2i(position.xy)), vec3f(0.0), vec3f(1.0));
  var color = to_srgb(max(through(look.light, to_linear(source)), vec3f(0.0)));
  color = vec3f(curve(color.r, 0u), curve(color.g, 1u), curve(color.b, 2u));

  if (look.has_hues != 0u) {
    color = clamp(turn_hues(color), vec3f(0.0), vec3f(1.0));
  }
  color = clamp(through(look.turn, color), vec3f(0.0), vec3f(1.0));
  color = mix(vec3f(dot(color, LUMA)), color, look.saturation);
  color = clamp(saturate_dull(clamp(color, vec3f(0.0), vec3f(1.0))), vec3f(0.0), vec3f(1.0));
  if (look.lut_size > 1u) {
    color = mix(color, apply_lut(color), look.lut_strength);
  }
  return vec4f(clamp(color, vec3f(0.0), vec3f(1.0)), 1.0);
}
