@group(0) @binding(0) var previous: texture_2d<f32>;
@group(0) @binding(1) var current: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> changed: atomic<u32>;

@compute @workgroup_size(8, 8)
fn compare(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(current)) { return; }

    let before = textureLoad(previous, id.xy, 0).rgb;
    let after = textureLoad(current, id.xy, 0).rgb;
    if any(before != after) { atomicStore(&changed, 1u); }
}
