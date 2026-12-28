// A port of Deband.fx of ReShade, by haasn and JPulowski, with one iteration, at a fixed seed and without its dithering,
// which the final draw does: https://github.com/crosire/reshade-shaders/blob/fd0022170615ce0d8162d219bff07232fa6dd84f/Shaders/Deband.fx
// Copyright (c) 2015 Niklas Haas. MIT License, see THIRD_PARTY_NOTICES.md at the root of this crate.

const DEVIATION = 0.007;
const WEBER_RATIO = 0.04;
// In pixels of a picture of 1080 lines.
const RANGE = 24.0;
const TAU = 6.2831853;

fn rand(x: f32) -> f32 {
  return fract(x / 41.0);
}

fn permute(x: f32) -> f32 {
  return ((34.0 * x + 1.0) * x) % 289.0;
}

@fragment
fn deband(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(picture));
  let place = position.xy / size;
  let source = load(picture, vec2i(position.xy));

  let h = permute(permute(permute(place.x + 1.0) + place.y + 1.0) + 1.0);
  let angle = rand(permute(h)) * TAU;
  let reach = rand(h) * RANGE * params.deband_range * size.y / 1080.0 / size;
  let along = vec2f(cos(angle), sin(angle));
  let across = vec2f(-along.y, along.x);
  let around = array(
    textureSampleLevel(picture, linear_sampler, place + reach * along, 0.0).rgb,
    textureSampleLevel(picture, linear_sampler, place - reach * along, 0.0).rgb,
    textureSampleLevel(picture, linear_sampler, place + reach * across, 0.0).rgb,
    textureSampleLevel(picture, linear_sampler, place - reach * across, 0.0).rgb,
  );

  let sum = around[0] + around[1] + around[2] + around[3];
  let mean = (source + sum) * 0.2;
  var ratio = abs(source - mean);
  var deviation = vec3f(0.0);
  for (var i = 0; i < 4; i++) {
    ratio += abs(around[i] - mean);
    deviation += (around[i] - source) * (around[i] - source);
  }
  // Black has no ratio: the original divides by 0 there, and leaves it.
  ratio *= 0.2 / max(mean, vec3f(1e-6));
  deviation = sqrt(deviation * 0.25);

  // The default thresholds at a half, those of its 4 iterations at 2.
  let strength = params.deband * 2.0;
  let is_band = (ratio <= vec3f(WEBER_RATIO * strength)) & (deviation <= vec3f(DEVIATION * strength));
  return vec4f(select(source, sum * 0.25, is_band), 1.0);
}
