@group(1) @binding(0) var<storage, read> field: array<vec4f>;
@group(1) @binding(1) var<storage, read> head: array<vec4f>;

fn change_at(at: vec2i) -> vec3f {
  let size = vec2i(params.work_size);
  let inside = clamp(at, vec2i(0), size - 1);
  let color = field[inside.y * size.x + inside.x].rgb;
  let residual = head[inside.y * i32(params.neural_stride) + inside.x].rgb / 4.0;
  return clamp(color + residual, vec3f(0.0), vec3f(1.0)) - textureLoad(reference, inside, 0).rgb;
}

// The network may work on a smaller picture: scaling what it changed, not what it drew, keeps the detail it was given.
fn change(position: vec2f) -> vec3f {
  let size = vec2f(textureDimensions(picture));
  let at = position * params.work_size / size - 0.5;
  let origin = floor(at);
  let part = at - origin;
  let corner = vec2i(origin);
  if (all(params.work_size == size)) {
    return change_at(corner);
  }

  let top = mix(change_at(corner), change_at(corner + vec2i(1, 0)), part.x);
  let bottom = mix(change_at(corner + vec2i(0, 1)), change_at(corner + vec2i(1, 1)), part.x);
  return mix(top, bottom, part.y);
}

// The light of `lit` with the hue and saturation of `tinted`: its exposure, then SetLum and ClipColor of the W3C
// Compositing and Blending module, in linear light.
fn recolor(tinted: vec3f, lit: vec3f) -> vec3f {
  let base = to_linear(tinted);
  let light = dot(to_linear(lit), LUMA);
  let gain = min(light / max(dot(base, LUMA), 1e-4), 8.0);
  let scaled = base * gain;
  let color = scaled + light - dot(scaled, LUMA);

  let highest = max(color.r, max(color.g, color.b));
  let kept = select(1.0, (1.0 - light) / (highest - light), highest > 1.0);
  return to_srgb(max(mix(vec3f(light), color, kept), vec3f(0.0)));
}

// Each part of the change, light up, light down and color, times its own factor.
fn weigh(change: vec3f) -> vec3f {
  let light = dot(change, LUMA);
  return light * select(params.darken, params.lighten, light > 0.0) + (change - light) * params.chroma;
}

fn apply(change: vec3f, at: vec2f) -> vec4f {
  let source = clamp(load(picture, vec2i(at)), vec3f(0.0), vec3f(1.0));
  // Above 1, extrapolation from the source through the picture of the network, as Haeberli and Voorhies (1994). It comes
  // before the colors are put back, which holds them however strong it gets.
  let pushed = weigh(change) * max(params.intensity, 1.0);
  let neural = clamp(source + pushed, vec3f(0.0), vec3f(1.0));
  let toned = mix(neural, recolor(source, neural), params.keep_colors);
  return vec4f(mix(source, toned, min(params.intensity, 1.0)), 1.0);
}

@fragment
fn blend(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return apply(change(position.xy), position.xy);
}

// `reference` is the change itself, once stabilized.
@fragment
fn blend_steady(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let steady = textureSampleLevel(reference, linear_sampler, position.xy / vec2f(textureDimensions(picture)), 0.0).rgb;
  return apply(steady, position.xy);
}
