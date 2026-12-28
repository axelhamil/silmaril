// Splits the change of the network by size, then puts the parts back together, each with its own strength.
@group(1) @binding(0) var broad_part: texture_2d<f32>;

// How many times smaller the picture of large areas is.
const REDUCTION = 8;

fn blur(at: vec2i, step: vec2i, deviation: f32) -> vec4f {
  let reach = i32(ceil(2.5 * deviation));
  var sum = vec4f(0.0);
  for (var i = -reach; i <= reach; i++) {
    let weight = exp(-0.5 * f32(i * i) / (deviation * deviation));
    sum += vec4f(load(picture, at + i * step), 1.0) * weight;
  }
  return vec4f(sum.rgb / sum.a, 1.0);
}

@fragment
fn fine_across(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return blur(vec2i(position.xy), vec2i(1, 0), params.radius);
}

@fragment
fn fine_down(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return blur(vec2i(position.xy), vec2i(0, 1), params.radius);
}

@fragment
fn reduce(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let corner = vec2i(position.xy) * REDUCTION;
  var sum = vec3f(0.0);
  for (var y = 0; y < REDUCTION; y++) {
    for (var x = 0; x < REDUCTION; x++) {
      sum += load(picture, corner + vec2i(x, y));
    }
  }
  return vec4f(sum / f32(REDUCTION * REDUCTION), 1.0);
}

@fragment
fn broad_across(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return blur(vec2i(position.xy), vec2i(1, 0), params.radius);
}

@fragment
fn broad_down(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return blur(vec2i(position.xy), vec2i(0, 1), params.radius);
}

// `reference` is the change without its fine detail.
@fragment
fn join(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  let place = position.xy / f32(REDUCTION) / vec2f(textureDimensions(broad_part));
  let whole = load(picture, at);
  let soft = load(reference, at);
  let broad = textureSampleLevel(broad_part, linear_sampler, place, 0.0).rgb;
  return vec4f((whole - soft) * params.fine + (soft - broad) * params.medium + broad * params.broad, 1.0);
}
