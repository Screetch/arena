//! A picture in the pixels of a screen, which the processor draws: the fills, the strokes, the
//! gradients and the text of a screen of the client, as the 2D context of a canvas draws them.
//! A pixel on an edge of a mark measures its cover from 4 by 4 points, and a pixel that the mark
//! covers whole, or does not touch, takes its cover with no measure.

use std::mem;
use std::ops::Range;

use crate::font::{Font, Writing, Written};

/// The points of a pixel on each side, which measure its cover.
pub(crate) const POINTS: u32 = 4;

/// A mark that draws a part of a screen, in the units of its picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
  /// A rectangle `[x, y, width, height]` with round corners of `radius`, filled with `colour`.
  Round { rect: [f64; 4], radius: f64, colour: [u8; 3] },
  /// A rectangle filled with `colour`.
  Fill { rect: [f64; 4], colour: [u8; 3] },
  /// A rectangle with round corners of `radius` filled with a gradient from `top` to `bottom`.
  Gradient { rect: [f64; 4], radius: f64, top: [u8; 3], bottom: [u8; 3] },
  /// The shadow that a canvas draws under a rectangle with a blur of `blur` pixels, in `colour`:
  /// the rectangle blurred by a Gaussian of `blur / 2` pixels at each scale, as a canvas draws a
  /// shadow in the pixels of its screen.
  Glow { rect: [f64; 4], blur: f64, colour: [u8; 3] },
  /// The polygon whose corners are `points`, in their order, filled with `colour`.
  Polygon { points: Vec<[f64; 2]>, colour: [u8; 3] },
  /// The polygon whose corners are `points` filled with the gradient between the two `ends`, each
  /// a unit y and the colour there.
  Slope { points: Vec<[f64; 2]>, ends: [(f64, [u8; 3]); 2] },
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
  /// The fills of the marks, each of which multiplies the colour under it, as the blend mode
  /// multiply of a canvas: over a transparent pixel a fill shows its own colour. A text, a stroke
  /// or a glow in it draws as it does out of it.
  Multiply(Vec<Mark>),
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
  /// The middle of the text and its baseline.
  Foot,
}

/// A line of text of a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
  /// The text.
  pub text: String,
  /// The point of the text that `at` gives.
  pub at: [f64; 2],
  /// Its font: its family, in bold or not.
  pub font: Font,
  /// The size of its font, in units.
  pub size: f64,
  /// The colour of its glyphs.
  pub colour: [u8; 3],
  /// The point of the text that stands at `at`.
  pub anchor: Anchor,
}

impl Line {
  /// The pixel of the left edge of the text and of the top of its em box, when `written` draws the
  /// text in a font of `size` pixels and the point of its anchor stands at the pixel `at`.
  pub(crate) fn top(&self, written: &Written, [x, y]: [f64; 2], size: f64) -> [f64; 2] {
    match self.anchor {
      Anchor::Top => [x, y],
      Anchor::Baseline => [x, y - written.ascent],
      Anchor::Middle => [x, y - size / 2.0],
      Anchor::Centre => [x - written.width / 2.0, y - size / 2.0],
      Anchor::Foot => [x - written.width / 2.0, y - written.ascent],
    }
  }
}

/// The pixel of the top left corner of `written` when the left edge of its text and the top of its
/// em box stand at the pixel `at`: its origin goes to the nearest whole pixel.
pub(crate) fn corner(written: &Written, at: [f64; 2]) -> [f64; 2] {
  // A half pixel goes to the next pixel on each side of 0, so that a text stands at the same
  // pixels of the screen wherever the picture that draws it starts.
  [0, 1].map(|axis| (at[axis] - written.origin[axis] + 0.5).floor())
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
  /// Says whether the fills that it draws multiply the colours under them.
  multiply: bool,
}

