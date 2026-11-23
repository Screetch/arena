//! The fonts of a browser, which draws the glyphs and the text with the 2D text of a canvas from
//! the fonts of the system.

use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use super::{Family, Glyphs, NAMED, PAD, Writing, Written, em};

/// A canvas out of the page, which draws each glyph in the first font of the list that the
/// browser finds on the system, else in its default monospace font, and each text in the first
/// font of its family that the browser finds.
pub struct CanvasFont {
  canvas: HtmlCanvasElement,
  context: CanvasRenderingContext2d,
}

/// Why the browser cannot draw the glyphs.
#[derive(Debug, thiserror::Error)]
pub enum Error {
  /// The page holds no document, or the browser gives no 2D context to a canvas.
  #[error("the browser gives no canvas to draw text on")]
  NoCanvas,
}

impl CanvasFont {
  /// Makes the canvas of the glyphs.
  pub fn new() -> Result<Self, Error> {
    let canvas = web_sys::window()
      .and_then(|window| window.document())
      .and_then(|document| document.create_element("canvas").ok())
      .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
      .ok_or(Error::NoCanvas)?;
    let context = canvas
      .get_context("2d")
      .ok()
      .flatten()
      .and_then(|context| context.dyn_into::<CanvasRenderingContext2d>().ok())
      .ok_or(Error::NoCanvas)?;
    Ok(Self { canvas, context })
  }

  /// Sizes the canvas to `size` pixels, which clears it and its stretch, and sets the font of its
  /// text.
  fn ready(&self, size: [u32; 2], font: &str) {
    self.canvas.set_width(size[0]);
    self.canvas.set_height(size[1]);
    self.context.set_font(font);
    self.context.set_fill_style_str("white");
  }

  /// The cover of each pixel of the canvas of `size` pixels, row by row.
  #[expect(
    clippy::expect_used,
    reason = "a canvas that holds only the text of the client gives its pixels"
  )]
  fn mask(&self, size: [u32; 2]) -> Vec<u8> {
    let [width, height] = size.map(f64::from);
    let pixels =
      self.context.get_image_data(0.0, 0.0, width, height).expect("the canvas gives its pixels");
    pixels.data().0.into_iter().skip(3).step_by(4).collect()
  }
}

impl Glyphs for CanvasFont {
  #[expect(
    clippy::expect_used,
    reason = "a canvas of at least 4 pixels on a side that holds only the text of the client \
              measures text and draws it"
  )]
  fn draw(&self, character: char, size: [u32; 2]) -> Vec<u8> {
    self.ready(size, &format!("bold {}px {}, monospace", em(size), NAMED.join(", ")));
    self.context.set_text_baseline("alphabetic");
    let text = character.to_string();
    let metrics = self.context.measure_text(&text).expect("the canvas measures text");
    let middle = f64::from(size[1]) / 2.0;
    let baseline =
      middle + (metrics.font_bounding_box_ascent() - metrics.font_bounding_box_descent()) / 2.0;
    self
      .context
      .fill_text(&text, f64::from(size[0]) / 2.0 - metrics.width() / 2.0, baseline)
      .expect("the canvas draws text");
    self.mask(size)
  }
}

impl Writing for CanvasFont {
  #[expect(
    clippy::expect_used,
    reason = "a canvas that holds only the text of the client measures it"
  )]
  fn width(&self, text: &str, family: Family, size: f64) -> f64 {
    self.context.set_font(&format!("{size}px {}", css(family)));
    self.context.measure_text(text).expect("the canvas measures text").width()
  }

  #[expect(
    clippy::expect_used,
    reason = "a canvas that holds only the text of the client measures text and draws it"
  )]
  fn write(&self, text: &str, family: Family, size: [f64; 2]) -> Written {
    let [across, size] = size;
    let stretch = across / size;
    let font = format!("{size}px {}", css(family));
    self.context.set_font(&font);
    self.context.set_text_baseline("alphabetic");
    let alphabetic = self.context.measure_text(text).expect("the canvas measures text");
    self.context.set_text_baseline("top");
    let metrics = self.context.measure_text(text).expect("the canvas measures text");
    let ascent = alphabetic.font_bounding_box_ascent() - metrics.font_bounding_box_ascent();
    let low = [
      (-metrics.actual_bounding_box_left() * stretch).min(0.0).floor(),
      (-metrics.actual_bounding_box_ascent()).min(0.0).floor(),
    ];
    let high = [
      (metrics.actual_bounding_box_right() * stretch).max(0.0).ceil(),
      metrics.actual_bounding_box_descent().max(0.0).ceil(),
    ];
    let origin = low.map(|at| f64::from(PAD) - at);
    let size = [0, 1].map(|axis| pixels(high[axis] - low[axis]) + 2 * PAD);
    self.ready(size, &font);
    self.context.set_text_baseline("top");
    self.context.set_text_align("left");
    self.context.scale(stretch, 1.0).expect("the canvas stretches its text");
    let start = origin[0] / stretch;
    self.context.fill_text(text, start, origin[1]).expect("the canvas draws text");
    let width = metrics.width() * stretch;
    Written { size, mask: self.mask(size), origin, width, ascent }
  }
}

/// The family as the font of a canvas names it.
fn css(family: Family) -> &'static str {
  match family {
    Family::Arial => "Arial, Helvetica, sans-serif",
    Family::Verdana => "Verdana, sans-serif",
    Family::SansSerif => "sans-serif",
  }
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "a side of the ink of a line of text is a whole number of pixels from 0, far under 2^32"
)]
fn pixels(value: f64) -> u32 {
  value as u32
}
