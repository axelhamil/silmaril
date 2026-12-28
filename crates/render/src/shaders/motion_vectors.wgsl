// The vectors of the optical flow hardware, one for a square of pixels, read between their centers. For a shader that
// binds them as `vectors`: the group is not the same in all of them.

// Side of the square of pixels that share a vector, `OpticalFlow::GRID`.
const GRID = 4;

// Two signed halves of 16 bits, in 1/32 of a pixel.
fn vector_at(square: vec2i) -> vec2f {
  let squares = (vec2i(params.work_size) + GRID - 1) / GRID;
  let inside = clamp(square, vec2i(0), squares - 1);
  let vector = vectors[inside.y * squares.x + inside.x];
  return vec2f(f32((vector << 16u) >> 16u), f32(vector >> 16u)) / 32.0;
}

// From a pixel to where it was in the previous picture.
fn velocity_at(at: vec2f) -> vec2f {
  let place = at / f32(GRID) - 0.5;
  let square = vec2i(floor(place));
  let part = fract(place);
  let above = mix(vector_at(square), vector_at(square + vec2i(1, 0)), part.x);
  let below = mix(vector_at(square + vec2i(0, 1)), vector_at(square + 1), part.x);
  return mix(above, below, part.y);
}
