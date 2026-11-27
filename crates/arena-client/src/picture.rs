//! A picture in the pixels of a screen, which the processor draws: the fills, the strokes, the
//! gradients and the text of a screen of the client, as the 2D context of a canvas draws them.
//! A pixel on an edge of a mark measures its cover from 4 by 4 points, and a pixel that the mark
//! covers whole, or does not touch, takes its cover with no measure.

use std::ops::Range;

use crate::font::{Family, Writing, Written};

/// The points of a pixel on each side, which measure its cover.
pub(crate) const POINTS: u32 = 4;

/// A mark that draws a part of a screen, in the units of its picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
  /// A rectangle `[x, y, width, height]` with round corners of `radius`, filled with `colour`.
  Round { rect: [f64; 4], radius: f64, colour: [u8; 3] },
  /// A rectangle filled with `colour`.
  Fill { rect: [f64; 4], colour: [u8; 3] },
  /// A rectangle filled with a gradient from `top` to `bottom`.
  Gradient { rect: [f64; 4], top: [u8; 3], bottom: [u8; 3] },
  /// The line of `width` units in `colour` whose middle runs round a rectangle.
  Frame { rect: [f64; 4], width: f64, colour: [u8; 3] },
  /// A line of text.
  Text(Line),
  /// The line of `width` units in `colour` along each segment `[from, to]`, with round ends, as
  /// a canvas strokes a path with round caps and round joins.
  Stroke { segments: Vec<[[f64; 2]; 2]>, width: f64, colour: [u8; 3] },
  /// The marks at the opacity `opacity`, from 0 to 1.
  Faded { opacity: f64, marks: Vec<Mark> },
  /// The marks, of which only the part in the rectangle `rect` shows.
  Clipped { rect: [f64; 4], marks: Vec<Mark> },
}

/// The point of a line of text that its place gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
  /// The left edge of the text and the top of its em box.
  Top,
  /// The left edge of the text and its baseline.
  Baseline,
  /// The left edge of the text and the middle of its em box.
  Middle,
  /// The middle of the text and of its em box.
  Centre,
}

/// A line of text of a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
  /// The text.
  pub text: String,
  /// The point of the text that `at` gives.
  pub at: [f64; 2],
  /// The family of its font.
  pub family: Family,
  /// The size of its font, in units.
  pub size: f64,
  /// The colour of its glyphs.
  pub colour: [u8; 3],
  /// The point of the text that stands at `at`.
  pub anchor: Anchor,
}

/// A picture of `size` pixels, transparent at first, whose units the scale and the origin take to
/// its pixels. Its colours are premultiplied, from 0 to 1.
pub struct Picture {
  size: [u32; 2],
  scale: f64,
  origin: [f64; 2],
  pixels: Vec<[f64; 4]>,
  /// The opacity of the marks that it draws.
  opacity: f64,
  /// The rectangle of units out of which the marks that it draws do not show, when one holds.
  clip: Option<[f64; 4]>,
}

impl Picture {
  /// The picture of `size` pixels, in which the unit point `[x, y]` stands at the pixel
  /// `origin + scale * [x, y]`.
  pub fn new(size: [u32; 2], scale: f64, origin: [f64; 2]) -> Self {
    let pixels = vec![[0.0; 4]; (size[0] * size[1]) as usize];
    Self { size, scale, origin, pixels, opacity: 1.0, clip: None }
  }

  /// The width and the height of the picture, in pixels.
  pub fn size(&self) -> [u32; 2] {
    self.size
  }

  /// The pixel of the unit point `at`.
  pub fn pixel(&self, at: [f64; 2]) -> [f64; 2] {
    [self.origin[0] + at[0] * self.scale, self.origin[1] + at[1] * self.scale]
  }

  /// The pixels for each unit.
  pub fn scale(&self) -> f64 {
    self.scale
  }

