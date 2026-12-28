// How different the picture is from the previous one: the content score of PySceneDetect, with its default weights.
//
// Port of `ContentDetector._calculate_frame_score` of scenedetect/detectors/content_detector.py, from PySceneDetect
// https://github.com/Breakthrough/PySceneDetect at 028262d5d8aa77f9356c6b868900fa74c01c032d, BSD 3-Clause licence.
// The conversion is `COLOR_BGR2HSV` of OpenCV on 8 bits: hue from 0 to 180, the rest from 0 to 255.
@group(1) @binding(0) var<storage, read_write> sum: atomic<u32>;

const POINTS = vec2f(256.0, 144.0);

fn hsv(color: vec3f) -> vec3f {
  let value = max(color.r, max(color.g, color.b));
  let range = value - min(color.r, min(color.g, color.b));
  if (range <= 0.0) {
    return vec3f(0.0, 0.0, value * 255.0);
  }

  var sector = 4.0 + (color.r - color.g) / range;
  if (value == color.r) {
    sector = (color.g - color.b) / range;
  } else if (value == color.g) {
    sector = 2.0 + (color.b - color.r) / range;
  }
  let hue = select(sector, sector + 6.0, sector < 0.0) * 30.0;
  return vec3f(hue, range / value * 255.0, value * 255.0);
}

@compute @workgroup_size(8, 8)
fn compare(@builtin(global_invocation_id) id: vec3u) {
  let at = (vec2f(id.xy) + 0.5) / POINTS;
  let now = round(hsv(clamp(textureSampleLevel(picture, linear_sampler, at, 0.0).rgb, vec3f(0.0), vec3f(1.0))));
  let before = round(hsv(textureSampleLevel(reference, linear_sampler, at, 0.0).rgb));
  let difference = abs(now - before);
  atomicAdd(&sum, u32(difference.x + difference.y + difference.z));
}
