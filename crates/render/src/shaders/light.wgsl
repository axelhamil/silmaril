const SAMPLES = vec2i(48, 27);

// The average light of the picture, in a single pixel.
@fragment
fn average_light() -> @location(0) vec4f {
  var sum = 0.0;
  for (var y = 0; y < SAMPLES.y; y++) {
    for (var x = 0; x < SAMPLES.x; x++) {
      let place = (vec2f(vec2i(x, y)) + 0.5) / vec2f(SAMPLES);
      sum += dot(textureSampleLevel(picture, linear_sampler, place, 0.0).rgb, LUMA);
    }
  }
  return vec4f(sum / f32(SAMPLES.x * SAMPLES.y), 0.0, 0.0, 1.0);
}