  /// Draws `marks` in their order, with the text that `writing` gives.
  pub fn marks(&mut self, marks: &[Mark], writing: &impl Writing) {
    for mark in marks {
      match mark {
        Mark::Round { rect, radius, colour } => self.round(*rect, *radius, *colour),
        Mark::Fill { rect, colour } => self.fill(*rect, *colour),
        Mark::Gradient { rect, top, bottom } => self.gradient(*rect, *top, *bottom),
        Mark::Frame { rect, width, colour } => self.frame(*rect, *width, *colour),
        Mark::Text(line) => self.line(line, writing),
        Mark::Stroke { segments, width, colour } => self.stroke(segments, *width, *colour),
        Mark::Faded { opacity, marks } => {
          let kept = self.opacity;
          self.opacity *= opacity;
          self.marks(marks, writing);
          self.opacity = kept;
        }
        Mark::Clipped { rect, marks } => {
          let kept = self.clip;
          self.clip = Some(kept.map_or(*rect, |clip| meet(clip, *rect)));
          self.marks(marks, writing);
          self.clip = kept;
        }
      }
    }
  }

  /// Draws over each pixel the colour that `colour` gives for it, with its red, green, blue and
  /// opacity premultiplied, from 0 to 1.
  pub fn shade(&mut self, colour: impl Fn([u32; 2]) -> [f64; 4]) {
    let width = self.size[0];
    for (index, pixel) in (0_u32..).zip(&mut self.pixels) {
      let source = colour([index % width, index / width]);
      *pixel = [0, 1, 2, 3].map(|at| source[at] + pixel[at] * (1.0 - source[3]));
    }
  }

  /// Draws `line` with its font at the scale of the picture, so that its glyphs stay sharp.
  fn line(&mut self, line: &Line, writing: &impl Writing) {
    let size = line.size * self.scale;
    let written = writing.write(&line.text, line.family.into(), size);
    let [x, y] = self.pixel(line.at);
    let at = match line.anchor {
      Anchor::Top => [x, y],
      Anchor::Baseline => [x, y - written.ascent],
      Anchor::Middle => [x, y - size / 2.0],
      Anchor::Centre => [x - written.width / 2.0, y - size / 2.0],
    };
    self.text(&written, at, line.colour);
  }

  /// Draws the line of `width` units in `colour` along each of `segments`, with round ends.
  pub fn stroke(&mut self, segments: &[[[f64; 2]; 2]], width: f64, colour: [u8; 3]) {
    let half = width / 2.0;
    let ends = segments.iter().flatten();
    let low = [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(f64::INFINITY, f64::min));
    let high = [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(-f64::INFINITY, f64::max));
    let rect = [low[0] - half, low[1] - half, high[0] - low[0] + width, high[1] - low[1] + width];
    self.cover(rect, &Area::Stroke { segments, half }, |_| colour);
  }

  /// Fills the rectangle `[x, y, width, height]` with `colour`.
  pub fn fill(&mut self, rect: [f64; 4], colour: [u8; 3]) {
    self.cover(rect, &Area::Whole, |_| colour);
  }

  /// Fills the rectangle `rect` with round corners of `radius`, each the curve of second degree
  /// from the edge to the edge about the corner, as the corners of a canvas path are.
  pub fn round(&mut self, rect: [f64; 4], radius: f64, colour: [u8; 3]) {
    let radius = radius.min(rect[2] / 2.0).min(rect[3] / 2.0);
    self.cover(rect, &Area::Round { rect, radius }, |_| colour);
  }

  /// Fills the rectangle `rect` with a gradient from `top` at its top edge to `bottom` at its
  /// bottom edge.
  pub fn gradient(&mut self, rect: [f64; 4], top: [u8; 3], bottom: [u8; 3]) {
    let colour = |v: f64| {
      let part = ((v - rect[1]) / rect[3]).clamp(0.0, 1.0);
      [0, 1, 2]
        .map(|at| channel(f64::from(top[at]) + (f64::from(bottom[at]) - f64::from(top[at])) * part))
    };
    self.cover(rect, &Area::Whole, colour);
  }

