//! The screen of a player whose fighter is down: the veil at full opacity over the whole view, and
//! over it, in white, the title, the name of the killer of the fighter, or `suicide` when it has
//! none, and the word of the corner. The veil stretches to the view in x and in y apart, but its
//! texts keep their shape: each text takes one scale in x and in y, the least of the two
//! stretches, with the middle of the stage at the middle of the view and its line at its
//! stretched place. The title and the name cast a black shadow, whose blur grows with that scale.
use crate::font::{Family, Writing};
use crate::picture::Picture;
use crate::veil::{self, STAGE};

/// A row of glyphs at their own places: the size of their font, their baseline, whether they cast a
/// shadow, and each glyph with its left edge, in the units of the stage.
struct Row {
  size: f64,
  baseline: f64,
  shadow: bool,
  glyphs: &'static [(char, f64)],
}

const TITLE: Row = Row {
  size: 36.9664,
  baseline: 68.0,
  shadow: true,
  glyphs: &[
    ('Y', 181.1),
    ('o', 201.5),
    ('u', 223.95),
    ('w', 260.35),
    ('e', 290.65),
    ('r', 312.7),
    ('e', 328.5),
    ('k', 363.55),
    ('i', 385.45),
    ('l', 395.6),
    ('l', 405.75),
    ('e', 415.9),
    ('d', 437.95),
    ('b', 474.0),
    ('y', 496.95),
  ],
};

const CORNER: Row = Row {
  size: 11.9808,
  baseline: 14.65,
  shadow: false,
  glyphs: &[
    ('K', 333.95),
    ('i', 342.25),
    ('l', 345.55),
    ('l', 348.85),
    ('C', 352.15),
    ('a', 360.55),
    ('m', 367.75),
  ],
};

/// The size of the font of the name of the killer, and the middle of the name and the top of its
/// em box, in the units of the stage.
const NAME: (f64, [f64; 2]) = (62.0, [351.475, 73.0]);

/// The name of the killer of a fighter that killed itself or left the world.
const ALONE: &str = "suicide";

/// The blur of a shadow, in pixels, for each pixel of the scale of the texts.
const BLUR: f64 = 5.0;

/// A text of the screen, in the pixels of the view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Text {
  pub(crate) words: String,
  /// The left edge of the text and its baseline, or the middle of the text and the top of its em
  /// box when `centred`.
  pub(crate) at: [f64; 2],
  /// The size of its font.
  pub(crate) size: f64,
  pub(crate) centred: bool,
  /// The blur of its black shadow, or 0 for no shadow.
  pub(crate) blur: f64,
}

/// The texts of the screen on a view of `size` pixels, in the order that they cover each other,
/// with the name of the killer, if any.
pub(crate) fn texts(size: [u32; 2], killer: Option<&str>) -> Vec<Text> {
  let stretch = [0, 1].map(|axis| f64::from(size[axis]) / STAGE[axis]);
  let scale = stretch[0].min(stretch[1]);
  let middle = f64::from(size[0]) / 2.0;
  let text = |words: String, [x, y]: [f64; 2], font: f64, centred: bool, shadow: bool| Text {
    words,
    at: [middle + scale * (x - STAGE[0] / 2.0), y * stretch[1]],
    size: scale * font,
    centred,
    blur: if shadow { BLUR * scale } else { 0.0 },
  };
  let row = |row: &Row| -> Vec<Text> {
    let glyph = |&(glyph, x): &(char, f64)| {
      text(glyph.to_string(), [x, row.baseline], row.size, false, row.shadow)
    };
    row.glyphs.iter().map(glyph).collect()
  };
  let (name_size, at) = NAME;
  let name = text(killer.unwrap_or(ALONE).to_owned(), at, name_size, true, true);
  [row(&TITLE), vec![name], row(&CORNER)].concat()
}

/// The screen on a view of `size` pixels, with the name of the killer, if any, in Verdana, else the
/// sans-serif font of the system, as `writing` draws it.
pub(crate) fn picture(size: [u32; 2], killer: Option<&str>, writing: &impl Writing) -> Picture {
  let mut picture = veil::picture(size);
  for text in texts(size, killer) {
    let written = writing.write(&text.words, Family::Verdana.into(), text.size);
    let [x, y] = text.at;
    let at = if text.centred { [x - written.width / 2.0, y] } else { [x, y - written.ascent] };
    if text.blur > 0.0 {
      picture.shadow(&written, at, text.blur / 2.0, [0; 3], 1.0);
    }
    picture.text(&written, at, [255; 3]);
  }
  picture
}

#[cfg(test)]
mod tests;
