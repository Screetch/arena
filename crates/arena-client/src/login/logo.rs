//! The logo of the sign-in screen, read from its file of SVG. The client reads only the part of SVG
//! that the file uses: groups with a fill, a fill opacity, the blend mode multiply and the
//! transforms translate and skewX, paths of M, L and Z, circles and rectangles. Each other element,
//! attribute or value is refused, so a change of the file that the client would draw wrong cannot
//! go unseen.

/// The file of the logo.
pub(super) const SVG: &str = include_str!("logo.svg");

/// The sides of the polygon that draws a circle.
pub(super) const SIDES: u32 = 32;

/// A logo: the width and the height of its view, and its shapes in their order.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Logo {
  pub size: [f64; 2],
  pub shapes: Vec<Shape>,
}

/// A filled polygon of a logo, in the units of its view.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shape {
  pub points: Vec<[f64; 2]>,
  pub colour: [u8; 3],
  /// The opacity of its fill, from 0 to 1.
  pub opacity: f64,
  /// Says whether its fill multiplies the colours under it.
  pub multiply: bool,
}

/// What a group gives to the shapes in it: the fill, its opacity, the blend mode and the matrix
/// `[a, b, c, d, e, f]` that takes a point `[x, y]` to `[a x + c y + e, b x + d y + f]`.
#[derive(Clone, Copy)]
struct Held {
  colour: Option<[u8; 3]>,
  opacity: f64,
  multiply: bool,
  matrix: [f64; 6],
}

/// The attributes of a tag, each with its value.
type Attributes = Vec<(String, String)>;

const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// The logo that `svg` holds, or the reason why the client cannot read it.
pub(super) fn read(svg: &str) -> Result<Logo, String> {
  let mut size = None;
  let mut shapes = Vec::new();
  let mut held = vec![Held { colour: None, opacity: 1.0, multiply: false, matrix: IDENTITY }];
  let mut rest = svg.trim();
  while !rest.is_empty() {
    let tag = rest.strip_prefix('<').and_then(|tail| tail.split_once('>'));
    let (tag, tail) = tag.ok_or_else(|| format!("a text out of a tag: {rest:.40}"))?;
    rest = tail.trim_start();
    let (name, closed) = tag.strip_suffix('/').map_or((tag, false), |tag| (tag, true));
    let (name, list) = name.split_once(' ').unwrap_or((name, ""));
    let attributes = attributes_of(list)?;
    let top = held[held.len() - 1];
    match (name, closed, held.len()) {
      ("/g", false, 3..) => drop(held.pop()),
      ("/svg", false, 2) if rest.is_empty() => drop(held.pop()),
      ("svg", false, 1) => {
        allowed(name, &attributes, &["xmlns", "width", "height", "viewBox"])?;
        size = Some(view(&value(&attributes, "viewBox")?)?);
        held.push(top);
      }
      ("g", false, 2..) => held.push(group(top, &attributes)?),
      ("path" | "circle" | "rect", true, 2..) => shapes.push(shape(name, &attributes, top)?),
      _ => return Err(format!("the tag <{tag}>")),
    }
  }
  match (size, held.len()) {
    (Some(size), 1) => Ok(Logo { size, shapes }),
    _ => Err("an svg that does not end".to_owned()),
  }
}

/// What a group of `attributes` in a group that gives `outer` gives to the shapes in it.
fn group(outer: Held, attributes: &Attributes) -> Result<Held, String> {
  allowed("g", attributes, &["fill", "fill-opacity", "style", "transform"])?;
  let mut inner = outer;
  if let Ok(fill) = value(attributes, "fill") {
    inner.colour = Some(colour(&fill)?);
  }
  if let Ok(opacity) = value(attributes, "fill-opacity") {
    inner.opacity = number(&opacity)?;
  }
  if let Ok(style) = value(attributes, "style") {
    (style == "mix-blend-mode:multiply").then_some(()).ok_or(format!("the style {style}"))?;
    inner.multiply = true;
  }
  if let Ok(transform) = value(attributes, "transform") {
    inner.matrix = times(outer.matrix, matrix(&transform)?);
  }
  Ok(inner)
}

/// The shape of the element `name` of `attributes` in a group that gives `held`.
fn shape(name: &str, attributes: &Attributes, held: Held) -> Result<Shape, String> {
  let points = match name {
    "path" => {
      allowed(name, attributes, &["d"])?;
      path(&value(attributes, "d")?)?
    }
    "circle" => {
      allowed(name, attributes, &["cx", "cy", "r"])?;
      let [across, down, radius] = numbers(attributes, ["cx", "cy", "r"])?;
      circle([across, down], radius)
    }
    _ => {
      allowed(name, attributes, &["x", "y", "width", "height"])?;
      let [left, top, wide, high] = numbers(attributes, ["x", "y", "width", "height"])?;
      let [right, bottom] = [left + wide, top + high];
      vec![[left, top], [right, top], [right, bottom], [left, bottom]]
    }
  };
  let colour = held.colour.ok_or_else(|| format!("a {name} with no fill"))?;
  let points = points.into_iter().map(|point| apply(held.matrix, point)).collect();
  Ok(Shape { points, colour, opacity: held.opacity, multiply: held.multiply })
}

