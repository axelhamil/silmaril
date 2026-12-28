// Temporal antialiasing of what the network changed: the picture itself is only read to tell where the past is wrong.
//
// Port of MiniEngine/Core/Shaders/TAAResolve.hlsl from Intel's TAA https://github.com/GameTechDev/TAA at
// 39786709cf70a1e0906196c600f6079571a33ceb, MIT licence, with its best options: bicubic history, 9 samples, clipping by
// intersection in YCoCg. Left out, for want of what a renderer knows: depth, jitter, and tone mapping, as a change may be
// negative. The width of the clipping is a setting, instead of 0.75 to 2 by speed, and so is the most the past weighs.
//
// The past is refused by the visibility mask of Lai et al., "Learning Blind Video Temporal Consistency", ECCV 2018, from
// train.py of https://github.com/phoenix104104/fast_blind_video_consistency at
// bce0c7eff41747ad4870f906c4b31cf96061ed80, MIT licence, with its weight of 50.
@group(1) @binding(0) var history: texture_2d<f32>;
@group(2) @binding(0) var<storage, read> field: array<vec4f>;
@group(2) @binding(1) var<storage, read> head: array<vec4f>;
@group(3) @binding(0) var<storage, read> vectors: array<i32>;

// Side of the square of pixels that share a vector, `OpticalFlow::GRID`.
const GRID = 4;
const VISIBILITY = 50.0;
const LONGEST_REACH = 100.0;

// Two signed halves of 16 bits, in 1/32 of a pixel.
fn vector_at(square: vec2i) -> vec2f {
  let squares = (vec2i(params.work_size) + GRID - 1) / GRID;
  let inside = clamp(square, vec2i(0), squares - 1);
  let vector = vectors[inside.y * squares.x + inside.x];
  return vec2f(f32((vector << 16u) >> 16u), f32(vector >> 16u)) / 32.0;
}

fn velocity_at(at: vec2f) -> vec2f {
  let place = at / f32(GRID) - 0.5;
  let square = vec2i(floor(place));
  let part = fract(place);
  let above = mix(vector_at(square), vector_at(square + vec2i(1, 0)), part.x);
  let below = mix(vector_at(square + vec2i(0, 1)), vector_at(square + 1), part.x);
  return mix(above, below, part.y);
}

fn change_at(at: vec2i) -> vec3f {
  let size = vec2i(params.work_size);
  let inside = clamp(at, vec2i(0), size - 1);
  let color = field[inside.y * size.x + inside.x].rgb;
  let residual = head[inside.y * i32(params.neural_stride) + inside.x].rgb / 4.0;
  return clamp(color + residual, vec3f(0.0), vec3f(1.0)) - load(picture, inside);
}

fn to_ycocg(color: vec3f) -> vec3f {
  let y = dot(color, vec3f(0.25, 0.5, 0.25));
  let co = dot(color, vec3f(0.5, 0.0, -0.5));
  let cg = dot(color, vec3f(-0.25, 0.5, -0.25));
  return vec3f(y, co, cg);
}

fn to_rgb(color: vec3f) -> vec3f {
  return vec3f(color.x + color.y - color.z, color.x + color.z, color.x - color.y - color.z);
}

fn past_at(uv: vec2f) -> vec4f {
  return textureSampleLevel(history, linear_sampler, uv, 0.0);
}

// `BicubicSampling5`, `position` counted from the center of the first pixel.
fn history_at(position: vec2f) -> vec4f {
  let texel = 1.0 / params.work_size;
  let uv = (floor(position) + 0.5) * texel;
  let t = fract(position);
  let t2 = t * t;
  let t3 = t2 * t;
  let w0 = -0.5 * t3 + t2 - 0.5 * t;
  let w1 = 1.5 * t3 - 2.5 * t2 + 1.0;
  let w2 = -1.5 * t3 + 2.0 * t2 + 0.5 * t;
  let w3 = 0.5 * t3 - 0.5 * t2;
  let s0 = w1 + w2;
  let m0 = uv + w2 / s0 * texel;
  let low = uv - texel;
  let high = uv + 2.0 * texel;

  let a = past_at(vec2f(m0.x, low.y));
  let b = past_at(vec2f(low.x, m0.y));
  let c = past_at(m0);
  let d = past_at(vec2f(high.x, m0.y));
  let e = past_at(vec2f(m0.x, high.y));

  let above = 0.5 * (a + b) * w0.x + a * s0.x + 0.5 * (a + b) * w3.x;
  let middle = b * w0.x + c * s0.x + d * w3.x;
  let below = 0.5 * (b + e) * w0.x + e * s0.x + 0.5 * (d + e) * w3.x;
  return above * w0.y + middle * s0.y + below * w3.y;
}

// `ClipHistoryColour`: brings the past back, towards the present, to what the network says around the pixel.
fn clip_history(current: vec3f, past: vec3f, at: vec2i) -> vec3f {
  var moment1 = vec3f(0.0);
  var moment2 = vec3f(0.0);
  for (var index = 0; index < 9; index++) {
    let near = to_ycocg(change_at(at + vec2i(index % 3, index / 3) - 1));
    moment1 += near;
    moment2 += near * near;
  }
  let mean = moment1 / 9.0;
  let extent = sqrt(max(moment2 / 9.0 - mean * mean, vec3f(0.0))) * params.stability_tolerance;

  let start = to_ycocg(past);
  let direction = to_ycocg(current) - start;
  let crossing = ((mean - sign(direction) * extent) - start) / direction;
  let possible = select(vec3f(LONGEST_REACH + 1.0), crossing, crossing >= vec3f(0.0));
  let reach = min(possible.x, min(possible.y, possible.z));
  return to_rgb(select(start, start + direction * reach, reach < LONGEST_REACH));
}

// 1 where the previous picture, moved, is this one, and 0 where something hid it.
fn visibility(at: vec2i, before: vec2f) -> f32 {
  let was = textureSampleLevel(reference, linear_sampler, before / params.work_size, 0.0).rgb;
  let gap = dot(load(picture, at) - was, vec3f(1.0));
  return exp(-VISIBILITY * gap * gap);
}

// Alpha is the weight of the past in the next frame: 1/2, 2/3, 3/4 and so on, an even average of all frames.
@fragment
fn taa(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  let current = change_at(at);
  let before = position.xy + velocity_at(position.xy);
  let is_inside = all(before >= vec2f(0.0)) && all(before < params.work_size);
  if (params.stability == 0.0 || !is_inside) {
    return vec4f(current, 0.5);
  }

  let past = history_at(before - 0.5);
  let weight = clamp(past.a, 0.0, params.stability) * visibility(at, before);
  let steady = mix(current, clip_history(current, past.rgb, at), weight);
  return vec4f(steady, 1.0 / (2.0 - weight));
}
