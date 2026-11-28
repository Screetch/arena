struct Spot {
  @builtin(position) at: vec4f,
  @location(0) @interpolate(flat) origin: vec2f,
  @location(1) @interpolate(flat) opacity: f32,
  @location(2) @interpolate(flat) shown: vec2u,
}

@group(0) @binding(0) var<uniform> screen: vec4f;
@group(1) @binding(0) var tile: texture_2d<f32>;

@vertex
fn place(
  @builtin(vertex_index) corner: u32,
  @location(0) origin: vec2i,
  @location(1) opacity: f32,
  @location(2) shown: vec2u,
) -> Spot {
  var corners = array(vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0));
  let at = (vec2f(origin) + corners[corner] * vec2f(shown)) / screen.xy;
  return Spot(vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), vec2f(origin), opacity, shown);
}

@fragment
fn show(spot: Spot) -> @location(0) vec4f {
  let texel = vec2u(spot.at.xy - spot.origin) * textureDimensions(tile) / spot.shown;
  return textureLoad(tile, vec2i(texel), 0) * spot.opacity;
}