  /// Draws the line of `width` units in `colour` whose middle runs round the rectangle `rect`.
  pub fn frame(&mut self, rect: [f64; 4], width: f64, colour: [u8; 3]) {
    let half = width / 2.0;
    let [x, y, w, h] = rect;
    let outer = [x - half, y - half, w + width, h + width];
    let inner = [x + half, y + half, w - width, h - width];
    self.cover(outer, &Area::Frame { inner }, |_| colour);
  }

  /// Draws the cover of `written` in `colour`, with its origin at the nearest whole pixel to the
  /// pixel `at`.
  pub fn text(&mut self, written: &Written, at: [f64; 2], colour: [u8; 3]) {
    self.faded(written, at, colour, 1.0);
  }

  /// Draws the glyphs of `written` as [`Picture::text`] does, at the opacity `opacity`.
  pub fn faded(&mut self, written: &Written, at: [f64; 2], colour: [u8; 3], opacity: f64) {
    let covers: Vec<f64> =
      written.mask.iter().map(|&cover| f64::from(cover) / 255.0 * opacity).collect();
    self.covered(written, &covers, at, colour);
  }

  /// Draws the cover of `written` blurred by a Gaussian of `sigma` pixels in `colour` at the
  /// opacity `opacity`, with its origin at the nearest whole pixel to the pixel `at`, as a canvas
  /// draws the shadow of a text.
  pub fn shadow(
    &mut self,
    written: &Written,
    at: [f64; 2],
    sigma: f64,
    colour: [u8; 3],
    opacity: f64,
  ) {
    let written = padded(written, steps(3.0 * sigma).unsigned_abs().into());
    let size = written.size.map(|side| side as usize);
    let covers: Vec<f64> =
      written.mask.iter().map(|&cover| f64::from(cover) / 255.0 * opacity).collect();
    let blurred = blur(&blur(&covers, size, sigma, [1, 0]), size, sigma, [0, 1]);
    self.covered(&written, &blurred, at, colour);
  }

  fn covered(&mut self, written: &Written, covers: &[f64], at: [f64; 2], colour: [u8; 3]) {
    // A half pixel goes to the next pixel on each side of 0, so that a text stands at the same
    // pixels of the screen wherever the picture that draws it starts.
    let left = [0, 1].map(|axis| (at[axis] - written.origin[axis] + 0.5).floor());
    let width = written.size[0] as usize;
    for (index, &cover) in covers.iter().enumerate() {
      let spot = [left[0] + whole(index % width), left[1] + whole(index / width)];
      let shown = self.opacity * self.shown(spot);
      if let Some(pixel) = self.at(spot) {
        blend(pixel, colour, cover * shown);
      }
    }
  }

  /// The part of the pixel `spot` that the clip shows, from the points that measure its cover.
  fn shown(&self, spot: [f64; 2]) -> f64 {
    let Some(clip) = self.clip else { return 1.0 };
    let [column, row] = [0, 1].map(|axis| self.points(spot[axis], axis, clip, &Area::Whole));
    f64::from(column.shown.count_ones() * row.shown.count_ones()) / f64::from(POINTS * POINTS)
  }

  /// The pixels, row by row, each with its red, green, blue and opacity premultiplied, from 0 to
  /// 255.
  pub fn bytes(&self) -> Vec<[u8; 4]> {
    self.pixels.iter().map(|pixel| pixel.map(|value| byte(value * 255.0))).collect()
  }

  fn at(&mut self, spot: [f64; 2]) -> Option<&mut [f64; 4]> {
    let [x, y] = spot;
    let fits = x >= 0.0 && y >= 0.0 && x < f64::from(self.size[0]) && y < f64::from(self.size[1]);
    fits.then(|| &mut self.pixels[(index(y) * self.size[0] + index(x)) as usize])
  }

