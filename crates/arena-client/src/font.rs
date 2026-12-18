//! The fonts of the system that draw the client: the glyphs of the characters of the cells, and
//! the text of the screens. A system draws them from the files of its fonts, and a browser through
//! the 2D text of a canvas.

#[cfg(target_arch = "wasm32")]
mod canvas;
#[cfg(not(target_arch = "wasm32"))]
mod system;

#[cfg(target_arch = "wasm32")]
pub use canvas::{CanvasFont, Error};
#[cfg(not(target_arch = "wasm32"))]
pub use system::{Error, SystemFont};

/// The families of the font, in the order of choice. When the system holds none of them, its
/// default monospace font draws the glyphs.
const NAMED: [&str; 2] = ["Menlo", "Consolas"];

/// The pixels about the ink of a [`Written`] on each side, which hold the glow of a text.
pub const PAD: u32 = 4;

/// A source of the glyphs of the characters of [`crate::cells::RAMP`].
///
/// A browser gives its fonts in another way than a system, so each platform has a source of its
/// own, and the drawing reads only this interface.
pub trait Glyphs {
  /// Draws `character` in bold, centred in a cell of `size` pixels, its width and its height, at
  /// the least of 1.15 times its height and 1.9 times its width, as one byte of coverage for each
  /// pixel, row by row. The cell clips the glyph.
  fn draw(&self, character: char, size: [u32; 2]) -> Vec<u8>;
}

/// The family of the font of a text, as a page of the web names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
  /// Arial, else Helvetica, else the sans-serif font of the system.
  Arial,
  /// Verdana, else the sans-serif font of the system.
  Verdana,
  /// The sans-serif font of the system.
  SansSerif,
  /// The monospace font of the cells, in bold whatever the font asks.
  Monospace,
}

/// The font of a text: its family, in bold or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Font {
  /// The family.
  pub family: Family,
  /// Says whether the text is bold.
  pub bold: bool,
}

impl From<Family> for Font {
  /// The family, not bold.
  fn from(family: Family) -> Self {
    Self { family, bold: false }
  }
}

/// A line of text, drawn as one byte of coverage for each pixel, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
  /// The width and the height of the drawing, in pixels.
  pub size: [u32; 2],
  /// The coverage of each pixel.
  pub mask: Vec<u8>,
  /// The point of the drawing at the left edge of the text and the top of its em box, in pixels.
  pub origin: [f64; 2],
  /// The advance of the text, in pixels.
  pub width: f64,
  /// The depth of the baseline of the text under the top of its em box, in pixels.
  pub ascent: f64,
}

/// A source of the text of the screens, in the fonts of the system.
pub trait Writing {
  /// The advance of `text` in `font` of `size` pixels.
  fn width(&self, text: &str, font: Font, size: f64) -> f64;

  /// Draws `text` in `font` whose em is `size` pixels, with [`PAD`] pixels about its ink.
  fn write(&self, text: &str, font: Font, size: f64) -> Written;
}

/// The size of the em of the font in a cell of `size` pixels, its width and its height: the least
/// of 1.15 times its height and 1.9 times its width, in whole pixels, at least 4.
#[expect(
  clippy::cast_precision_loss,
  reason = "a side of a cell is far under 2^24, which an f32 holds whole"
)]
fn em(size: [u32; 2]) -> f32 {
  (1.15 * size[1] as f32).min(1.9 * size[0] as f32).round().max(4.0)
}
