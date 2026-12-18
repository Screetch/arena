//! The fonts of a system, drawn from the files of the fonts of the system.

use ab_glyph::{Font as _, FontVec, GlyphId, PxScale, PxScaleFont, ScaleFont, point};
use fontdb::{Database, Family as Named, Query, Weight};

use super::{Family, Font, Glyphs, NAMED, PAD, Writing, Written, em};

/// The fonts of the system that the client draws with: a bold monospace font for the cells, and a
/// normal and a bold font for each [`Family`] of the text.
///
/// The monospace font is Menlo, else Consolas, else the default monospace font of the system. A
/// family of the text takes the face of its first font that the system holds whose weight is
/// nearest to the weight that the text asks. When the system holds none, the font is a face of
/// the right kind, monospace or not, whose name holds `Sans` first, and whose weight is nearest to
/// the weight that the font asks: bold for the cells, normal or bold for the text.
pub struct SystemFont {
  mono: Face,
  /// The normal face, then the bold face, of each family.
  arial: [Face; 2],
  verdana: [Face; 2],
  sans: [Face; 2],
}

struct Face {
  name: String,
  font: FontVec,
}

/// A line of text in a font: its glyphs, with the top left corner of its em box at the origin,
/// and its advance.
struct Laid<'a> {
  font: PxScaleFont<&'a FontVec>,
  glyphs: Vec<ab_glyph::Glyph>,
  width: f32,
  /// The depth of the baseline under the top of the em box.
  top: f32,
}

/// Why no font of the system can draw the glyphs.
#[derive(Debug, thiserror::Error)]
pub enum Error {
  /// The system holds no font of the kind that it names, as monospace.
  #[error("the system holds no {0} font")]
  NoFont(&'static str),
  /// The file of the font cannot be read.
  #[error("the file of the font {0} cannot be read")]
  Unread(String),
  /// The file of the font holds no font that can be read.
  #[error("the font {name} is not valid")]
  Invalid {
    /// The name of the font.
    name: String,
    /// The fault of the font.
    source: ab_glyph::InvalidFont,
  },
}

impl SystemFont {
  /// Finds the fonts in the fonts of the system, and reads them.
  pub fn find() -> Result<Self, Error> {
    let mut fonts = Database::new();
    fonts.load_system_fonts();
    Self::among(&fonts)
  }

  /// The PostScript name of the monospace font, as `Menlo-Bold`.
  pub fn name(&self) -> &str {
    &self.mono.name
  }

  /// The PostScript name of `font`, as `ArialMT`.
  pub fn text(&self, font: Font) -> &str {
    &self.face(font).name
  }

  fn among(fonts: &Database) -> Result<Self, Error> {
    let mono = [Named::Name(NAMED[0]), Named::Name(NAMED[1]), Named::Monospace];
    let mono = chosen(fonts, &mono, Weight::BOLD, true)?;
    let weights = |families: &[Named<'_>]| -> Result<[Face; 2], Error> {
      let normal = chosen(fonts, families, Weight::NORMAL, false)?;
      Ok([normal, chosen(fonts, families, Weight::BOLD, false)?])
    };
    let arial = weights(&[Named::Name("Arial"), Named::Name("Helvetica"), Named::SansSerif])?;
    let sans = weights(&[Named::SansSerif])?;
    let verdana = weights(&[Named::Name("Verdana"), Named::SansSerif])?;
    Ok(Self { mono, arial, verdana, sans })
  }

  fn face(&self, font: Font) -> &Face {
    let faces = match font.family {
      Family::Monospace => return &self.mono,
      Family::Arial => &self.arial,
      Family::Verdana => &self.verdana,
      Family::SansSerif => &self.sans,
    };
    &faces[usize::from(font.bold)]
  }

