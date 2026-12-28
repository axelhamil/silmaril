@group(1) @binding(0) var<storage, read_write> field: array<vec4f>;
@group(1) @binding(1) var<storage, read> head: array<vec4f>;

@compute @workgroup_size(8, 8)
fn fill(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2u(params.work_size);
  if (any(id.xy >= size)) {
    return;
  }
  let color = clamp(textureLoad(picture, id.xy, 0).rgb, vec3f(0.0), vec3f(1.0));
  field[id.y * size.x + id.x] = vec4f(color, 1.0);
}

@compute @workgroup_size(8, 8)
fn feed_back(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2u(params.work_size);
  if (any(id.xy >= size)) {
    return;
  }
  let index = id.y * size.x + id.x;
  let residual = head[id.y * params.neural_stride + id.x].rgb / 4.0;
  field[index] = vec4f(clamp(field[index].rgb + residual, vec3f(0.0), vec3f(1.0)), 1.0);
}
