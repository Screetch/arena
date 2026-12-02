struct Radial {
  centre: vec2f,
  radius: f32,
  inner: vec4f,
  outer: vec4f,
}

@group(0) @binding(0) var<uniform> radial: Radial;

@vertex
fn place(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
  var corners = array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0), vec2f(1.0, 1.0));
  return vec4f(corners[corner], 0.0, 1.0);
}

@fragment
fn shade(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let part = clamp(distance(at.xy, radial.centre) / radial.radius, 0.0, 1.0);
  let colour = mix(radial.inner, radial.outer, part);
  return vec4f(colour.rgb * colour.a, colour.a);
}