  /// The line of `text` in `font` whose em is `size` pixels.
  fn laid(&self, text: &str, font: Font, size: f64) -> Laid<'_> {
    let font = &self.face(font).font;
    let em = single(size);
    let scaled = scaled(font, em);
    let (ascent, descent) = (font.ascent_unscaled(), font.descent_unscaled());
    let top = em * ascent / (ascent - descent);
    let (mut glyphs, mut pen, mut last) = (Vec::new(), 0.0, None::<GlyphId>);
    for character in text.chars() {
      let id = scaled.glyph_id(character);
      if let Some(last) = last {
        pen += scaled.kern(last, id);
      }
      glyphs.push(id.with_scale_and_position(scaled.scale(), point(pen, top)));
      pen += scaled.h_advance(id);
      last = Some(id);
    }
    Laid { font: scaled, glyphs, width: pen, top }
  }
}

/// The face of the first of `families` that `fonts` hold, else the face of the kind `monospaced`
/// whose name holds `Sans` first, and whose weight is nearest to `weight`.
fn chosen(
  fonts: &Database,
  families: &[Named<'_>],
  weight: Weight,
  monospaced: bool,
) -> Result<Face, Error> {
  let query = Query { families, weight, ..Query::default() };
  let kind = if monospaced { "monospace" } else { "sans-serif" };
  let info = fonts
    .query(&query)
    .and_then(|id| fonts.face(id))
    .or_else(|| {
      let faces = fonts.faces().filter(|face| face.monospaced == monospaced);
      faces.min_by_key(|face| {
        let sans = face.families.iter().any(|(name, _)| name.contains("Sans"));
        (!sans, face.weight.0.abs_diff(weight.0))
      })
    })
    .ok_or(Error::NoFont(kind))?;
  let name = info.post_script_name.clone();
  match fonts
    .with_face_data(info.id, |data, index| FontVec::try_from_vec_and_index(data.to_vec(), index))
  {
    Some(Ok(font)) => Ok(Face { name, font }),
    Some(Err(source)) => Err(Error::Invalid { name, source }),
    None => Err(Error::Unread(name)),
  }
}

/// `font` at an em of `em` pixels.
fn scaled(font: &FontVec, em: f32) -> PxScaleFont<&FontVec> {
  let units = font.units_per_em().unwrap_or(1.0);
  font.as_scaled(PxScale::from(em * font.height_unscaled() / units))
}

impl Glyphs for SystemFont {
  fn draw(&self, character: char, size: [u32; 2]) -> Vec<u8> {
    let [width, height] = size.map(float);
    let font = scaled(&self.mono.font, em(size));
    let mut glyph = font.scaled_glyph(character);
    glyph.position = point(
      width / 2.0 - font.h_advance(glyph.id) / 2.0,
      height / 2.0 + f32::midpoint(font.ascent(), font.descent()),
    );
    let mut mask = vec![0; (size[0] * size[1]) as usize];
    if let Some(outline) = font.outline_glyph(glyph) {
      let bounds = outline.px_bounds();
      outline.draw(|x, y, coverage| {
        let (x, y) = (bounds.min.x + float(x), bounds.min.y + float(y));
        if (0.0..width).contains(&x) && (0.0..height).contains(&y) {
          mask[(whole(y) * size[0] + whole(x)) as usize] = byte(coverage);
        }
      });
    }
    mask
  }
}

impl Writing for SystemFont {
  fn width(&self, text: &str, font: Font, size: f64) -> f64 {
    f64::from(self.laid(text, font, size).width)
  }

  fn write(&self, text: &str, font: Font, size: f64) -> Written {
    let Laid { font, glyphs, width, top } = self.laid(text, font, size);
    let outlines: Vec<_> =
      glyphs.into_iter().filter_map(|glyph| font.outline_glyph(glyph)).collect();
    let (mut low, mut high) = ([0.0_f32; 2], [0.0_f32; 2]);
    for outline in &outlines {
      let bounds = outline.px_bounds();
      low = [low[0].min(bounds.min.x), low[1].min(bounds.min.y)];
      high = [high[0].max(bounds.max.x), high[1].max(bounds.max.y)];
    }
    let shift = low.map(|at| float(PAD) - at.floor());
    let size = [0, 1].map(|axis| whole(high[axis].ceil() - low[axis].floor()) + 2 * PAD);
    let mut mask = vec![0_u8; (size[0] * size[1]) as usize];
    for outline in &outlines {
      let bounds = outline.px_bounds();
      outline.draw(|x, y, coverage| {
        let at = [bounds.min.x + float(x) + shift[0], bounds.min.y + float(y) + shift[1]];
        let pixel = &mut mask[(whole(at[1]) * size[0] + whole(at[0])) as usize];
        let held = f32::from(*pixel) / 255.0;
        *pixel = byte(held + coverage * (1.0 - held));
      });
    }
    let (origin, width, ascent) = (shift.map(f64::from), f64::from(width), f64::from(top));
    Written { size, mask, origin, width, ascent }
  }
}

#[expect(clippy::cast_precision_loss, reason = "a pixel of a drawing is far under 2^24")]
fn float(pixels: u32) -> f32 {
  pixels as f32
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "each caller gives a whole pixel of a drawing, from 0 and far under 2^32"
)]
fn whole(value: f32) -> u32 {
  value as u32
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "a coverage lies from 0 to 1"
)]
fn byte(coverage: f32) -> u8 {
  (coverage * 255.0).round() as u8
}

