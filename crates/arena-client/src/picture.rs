//! A picture in the pixels of a screen, which the processor draws: the fills, the strokes, the
//! gradients and the text of a screen of the client, as the 2D context of a canvas draws them.
//! Each pixel measures its cover from 4 by 4 points.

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
}

/// A line of text of a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
  /// The text.
  pub text: String,
  /// The left edge of the text and the top of its em box, or the middle of each when `centred`.
  pub at: [f64; 2],
  /// The family of its font.
  pub family: Family,
  /// The size of its font, in units.
  pub size: f64,
  /// The colour of its glyphs.
  pub colour: [u8; 3],
  /// Says whether `at` is the middle of the text.
  pub centred: bool,
}

/// A picture of `size` pixels, transparent at first, whose units the scale and the origin take to
/// its pixels. Its colours are premultiplied, from 0 to 1.
pub struct Picture {
  size: [u32; 2],
  scale: f64,
  origin: [f64; 2],
  pixels: Vec<[f64; 4]>,
}

impl Picture {
  /// The picture of `size` pixels, in which the unit point `[x, y]` stands at the pixel
  /// `origin + scale * [x, y]`.
  pub fn new(size: [u32; 2], scale: f64, origin: [f64; 2]) -> Self {
    let pixels = vec![[0.0; 4]; (size[0] * size[1]) as usize];
    Self { size, scale, origin, pixels }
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
    let at = self.pixel(line.at);
    let at = if line.centred { [at[0] - written.width / 2.0, at[1] - size / 2.0] } else { at };
    self.text(&written, at, line.colour);
  }

  /// Fills the rectangle `[x, y, width, height]` with `colour`.
  pub fn fill(&mut self, rect: [f64; 4], colour: [u8; 3]) {
    self.cover(rect, |_| true, |_| colour);
  }

  /// Fills the rectangle `rect` with round corners of `radius`, each the curve of second degree
  /// from the edge to the edge about the corner, as the corners of a canvas path are.
  pub fn round(&mut self, rect: [f64; 4], radius: f64, colour: [u8; 3]) {
    let [x, y, width, height] = rect;
    let radius = radius.min(width / 2.0).min(height / 2.0);
    let past = |at: f64, low: f64, high: f64| {
      if at < low + radius {
        low + radius - at
      } else if at > high - radius {
        at - (high - radius)
      } else {
        0.0
      }
    };
    let inside = |[u, v]: [f64; 2]| {
      let (across, down) = (past(u, x, x + width), past(v, y, y + height));
      across <= 0.0
        || down <= 0.0
        || ((radius - across) / radius).sqrt() + ((radius - down) / radius).sqrt() >= 1.0
    };
    self.cover(rect, inside, |_| colour);
  }

  /// Fills the rectangle `rect` with a gradient from `top` at its top edge to `bottom` at its
  /// bottom edge.
  pub fn gradient(&mut self, rect: [f64; 4], top: [u8; 3], bottom: [u8; 3]) {
    let colour = |v: f64| {
      let part = ((v - rect[1]) / rect[3]).clamp(0.0, 1.0);
      [0, 1, 2]
        .map(|at| channel(f64::from(top[at]) + (f64::from(bottom[at]) - f64::from(top[at])) * part))
    };
    self.cover(rect, |_| true, colour);
  }

  /// Draws the line of `width` units in `colour` whose middle runs round the rectangle `rect`.
  pub fn frame(&mut self, rect: [f64; 4], width: f64, colour: [u8; 3]) {
    let half = width / 2.0;
    let [x, y, w, h] = rect;
    let outer = [x - half, y - half, w + width, h + width];
    let inner = [x + half, y + half, w - width, h - width];
    self.cover(outer, |at| !inside(inner, at), |_| colour);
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
    let left = [0, 1].map(|axis| (at[axis] - written.origin[axis]).round());
    let width = written.size[0] as usize;
    for (index, &cover) in covers.iter().enumerate() {
      let spot = [left[0] + whole(index % width), left[1] + whole(index / width)];
      if let Some(pixel) = self.at(spot) {
        blend(pixel, colour, cover);
      }
    }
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

  /// Fills the points of `rect` that `inside` holds, each pixel in the colour that `colour` gives
  /// for the unit y of its middle.
  fn cover(
    &mut self,
    rect: [f64; 4],
    inside: impl Fn([f64; 2]) -> bool,
    colour: impl Fn(f64) -> [u8; 3],
  ) {
    let [low, high] =
      [self.pixel([rect[0], rect[1]]), self.pixel([rect[0] + rect[2], rect[1] + rect[3]])];
    let unit = |pixel: f64, axis: usize| (pixel - self.origin[axis]) / self.scale;
    let step = 1.0 / f64::from(POINTS);
    for y in span(low[1], high[1], self.size[1]) {
      for x in span(low[0], high[0], self.size[0]) {
        let mut covered = 0_u32;
        for point in 0..POINTS * POINTS {
          let offset = [point % POINTS, point / POINTS].map(|at| (f64::from(at) + 0.5) * step);
          let at = [unit(f64::from(x) + offset[0], 0), unit(f64::from(y) + offset[1], 1)];
          covered += u32::from(self::inside(rect, at) && inside(at));
        }
        let paint = colour(unit(f64::from(y) + 0.5, 1));
        let pixel = &mut self.pixels[(y * self.size[0] + x) as usize];
        blend(pixel, paint, f64::from(covered) / f64::from(POINTS * POINTS));
      }
    }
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

/// Says whether the point `at` lies in the rectangle `rect`, with its top and its left edges.
fn inside(rect: [f64; 4], at: [f64; 2]) -> bool {
  let [x, y, width, height] = rect;
  (x..x + width).contains(&at[0]) && (y..y + height).contains(&at[1])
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
  use super::{Line, Mark, Picture};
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
        ascent: 0.0,
      }
    }
  }

  fn line(text: &str, at: [f64; 2], size: f64, centred: bool) -> Mark {
    let family = Family::Arial;
    Mark::Text(Line { text: text.to_owned(), at, family, size, colour: WHITE, centred })
  }

  #[test]
  fn the_marks_of_a_screen_draw_in_their_order_with_their_text_left_or_centred() {
    let mut picture = Picture::new([10, 10], 1.0, [0.0, 0.0]);
    let marks = [
      Mark::Round { rect: [0.0, 0.0, 4.0, 4.0], radius: 1.0, colour: [0, 255, 0] },
      Mark::Fill { rect: [5.0, 0.0, 1.0, 1.0], colour: [255, 0, 0] },
      Mark::Gradient { rect: [6.0, 0.0, 1.0, 1.0], top: [0; 3], bottom: WHITE },
      Mark::Frame { rect: [8.0, 1.0, 1.0, 1.0], width: 1.0, colour: [0, 0, 255] },
      line("ab", [1.0, 6.0], 12.0, false),
      line("abcd", [5.0, 8.0], 2.0, true),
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
}
