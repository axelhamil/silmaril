// The fine grading: light, curves, mixer, wheels, primaries and the look of a file. OKLab is by Bjorn Ottosson.

struct Grade {
  // Rows of the matrix of the primaries, on linear colors.
  red: vec4f,
  green: vec4f,
  blue: vec4f,
  // Shift of the hue in turns, saturation, light, and light in black and white, for each range of hue.
  bands: array<vec4f, 8>,
  // The color of each wheel in OKLab, then its light: shadows, mid tones, highlights, everything.
  wheels: array<vec4f, 4>,
  // Of the look, from what comes in to its place in the table.
  lut_low: vec4f,
  lut_scale: vec4f,
  exposure: f32,
  black_point: f32,
  point_gain: f32,
  tint: f32,
  hue: f32,
  shadow_tint: f32,
  pivot: f32,
  softness: f32,
  is_gray: u32,
  has_hues: u32,
  lut_strength: f32,
  // Along each side of its table. 0 without a look.
  lut_size: u32,
  lut_input: u32,
  unused_1: u32,
  unused_2: u32,
  unused_3: u32,
  // The light alone, then red, green and blue.
  curves: array<vec4f, 1024>,
}

@group(1) @binding(0) var<storage, read> look: Grade;
@group(1) @binding(1) var<storage, read> lut: array<vec4f>;

const TURN = 6.2831853;
// The middle of each range of hue in OKLab, in turns: red, orange, yellow, green, aqua, blue, purple, magenta.
const CENTERS = array<f32, 9>(0.081, 0.153, 0.305, 0.396, 0.542, 0.733, 0.836, 0.912, 1.081);

fn to_oklab(color: vec3f) -> vec3f {
  let cones = mat3x3f(
    0.4122214708, 0.2119034982, 0.0883024619,
    0.5363325363, 0.6806995451, 0.2817188376,
    0.0514459929, 0.1073969566, 0.6299787005,
  ) * color;
  return mat3x3f(
    0.2104542553, 1.9779984951, 0.0259040371,
    0.7936177850, -2.4285922050, 0.7827717662,
    -0.0040720468, 0.4505937099, -0.8086757660,
  ) * pow(max(cones, vec3f(0.0)), vec3f(1.0 / 3.0));
}

fn from_oklab(lab: vec3f) -> vec3f {
  let cones = mat3x3f(
    1.0, 1.0, 1.0,
    0.3963377774, -0.1055613458, -0.0894841775,
    0.2158037573, -0.0638541728, -1.2914855480,
  ) * lab;
  return mat3x3f(
    4.0767416621, -1.2684380046, -0.0041960863,
    -3.3077115913, 2.6097574011, -0.7034186147,
    0.2309699292, -0.3413193965, 1.7076147010,
  ) * (cones * cones * cones);
}

fn curve(value: f32, channel: u32) -> f32 {
  let place = saturate(value) * 1023.0;
  let low = u32(place);
  return mix(look.curves[low][channel], look.curves[min(low + 1u, 1023u)][channel], fract(place));
}

fn scale_light(color: vec3f, light: f32, wanted: f32) -> vec3f {
  let gain = min(wanted / max(light, 1e-4), 4.0);
  // What is almost black has no color to multiply.
  return color * gain + max(wanted - light * gain, 0.0);
}

// What the ranges of hue ask for at `hue`, in turns.
fn band_at(hue: f32) -> vec4f {
  let place = select(hue, hue + 1.0, hue < CENTERS[0]);
  for (var i = 0; i < 8; i++) {
    if (place < CENTERS[i + 1]) {
      let part = smoothstep(CENTERS[i], CENTERS[i + 1], place);
      return mix(look.bands[i], look.bands[(i + 1) % 8], part);
    }
  }
  return look.bands[0];
}

fn wheel_colors(lab: vec3f) -> vec3f {
  let shadows = 1.0 - smoothstep(look.pivot - 0.25 - look.softness, look.pivot - 0.25 + look.softness, lab.x);
  let highlights = smoothstep(look.pivot + 0.25 - look.softness, look.pivot + 0.25 + look.softness, lab.x);
  let middle = max(1.0 - shadows - highlights, 0.0);
  let added = look.wheels[0] * shadows + look.wheels[1] * middle + look.wheels[2] * highlights + look.wheels[3];
  // Black stays black and white stays white.
  let room = saturate(lab.x * 5.0) * saturate((1.0 - lab.x) * 5.0);
  return vec3f(lab.x + added.z * room, lab.yz + added.xy * room);
}

