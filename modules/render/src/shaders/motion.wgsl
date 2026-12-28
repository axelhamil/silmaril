// Gives the picture to the optical flow hardware, as BGRA8.
@group(1) @binding(0) var<storage, read_write> seen: array<u32>;

@compute @workgroup_size(8, 8)
fn show_flow(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2u(params.work_size);
  if (any(id.xy >= size)) {
    return;
  }
  seen[id.y * size.x + id.x] = pack4x8unorm(vec4f(textureLoad(picture, id.xy, 0).bgr, 1.0));
}
