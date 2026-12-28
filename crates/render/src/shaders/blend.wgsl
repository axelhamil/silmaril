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

// The light of `lit` with the hue and saturation of `tinted`, brought back in gamut by fading to grey.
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

// A pixel without color takes the hue of the other one.
fn direction(color: vec3f, other: vec3f) -> vec3f {
  let chosen = select(other, color, length(color) > 1e-3);
  return chosen / max(length(chosen), 1e-6);
}

// `stops` above or below `light`, on the scale of the picture.
fn exposed(light: f32, stops: f32) -> f32 {
  return to_srgb(min(to_linear(vec3f(light)) * exp2(stops), vec3f(1.0))).r;
}

fn hold_halos(light: f32, source: f32, at: vec2i) -> f32 {
  var lowest = source;
  var highest = source;
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      let near = dot(load(picture, at + vec2i(x, y)), LUMA);
      lowest = min(lowest, near);
      highest = max(highest, near);
    }
  }
  // Away from an edge, going past what is around is new light and not a halo.
  let edge = smoothstep(0.08, 0.3, highest - lowest);
  let lower = mix(light, min(light, highest), params.bright_halo * edge);
  return mix(lower, max(lower, lowest), params.dark_halo * edge);
}

// The source once changed, with each part of the change, light, saturation and hue, as strong as the settings say.
fn shape(source: vec3f, change: vec3f, at: vec2i) -> vec3f {
  let light = dot(source, LUMA);
  let dark = 1.0 - smoothstep(0.05, 0.4, light);
  let bright = smoothstep(0.6, 0.95, light);
  let zone = dark * params.in_shadows + bright * params.in_highlights + (1.0 - dark - bright) * params.in_midtones;

  var lift = dot(change, LUMA) * zone * params.lightness;
  lift *= select(params.darken, params.lighten, lift > 0.0);
  lift *= 1.0 - 0.7 * params.automatic * select(dark, bright, lift > 0.0);
  lift /= 1.0 + 8.0 * max(params.compression, 0.5 * params.automatic) * abs(lift);
  var lit = light + lift;
  if (params.max_lighten > 0.0) {
    lit = min(lit, exposed(light, params.max_lighten));
  }
  if (params.max_darken > 0.0) {
    lit = max(lit, exposed(light, -params.max_darken));
  }
  if (params.dark_halo + params.bright_halo > 0.0) {
    lit = hold_halos(lit, light, at);
  }

  let before = source - light;
  let after = before + (change - dot(change, LUMA)) * zone;
  var gain = (length(after) - length(before)) * params.chroma;
  if (params.max_color > 0.0) {
    gain = clamp(gain, -params.max_color, params.max_color);
  }
  let greyness = 1.0 - smoothstep(0.02, 0.15, length(before));
  gain = mix(gain, min(gain, 0.0), greyness * max(params.neutral_tint, 0.5 * params.automatic));
  let turned = mix(direction(before, after), direction(after, before), params.hue);

  return vec3f(lit) + direction(turned, before) * max(length(before) + gain, 0.0);
}

fn apply(change: vec3f, at: vec2f) -> vec4f {
  let source = clamp(load(picture, vec2i(at)), vec3f(0.0), vec3f(1.0));
  // The network has given all it can at 1. Above, its change is multiplied before the colors are put back, which holds
  // them however strong it gets.
  let pushed = change * max(params.intensity, 1.0);
  var neural = source + pushed;
  if (params.shaped != 0u) {
    neural = shape(source, pushed, vec2i(at));
  }
  neural = clamp(neural, vec3f(0.0), vec3f(1.0));
  let toned = mix(neural, recolor(source, neural), params.keep_colors);
  return vec4f(mix(source, toned, min(params.intensity, 1.0)), 1.0);
}

@fragment
fn blend(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return apply(change(position.xy), position.xy);
}

// The change alone, at the size of the network.
@fragment
fn take_change(@builtin(position) position: vec4f) -> @location(0) vec4f {
  return vec4f(change_at(vec2i(position.xy)), 1.0);
}

// `reference` is the change itself, once stabilized or split.
@fragment
fn blend_steady(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let steady = textureSampleLevel(reference, linear_sampler, position.xy / vec2f(textureDimensions(picture)), 0.0).rgb;
  return apply(steady, position.xy);
}