// Takes the saturation the screen lacks away, where cutting the 3 colors would turn the hue.
fn fit_screen(color: vec3f) -> vec3f {
  let light = saturate(dot(color, vec3f(0.2126, 0.7152, 0.0722)));
  let lowest = min(color.r, min(color.g, color.b));
  let highest = max(color.r, max(color.g, color.b));
  let room = min(light / max(light - lowest, 1e-5), (1.0 - light) / max(highest - light, 1e-5));
  return light + (color - light) * min(room, 1.0);
}

fn turn_hues(color: vec3f) -> vec3f {
  var lab = to_oklab(to_linear(max(color, vec3f(0.0))));
  let chroma = length(lab.yz);
  let hue = fract(atan2(lab.z, lab.y) / TURN + 1.0);
  let band = band_at(hue);
  let presence = smoothstep(0.0, 0.08, chroma);

  lab.x = max(lab.x * (1.0 + 0.35 * band.z * presence), 0.0);
  let turned = (hue + band.x + look.hue) * TURN;
  lab = vec3f(lab.x, vec2f(cos(turned), sin(turned)) * chroma * (1.0 + band.y));
  if (look.is_gray != 0u) {
    lab = vec3f(max(lab.x * (1.0 + 0.5 * band.w * presence), 0.0), 0.0, 0.0);
  }
  return to_srgb(clamp(fit_screen(from_oklab(wheel_colors(lab))), vec3f(0.0), vec3f(1.0)));
}

fn encode(color: vec3f) -> vec3f {
  if (look.lut_input == 1u) {
    // Cineon, with white at 685 and black at 95.
    let offset = 0.0107977516;
    return saturate((685.0 + 300.0 * log2(max(to_linear(color) * (1.0 - offset) + offset, vec3f(1e-6))) / 3.3219281) / 1023.0);
  }
  if (look.lut_input == 2u) {
    let light = pow(to_linear(color) * 0.0203, vec3f(0.1593017578));
    return pow((0.8359375 + 18.8515625 * light) / (1.0 + 18.6875 * light), vec3f(78.84375));
  }
  return color;
}

fn lut_at(at: vec3u) -> vec3f {
  return lut[at.x + look.lut_size * (at.y + look.lut_size * at.z)].rgb;
}

// Tetrahedral, as the tools that make these files do.
fn apply_lut(color: vec3f) -> vec3f {
  let last = f32(look.lut_size - 1u);
  let place = saturate((encode(color) - look.lut_low.rgb) * look.lut_scale.rgb) * last;
  let low = min(vec3u(place), vec3u(look.lut_size - 2u));
  let part = place - vec3f(low);

  // From the largest part to the smallest: each step goes one side further.
  let first = vec3u(
    u32(part.r >= part.g && part.r >= part.b),
    u32(part.g > part.r && part.g >= part.b),
    u32(part.b > part.r && part.b > part.g),
  );
  let third = vec3u(
    u32(part.r < part.g && part.r < part.b),
    u32(part.g <= part.r && part.g < part.b),
    u32(part.b <= part.r && part.b <= part.g),
  );
  let highest = max(part.r, max(part.g, part.b));
  let lowest = min(part.r, min(part.g, part.b));
  let middle = part.r + part.g + part.b - highest - lowest;
  return lut_at(low) * (1.0 - highest) + lut_at(low + first) * (highest - middle)
    + lut_at(low + vec3u(1u) - third) * (middle - lowest) + lut_at(low + vec3u(1u)) * lowest;
}

@fragment
fn fine_grade(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let source = clamp(load(picture, vec2i(position.xy)), vec3f(0.0), vec3f(1.0));
  let linear = to_linear(source) * look.exposure;
  var color = to_srgb(max(vec3f(dot(look.red.rgb, linear), dot(look.green.rgb, linear), dot(look.blue.rgb, linear)), vec3f(0.0)));
  color = max(color - look.black_point, vec3f(0.0)) * look.point_gain;

  let depth = 1.0 - saturate(dot(color, LUMA));
  let tinted = color * (1.0 + (look.tint + look.shadow_tint * depth * depth) * vec3f(0.1, -0.1, 0.1));
  color = tinted * dot(color, LUMA) / max(dot(tinted, LUMA), 1e-4);

  let light = dot(color, LUMA);
  color = scale_light(color, light, curve(light, 0u));
  color = vec3f(curve(color.r, 1u), curve(color.g, 2u), curve(color.b, 3u));

  if (look.has_hues != 0u) {
    color = turn_hues(color);
  }
  if (look.lut_size > 1u) {
    color = mix(color, apply_lut(color), look.lut_strength);
  }
  return vec4f(clamp(color, vec3f(0.0), vec3f(1.0)), 1.0);
}