#[expect(clippy::cast_possible_truncation, reason = "the size of a text is a few pixels")]
fn single(value: f64) -> f32 {
  value as f32
}

#[cfg(test)]
mod tests {
  use std::path::PathBuf;
  use std::sync::Arc;

  use fontdb::{Database, FaceInfo, ID, Language, Source, Stretch, Style, Weight};

  use super::{Error, SystemFont};
  use crate::cells::RAMP;
  use crate::font::{Family, Font, Glyphs, PAD, Writing};

  fn face(family: &str, monospaced: bool, source: Source) -> FaceInfo {
    FaceInfo {
      id: ID::dummy(),
      source,
      index: 0,
      families: vec![(family.to_owned(), Language::English_UnitedStates)],
      post_script_name: format!("{}-Bold", family.replace(' ', "")),
      style: Style::Normal,
      weight: Weight::BOLD,
      stretch: Stretch::Normal,
      monospaced,
    }
  }

  fn holding(family: &str, monospaced: bool, source: Source) -> Database {
    let mut fonts = Database::new();
    fonts.push_face_info(face(family, monospaced, source));
    fonts
  }

  /// The monospace faces of the system alone.
  fn monospace() -> Database {
    let mut fonts = Database::new();
    fonts.load_system_fonts();
    let plain: Vec<ID> =
      fonts.faces().filter(|face| !face.monospaced).map(|face| face.id).collect();
    for id in plain {
      fonts.remove_face(id);
    }
    fonts
  }

  fn text() -> Source {
    Source::Binary(Arc::new(b"not a font".to_vec()))
  }

  #[test]
  fn the_font_of_the_system_draws_each_character_of_the_ramp_but_the_space() {
    let font = SystemFont::find().expect("the system holds a monospace font");
    assert!(!font.name().is_empty());
    let ink = |character: char| {
      let mask = font.draw(character, [16, 16]);
      assert_eq!(mask.len(), 256, "{character}");
      mask.iter().map(|&coverage| u32::from(coverage)).sum::<u32>()
    };
    for (level, &character) in RAMP.iter().enumerate() {
      assert_eq!(ink(character) == 0, level == 0, "{character}");
    }
    assert!(ink('.') < ink('@'));
    let narrow = font.draw('@', [3, 4]);
    assert_eq!(narrow.len(), 12);
    assert!(narrow.iter().any(|&coverage| coverage > 0));
  }

  /// Each family of the text, normal and bold, draws its ink about its origin, and the bold of a
  /// family is another face, whose letters take more ink.
  #[test]
  fn the_text_of_a_screen_draws_its_ink_about_its_origin_with_its_advance() {
    let font = SystemFont::find().expect("the system holds its fonts");
    let ink = |written: &crate::font::Written| written.mask.iter().map(|&at| u32::from(at)).sum();
    for family in [Family::Arial, Family::Verdana, Family::SansSerif] {
      let mut inks: Vec<u32> = Vec::new();
      for bold in [false, true] {
        let text = Font { family, bold };
        assert!(!font.text(text).is_empty());
        let written = font.write("Hello", text, 15.0);
        let [width, height] = written.size;
        assert_eq!(written.mask.len(), (width * height) as usize);
        inks.push(ink(&written));
        assert!((written.width - font.width("Hello", text, 15.0)).abs() < 1e-9);
        assert!(written.width > font.width("Hell", text, 15.0));
        assert!(written.origin.iter().all(|&at| at >= f64::from(PAD)));
      }
      assert!(0 < inks[0] && inks[0] < inks[1], "{family:?}: {inks:?}");
    }
    let empty = font.write("", Family::Arial.into(), 12.0);
    assert_eq!((empty.size, empty.origin, empty.width), ([8, 8], [4.0, 4.0], 0.0));
    assert_eq!(empty.mask, vec![0; 64]);
  }

