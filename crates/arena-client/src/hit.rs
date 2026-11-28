//! The word "HIT!" over the fighter of the player, which shows each time a shot of his fighter
//! strikes another fighter, a parried shot too, from the step at which the client predicts the hit:
//! a short white streak and the word with a yellow glow, which shrinks and fades in less than a
//! second.
//!
//! The counter is a clip of the book of the interface, of 25 frames, which stops at its last. A hit
//! plays it from its first frame and shows it for [`SHOWN`] steps. It stands on a stage of the size
//! of the veil, in units of the map, about the fighter that the view follows, so it moves with the
//! view. Its streak is a shape of the book, and its word a word of the book, which the glyphs of a
//! font of the system write letter by letter over the glow of the shadow of their place.

use arena_sim::clip::{At, Book, Clip};

use crate::cells::Patch;
use crate::font::{Family, Writing};
use crate::menu::Detail;
use crate::picture::Picture;
use crate::sample::{Matrix, mul, sample};
use crate::shapes::{Word, shapes};
use crate::veil::STAGE;

/// The clip of the counter in the book of the interface.
const CLIP: u16 = 369;

/// The place of the clip on its stage.
const AT: [f64; 2] = [362.45, 105.25];

/// The steps that the counter shows after a hit.
const SHOWN: u32 = 30;

/// The box about the place of the clip that holds its streak, its word and the glow of the word, in
/// the units of its stage: `[left, top, right, bottom]`.
const BOX: [f64; 4] = [-52.0, -26.0, 52.0, 26.0];

/// The counter of the hits of the shots of the fighter of the player.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Counter {
  clip: Clip,
  /// The steps that it still shows.
  timer: u32,
}

impl Default for Counter {
  /// The counter, hidden.
  fn default() -> Self {
    let mut clip = Clip::new(Book::Hud, CLIP);
    (clip.x, clip.y, clip.visible) = (AT[0], AT[1], false);
    Self { clip, timer: 0 }
  }
}

impl Counter {
  /// Shows the counter for [`SHOWN`] steps, and plays its clip from its first frame, also while it
  /// shows.
  pub(crate) fn play(&mut self) {
    self.timer = SHOWN;
    self.clip.visible = true;
    self.clip.play_from(At::Frame(1));
  }

  /// Plays a step: the clip advances, and the counter hides at the last step that it shows.
  pub(crate) fn step(&mut self) {
    self.clip.advance();
    if self.timer > 0 {
      self.timer -= 1;
      self.clip.visible = self.timer > 0;
    }
  }

  /// Hides the counter at once, as when the hit that played it did not happen.
  pub(crate) fn end(&mut self) {
    self.timer = 0;
    self.clip.visible = false;
  }

  /// The clip of the counter, while it shows.
  pub(crate) fn shown(&self) -> Option<&Clip> {
    self.clip.visible.then_some(&self.clip)
  }
}

/// The corner of the stage of the counter in a world of `size` units, for the feet `feet` of the
/// fighter that the view follows: the stage stands about the feet, in the world in x, and never
/// past the bottom of the world in y.
pub(crate) fn corner(feet: [f64; 2], size: [f64; 2]) -> [f64; 2] {
  let [x, y] = [0, 1].map(|axis| feet[axis] - STAGE[axis] / 2.0);
  [x.min(size[0] - STAGE[0]).max(0.0), y.min(size[1] - STAGE[1])]
}

