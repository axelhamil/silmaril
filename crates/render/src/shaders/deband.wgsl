const ITERATIONS = 3u;
const THRESHOLD = 7.0 / 255.0;
const TAU = 6.2831853;

// Same idea as the debanding of mpv: a pixel close to the mean of 4 far neighbours belongs to a gradient.
@fragment
fn deband(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  let pixel = vec2u(at);
  let reach = 14.0 * params.deband_range * f32(textureDimensions(picture).y) / 1080.0;
  var color = load(picture, at);

  for (var i = 1u; i <= ITERATIONS; i++) {
    let radius = (0.25 + 0.75 * hash(pixel, i)) * reach * f32(i);
    let angle = hash(pixel, i + 16u) * TAU;
    let offset = vec2f(cos(angle), sin(angle)) * radius;
    let across = vec2f(-offset.y, offset.x);

    let mean = 0.25 * (load(picture, at + vec2i(round(offset))) + load(picture, at - vec2i(round(offset)))
      + load(picture, at + vec2i(round(across))) + load(picture, at - vec2i(round(across))));
    let gap = abs(mean - color);
    let widest = max(gap.r, max(gap.g, gap.b));
    color = select(color, mean, widest < THRESHOLD * params.deband / f32(i));
  }
  return vec4f(color, 1.0);
}