  /// Fills the points of `rect` that `area` holds, each pixel in the colour that `colour` gives
  /// for the unit y of its middle.
  fn cover(&mut self, rect: [f64; 4], area: &Area, colour: impl Fn(f64) -> [u8; 3]) {
    let [low, high] =
      [self.pixel([rect[0], rect[1]]), self.pixel([rect[0] + rect[2], rect[1] + rect[3]])];
    let columns: Vec<(u32, Points)> = span(low[0], high[0], self.size[0])
      .map(|x| (x, self.points(f64::from(x), 0, rect, area)))
      .collect();
    for y in span(low[1], high[1], self.size[1]) {
      let row = self.points(f64::from(y), 1, rect, area);
      let paint = colour(row.middle);
      for (x, column) in &columns {
        let covered = area.covered(column, &row, self.scale);
        if covered > 0 {
          let part = self.opacity * f64::from(covered) / f64::from(POINTS * POINTS);
          blend(&mut self.pixels[(y * self.size[0] + x) as usize], paint, part);
        }
      }
    }
  }

  /// The points of the column or of the row `pixel` along `axis`, as `rect`, the clip and `area`
  /// hold them.
  fn points(&self, pixel: f64, axis: usize, rect: [f64; 4], area: &Area) -> Points {
    let unit = |at: f64| (at - self.origin[axis]) / self.scale;
    let step = 1.0 / f64::from(POINTS);
    let at: [f64; SIDE] = std::array::from_fn(|point| unit(pixel + (whole(point) + 0.5) * step));
    let bits = |holds: &dyn Fn(f64) -> bool| {
      at.iter().enumerate().fold(0_u8, |bits, (point, &at)| bits | u8::from(holds(at)) << point)
    };
    let shown =
      bits(&|at| within(rect, axis, at) && self.clip.is_none_or(|clip| within(clip, axis, at)));
    Points { at, middle: unit(pixel + 0.5), shown, spans: bits(&|at| area.spans(axis, at)) }
  }
}

/// The points of a pixel on one side, as an array holds them.
const SIDE: usize = POINTS as usize;

/// The least distance, in units, between a bound of a stroke and its points that a pixel takes as
/// sure with no measure: far above the rounding of an f64 on a unit of a screen, and far under a
/// point.
const SLACK: f64 = 1e-9;

/// The points of a column or of a row of pixels, along one axis.
struct Points {
  /// The unit of each point along the axis.
  at: [f64; SIDE],
  /// The unit of the middle of the pixel along the axis.
  middle: f64,
  /// The bits of the points that the rectangle of the mark and the clip hold along the axis.
  shown: u8,
  /// The bits of the points that the area holds along the axis, whatever their other unit.
  spans: u8,
}

/// The part of the rectangle of a mark that the mark covers.
enum Area<'a> {
  /// The whole rectangle.
  Whole,
  /// The rectangle `rect` with round corners of `radius`.
  Round { rect: [f64; 4], radius: f64 },
  /// The rectangle less the rectangle `inner`.
  Frame { inner: [f64; 4] },
  /// The points at most `half` units from one of `segments`.
  Stroke { segments: &'a [[[f64; 2]; 2]], half: f64 },
}

impl Area<'_> {
  /// Says whether the area holds each point whose unit along `axis` is `at`.
  fn spans(&self, axis: usize, at: f64) -> bool {
    match *self {
      Area::Whole => true,
      Area::Round { rect, radius } => past(at, rect, axis, radius) <= 0.0,
      Area::Frame { inner } => !within(inner, axis, at),
      Area::Stroke { .. } => false,
    }
  }

  /// The points of the pixel of `column` and `row` that the area and the bounds hold. Only the
  /// points that neither axis settles take a measure, and only on a round corner or a stroke.
  fn covered(&self, column: &Points, row: &Points, scale: f64) -> u32 {
    let all = column.shown.count_ones() * row.shown.count_ones();
    let open = [column, row].map(|side| side.shown & !side.spans);
    let count = open[0].count_ones() * open[1].count_ones();
    let measured = |holds: &dyn Fn([f64; 2]) -> bool| {
      let held = (0..SIDE)
        .filter(|&across| open[0] >> across & 1 == 1)
        .flat_map(|across| {
          (0..SIDE).filter(|&down| open[1] >> down & 1 == 1).map(move |down| [across, down])
        })
        .map(|[across, down]| u32::from(holds([column.at[across], row.at[down]])))
        .sum::<u32>();
      all - count + held
    };
    match *self {
      _ if count == 0 => all,
      Area::Whole | Area::Frame { .. } => all - count,
      Area::Round { rect, radius } => measured(&|at| {
        let [across, down] = [0, 1].map(|axis| past(at[axis], rect, axis, radius));
        ((radius - across) / radius).sqrt() + ((radius - down) / radius).sqrt() >= 1.0
      }),
      Area::Stroke { segments, half } => {
        let near =
          |at| segments.iter().map(|&segment| distance(at, segment)).fold(f64::INFINITY, f64::min);
        let middle = near([column.middle, row.middle]);
        let reach = (0.5 - 0.5 / f64::from(POINTS)) * std::f64::consts::SQRT_2 / scale + SLACK;
        if middle + reach < half {
          all
        } else if middle - reach > half {
          all - count
        } else {
          measured(&|at| near(at) <= half)
        }
      }
    }
  }
}