/// What a counter draws.
#[derive(Debug)]
pub(crate) enum Mark<'a> {
  /// A shape of the book, the clip `clip`, through `matrix` to the pixels, at the opacity `alpha`.
  Shape { clip: &'a Clip, matrix: Matrix, alpha: f64 },
  /// A word of the book through `matrix` to the pixels, at the opacity `alpha`, with its glow.
  Word { word: &'static Word, matrix: Matrix, alpha: f64, glow: Glow },
}

/// The glow of a word: the shadow that a canvas casts under each of its glyphs, with no offset.
#[derive(Debug)]
pub(crate) struct Glow {
  pub(crate) colour: [u8; 3],
  /// Its opacity, from 0 to 1, which the opacity of the glyph multiplies, as on a canvas.
  pub(crate) opacity: f64,
  /// The blur of the shadow of a canvas, in pixels: twice the sigma of its Gaussian. It grows with
  /// the scale of the screen, as the blur of the filter of the clip, in units, asks.
  pub(crate) blur: f64,
}

/// The marks of `clip`, the clip of a counter at its frame, through `matrix` from the units of its
/// stage to the pixels of the screen, in the order that they cover each other. A child of the clip
/// at an opacity of 0 draws nothing. A word glows with the shadow that its place casts.
pub(crate) fn marks(clip: &Clip, matrix: Matrix) -> Vec<Mark<'_>> {
  let scale = matrix[0].hypot(matrix[1]);
  let at = mul(matrix, [1.0, 0.0, 0.0, 1.0, clip.x, clip.y]);
  let words = &shapes(Book::Hud).words;
  let children = clip.parts().iter().filter(|part| part.place.alpha > 0.0);
  children
    .flat_map(|part| part.clip.parts().iter().map(move |inner| (part, inner)))
    .map(|(part, inner)| {
      let (matrix, alpha) = (mul(mul(at, part.place.matrix), inner.place.matrix), part.place.alpha);
      match (words.get(&inner.clip.id()), &inner.place.shadow) {
        (Some(word), Some(shadow)) => {
          let glow = Glow {
            colour: [0, 1, 2].map(|channel| byte(shadow.colour[channel])),
            opacity: (shadow.colour[3] * shadow.strength).min(1.0) * alpha,
            blur: f64::midpoint(shadow.blur[0], shadow.blur[1]) * scale,
          };
          Mark::Word { word, matrix, alpha, glow }
        }
        _ => Mark::Shape { clip: &inner.clip, matrix, alpha },
      }
    })
    .collect()
}

/// The picture of `clip`, the clip of a counter at its frame, through `matrix`, which scales and
/// moves the units of its stage to the pixels of the screen with no turn, with the pixel of its
/// top left corner on the screen. The shapes of the streak show as the shapes of the clips measure
/// them, at the points in each pixel that `detail` gives. Each letter of the word shows at the
/// place of its left edge on its baseline, in Arial, else Helvetica, else the sans-serif font of
/// the system, as `writing` gives it, over its glow when `detail` keeps it.
pub(crate) fn picture(
  clip: &Clip,
  matrix: Matrix,
  writing: &impl Writing,
  detail: Detail,
) -> (Picture, [i32; 2]) {
  let at = mul(matrix, [1.0, 0.0, 0.0, 1.0, clip.x, clip.y]);
  let low = point(at, [BOX[0], BOX[1]]).map(f64::floor);
  let high = point(at, [BOX[2], BOX[3]]).map(f64::ceil);
  let size = [0, 1].map(|axis| side(high[axis] - low[axis]));
  let width = u32::from(size[0]);
  let mut picture = Picture::new(size.map(u32::from), 1.0, [0.0, 0.0]);
  for mark in marks(clip, matrix) {
    match mark {
      Mark::Shape { clip, matrix, alpha } => {
        let (columns, rows) = (size[0], size[1]);
        let points = detail.points;
        let patch = Patch { x0: low[0], y0: low[1], columns, rows, width: 1, height: 1, points };
        let covers = sample(clip, matrix, true, &patch, detail.shadows);
        picture
          .shade(|[x, y]| covers[(y * width + x) as usize].map(|cover| f64::from(cover) * alpha));
      }
      Mark::Word { word, matrix, alpha, glow } => {
        let (size, opacity) = (word.size * matrix[0].hypot(matrix[1]), word.colour[3] * alpha);
        let colour = [0, 1, 2].map(|channel| byte(word.colour[channel] * 255.0));
        for (letter, x) in &word.letters {
          let written = writing.write(letter, Family::Arial.into(), size);
          let [left, baseline] = point(matrix, [*x, word.baseline]);
          let place = [left - low[0], baseline - written.ascent - low[1]];
          if detail.glow {
            picture.shadow(&written, place, glow.blur / 2.0, glow.colour, glow.opacity * opacity);
          }
          picture.faded(&written, place, colour, opacity);
        }
      }
    }
  }
  (picture, low.map(pixel))
}

fn point(matrix: Matrix, [x, y]: [f64; 2]) -> [f64; 2] {
  [matrix[0] * x + matrix[2] * y + matrix[4], matrix[1] * x + matrix[3] * y + matrix[5]]
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "a channel lies from 0 to 255"
)]
fn byte(value: f64) -> u8 {
  value.round() as u8
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "the box of the counter on a screen is a whole number of pixels from 0, far under 65536"
)]
fn side(value: f64) -> u16 {
  value as u16
}

#[expect(
  clippy::cast_possible_truncation,
  reason = "a pixel of the screen is a whole number far under 2^31"
)]
fn pixel(value: f64) -> i32 {
  value as i32
}

#[cfg(test)]
mod tests;
