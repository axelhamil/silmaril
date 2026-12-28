// A port of the 2D simplex noise of webgl-noise, by Ian McEwan:
// https://github.com/stegu/webgl-noise/blob/22434e04d7753f7e949e8d724ab3da2864c17a0f/src/noise2D.glsl
// Copyright (C) 2011 Ashima Arts. MIT License, see THIRD_PARTY_NOTICES.md at the root of this crate.

fn mod289(x: vec3f) -> vec3f {
  return x - floor(x * (1.0 / 289.0)) * 289.0;
}

fn permute(x: vec3f) -> vec3f {
  return mod289((x * 34.0 + 10.0) * x);
}

// From -1 to 1.
fn simplex_noise(v: vec2f) -> f32 {
  let c = vec4f(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
  let i = floor(v + dot(v, c.yy));
  let x0 = v - i + dot(i, c.xx);
  let i1 = select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), x0.x > x0.y);
  let x1 = x0 + c.xx - i1;
  let x2 = x0 + c.zz;

  let cell = mod289(vec3f(i, 0.0)).xy;
  let p = permute(permute(cell.y + vec3f(0.0, i1.y, 1.0)) + cell.x + vec3f(0.0, i1.x, 1.0));
  var m = max(0.5 - vec3f(dot(x0, x0), dot(x1, x1), dot(x2, x2)), vec3f(0.0));
  m = m * m;
  m = m * m;

  let x = 2.0 * fract(p * c.www) - 1.0;
  let h = abs(x) - 0.5;
  let a0 = x - floor(x + 0.5);
  m *= 1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h);
  let g = vec3f(a0.x * x0.x + h.x * x0.y, a0.y * x1.x + h.y * x1.y, a0.z * x2.x + h.z * x2.y);
  return 130.0 * dot(m, g);
}