/// How far `at` lies along `axis` in the round corner of `rect` of `radius`, or 0 when it lies
/// between the corners.
fn past(at: f64, rect: [f64; 4], axis: usize, radius: f64) -> f64 {
  let (low, high) = (rect[axis], rect[axis] + rect[axis + 2]);
  if at < low + radius {
    low + radius - at
  } else if at > high - radius {
    at - (high - radius)
  } else {
    0.0
  }
}

/// `written` with `pad` more pixels of no cover on each side, which hold the reach of a blur.
fn padded(written: &Written, pad: u32) -> Written {
  let [width, height] = written.size;
  let wide = width + 2 * pad;
  let mut mask = vec![0; (wide * (height + 2 * pad)) as usize];
  for (row, line) in (pad..).zip(written.mask.chunks(width.max(1) as usize)) {
    let start = (row * wide + pad) as usize;
    mask[start..start + line.len()].copy_from_slice(line);
  }
  let origin = written.origin.map(|at| at + f64::from(pad));
  Written { size: [wide, height + 2 * pad], mask, origin, ..*written }
}

/// The covers of a drawing of `size` pixels, blurred along `along` by a Gaussian of `sigma`
/// pixels, which reaches 3 sigma. A pixel out of the drawing covers nothing.
fn blur(covers: &[f64], size: [usize; 2], sigma: f64, along: [i16; 2]) -> Vec<f64> {
  let reach = steps(3.0 * sigma);
  let weights: Vec<(i16, f64)> = (-reach..=reach)
    .map(|step| (step, (-f64::from(step).powi(2) / (2.0 * sigma * sigma)).exp()))
    .collect();
  let total: f64 = weights.iter().map(|&(_, weight)| weight).sum();
  (0..size[0] * size[1])
    .map(|index| {
      let (x, y) = (index % size[0], index / size[0]);
      let near = |&(step, weight): &(i16, f64)| {
        let x = x.checked_add_signed(isize::from(step * along[0])).filter(|&x| x < size[0])?;
        let y = y.checked_add_signed(isize::from(step * along[1])).filter(|&y| y < size[1])?;
        Some(covers[y * size[0] + x] * weight)
      };
      weights.iter().filter_map(near).sum::<f64>() / total
    })
    .collect()
}

#[expect(clippy::cast_possible_truncation, reason = "a blur reaches a few pixels")]
fn steps(value: f64) -> i16 {
  value.ceil() as i16
}

/// The part of the rectangles `one` and `other` that lies in both.
fn meet(one: [f64; 4], other: [f64; 4]) -> [f64; 4] {
  let [x, y] = [0, 1].map(|axis| one[axis].max(other[axis]));
  let [right, bottom] =
    [0, 1].map(|axis| (one[axis] + one[axis + 2]).min(other[axis] + other[axis + 2]));
  [x, y, (right - x).max(0.0), (bottom - y).max(0.0)]
}

