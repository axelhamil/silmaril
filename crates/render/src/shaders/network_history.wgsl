// The temporal loop of DLSS 5: the network sees its previous result, moved to where things are now, and says how much
// of it to keep in the new one.
//
// Port of `historySample`, `hasHistory` and `truncateHalf` of demo/shaders/nr_common.glsl, and of the temporal part of
// demo/shaders/nr_preprocess.comp and demo/shaders/nr_composite.comp, from OpenDLSS-NR
// https://github.com/maanHimself/OpenDLSS-NR at 9d08f4184bbcb9d858e2fb7a7834ec0837a9d2f1, MIT licence.
//
// Two differences: the motion comes from the optical flow hardware, one vector for 4x4 pixels, instead of a renderer;
// the picture of a video already is the display proxy the network wants.
@group(1) @binding(0) var<storage, read> vectors: array<i32>;
@group(2) @binding(0) var<storage, read_write> recalled: array<vec4f>;

@group(1) @binding(0) var<storage, read> field: array<vec4f>;
@group(1) @binding(1) var<storage, read> head: array<vec4f>;
@group(2) @binding(0) var<storage, read> history: array<vec4f>;

// Side of the square of pixels that share a vector, `OpticalFlow::GRID`.
const GRID = 4;

// Two signed halves of 16 bits, in 1/32 of a pixel.
fn vector_at(square: vec2i) -> vec2f {
  let squares = (vec2i(params.work_size) + GRID - 1) / GRID;
  let inside = clamp(square, vec2i(0), squares - 1);
  let vector = vectors[inside.y * squares.x + inside.x];
  return vec2f(f32((vector << 16u) >> 16u), f32(vector >> 16u)) / 32.0;
}

// Where the pixel was in the previous picture.
fn history_position(at: vec2f) -> vec2f {
  let place = at / f32(GRID) - 0.5;
  let square = vec2i(floor(place));
  let part = fract(place);
  let above = mix(vector_at(square), vector_at(square + vec2i(1, 0)), part.x);
  let below = mix(vector_at(square + vec2i(0, 1)), vector_at(square + 1), part.x);
  return at + mix(above, below, part.y);
}

fn past_at(position: vec2f) -> vec3f {
  return textureSampleLevel(picture, linear_sampler, position / params.work_size, 0.0).rgb;
}

// Catmull-Rom over 5 bilinear reads.
fn history_sample(position: vec2f) -> vec3f {
  let base = floor(position - 0.5) + 0.5;
  let f = clamp(position - base, vec2f(0.0), vec2f(1.0));
  let square = f * f;
  let cube = f * square;
  let w0 = (f + cube) * -0.5 + square;
  let w1 = (cube * 1.5 - square * 2.5) + 1.0;
  let w3 = (cube - square) * 0.5;
  let w2 = ((1.0 - w0) - w1) - w3;
  let middle = w1 + w2;

  let last = params.work_size - 0.5;
  let low = clamp(base - 1.0, vec2f(0.5), last);
  let center = clamp(base + w2 / middle, vec2f(0.5), last);
  let high = clamp(base + 2.0, vec2f(0.5), last);

  let a = w0.x * middle.y;
  let b = w0.y * middle.x;
  let c = middle.x * middle.y;
  let d = w3.y * middle.x;
  let e = w3.x * middle.y;
  var value = past_at(vec2f(low.x, center.y)) * a + past_at(vec2f(center.x, low.y)) * b;
  value += past_at(center) * c;
  value += past_at(vec2f(center.x, high.y)) * d;
  value += past_at(vec2f(high.x, center.y)) * e;
  return value / (e + (d + (c + (a + b))));
}

// Towards zero on the grid of half floats, for a value from 0 to 1.
fn truncate_half(value: f32) -> f32 {
  let bits = bitcast<u32>(value);
  let exponent = i32((bits >> 23u) & 0xffu) - 112;
  let mantissa = bits & 0x7fffffu;
  if (exponent < -10) { return 0.0; }
  if (exponent <= 0) { return unpack2x16float((mantissa | 0x800000u) >> u32(14 - exponent)).x; }
  return unpack2x16float((u32(exponent) << 10u) | (mantissa >> 13u)).x;
}

// `picture` is the previous result, `recalled` what the network reads of it. Alpha is 0 where there is none.
@compute @workgroup_size(8, 8)
fn recall(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2u(params.work_size);
  if (any(id.xy >= size)) {
    return;
  }

  let position = history_position(vec2f(id.xy) + 0.5);
  let is_inside = all(position >= vec2f(0.0)) && all(position <= params.work_size);
  var before = vec4f(0.0);
  if (is_inside) {
    before = vec4f(history_sample(position), 1.0);
  }
  recalled[id.y * size.x + id.x] = before;
}

// The result of the network, which is also its next past.
@fragment
fn remember(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2u(position.xy);
  let index = at.y * u32(params.work_size.x) + at.x;
  let output = head[at.y * params.neural_stride + at.x];
  var neural = clamp(field[index].rgb + output.rgb / 4.0, vec3f(0.0), vec3f(1.0));

  let before = history[index];
  if (before.a > 0.0) {
    let weight = clamp(params.blend_scale / (1.0 + exp(-output.a)), 0.0, 1.0);
    neural = mix(neural, before.rgb, weight);
  }
  return vec4f(truncate_half(neural.r), truncate_half(neural.g), truncate_half(neural.b), 1.0);
}

// `picture` is the result, `reference` what the network was given.
@fragment
fn difference(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  return vec4f(load(picture, at) - load(reference, at), 1.0);
}
