// WGSL port of FSR 1 EASU, from ffx_fsr1.h (FidelityFX Super Resolution).
// Copyright (c) 2021 Advanced Micro Devices, Inc. MIT License, see THIRD_PARTY_NOTICES.md at the root of this crate.

struct Edge {
  direction: vec2f,
  length: f32,
}

struct Kernel {
  direction: vec2f,
  scale: vec2f,
  lobe: f32,
  clip: f32,
}

fn luma(color: vec3f) -> f32 {
  return color.b * 0.5 + color.r * 0.5 + color.g;
}

fn axis_length(before: f32, center: f32, after: f32) -> f32 {
  let steepest = max(abs(after - center), abs(center - before));
  let ratio = saturate(abs(after - before) / max(steepest, 1.0 / 32768.0));
  return ratio * ratio;
}

fn accumulate(edge: Edge, weight: f32, top: f32, left: f32, center: f32, right: f32, bottom: f32) -> Edge {
  let direction = vec2f(right - left, bottom - top);
  let length = axis_length(left, center, right) + axis_length(top, center, bottom);
  return Edge(edge.direction + direction * weight, edge.length + length * weight);
}

fn kernel_for(edge: Edge) -> Kernel {
  let squared = dot(edge.direction, edge.direction);
  var direction = vec2f(1.0, 0.0);
  if (squared >= 1.0 / 32768.0) {
    direction = edge.direction * inverseSqrt(squared);
  }

  let halved = edge.length * 0.5;
  let strength = halved * halved;
  let stretch = 1.0 / max(abs(direction.x), abs(direction.y));
  let scale = vec2f(1.0 + (stretch - 1.0) * strength, 1.0 - 0.5 * strength);
  let lobe = 0.5 + ((1.0 / 4.0 - 0.04) - 0.5) * strength;
  return Kernel(direction, scale, lobe, 1.0 / lobe);
}

fn tap(kernel: Kernel, offset: vec2f, color: vec3f) -> vec4f {
  let along = dot(offset, kernel.direction);
  let across = dot(offset, vec2f(-kernel.direction.y, kernel.direction.x));
  let rotated = vec2f(along, across) * kernel.scale;
  let distance = min(dot(rotated, rotated), kernel.clip);

  let base = 2.0 / 5.0 * distance - 1.0;
  let window = kernel.lobe * distance - 1.0;
  let weight = (25.0 / 16.0 * base * base - (25.0 / 16.0 - 1.0)) * window * window;
  return vec4f(color * weight, weight);
}

@fragment
fn easu(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let ratio = vec2f(textureDimensions(picture)) / params.output_size;
  let sample = position.xy * ratio - 0.5;
  let origin = floor(sample);
  let p = sample - origin;
  let at = vec2i(origin);

  let b = load(picture, at + vec2i(0, -1));
  let c = load(picture, at + vec2i(1, -1));
  let e = load(picture, at + vec2i(-1, 0));
  let f = load(picture, at);
  let g = load(picture, at + vec2i(1, 0));
  let h = load(picture, at + vec2i(2, 0));
  let i = load(picture, at + vec2i(-1, 1));
  let j = load(picture, at + vec2i(0, 1));
  let k = load(picture, at + vec2i(1, 1));
  let l = load(picture, at + vec2i(2, 1));
  let n = load(picture, at + vec2i(0, 2));
  let o = load(picture, at + vec2i(1, 2));

  let luma_f = luma(f);
  let luma_g = luma(g);
  let luma_j = luma(j);
  let luma_k = luma(k);

  var edge = Edge(vec2f(0.0), 0.0);
  edge = accumulate(edge, (1.0 - p.x) * (1.0 - p.y), luma(b), luma(e), luma_f, luma_g, luma_j);
  edge = accumulate(edge, p.x * (1.0 - p.y), luma(c), luma_f, luma_g, luma(h), luma_k);
  edge = accumulate(edge, (1.0 - p.x) * p.y, luma_f, luma(i), luma_j, luma_k, luma(n));
  edge = accumulate(edge, p.x * p.y, luma_g, luma_j, luma_k, luma(l), luma(o));

  let kernel = kernel_for(edge);
  var sum = tap(kernel, vec2f(0.0, -1.0) - p, b);
  sum += tap(kernel, vec2f(1.0, -1.0) - p, c);
  sum += tap(kernel, vec2f(-1.0, 1.0) - p, i);
  sum += tap(kernel, vec2f(0.0, 1.0) - p, j);
  sum += tap(kernel, -p, f);
  sum += tap(kernel, vec2f(-1.0, 0.0) - p, e);
  sum += tap(kernel, vec2f(1.0, 1.0) - p, k);
  sum += tap(kernel, vec2f(2.0, 1.0) - p, l);
  sum += tap(kernel, vec2f(2.0, 0.0) - p, h);
  sum += tap(kernel, vec2f(1.0, 0.0) - p, g);
  sum += tap(kernel, vec2f(1.0, 2.0) - p, o);
  sum += tap(kernel, vec2f(0.0, 2.0) - p, n);

  let lowest = min(min(f, g), min(j, k));
  let highest = max(max(f, g), max(j, k));
  return vec4f(clamp(sum.rgb / sum.a, lowest, highest), 1.0);
}
