struct Radial {
  centre: vec2f,
  radius: f32,
  count: f32,
  places: vec4f,
  colours: array<vec4f, 4>,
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
  var colour = radial.colours[0];
  for (var stop = 1u; stop < u32(radial.count); stop++) {
    let low = radial.places[stop - 1u];
    let high = radial.places[stop];
    if (part > low) {
      colour = mix(radial.colours[stop - 1u], radial.colours[stop], clamp((part - low) / max(high - low, 1e-6), 0.0, 1.0));
    }
  }
  return vec4f(colour.rgb * colour.a, colour.a);
}
