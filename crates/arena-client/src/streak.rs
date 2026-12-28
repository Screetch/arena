//! The image of the level of each kill of the fighter of the player, which only his client shows,
//! when the server sends that level: a word or a face of blood that shakes, grows, then fades,
//! drawn in characters alone.
//!
//! The image is a clip of the book of the interface, of 59 frames, which holds the clip of the 7
//! images, one image for each frame. It stops hidden on its first frame. A level shows its image
//! and plays the clip, which passes to its second frame at the same step. A level that comes while
//! the clip plays shows its own image, and the clip goes on from the frame that it shows. The clip
//! stands on the stage of 700 by 500 units of the message of a kill, under that message.

use arena_sim::clip::{At, Book, Clip};
use arena_sim::moves::Level;

use crate::cells::Look;
use crate::feed;
use crate::sample::Matrix;
use crate::sprites::{Drawn, Frame, drawn};
use crate::veil::STAGE;

/// The clip of the image in the book of the interface.
const CLIP: u16 = 383;

/// The name of the clip of the 7 images in the clip of the image.
const IMAGES: &str = "msg";

/// The place of the clip on its stage.
const AT: [f64; 2] = [366.0, 104.75];

/// The box that holds each frame of each image and its glow, in the units of the stage:
/// `[left, top, right, bottom]`.
const BOX: [f64; 4] = [170.0, -36.0, 576.0, 242.0];

/// The look of the characters of the image.
const LOOK: Look =
  Look { cell: 2.0, density: 1.6, opacity: 1.5, fill: 0.6, fill_shade: 0.5, ..Look::PLAIN };

/// The image of the level of the last kill of the fighter of the player.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Image {
  clip: Clip,
}

impl Default for Image {
  /// The image, hidden on the first frame of its clip.
  fn default() -> Self {
    let mut clip = Clip::new(Book::Hud, CLIP);
    (clip.x, clip.y, clip.visible) = (AT[0], AT[1], false);
    Self { clip }
  }
}

impl Image {
  /// Shows the image of `level` and plays the clip from the frame that it holds.
  #[expect(
    clippy::expect_used,
    reason = "each frame of the clip of the image places the clip of the 7 images"
  )]
  pub(crate) fn play(&mut self, level: Level) {
    let images = self.clip.named_mut(IMAGES).expect("the clip of the 7 images");
    images.stop_at(At::Frame(frame(level)));
    self.clip.set_playing(true);
  }

  /// Plays a step: the clip advances, and shows on each frame but its first.
  pub(crate) fn step(&mut self) {
    self.clip.advance();
    self.clip.visible = self.clip.frame() != 1;
  }

  /// The clip of the image, while it shows.
  pub(crate) fn shown(&self) -> Option<&Clip> {
    self.clip.visible.then_some(&self.clip)
  }
}

/// The frame of the clip of the 7 images that holds the image of `level`.
fn frame(level: Level) -> u16 {
  match level {
    Level::First => 1,
    Level::Awesome => 2,
    Level::Kicking => 3,
    Level::Insane => 4,
    Level::Owning => 5,
    Level::Ripping => 6,
    Level::Devil => 7,
  }
}

/// The matrix from the units of the stage of the image to the pixels of a view of `size` pixels:
/// the stage at the scale of the message of a kill, in the middle of the view in x, at its top.
pub(crate) fn stage(size: [u32; 2]) -> Matrix {
  let scale = feed::scale(size);
  [scale, 0.0, 0.0, scale, (f64::from(size[0]) - STAGE[0] * scale) / 2.0, 0.0]
}

/// The characters of `clip`, the clip of an image, through `matrix` from the units of its stage
/// to the pixels of `frame`, in the box of each frame of each image.
pub(crate) fn characters(clip: &Clip, matrix: Matrix, frame: Frame) -> Option<Drawn> {
  drawn(clip, matrix, false, BOX, LOOK, frame)
}

#[cfg(test)]
mod tests;