/// The number of each of `keys` in `attributes`.
fn numbers<const N: usize>(attributes: &Attributes, keys: [&str; N]) -> Result<[f64; N], String> {
  let mut found = [0.0; N];
  for (slot, key) in found.iter_mut().zip(keys) {
    *slot = number(&value(attributes, key)?)?;
  }
  Ok(found)
}

/// The attributes of a tag from `list`, as `name="value"` with spaces.
fn attributes_of(list: &str) -> Result<Attributes, String> {
  let mut attributes = Vec::new();
  let mut rest = list.trim();
  while !rest.is_empty() {
    let pair = rest.split_once("=\"").and_then(|(key, tail)| Some((key, tail.split_once('"')?)));
    let (key, (value, tail)) = pair.ok_or_else(|| format!("the attributes {rest}"))?;
    attributes.push((key.to_owned(), value.to_owned()));
    rest = tail.trim_start();
  }
  Ok(attributes)
}

fn value(attributes: &Attributes, key: &str) -> Result<String, String> {
  let found = attributes.iter().find(|(name, _)| name == key);
  found.map(|(_, value)| value.clone()).ok_or_else(|| format!("no {key}"))
}

/// Refuses an attribute of `name` out of `known`.
fn allowed(name: &str, attributes: &Attributes, known: &[&str]) -> Result<(), String> {
  match attributes.iter().find(|(key, _)| !known.contains(&key.as_str())) {
    Some((key, _)) => Err(format!("the attribute {key} of a {name}")),
    None => Ok(()),
  }
}

fn number(text: &str) -> Result<f64, String> {
  text.parse().map_err(|error| format!("the number {text}: {error}"))
}

/// The width and the height of a view of `0 0 <width> <height>`.
fn view(text: &str) -> Result<[f64; 2], String> {
  match text.split(' ').map(number).collect::<Result<Vec<f64>, String>>()?[..] {
    [0.0, 0.0, width, height] => Ok([width, height]),
    _ => Err(format!("the view {text}")),
  }
}

/// The colour of `#rrggbb`.
fn colour(text: &str) -> Result<[u8; 3], String> {
  let refused = || format!("the colour {text}");
  let hex =
    text.strip_prefix('#').filter(|hex| hex.len() == 6 && hex.is_ascii()).ok_or_else(refused)?;
  let mut channels = [0; 3];
  for (channel, at) in channels.iter_mut().zip([0, 2, 4]) {
    let found = u8::from_str_radix(&hex[at..at + 2], 16);
    *channel = found.map_err(|error| format!("the colour {text}: {error}"))?;
  }
  Ok(channels)
}

/// The matrix of a list of transforms, each `translate(x,y)` or `skewX(angle)`, applied from the
/// last to the first.
fn matrix(text: &str) -> Result<[f64; 6], String> {
  let mut matrix = IDENTITY;
  for transform in text.split(' ') {
    let refused = || format!("the transform {transform}");
    let (name, list) =
      transform.strip_suffix(')').and_then(|inner| inner.split_once('(')).ok_or_else(refused)?;
    let values = list.split(',').map(number).collect::<Result<Vec<f64>, String>>()?;
    let one = match (name, &values[..]) {
      ("translate", &[across, down]) => [1.0, 0.0, 0.0, 1.0, across, down],
      ("skewX", &[angle]) => [1.0, 0.0, angle.to_radians().tan(), 1.0, 0.0, 0.0],
      _ => return Err(refused()),
    };
    matrix = times(matrix, one);
  }
  Ok(matrix)
}

/// The matrix that applies `inner`, then `outer`.
fn times(outer: [f64; 6], inner: [f64; 6]) -> [f64; 6] {
  let first = linear(outer, [inner[0], inner[1]]);
  let second = linear(outer, [inner[2], inner[3]]);
  let shift = apply(outer, [inner[4], inner[5]]);
  [first[0], first[1], second[0], second[1], shift[0], shift[1]]
}

/// The point that `matrix` takes `point` to, with no shift.
fn linear(matrix: [f64; 6], [across, down]: [f64; 2]) -> [f64; 2] {
  [matrix[0] * across + matrix[2] * down, matrix[1] * across + matrix[3] * down]
}

/// The point that `matrix` takes `point` to.
fn apply(matrix: [f64; 6], point: [f64; 2]) -> [f64; 2] {
  let [across, down] = linear(matrix, point);
  [across + matrix[4], down + matrix[5]]
}

/// The corners of a path of one M, then L, then one Z at its end.
fn path(text: &str) -> Result<Vec<[f64; 2]>, String> {
  let refused = || format!("the path {text:.40}");
  let body = text.strip_prefix('M').and_then(|body| body.strip_suffix('Z')).ok_or_else(refused)?;
  body
    .split('L')
    .map(|point| {
      match point.split_whitespace().map(number).collect::<Result<Vec<f64>, String>>()?[..] {
        [across, down] => Ok([across, down]),
        _ => Err(refused()),
      }
    })
    .collect()
}

/// The polygon of [`SIDES`] corners on the circle about `centre` of radius `radius`.
fn circle(centre: [f64; 2], radius: f64) -> Vec<[f64; 2]> {
  (0..SIDES)
    .map(|side| {
      let angle = std::f64::consts::TAU * f64::from(side) / f64::from(SIDES);
      [centre[0] + radius * angle.cos(), centre[1] + radius * angle.sin()]
    })
    .collect()
}
