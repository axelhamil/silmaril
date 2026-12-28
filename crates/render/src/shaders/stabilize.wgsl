// Averages what the network changed over time, along the motion of the picture.
@group(1) @binding(0) var history: texture_2d<f32>;
@group(2) @binding(0) var<storage, read> field: array<vec4f>;
@group(2) @binding(1) var<storage, read> head: array<vec4f>;
@group(3) @binding(0) var<storage, read> vectors: array<i32>;

// Side of the square of pixels that share a vector, `OpticalFlow::GRID`.
const GRID = 4;
// How far a pixel may be from the previous picture, moved, to be fully trusted, then to be another surface.
const KNOWN = 2.0 / 255.0;
const UNKNOWN = 8.0 / 255.0;
// The past stays within that many standard deviations of what the network says around the pixel, plus a rounding error.
const SPREAD = 1.5;
const SLACK = 0.5 / 255.0;

// Two signed halves of 16 bits, in 1/32 of a pixel.
fn vector_at(square: vec2i) -> vec2f {
  let squares = (vec2i(params.work_size) + GRID - 1) / GRID;
  let inside = clamp(square, vec2i(0), squares - 1);
  let vector = vectors[inside.y * squares.x + inside.x];
  return vec2f(f32((vector << 16u) >> 16u), f32(vector >> 16u)) / 32.0;
}

// Where the pixel was in the previous picture, relative to where it is.
fn shift_at(at: vec2i) -> vec2f {
  let place = (vec2f(at) + 0.5) / f32(GRID) - 0.5;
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

// Catmull-Rom over 5 bilinear reads: a plain bilinear one would blur the average a little more at every frame.
fn sharp(image: texture_2d<f32>, at: vec2f) -> vec4f {
  let size = vec2f(textureDimensions(image));
  let center = floor(at - 0.5) + 0.5;
  let part = at - center;
  let before = part * (-0.5 + part * (1.0 - 0.5 * part));
  let near = 1.0 + part * part * (-2.5 + 1.5 * part);
  let far = part * (0.5 + part * (2.0 - 1.5 * part));
  let after = part * part * (-0.5 + 0.5 * part);
  let middle = near + far;
  let low = (center - 1.0) / size;
  let between = (center + far / middle) / size;
  let high = (center + 2.0) / size;

  var sum = textureSampleLevel(image, linear_sampler, between, 0.0) * middle.x * middle.y;
  sum += textureSampleLevel(image, linear_sampler, vec2f(between.x, low.y), 0.0) * middle.x * before.y;
  sum += textureSampleLevel(image, linear_sampler, vec2f(low.x, between.y), 0.0) * before.x * middle.y;
  sum += textureSampleLevel(image, linear_sampler, vec2f(high.x, between.y), 0.0) * after.x * middle.y;
  sum += textureSampleLevel(image, linear_sampler, vec2f(between.x, high.y), 0.0) * middle.x * after.y;
  let weight = middle.x * middle.y + middle.x * (before.y + after.y) + middle.y * (before.x + after.x);
  return sum / weight;
}

// How far the picture is from the previous one, moved: 0 when it is the same surface.
fn strangeness(at: vec2i, shift: vec2f) -> f32 {
  let size = params.work_size;
  var sum = 0.0;
  for (var index = 0; index < 9; index++) {
    let there = at + vec2i(index % 3, index / 3) - 1;
    let before = textureSampleLevel(reference, linear_sampler, (vec2f(there) + 0.5 + shift) / size, 0.0).rgb;
    let difference = abs(load(picture, there) - before);
    sum += max(difference.r, max(difference.g, difference.b));
  }
  return sum / 9.0;
}

// Brings the past back to what the network could say here now.
fn bound(past: vec3f, at: vec2i) -> vec3f {
  var sum = vec3f(0.0);
  var squares = vec3f(0.0);
  for (var index = 0; index < 9; index++) {
    let near = change_at(at + vec2i(index % 3, index / 3) - 1);
    sum += near;
    squares += near * near;
  }
  let mean = sum / 9.0;
  let reach = sqrt(max(squares / 9.0 - mean * mean, vec3f(0.0))) * SPREAD + SLACK;
  return clamp(past, mean - reach, mean + reach);
}

// The alpha of the history counts the frames averaged so far, those of a doubtful past for less.
@fragment
fn stabilize(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  let current = change_at(at);
  let shift = shift_at(at);
  let origin = position.xy + shift;
  let is_inside = all(origin >= vec2f(0.0)) && all(origin <= params.work_size);
  if (params.stability == 0.0 || !is_inside) {
    return vec4f(current, 1.0);
  }

  let past = sharp(history, origin);
  let trust = 1.0 - smoothstep(KNOWN, UNKNOWN, strangeness(at, shift));
  let oldest = params.stability / (1.0 - params.stability);
  let age = clamp(past.a, 0.0, oldest) * trust;
  return vec4f(mix(current, bound(past.rgb, at), age / (age + 1.0)), age + 1.0);
}