/// The distance from the point `at` to the segment `[from, to]`.
fn distance(at: [f64; 2], [from, to]: [[f64; 2]; 2]) -> f64 {
  let along = [to[0] - from[0], to[1] - from[1]];
  let length = along[0] * along[0] + along[1] * along[1];
  let off = [at[0] - from[0], at[1] - from[1]];
  let part = if length > 0.0 {
    ((off[0] * along[0] + off[1] * along[1]) / length).clamp(0.0, 1.0)
  } else {
    0.0
  };
  (off[0] - part * along[0]).hypot(off[1] - part * along[1])
}

/// Says whether the unit `at` along `axis` lies in the rectangle `rect`, with its low edge.
fn within(rect: [f64; 4], axis: usize, at: f64) -> bool {
  (rect[axis]..rect[axis] + rect[axis + 2]).contains(&at)
}

/// Draws `colour` at the opacity `cover` over `pixel`.
fn blend(pixel: &mut [f64; 4], colour: [u8; 3], cover: f64) {
  let source = [colour[0], colour[1], colour[2], 255].map(|value| f64::from(value) / 255.0 * cover);
  *pixel = [0, 1, 2, 3].map(|at| source[at] + pixel[at] * (1.0 - cover));
}

/// The whole pixels from `low` to `high` that lie in a side of `most` pixels.
fn span(low: f64, high: f64, most: u32) -> Range<u32> {
  let most = f64::from(most);
  index(low.floor().clamp(0.0, most))..index(high.ceil().clamp(0.0, most))
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "each caller gives a whole pixel of a picture, from 0 and far under 2^32"
)]
fn index(value: f64) -> u32 {
  value as u32
}

#[expect(clippy::cast_precision_loss, reason = "a pixel of a text is far under 2^52")]
fn whole(value: usize) -> f64 {
  value as f64
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "a channel lies from 0 to 255"
)]
fn byte(value: f64) -> u8 {
  value.round() as u8
}

fn channel(value: f64) -> u8 {
  byte(value)
}

#[cfg(test)]
mod tests {
  use super::{Anchor, Line, Mark, Picture};
  use crate::font::{Family, Font, Writing, Written};

  const WHITE: [u8; 3] = [255; 3];

  /// Writes each character as one full pixel at the top of its em box.
  struct Bars;

  impl Writing for Bars {
    fn width(&self, text: &str, _: Font, _: f64) -> f64 {
      f64::from(u8::try_from(text.len()).expect("a short text"))
    }

    fn write(&self, text: &str, font: Font, size: f64) -> Written {
      let length = u32::try_from(text.len()).expect("a short text");
      let width = self.width(text, font, size);
      Written {
        size: [length, 1],
        mask: vec![255; text.len()],
        origin: [0.0, 0.0],
        width,
        ascent: 1.0,
      }
    }
  }

  fn line(text: &str, at: [f64; 2], size: f64, anchor: Anchor) -> Mark {
    let family = Family::Arial;
    Mark::Text(Line { text: text.to_owned(), at, family, size, colour: WHITE, anchor })
  }

