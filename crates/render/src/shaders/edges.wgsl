// WGSL port of the FXAA of three.js, by Jasper Flick and Dave Hoskins after the algorithm of Timothy Lottes.
// Copyright (c) 2010-2026 three.js authors. MIT License, see THIRD_PARTY_NOTICES.md at the root of this crate.

const STEPS = array<f32, 6>(1.0, 1.5, 2.0, 2.0, 2.0, 4.0);
const GUESS = 8.0;

fn color_at(at: vec2f) -> vec3f {
  return textureSampleLevel(picture, linear_sampler, at / vec2f(textureDimensions(picture)), 0.0).rgb;
}

fn light_at(at: vec2f) -> f32 {
  return dot(color_at(at), LUMA);
}

struct End {
  distance: f32,
  delta: f32,
}

// Walks along an edge until its light changes.
fn find_end(start: vec2f, along: vec2f, edge_light: f32, limit: f32) -> End {
  var walked = 0.0;
  var delta = 0.0;
  for (var i = 0; i < 6; i++) {
    walked += STEPS[i];
    delta = light_at(start + along * walked) - edge_light;
    if (abs(delta) >= limit) {
      return End(walked, delta);
    }
  }
  return End(walked + GUESS, delta);
}

fn edge_blend(at: vec2f, along: vec2f, across: vec2f, middle: f32, opposite: f32) -> f32 {
  let edge_light = (middle + opposite) * 0.5;
  let limit = abs(middle - opposite) * 0.25;
  let start = at + across * 0.5;
  let ahead = find_end(start, along, edge_light, limit);
  let behind = find_end(start, -along, edge_light, limit);

  var nearest = ahead;
  if (behind.distance < ahead.distance) {
    nearest = behind;
  }
  if ((nearest.delta >= 0.0) == (middle >= edge_light)) {
    return 0.0;
  }
  return 0.5 - nearest.distance / (ahead.distance + behind.distance);
}

fn smoothed(at: vec2f) -> vec3f {
  let m = light_at(at);
  let n = light_at(at + vec2f(0.0, -1.0));
  let s = light_at(at + vec2f(0.0, 1.0));
  let e = light_at(at + vec2f(1.0, 0.0));
  let w = light_at(at + vec2f(-1.0, 0.0));
  let highest = max(max(max(n, e), max(s, w)), m);
  let contrast = highest - min(min(min(n, e), min(s, w)), m);
  if (contrast < max(0.25 * params.edge_threshold, params.edge_threshold * highest)) {
    return color_at(at);
  }

  let ne = light_at(at + vec2f(1.0, -1.0));
  let nw = light_at(at + vec2f(-1.0, -1.0));
  let se = light_at(at + vec2f(1.0, 1.0));
  let sw = light_at(at + vec2f(-1.0, 1.0));
  let around = (2.0 * (n + e + s + w) + ne + nw + se + sw) / 12.0;
  let lone = smoothstep(0.0, 1.0, saturate(abs(around - m) / contrast));

  let horizontal = 2.0 * abs(n + s - 2.0 * m) + abs(ne + se - 2.0 * e) + abs(nw + sw - 2.0 * w);
  let vertical = 2.0 * abs(e + w - 2.0 * m) + abs(ne + nw - 2.0 * n) + abs(se + sw - 2.0 * s);
  let is_horizontal = horizontal >= vertical;
  let before = select(w, n, is_horizontal);
  let after = select(e, s, is_horizontal);
  let is_after = abs(after - m) > abs(before - m);
  let along = select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), is_horizontal);
  let across = (vec2f(1.0) - along) * select(-1.0, 1.0, is_after);

  let blend = max(lone * lone * 0.75, edge_blend(at, along, across, m, select(before, after, is_after)));
  return color_at(at + across * blend);
}

@fragment
fn smooth_edges(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let color = load(picture, vec2i(position.xy));
  return vec4f(mix(color, smoothed(position.xy), params.edge_smoothing), 1.0);
}