  fn fault(fonts: &Database) -> Option<String> {
    SystemFont::among(fonts).err().as_ref().map(Error::to_string)
  }

  #[test]
  fn a_system_with_no_monospace_font_gives_no_font() {
    let none = Some("the system holds no monospace font");
    assert_eq!(fault(&Database::new()).as_deref(), none);
    assert_eq!(fault(&holding("Plain Sans", false, text())).as_deref(), none);
  }

  #[test]
  fn a_system_with_only_monospace_faces_gives_no_font_for_the_text() {
    assert_eq!(fault(&monospace()).as_deref(), Some("the system holds no sans-serif font"));
  }

  #[test]
  fn a_family_of_the_text_whose_font_is_not_valid_gives_its_name_in_the_error() {
    let mut fonts = monospace();
    let source = fonts.faces().next().expect("a monospace face").source.clone();
    fonts.push_face_info(face("Arial", false, source));
    fonts.push_face_info(face("Plain Sans", false, text()));
    fonts.set_sans_serif_family("Plain Sans");
    assert_eq!(fault(&fonts).as_deref(), Some("the font PlainSans-Bold is not valid"));
  }

  #[test]
  fn a_verdana_that_is_not_valid_gives_its_name_in_the_error() {
    let mut fonts = monospace();
    let source = fonts.faces().next().expect("a monospace face").source.clone();
    fonts.push_face_info(face("Arial", false, source));
    fonts.set_sans_serif_family("Arial");
    fonts.push_face_info(face("Verdana", false, text()));
    assert_eq!(fault(&fonts).as_deref(), Some("the font Verdana-Bold is not valid"));
  }

  #[test]
  fn a_bold_face_that_is_not_valid_gives_its_name_in_the_error() {
    let mut fonts = monospace();
    let source = fonts.faces().next().expect("a monospace face").source.clone();
    let name = "ArialMT".to_owned();
    let normal = face("Arial", false, source);
    fonts.push_face_info(FaceInfo { weight: Weight::NORMAL, post_script_name: name, ..normal });
    fonts.push_face_info(face("Arial", false, text()));
    assert_eq!(fault(&fonts).as_deref(), Some("the font Arial-Bold is not valid"));
  }

  #[test]
  fn a_monospace_face_stands_for_a_default_that_the_system_does_not_hold() {
    let other = holding("Plain Mono", true, text());
    assert_eq!(fault(&other).as_deref(), Some("the font PlainMono-Bold is not valid"));
  }

  #[test]
  fn a_font_whose_file_is_gone_or_not_a_font_gives_its_name_in_the_error() {
    let gone = holding("Menlo", true, Source::File(PathBuf::from("/no/such/folder/menlo.ttc")));
    assert_eq!(fault(&gone).as_deref(), Some("the file of the font Menlo-Bold cannot be read"));
    let text = holding("Menlo", true, text());
    assert_eq!(fault(&text).as_deref(), Some("the font Menlo-Bold is not valid"));
  }

  /// The monospace family writes in the bold monospace face of the cells, bold or not.
  #[test]
  fn the_monospace_family_writes_in_the_face_of_the_cells() {
    let font = SystemFont::find().expect("the system holds its fonts");
    let mono = Font { family: Family::Monospace, bold: false };
    assert_eq!(font.text(mono), font.name());
    assert!(font.write("~", mono, 9.0).mask.iter().any(|&coverage| coverage > 0));
  }
}