impl Picture {
  /// The picture of `size` pixels, in which the unit point `[x, y]` stands at the pixel
  /// `origin + scale * [x, y]`.
  pub fn new(size: [u32; 2], scale: f64, origin: [f64; 2]) -> Self {
    let pixels = vec![[0.0; 4]; (size[0] * size[1]) as usize];
    Self { size, scale, origin, pixels, opacity: 1.0, clip: None, multiply: false }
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
        Mark::Gradient { rect, radius, top, bottom } => {
          self.gradient(*rect, *radius, *top, *bottom);
        }
        Mark::Glow { rect, blur: spread, colour } => self.glow(*rect, *spread, *colour),
        Mark::Polygon { points, colour } => self.polygon(points, *colour),
        Mark::Slope { points, ends } => self.slope(points, *ends),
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
        Mark::Multiply(marks) => {
          let kept = mem::replace(&mut self.multiply, true);
          self.marks(marks, writing);
          self.multiply = kept;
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
    let written = writing.write(&line.text, line.font, size);
    self.text(&written, line.top(&written, self.pixel(line.at), size), line.colour);
  }

  /// Draws the line of `width` units in `colour` along each of `segments`, with round ends. Only
  /// the pixels that a segment can reach take a measure, and only of the segments that can reach
  /// them, so the work grows with the length of the line and not with the area of its box.
  pub fn stroke(&mut self, segments: &[[[f64; 2]; 2]], width: f64, colour: [u8; 3]) {
    let half = width / 2.0;
    let paint = premultiplied(colour);
    let (reached, near) = self.reached(segments, half);
    for Reached { pixel, points: [column, row], near: at } in reached {
      self.dab(pixel, [&column, &row], &Area::Stroke { segments: &near[at], half }, paint);
    }
  }

  /// The pixels of the box of a stroke of `half` units on each side of `segments` whose middle lies
  /// in the box of a segment grown by the half width and the reach of the points of a pixel. A
  /// pixel out of each such box lies too far from each segment to hold a point of the line, so it
  /// takes no cover, as a pixel that a fill does not touch. The segments near the pixels follow
  /// each other in one list, so that a pixel holds only where its own start and end.
  fn reached(&self, segments: &[[[f64; 2]; 2]], half: f64) -> (Vec<Reached>, Vec<[[f64; 2]; 2]>) {
    let ends = segments.iter().flatten();
    let low = [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(f64::INFINITY, f64::min));
    let high = [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(-f64::INFINITY, f64::max));
    let rect =
      [low[0] - half, low[1] - half, high[0] - low[0] + 2.0 * half, high[1] - low[1] + 2.0 * half];
    let grown = half + reach(self.scale) + SLACK;
    let boxes: Vec<[[f64; 2]; 2]> = segments
      .iter()
      .map(|&[from, to]| {
        [0, 1].map(|axis| [from[axis].min(to[axis]) - grown, from[axis].max(to[axis]) + grown])
      })
      .collect();
    let holds = |[low, high]: [f64; 2], at: f64| (low..=high).contains(&at);
    let area = Area::Stroke { segments: &[], half };
    let [first, last] =
      [self.pixel([rect[0], rect[1]]), self.pixel([rect[0] + rect[2], rect[1] + rect[3]])];
    let columns: Vec<(u32, Points)> = span(first[0], last[0], self.size[0])
      .map(|x| (x, self.points(f64::from(x), 0, rect, &area)))
      .collect();
    let (mut reached, mut near) = (Vec::new(), Vec::new());
    for y in span(first[1], last[1], self.size[1]) {
      let row = self.points(f64::from(y), 1, rect, &area);
      let crossing: Vec<usize> =
        (0..segments.len()).filter(|&at| holds(boxes[at][1], row.middle)).collect();
      let mut ranges: Vec<Range<usize>> = crossing
        .iter()
        .map(|&at| {
          let [left, right] = boxes[at][0];
          columns.partition_point(|(_, column)| column.middle < left)
            ..columns.partition_point(|(_, column)| column.middle <= right)
        })
        .collect();
      ranges.sort_by_key(|range| range.start);
      let mut next = 0;
      for range in ranges {
        for &(x, column) in &columns[range.start.max(next)..range.end.max(next)] {
          let start = near.len();
          let held = crossing.iter().filter(|&&at| holds(boxes[at][0], column.middle));
          near.extend(held.map(|&at| segments[at]));
          reached.push(Reached { pixel: [x, y], points: [column, row], near: start..near.len() });
        }
        next = next.max(range.end);
      }
    }
    (reached, near)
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

  /// Fills the rectangle `rect` with round corners of `radius`, as [`Picture::round`] does, with a
  /// gradient from `top` at its top edge to `bottom` at its bottom edge.
  pub fn gradient(&mut self, rect: [f64; 4], radius: f64, top: [u8; 3], bottom: [u8; 3]) {
    let colour = |v: f64| mix(top, bottom, ((v - rect[1]) / rect[3]).clamp(0.0, 1.0));
    let radius = radius.min(rect[2] / 2.0).min(rect[3] / 2.0);
    self.cover(rect, &Area::Round { rect, radius }, colour);
  }

  /// Draws the shadow of the rectangle `rect` with a blur of `spread` pixels in `colour`, as a
  /// canvas draws it: the cover of the rectangle along each axis, blurred by a Gaussian of
  /// `spread / 2` pixels, which reaches 3 sigma.
  pub fn glow(&mut self, rect: [f64; 4], spread: f64, colour: [u8; 3]) {
    let sigma = spread / 2.0;
    let reach = f64::from(steps(3.0 * sigma));
    let [low, high] =
      [self.pixel([rect[0], rect[1]]), self.pixel([rect[0] + rect[2], rect[1] + rect[3]])];
    let left = [0, 1].map(|axis| low[axis].floor() - reach);
    let size = [0, 1].map(|axis| index(high[axis].ceil() + reach - left[axis]));
    let [across, down] = [0, 1].map(|axis| {
      let pixel = |step: u32| left[axis] + f64::from(step);
      let cover: Vec<f64> = (0..size[axis])
        .map(|step| {
          (high[axis].min(pixel(step) + 1.0) - low[axis].max(pixel(step))).clamp(0.0, 1.0)
        })
        .collect();
      blur(&cover, [cover.len(), 1], sigma, [1, 0])
    });
    let covers: Vec<f64> =
      down.iter().flat_map(|row| across.iter().map(move |column| row * column)).collect();
    let written = Written { size, mask: Vec::new(), origin: [0.0; 2], width: 0.0, ascent: 0.0 };
    self.covered(&written, &covers, left, colour);
  }

  /// Fills the polygon whose corners are `points` with `colour`. A point lies in it when a ray
  /// from it crosses its edges an odd count of times.
  pub fn polygon(&mut self, points: &[[f64; 2]], colour: [u8; 3]) {
    self.cover(bounds(points), &Area::polygon(points), |_| colour);
  }

  /// Fills the polygon whose corners are `points` with the gradient between the two `ends`, each a
  /// unit y and the colour there, flat past each end, as a canvas fills a path with a linear
  /// gradient along y.
  pub fn slope(&mut self, points: &[[f64; 2]], ends: [(f64, [u8; 3]); 2]) {
    let [(from, first), (to, last)] = ends;
    let colour = |v: f64| mix(first, last, ((v - from) / (to - from)).clamp(0.0, 1.0));
    self.cover(bounds(points), &Area::polygon(points), colour);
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

  /// Draws the edge of `width` pixels that a canvas strokes with round joins about the glyphs of
  /// `written`, in `colour` at the opacity `opacity`, as [`Picture::text`] places the glyphs: each
  /// pixel takes the most cover of a glyph within half the width from it, so the edge also covers
  /// the glyphs, which a text drawn over it hides.
  pub fn outline(
    &mut self,
    written: &Written,
    at: [f64; 2],
    width: f64,
    colour: [u8; 3],
    opacity: f64,
  ) {
    let (reach, pad) = (width / 2.0, steps(width / 2.0));
    let written = padded(written, pad.unsigned_abs().into());
    let [wide, high] = written.size.map(|side| side as usize);
    // The pad holds the reach of the edge, so each pixel that an offset reaches lies in the mask.
    let offsets: Vec<(isize, isize, f64)> = (-pad..=pad)
      .flat_map(|dy| (-pad..=pad).map(move |dx| (dx, dy)))
      .map(|(dx, dy)| {
        let weight = (reach + 0.5 - f64::from(dx).hypot(f64::from(dy))).clamp(0.0, 1.0);
        (isize::from(dx), isize::from(dy), weight)
      })
      .filter(|&(_, _, weight)| weight > 0.0)
      .collect();
    let mut covers = vec![0.0; wide * high];
    for (index, &cover) in written.mask.iter().enumerate().filter(|&(_, &cover)| cover > 0) {
      let cover = f64::from(cover) / 255.0 * opacity;
      for &(dx, dy, weight) in &offsets {
        let [x, y] =
          [(index % wide).wrapping_add_signed(dx), (index / wide).wrapping_add_signed(dy)];
        let spot = &mut covers[y * wide + x];
        *spot = f64::max(*spot, cover * weight);
      }
    }
    self.covered(&written, &covers, at, colour);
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

  /// Draws `covers`, the cover of each pixel of `written`, in `colour`. A pixel of no cover
  /// changes nothing, so the loop skips it.
  fn covered(&mut self, written: &Written, covers: &[f64], at: [f64; 2], colour: [u8; 3]) {
    let left = corner(written, at);
    let [columns, rows] = [0, 1].map(|axis| self.along(left[axis], written.size[axis], axis));
    let (source, width, wide) = (premultiplied(colour), written.size[0], self.size[0]);
    for &(row, y, down) in &rows {
      for &(column, x, across) in &columns {
        let cover = covers[(row * width + column) as usize];
        if cover > 0.0 {
          let shown = self.opacity * (across * down);
          blend(&mut self.pixels[(y * wide + x) as usize], source, cover * shown);
        }
      }
    }
  }

  /// The steps of a drawing of `count` pixels from the pixel `left` along `axis` that fall in the
  /// picture, each with its pixel and the part of it that the clip shows along the axis.
  fn along(&self, left: f64, count: u32, axis: usize) -> Vec<(u32, u32, f64)> {
    let most = f64::from(self.size[axis]);
    let inside = (0..count).filter(|&step| (0.0..most).contains(&(left + f64::from(step))));
    let part = |spot: f64| {
      let shown = |clip| self.points(spot, axis, clip, &Area::Whole).count;
      self.clip.map_or(1.0, |clip| f64::from(shown(clip)) / f64::from(POINTS))
    };
    inside.map(|step| (step, index(left + f64::from(step)), part(left + f64::from(step)))).collect()
  }

  /// The pixels, row by row, each with its red, green, blue and opacity premultiplied, from 0 to
  /// 255.
  pub fn bytes(&self) -> Vec<[u8; 4]> {
    let mut bytes = Vec::with_capacity(self.pixels.len());
    for pixel in &self.pixels {
      let [red, green, blue, opacity] = *pixel;
      bytes.push([
        byte(red * 255.0),
        byte(green * 255.0),
        byte(blue * 255.0),
        byte(opacity * 255.0),
      ]);
    }
    bytes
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
      let area = &area.on(&row);
      let paint = premultiplied(colour(row.middle));
      for (x, column) in &columns {
        self.dab([*x, y], [column, &row], area, paint);
      }
    }
  }

  /// Draws `paint` over the pixel `[x, y]` by the part of its points, the points of `column` and of
  /// `row`, that `area` holds.
  fn dab(&mut self, [x, y]: [u32; 2], [column, row]: [&Points; 2], area: &Area, paint: [f64; 4]) {
    let covered = if column.open == 0 || row.open == 0 {
      column.count * row.count
    } else {
      area.covered(column, row, self.scale)
    };
    if covered > 0 {
      let part = self.opacity * f64::from(covered) / f64::from(POINTS * POINTS);
      let pixel = &mut self.pixels[(y * self.size[0] + x) as usize];
      if self.multiply { multiplied(pixel, paint, part) } else { blend(pixel, paint, part) }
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
    let open = shown & !bits(&|at| area.spans(axis, at));
    Points { at, middle: unit(pixel + 0.5), count: shown.count_ones(), open }
  }
}

/// The points of a pixel on one side, as an array holds them.
const SIDE: usize = POINTS as usize;

/// The least distance, in units, between a bound of a stroke and its points that a pixel takes as
/// sure with no measure: far above the rounding of an f64 on a unit of a screen, and far under a
/// point.
const SLACK: f64 = 1e-9;

/// The points of a column or of a row of pixels, along one axis.
#[derive(Clone, Copy)]
struct Points {
  /// The unit of each point along the axis.
  at: [f64; SIDE],
  /// The unit of the middle of the pixel along the axis.
  middle: f64,
  /// The count of the points that the rectangle of the mark and the clip hold along the axis.
  count: u32,
  /// The bits of the points that the rectangle and the clip hold along the axis, but not the
  /// area whatever their other unit: the points that a pixel measures.
  open: u8,
}

/// A pixel of a stroke that a segment can reach.
struct Reached {
  /// The column and the row of the pixel.
  pixel: [u32; 2],
  /// The points of its column and of its row.
  points: [Points; 2],
  /// Where the segments that can reach a point of the pixel stand in the list of the segments near
  /// the pixels: each other segment lies farther from its middle than the half width of the stroke
  /// and the reach of its points.
  near: Range<usize>,
}

/// The distance, in units, from the middle of a pixel to its farthest point at the scale `scale`,
/// with the slack.
fn reach(scale: f64) -> f64 {
  (0.5 - 0.5 / f64::from(POINTS)) * std::f64::consts::SQRT_2 / scale + SLACK
}

/// The part of the rectangle of a mark that the mark covers.
#[derive(Clone)]
enum Area<'a> {
  /// The whole rectangle.
  Whole,
  /// The rectangle `rect` with round corners of `radius`.
  Round { rect: [f64; 4], radius: f64 },
  /// The rectangle less the rectangle `inner`.
  Frame { inner: [f64; 4] },
  /// The points at most `half` units from one of `segments`.
  Stroke { segments: &'a [[[f64; 2]; 2]], half: f64 },
  /// The points in the polygon whose corners are `points`. On one row of pixels, `lines` holds,
  /// for each line of points of the row, the units x where the edges cross that line, in their
  /// order, so that a point counts its crossings with no walk of the edges.
  Polygon { points: &'a [[f64; 2]], lines: [Vec<f64>; SIDE] },
}

impl<'a> Area<'a> {
  /// The polygon whose corners are `points`, before its first row.
  fn polygon(points: &'a [[f64; 2]]) -> Self {
    Area::Polygon { points, lines: Default::default() }
  }

  /// The area on the row of pixels `row`.
  fn on(&self, row: &Points) -> Self {
    match *self {
      Area::Polygon { points, .. } => {
        Area::Polygon { points, lines: row.at.map(|y| crossings(points, y)) }
      }
      _ => self.clone(),
    }
  }

  /// Says whether the area holds each point whose unit along `axis` is `at`.
  fn spans(&self, axis: usize, at: f64) -> bool {
    match *self {
      Area::Whole => true,
      Area::Round { rect, radius } => past(at, rect, axis, radius) <= 0.0,
      Area::Frame { inner } => !within(inner, axis, at),
      Area::Stroke { .. } | Area::Polygon { .. } => false,
    }
  }

  /// The points of the pixel of `column` and `row` that the area and the bounds hold, when each of
  /// them has an open point: a pixel with none settles with no call. Only the points that neither
  /// axis settles take a measure, and only on a round corner or a stroke.
  fn covered(&self, column: &Points, row: &Points, scale: f64) -> u32 {
    let all = column.count * row.count;
    let open = [column.open, row.open];
    let count = open[0].count_ones() * open[1].count_ones();
    let measured = |holds: &dyn Fn([f64; 2], usize) -> bool| {
      let held = (0..SIDE)
        .filter(|&across| open[0] >> across & 1 == 1)
        .flat_map(|across| {
          (0..SIDE).filter(|&down| open[1] >> down & 1 == 1).map(move |down| [across, down])
        })
        .map(|[across, down]| u32::from(holds([column.at[across], row.at[down]], down)))
        .sum::<u32>();
      all - count + held
    };
    match *self {
      Area::Whole | Area::Frame { .. } => all - count,
      Area::Round { rect, radius } => measured(&|at, _| {
        let [across, down] = [0, 1].map(|axis| past(at[axis], rect, axis, radius));
        ((radius - across) / radius).sqrt() + ((radius - down) / radius).sqrt() >= 1.0
      }),
      Area::Polygon { ref lines, .. } => measured(&|[across, _], down| {
        (lines[down].len() - lines[down].partition_point(|&cross| cross <= across)) % 2 == 1
      }),
      Area::Stroke { segments, half } => {
        let near =
          |at| segments.iter().map(|&segment| distance(at, segment)).fold(f64::INFINITY, f64::min);
        let middle = near([column.middle, row.middle]);
        let reach = reach(scale);
        if middle + reach < half {
          all
        } else if middle - reach > half {
          all - count
        } else {
          measured(&|at, _| near(at) <= half)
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
pub(crate) fn padded(written: &Written, pad: u32) -> Written {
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

/// The units x, in their order, where the edges of the polygon whose corners are `points` cross
/// the line of unit `y`. A point of that line lies in the polygon when an odd count of them stand
/// to its right.
fn crossings(points: &[[f64; 2]], y: f64) -> Vec<f64> {
  let edges = points.iter().zip(points.iter().cycle().skip(1));
  let mut crossed: Vec<f64> = edges
    .filter(|(from, to)| (from[1] > y) != (to[1] > y))
    .map(|(from, to)| from[0] + (y - from[1]) / (to[1] - from[1]) * (to[0] - from[0]))
    .collect();
  crossed.sort_by(f64::total_cmp);
  crossed
}

/// The rectangle that holds each of `points`.
fn bounds(points: &[[f64; 2]]) -> [f64; 4] {
  let low = [0, 1].map(|axis| points.iter().map(|at| at[axis]).fold(f64::INFINITY, f64::min));
  let high = [0, 1].map(|axis| points.iter().map(|at| at[axis]).fold(-f64::INFINITY, f64::max));
  [low[0], low[1], high[0] - low[0], high[1] - low[1]]
}

/// The colour at the part `part`, from 0 to 1, of the way from `first` to `last`.
fn mix(first: [u8; 3], last: [u8; 3], part: f64) -> [u8; 3] {
  [0, 1, 2]
    .map(|at| channel(f64::from(first[at]) + (f64::from(last[at]) - f64::from(first[at])) * part))
}

/// The 9 points of the curve of second degree from `from` to `to` about `control`, at each eighth
/// of its parameter, as a canvas bends a path: a [`Mark::Stroke`] along them draws the curve.
pub(crate) fn curve(from: [f64; 2], control: [f64; 2], to: [f64; 2]) -> [[f64; 2]; 9] {
  std::array::from_fn(|step| {
    let part = f64::from(u8::try_from(step).unwrap_or_default()) / 8.0;
    let remaining = 1.0 - part;
    [0, 1].map(|axis| {
      remaining * remaining * from[axis]
        + 2.0 * remaining * part * control[axis]
        + part * part * to[axis]
    })
  })
}

/// The segments of the edge of the rectangle `rect` with round corners of `radius`, the path that
/// [`Picture::round`] fills, with each corner as 8 segments of its curve: a [`Mark::Stroke`] along
/// them draws the edge as a canvas strokes that path.
pub(crate) fn outline(rect: [f64; 4], radius: f64) -> Vec<[[f64; 2]; 2]> {
  let [left, top] = [rect[0], rect[1]];
  let [right, bottom] = [left + rect[2], top + rect[3]];
  let round = radius.min(rect[2] / 2.0).min(rect[3] / 2.0);
  let corners = [
    [[right - round, top], [right, top], [right, top + round]],
    [[right, bottom - round], [right, bottom], [right - round, bottom]],
    [[left + round, bottom], [left, bottom], [left, bottom - round]],
    [[left, top + round], [left, top], [left + round, top]],
  ];
  let mut points = Vec::new();
  for [from, control, to] in corners {
    points.extend(curve(from, control, to));
  }
  points.iter().zip(points.iter().cycle().skip(1)).map(|(&from, &to)| [from, to]).collect()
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

/// `colour` opaque, with its red, green, blue and opacity from 0 to 1.
fn premultiplied(colour: [u8; 3]) -> [f64; 4] {
  let [red, green, blue] = colour.map(|value| f64::from(value) / 255.0);
  [red, green, blue, 1.0]
}

/// Draws `source`, an opaque colour that [`premultiplied`] gives, at the opacity `cover` over
/// `pixel`. The loops of a picture call it for each pixel, so it holds no closure.
fn blend(pixel: &mut [f64; 4], source: [f64; 4], cover: f64) {
  let keep = 1.0 - cover;
  let [red, green, blue, opacity] = *pixel;
  *pixel = [
    source[0] * cover + red * keep,
    source[1] * cover + green * keep,
    source[2] * cover + blue * keep,
    source[3] * cover + opacity * keep,
  ];
}

/// Draws `source`, an opaque colour that [`premultiplied`] gives, at the opacity `cover` over
/// `pixel` in the blend mode multiply: where the pixel is opaque the two colours multiply, and
/// where it is transparent the source shows alone.
fn multiplied(pixel: &mut [f64; 4], source: [f64; 4], cover: f64) {
  let [red, green, blue, opacity] = *pixel;
  let mix =
    |colour: f64, under: f64| cover * colour * (1.0 - opacity + under) + (1.0 - cover) * under;
  *pixel = [
    mix(source[0], red),
    mix(source[1], green),
    mix(source[2], blue),
    cover + opacity * (1.0 - cover),
  ];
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
  use super::{Anchor, Line, Mark, Picture, outline};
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
    let font = Family::Arial.into();
    Mark::Text(Line { text: text.to_owned(), at, font, size, colour: WHITE, anchor })
  }

  /// The edge of 5 pixels about a glyph of one pixel covers each pixel within 2.5 pixels of it
  /// whole, the pixels on the edge of that disc in part, and none past it, in its colour at its
  /// opacity.
  #[test]
  fn the_edge_of_a_text_covers_a_disc_of_half_its_width_about_each_glyph() {
    let written =
      Written { size: [1, 1], mask: vec![255], origin: [0.0; 2], width: 1.0, ascent: 0.0 };
    let mut picture = Picture::new([9, 9], 1.0, [0.0; 2]);
    picture.outline(&written, [4.0, 4.0], 5.0, [0; 3], 0.5);
    let alpha: Vec<u8> = picture.bytes().iter().skip(4 * 9).take(9).map(|pixel| pixel[3]).collect();
    assert_eq!(alpha, [0, 0, 128, 128, 128, 128, 128, 0, 0]);
    let corner = picture.bytes()[9 + 1][3];
    assert_eq!(corner, 0);
  }

  #[test]
  fn the_marks_of_a_screen_draw_in_their_order_with_their_text_left_or_centred() {
    let mut picture = Picture::new([10, 10], 1.0, [0.0, 0.0]);
    let marks = [
      Mark::Round { rect: [0.0, 0.0, 4.0, 4.0], radius: 1.0, colour: [0, 255, 0] },
      Mark::Fill { rect: [5.0, 0.0, 1.0, 1.0], colour: [255, 0, 0] },
      Mark::Gradient { rect: [6.0, 0.0, 1.0, 1.0], radius: 0.0, top: [0; 3], bottom: WHITE },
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
    picture.gradient([0.0, 0.0, 1.0, 4.0], 0.0, [0; 3], WHITE);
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

  /// A Gaussian of sigma 2 that reaches 6 pixels holds the weights exp(-k^2 / 8) for k from -6 to
  /// 6, 5.008 in all, and a column of the middle of a rectangle of 4 pixels takes 4 of them,
  /// 3.3715, so a pixel of its middle takes 0.6732 on each axis: 0.4532, 116 in a byte.
  #[test]
  fn a_glow_blurs_its_rectangle_by_a_gaussian_of_half_its_blur_in_pixels_and_reaches_3_sigma() {
    let glow = || Mark::Glow { rect: [4.0, 4.0, 2.0, 2.0], blur: 4.0, colour: [0, 255, 0] };
    let mut picture = Picture::new([20, 20], 2.0, [0.0, 0.0]);
    picture.marks(&[glow()], &Bars);
    let at = |picture: &Picture, x: usize, y: usize| picture.bytes()[y * 20 + x];
    assert_eq!([at(&picture, 9, 9), at(&picture, 10, 10)], [[0, 116, 0, 116]; 2]);
    assert_eq!([at(&picture, 1, 9), at(&picture, 9, 18)], [[0; 4]; 2]);
    let mut faded = Picture::new([20, 20], 2.0, [0.0, 0.0]);
    faded.marks(&[Mark::Faded { opacity: 0.5, marks: vec![glow()] }], &Bars);
    assert_eq!(at(&faded, 9, 9), [0, 58, 0, 58]);
  }

  #[test]
  fn a_polygon_fills_the_points_inside_its_edges() {
    let mut picture = Picture::new([8, 5], 1.0, [0.0, 0.0]);
    let points = vec![[1.0, 1.0], [7.0, 1.0], [4.0, 4.0]];
    picture.marks(&[Mark::Polygon { points, colour: WHITE }], &Bars);
    let at = |x: usize, y: usize| picture.bytes()[y * 8 + x][3];
    assert_eq!([at(4, 1), at(4, 2), at(0, 0), at(4, 4), at(1, 2)], [255, 255, 0, 0, 0]);
    assert!((1..255).contains(&at(1, 1)));
  }

  #[test]
  fn a_round_gradient_and_the_stroke_of_its_outline_leave_its_corners_out() {
    let mut picture = Picture::new([8, 8], 1.0, [0.0, 0.0]);
    picture.gradient([0.0, 0.0, 8.0, 8.0], 4.0, WHITE, WHITE);
    let at = |picture: &Picture, x: usize, y: usize| picture.bytes()[y * 8 + x][3];
    assert_eq!([at(&picture, 0, 0), at(&picture, 7, 7), at(&picture, 4, 4)], [0, 0, 255]);
    let mut edge = Picture::new([8, 8], 1.0, [0.0, 0.0]);
    let segments = outline([0.5, 0.5, 7.0, 7.0], 3.0);
    edge.marks(&[Mark::Stroke { segments, width: 1.0, colour: WHITE }], &Bars);
    let shown =
      [(4, 0), (0, 4), (7, 4), (4, 7), (4, 4), (0, 0), (7, 7)].map(|(x, y)| at(&edge, x, y));
    assert_eq!(shown, [255, 255, 255, 255, 0, 0, 0]);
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

  /// A stroke of 1 unit round a rectangle with round corners at the scale 3.42, as the row of the
  /// room of the player on the screen that creates a room, measures only the pixels near its line,
  /// each against the segments near it: the work grows with the length of the line, and the inside
  /// of its box, which its line never covers, takes none. The box of the row holds 2220 x 83
  /// pixels, and a rectangle 50 units taller, 171 more rows of pixels, adds only the 1539 pixels of
  /// its two longer sides.
  #[test]
  fn a_stroke_measures_only_the_pixels_near_its_line() {
    let work = |[width, height]: [f64; 2]| {
      let picture = Picture::new([2400, 260], 3.42, [0.3, 0.7]);
      let (reached, _) = picture.reached(&outline([0.5, 0.5, width, height], 3.0), 0.5);
      [reached.len(), reached.iter().map(|pixel| pixel.near.len()).sum()]
    };
    let works = [[646.95, 22.0], [646.95, 72.0], [149.0, 21.0]].map(work);
    assert_eq!(works, [[22809, 23540], [24348, 25079], [5259, 5988]]);
  }

  /// At the scale 1, a line of 1 unit along whole units covers half of each of the two pixels
  /// beside it, and a clip that ends in the middle of a pixel keeps half of that cover.
  #[test]
  fn a_stroke_round_a_rectangle_with_round_corners_covers_the_parts_of_the_pixels_near_its_line() {
    let stroke =
      || Mark::Stroke { segments: outline([1.0, 1.0, 8.0, 5.0], 2.0), width: 1.0, colour: WHITE };
    let alpha = |marks: &[Mark]| {
      let mut picture = Picture::new([10, 7], 1.0, [0.0, 0.0]);
      picture.marks(marks, &Bars);
      picture.bytes().iter().map(|pixel| pixel[3]).collect::<Vec<_>>()
    };
    assert_eq!(
      alpha(&[stroke()]),
      [
        0, 32, 128, 128, 128, 128, 128, 128, 32, 0, //
        32, 223, 143, 128, 128, 128, 128, 143, 223, 32, //
        128, 143, 0, 0, 0, 0, 0, 0, 143, 128, //
        128, 128, 0, 0, 0, 0, 0, 0, 128, 128, //
        128, 143, 0, 0, 0, 0, 0, 0, 143, 128, //
        32, 223, 143, 128, 128, 128, 128, 143, 223, 32, //
        0, 32, 128, 128, 128, 128, 128, 128, 32, 0, //
      ]
    );
    let clipped = Mark::Clipped { rect: [0.0, 0.5, 5.5, 3.0], marks: vec![stroke()] };
    assert_eq!(
      alpha(&[clipped]),
      [
        0, 32, 128, 128, 128, 64, 0, 0, 0, 0, //
        32, 223, 143, 128, 128, 64, 0, 0, 0, 0, //
        128, 143, 0, 0, 0, 0, 0, 0, 0, 0, //
        64, 64, 0, 0, 0, 0, 0, 0, 0, 0, //
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
      ]
    );
  }
}