  #[test]
  fn the_marks_of_a_screen_draw_in_their_order_with_their_text_left_or_centred() {
    let mut picture = Picture::new([10, 10], 1.0, [0.0, 0.0]);
    let marks = [
      Mark::Round { rect: [0.0, 0.0, 4.0, 4.0], radius: 1.0, colour: [0, 255, 0] },
      Mark::Fill { rect: [5.0, 0.0, 1.0, 1.0], colour: [255, 0, 0] },
      Mark::Gradient { rect: [6.0, 0.0, 1.0, 1.0], top: [0; 3], bottom: WHITE },
      Mark::Frame { rect: [8.0, 1.0, 1.0, 1.0], width: 1.0, colour: [0, 0, 255] },
      line("ab", [1.0, 6.0], 12.0, Anchor::Top),
      line("abcd", [5.0, 8.0], 2.0, Anchor::Centre),
    ];
    picture.marks(&marks, &Bars);
    let at = |x: usize, y: usize| picture.bytes()[y * 10 + x];
    assert_eq!(
      [at(2, 2), at(5, 0), at(6, 0), at(8, 1)],
      [[0, 255, 0, 255], [255, 0, 0, 255], [128, 128, 128, 255], [0, 0, 255, 255]]
    );
    let row = |y: usize| (0..10).map(|x| at(x, y)[3]).collect::<Vec<_>>();
    assert_eq!(row(6), [0, 255, 255, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(row(7), [0, 0, 0, 255, 255, 255, 255, 0, 0, 0]);
  }

  #[test]
  fn a_fill_covers_each_pixel_by_the_part_of_it_that_its_rectangle_holds() {
    let mut picture = Picture::new([3, 1], 1.0, [0.0, 0.0]);
    picture.fill([0.5, 0.0, 1.0, 1.0], [255, 0, 0]);
    assert_eq!(picture.bytes(), [[128, 0, 0, 128], [128, 0, 0, 128], [0; 4]]);
    picture.fill([-5.0, -5.0, 2.0, 2.0], WHITE);
    picture.fill([0.0, 0.0, 3.0, 1.0], WHITE);
    picture.fill([0.5, 0.0, 9.0, 1.0], [0; 3]);
    assert_eq!(picture.bytes(), [[128, 128, 128, 255], [0, 0, 0, 255], [0, 0, 0, 255]]);
    assert_eq!(picture.size(), [3, 1]);
  }

  #[test]
  fn the_scale_and_the_origin_take_the_units_to_the_pixels() {
    let mut picture = Picture::new([4, 4], 2.0, [1.0, 1.0]);
    picture.fill([0.0, 0.0, 1.0, 1.0], WHITE);
    let full = [255; 4];
    let row = |y: usize| picture.bytes()[y * 4..y * 4 + 4].to_vec();
    assert_eq!(row(0), [[0; 4]; 4]);
    assert_eq!(row(1), [[0; 4], full, full, [0; 4]]);
    assert_eq!(row(2), [[0; 4], full, full, [0; 4]]);
    assert_eq!(row(3), [[0; 4]; 4]);
    assert_eq!((picture.pixel([3.0, 0.5]), picture.scale()), ([7.0, 2.0], 2.0));
  }

  #[test]
  fn a_round_rectangle_leaves_its_corners_out() {
    let mut picture = Picture::new([8, 8], 1.0, [0.0, 0.0]);
    picture.round([0.0, 0.0, 8.0, 8.0], 4.0, WHITE);
    let at = |x: usize, y: usize| picture.bytes()[y * 8 + x];
    assert_eq!([at(0, 0), at(7, 0), at(0, 7), at(7, 7)], [[0; 4]; 4]);
    assert_eq!([at(3, 3), at(4, 0), at(0, 4), at(4, 4)], [[255; 4]; 4]);
    let edge = at(0, 1);
    assert!(edge[3] > 0 && edge[3] < 255, "{edge:?}");
  }

  #[test]
  fn a_gradient_runs_from_its_top_colour_to_its_bottom_colour() {
    let mut picture = Picture::new([1, 4], 1.0, [0.0, 0.0]);
    picture.gradient([0.0, 0.0, 1.0, 4.0], [0; 3], WHITE);
    let shades: Vec<u8> = picture.bytes().iter().map(|pixel| pixel[0]).collect();
    assert_eq!(shades, [32, 96, 159, 223]);
  }

  #[test]
  fn a_shadow_blurs_the_cover_of_its_text_by_a_gaussian() {
    let mut mask = vec![0; 81];
    mask[40] = 255;
    let written = Written { size: [9, 9], mask, origin: [4.0, 4.0], width: 1.0, ascent: 0.0 };
    let mut picture = Picture::new([9, 9], 1.0, [0.0, 0.0]);
    picture.shadow(&written, [4.0, 4.0], 1.0, WHITE, 1.0);
    let at = |x: usize, y: usize| picture.bytes()[y * 9 + x];
    assert_eq!([at(4, 4), at(5, 4), at(4, 3), at(8, 4)], [[41; 4], [25; 4], [25; 4], [0; 4]]);
    let mut picture = Picture::new([9, 9], 1.0, [0.0, 0.0]);
    picture.shadow(&written, [4.0, 4.0], 1.0, WHITE, 0.5);
    assert_eq!(picture.bytes()[40], [20; 4]);
  }

  #[test]
  fn a_frame_draws_its_line_about_its_rectangle_and_leaves_the_inside() {
    let mut picture = Picture::new([6, 6], 1.0, [0.0, 0.0]);
    picture.frame([1.0, 1.0, 4.0, 4.0], 2.0, WHITE);
    let diagonal: Vec<u8> = (0..6).map(|at| picture.bytes()[at * 6 + at][3]).collect();
    assert_eq!(diagonal, [255, 255, 0, 0, 255, 255]);
  }

  #[test]
  fn a_text_shows_its_cover_from_its_origin_at_the_nearest_whole_pixel() {
    let written = Written {
      size: [3, 1],
      mask: vec![255, 128, 0],
      origin: [1.0, 0.0],
      width: 2.0,
      ascent: 0.0,
    };
    let mut picture = Picture::new([4, 2], 1.0, [0.0, 0.0]);
    picture.text(&written, [2.2, 0.6], WHITE);
    let gray = [128, 128, 128, 128];
    assert_eq!(picture.bytes(), [[0; 4], [0; 4], [0; 4], [0; 4], [0; 4], [255; 4], gray, [0; 4]]);
    let mut picture = Picture::new([1, 1], 1.0, [0.0, 0.0]);
    picture.text(&written, [0.0, 0.0], WHITE);
    assert_eq!(picture.bytes(), [gray]);
  }

  #[test]
  fn a_text_stands_on_its_baseline_or_about_the_middle_of_its_em_box() {
    let mut picture = Picture::new([2, 4], 1.0, [0.0, 0.0]);
    let marks =
      [line("a", [0.0, 3.0], 2.0, Anchor::Baseline), line("b", [1.0, 1.0], 2.0, Anchor::Middle)];
    picture.marks(&marks, &Bars);
    let alpha: Vec<u8> = picture.bytes().iter().map(|pixel| pixel[3]).collect();
    assert_eq!(alpha, [0, 255, 0, 0, 255, 0, 0, 0]);
  }

  #[test]
  fn a_stroke_runs_along_its_segments_with_round_ends() {
    let mut picture = Picture::new([8, 3], 1.0, [0.0, 0.0]);
    let segments = vec![[[1.0, 1.0], [5.0, 1.0]]];
    picture.marks(&[Mark::Stroke { segments, width: 2.0, colour: WHITE }], &Bars);
    let row = |y: usize| (0..8).map(|x| picture.bytes()[y * 8 + x][3]).collect::<Vec<_>>();
    assert_eq!(row(0), [207, 255, 255, 255, 255, 207, 0, 0]);
    assert_eq!(row(2), [0; 8]);
    let mut dot = Picture::new([2, 2], 1.0, [0.0, 0.0]);
    let segments = vec![[[1.0, 1.0], [1.0, 1.0]]];
    dot.marks(&[Mark::Stroke { segments, width: 2.0, colour: WHITE }], &Bars);
    assert_eq!(dot.bytes(), [[207; 4]; 4]);
  }

  #[test]
  fn a_faded_or_clipped_group_draws_its_marks_at_its_opacity_and_only_inside_its_rectangle() {
    let fill = || Mark::Fill { rect: [0.0, 0.0, 4.0, 1.0], colour: WHITE };
    let clipped = |rect, marks| Mark::Clipped { rect, marks };
    let mut picture = Picture::new([4, 1], 1.0, [0.0, 0.0]);
    let inner =
      clipped([1.0, 0.0, 9.0, 1.0], vec![fill(), line("abcd", [0.0, 0.0], 1.0, Anchor::Top)]);
    let marks = [
      Mark::Faded { opacity: 0.5, marks: vec![clipped([0.0, 0.0, 3.5, 1.0], vec![inner])] },
      clipped([9.0, 0.0, 1.0, 1.0], vec![fill()]),
    ];
    picture.marks(&marks, &Bars);
    let alpha: Vec<u8> = picture.bytes().iter().map(|pixel| pixel[3]).collect();
    assert_eq!(alpha, [0, 191, 191, 112]);
  }
}
