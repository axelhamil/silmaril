// Where each point of the picture was in the previous one, found on halved copies of the light, from the smallest one up.
// A light map holds the light in red, and in green the largest change since the previous picture.
@group(1) @binding(0) var coarser: texture_2d<f32>;

const WINDOW = 2;
const TAPS = 25;
const WIDE_REACH = 4;
// Between two equal matches, the one closer to its neighbours. In squared light per pixel of distance.
// What the best shift may leave, in light, before a point is taken for one the previous picture did not have.
const STRANGE = 0.03;
const ROUGHNESS = 2e-6;

@fragment
fn measure(@builtin(position) position: vec4f) -> @location(0) vec4f {
  var light = 0.0;
  var change = 0.0;
  for (var index = 0; index < 4; index++) {
    let at = vec2i(position.xy) * 2 + vec2i(index & 1, index >> 1);
    let color = load(picture, at);
    let moved = abs(color - load(reference, at));
    light += dot(color, LUMA) / 4.0;
    change = max(change, max(moved.r, max(moved.g, moved.b)));
  }
  return vec4f(light, change, 0.0, 0.0);
}

@fragment
fn halve(@builtin(position) position: vec4f) -> @location(0) vec4f {
  var light = 0.0;
  var change = 0.0;
  for (var index = 0; index < 4; index++) {
    let texel = load(picture, vec2i(position.xy) * 2 + vec2i(index & 1, index >> 1));
    light += texel.r / 4.0;
    change = max(change, texel.g);
  }
  return vec4f(light, change, 0.0, 0.0);
}

fn window_at(at: vec2i) -> array<f32, TAPS> {
  var window: array<f32, TAPS>;
  for (var index = 0; index < TAPS; index++) {
    window[index] = load(picture, at + vec2i(index % 5, index / 5) - WINDOW).r;
  }
  return window;
}

fn mismatch(window: ptr<function, array<f32, TAPS>>, center: vec2f) -> f32 {
  let size = vec2f(textureDimensions(reference));
  var sum = 0.0;
  for (var index = 0; index < TAPS; index++) {
    let at = center + vec2f(vec2i(index % 5, index / 5) - WINDOW);
    let difference = (*window)[index] - textureSampleLevel(reference, linear_sampler, at / size, 0.0).r;
    sum += difference * difference;
  }
  return sum / f32(TAPS);
}

// The smallest map: every shift is tried. What the best one leaves goes to blue, for `judge`.
@fragment
fn search_wide(@builtin(position) position: vec4f) -> @location(0) vec4f {
  var window = window_at(vec2i(position.xy));
  var best = vec2f(0.0);
  var lowest = mismatch(&window, position.xy);
  for (var y = -WIDE_REACH; y <= WIDE_REACH; y++) {
    for (var x = -WIDE_REACH; x <= WIDE_REACH; x++) {
      let shift = vec2f(f32(x), f32(y));
      let cost = mismatch(&window, position.xy + shift) + ROUGHNESS * length(shift);
      if (cost < lowest) {
        lowest = cost;
        best = shift;
      }
    }
  }
  return vec4f(best, sqrt(lowest), 0.0);
}

// Offset of the lowest point of a parabola through three costs, one step apart.
fn valley(before: f32, middle: f32, after: f32) -> f32 {
  let bend = before + after - 2.0 * middle;
  return select(0.0, clamp(0.5 * (before - after) / bend, -0.5, 0.5), bend > 1e-9);
}

// The shifts found around this point on the smaller map, and none at all, then a step finer than a pixel.
@fragment
fn search(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  var window = window_at(at);
  let parent = at / 2;
  let side = (at & vec2i(1)) * 2 - 1;
  let expected = load(coarser, parent).rg * 2.0;
  var guesses = array(
    expected,
    load(coarser, parent + vec2i(side.x, 0)).rg * 2.0,
    load(coarser, parent + vec2i(0, side.y)).rg * 2.0,
    load(coarser, parent + side).rg * 2.0,
    vec2f(0.0),
  );

  var best = vec2f(0.0);
  var lowest = 1e9;
  for (var index = 0; index < 5; index++) {
    let cost = mismatch(&window, position.xy + guesses[index]) + ROUGHNESS * length(guesses[index] - expected);
    if (cost < lowest) {
      lowest = cost;
      best = guesses[index];
    }
  }

  for (var step = 0; step < 2; step++) {
    let middle = mismatch(&window, position.xy + best);
    let left = mismatch(&window, position.xy + best - vec2f(1.0, 0.0));
    let right = mismatch(&window, position.xy + best + vec2f(1.0, 0.0));
    let above = mismatch(&window, position.xy + best - vec2f(0.0, 1.0));
    let below = mismatch(&window, position.xy + best + vec2f(0.0, 1.0));
    let fine = best + vec2f(valley(left, middle, right), valley(above, middle, below));
    if (mismatch(&window, position.xy + fine) < middle) {
      best = fine;
    }
  }
  return vec4f(best, 0.0, 0.0);
}

// Red: the share of the picture that comes from nowhere. Green: the largest change of a pixel since the previous picture.
@fragment
fn judge() -> @location(0) vec4f {
  let size = vec2f(textureDimensions(picture));
  let last = (vec2i(size) + 1) / 2;
  var strangers = 0.0;
  var change = 0.0;
  for (var y = 0; y < last.y; y++) {
    for (var x = 0; x < last.x; x++) {
      let corner = (vec2f(vec2i(x, y)) * 2.0 + 1.0) / size;
      let left = textureGather(2, reference, linear_sampler, corner);
      let changes = textureGather(1, picture, linear_sampler, corner);
      strangers += dot(vec4f(1.0), step(vec4f(STRANGE), left));
      change = max(change, max(max(changes.x, changes.y), max(changes.z, changes.w)));
    }
  }
  return vec4f(strangers / f32(4 * last.x * last.y), change, 0.0, 0.0);
}
