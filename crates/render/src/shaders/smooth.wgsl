fn luma_at(at: vec2i) -> f32 {
  return dot(load(picture, at), LUMA);
}

// Blurs along the edge, never across it: the steps of a staircase melt and the edge stays as sharp.
@fragment
fn smooth_edges(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let at = vec2i(position.xy);
  var lumas: array<f32, 25>;
  for (var index = 0; index < 25; index++) {
    lumas[index] = luma_at(at + vec2i(index % 5, index / 5) - 2);
  }

  var tensor = vec3f(0.0);
  for (var y = 1; y <= 3; y++) {
    for (var x = 1; x <= 3; x++) {
      let i = y * 5 + x;
      let horizontal = lumas[i - 4] + 2.0 * lumas[i + 1] + lumas[i + 6] - lumas[i - 6] - 2.0 * lumas[i - 1] - lumas[i + 4];
      let vertical = lumas[i + 4] + 2.0 * lumas[i + 5] + lumas[i + 6] - lumas[i - 6] - 2.0 * lumas[i - 5] - lumas[i - 4];
      tensor += vec3f(horizontal * horizontal, vertical * vertical, horizontal * vertical);
    }
  }
  tensor /= 9.0;

  let center = load(picture, at);
  let trace = tensor.x + tensor.y;
  let spread = length(vec2f(tensor.x - tensor.y, 2.0 * tensor.z));
  if (spread < 1e-5) {
    return vec4f(center, 1.0);
  }

  let normal_angle = 0.5 * atan2(2.0 * tensor.z, tensor.x - tensor.y);
  let tangent = vec2f(-sin(normal_angle), cos(normal_angle));
  let coherence = spread / trace;
  let edge = smoothstep(0.05, 0.3, sqrt(trace));

  let texel = 1.0 / vec2f(textureDimensions(picture));
  var sum = center * 0.28;
  for (var side = -1.0; side <= 1.0; side += 2.0) {
    let near = textureSampleLevel(picture, linear_sampler, (position.xy + side * tangent) * texel, 0.0).rgb;
    let far = textureSampleLevel(picture, linear_sampler, (position.xy + side * 2.2 * tangent) * texel, 0.0).rgb;
    sum += near * 0.22 + far * 0.14;
  }
  return vec4f(mix(center, sum, params.edge_smoothing * coherence * coherence * edge), 1.0);
}
