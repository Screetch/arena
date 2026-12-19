struct Mirror {
  places: vec4f,
  line: vec4f,
  points: array<vec4f, 64>,
}

@group(0) @binding(0) var<uniform> mirror: Mirror;
@group(0) @binding(1) var source: texture_2d<f32>;

@vertex
fn corner(@builtin(vertex_index) at: u32) -> @builtin(position) vec4f {
  var corners = array(vec2f(-1.0, 1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, -1.0));
  return vec4f(corners[at], 0.0, 1.0);
}

fn point(k: u32) -> vec2f {
  let pair = mirror.points[k / 2u];
  return select(pair.xy, pair.zw, k % 2u == 1u);
}

fn edge(x: f32, count: u32) -> f32 {
  var last = point(0u);
  for (var k = 1u; k < count; k++) {
    let next = point(k);
    if (x <= next.x) {
      if (next.x <= last.x) {
        return max(last.y, next.y);
      }
      return mix(last.y, next.y, (x - last.x) / (next.x - last.x));
    }
    last = next;
  }
  return mirror.line.x;
}

@fragment
fn reflect(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let count = u32(mirror.line.w);
  let window = mirror.places.zw + at.xy;
  let floor_y = mirror.line.x;
  if (window.x < point(0u).x || window.x > point(count - 1u).x || window.y < floor_y || window.y >= edge(window.x, count)) {
    return vec4f(0.0);
  }
  let seen = vec2f(window.x - mirror.line.z, floor_y - (window.y - floor_y) / mirror.line.y);
  let texel = floor(seen - mirror.places.xy);
  let size = vec2f(textureDimensions(source));
  if (any(texel < vec2f(0.0)) || any(texel >= size)) {
    return vec4f(0.0);
  }
  return textureLoad(source, vec2i(texel), 0);
}
