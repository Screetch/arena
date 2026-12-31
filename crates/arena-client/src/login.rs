//! The sign-in screen: the logo over a form in which the player types his name, then sends it with
//! Enter or with the button, on a dark window with a red glow. The screen holds no font and no
//! device: it gives the marks that draw it, the parts of the form in the units of the form, from
//! its top left corner, and the glow of the window, the halo and the logo in pixels of the window
//! or in units of the stage.

mod logo;

use std::mem;
use std::sync::LazyLock;

use arena_protocol::{Misnamed, NAME_MOST, named};
use winit::keyboard::{Key, NamedKey};

use crate::font::{Family, Font};
use crate::picture::{Anchor, Line, Mark, outline};
use crate::stage::{Part, STAGE, fit};

/// The width and the height of the form, with no fault.
pub const SIZE: [f64; 2] = [288.0, 71.0];
/// The width of the logo on the stage, and the gap between the logo and the form, in units.
pub const LOGO_W: f64 = 320.0;
const LOGO_GAP: f64 = 22.0;

const RADIUS: f64 = 4.5;
const LABEL: [f64; 2] = [SIZE[0] / 2.0, 0.0];
const FIELD: [f64; 4] = [54.0, 17.0, 180.0, 22.0];
const BUTTON: [f64; 4] = [(SIZE[0] - 90.0) / 2.0, 48.0, 90.0, 23.0];
/// The middle of the top of the first line of a fault, and the height of each line.
const FAULT_TEXT: [f64; 2] = [SIZE[0] / 2.0, SIZE[1] + 5.0];
const FAULT_LINE: f64 = 12.0;
const FAULT_SIZE: f64 = 10.0;
/// The frames of a blink of the caret: it shows in the first half.
const BLINK: u32 = 40;

/// The colour of the window under the glow.
pub const BACK: [u8; 3] = [0x0a, 0x05, 0x05];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
const INPUT: [u8; 3] = [0x22, 0x22, 0x22];
const RED: [u8; 3] = [0xe3, 0x02, 0x02];
const FAULT_FRAME: [u8; 3] = [0xe0, 0x31, 0x31];
const FAULT_INK: [u8; 3] = [0xff, 0x6b, 0x6b];
/// The blur of the glow of the field and of the button, in units, and its opacity.
const FIELD_GLOW: (f64, f64) = (10.0, 0.5);
const BUTTON_GLOW: (f64, f64) = (14.0, 0.45);
/// The top and the bottom colours of the gradient of a grey button, up, over and down.
pub(crate) const GREY: Looks = [
  [[0x9d, 0x9d, 0x9d], [0x6a, 0x6a, 0x6a]],
  [[0xc4, 0xc4, 0xc4], [0x6a, 0x6a, 0x6a]],
  [[0x6a, 0x6a, 0x6a], [0xbb, 0xbb, 0xbb]],
];
/// The looks of the red button of the form.
const REDS: Looks = [
  [[0xe3, 0x02, 0x02], [0x7d, 0x01, 0x01]],
  [[0xff, 0x2a, 0x2a], [0x97, 0x01, 0x01]],
  [[0x7d, 0x01, 0x01], [0xc0, 0x02, 0x02]],
];

/// The stops of the red glow of the window, each its place from the middle to the far corner,
/// its colour and its opacity.
pub const GLOW: [(f64, [u8; 3], f64); 4] = [
  (0.0, [110, 16, 16], 0.3),
  (0.35, [90, 13, 13], 0.26),
  (0.7, [60, 10, 10], 0.17),
  (1.0, [40, 6, 6], 0.08),
];
/// The stops of the halo about the logo, each its place from the middle to the edge, its colour
/// and its opacity.
pub const HALO: [(f64, [u8; 3], f64); 4] = [
  (0.0, [200, 40, 40], 0.22),
  (0.4, [160, 25, 25], 0.12),
  (0.75, [110, 16, 16], 0.04),
  (1.0, [110, 16, 16], 0.0),
];
/// The half width of the halo, in units. Its half height is half of it.
const HALO_RADIUS: f64 = LOGO_W * 1.1;
/// The glow of the strokes of the logo: its blur in units, as a canvas blurs a shadow, its colour
/// and its opacity.
pub const SHINE: (f64, [u8; 3], f64) = (44.0, [237, 91, 91], 0.3);

/// The logo, as its file holds it, which a test reads whole.
#[expect(clippy::expect_used, reason = "a test reads the file of the logo with no refusal")]
static LOGO: LazyLock<logo::Logo> =
  LazyLock::new(|| logo::read(logo::SVG).expect("the file of the logo holds only what it reads"));

/// The top and the bottom colours of the gradient of a button in each of its looks: up, over and
/// down.
pub(crate) type Looks = [[[u8; 3]; 2]; 3];

/// The sign-in screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Login {
  value: String,
  hover: Option<Target>,
  pressed: Option<Target>,
  blink: u32,
  fault: Option<Fault>,
}

/// A part of the form that the pointer can press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
  Field,
  Button,
}

/// Why the screen does not let the player play yet. The form shows it under the button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
  /// The player sent no name.
  Empty,
  /// The player typed a character that a name does not hold.
  Character,
  /// The player typed a character past the [`NAME_MOST`] of a name.
  Long,
  /// The server refused the player, or the client lost it, for this reason.
  Server(String),
}

/// What the player asks when he sends the form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
  /// He joins the game under this name.
  Join(String),
}

impl Fault {
  /// The message that the form shows.
  pub fn message(&self) -> String {
    match self {
      Self::Empty => "Type a name first.".to_owned(),
      Self::Character => "A name has only letters A to Z.".to_owned(),
      Self::Long => format!("A name has {NAME_MOST} characters at most."),
      Self::Server(why) => why.clone(),
    }
  }
}

impl Login {
  /// The screen with `name` in its field, which holds only the characters of a name that it
  /// allows, and no fault.
  pub fn new(name: &str) -> Self {
    let mut login = Self::default();
    for character in name.chars() {
      login.typed(character);
    }
    login.fault = None;
    login
  }

  /// The name in the field.
  pub fn name(&self) -> &str {
    &self.value
  }

  /// The fault that the form shows.
  pub fn fault(&self) -> Option<&Fault> {
    self.fault.as_ref()
  }

  /// Shows `fault` in the form, until the next key that the field takes.
  pub fn show(&mut self, fault: Fault) {
    self.fault = Some(fault);
  }

  /// Takes `key`, held with no modifier when `plain`: a letter goes into the field,
  /// Backspace takes the last character out, and Enter sends the form. Each key restarts the
  /// blink of the caret. A key that changes the field clears the fault.
  pub fn key(&mut self, key: &Key, plain: bool) -> Option<Sent> {
    self.blink = 0;
    match key {
      Key::Named(NamedKey::Backspace) => {
        self.value.pop();
        self.fault = None;
        None
      }
      Key::Named(NamedKey::Enter) => self.send(),
      Key::Named(NamedKey::Space) if plain => {
        self.typed(' ');
        None
      }
      Key::Character(text) if plain => {
        let mut characters = text.chars();
        if let (Some(character), None) = (characters.next(), characters.next()) {
          self.typed(character);
        }
        None
      }
      _ => None,
    }
  }

  /// Moves the pointer to `at`, in the units of the form.
  pub fn point(&mut self, at: [f64; 2]) {
    self.hover = target(at);
  }

  /// Presses the button of the pointer at `at`.
  pub fn press(&mut self, at: [f64; 2]) {
    self.pressed = target(at);
    self.blink = 0;
  }

  /// Lets go the button of the pointer at `at`: a press and a release on the button send the form.
  pub fn release(&mut self, at: [f64; 2]) -> Option<Sent> {
    let hit = self.pressed == Some(Target::Button) && target(at) == Some(Target::Button);
    self.pressed = None;
    self.hover = target(at);
    if hit { self.send() } else { None }
  }

  /// Plays one frame of the blink of the caret.
  pub fn tick(&mut self) {
    self.blink = (self.blink + 1) % BLINK;
  }

  /// The parts that draw the form at `scale` pixels for each unit, in their order: the label, the
  /// field with its red glow and its border, which a fault turns wider and red and which then
  /// loses its glow, the text of the field, its caret while it blinks on, the red button with its
  /// glow, and each line of the fault. `width` gives the advance in units of a text in a font and
  /// a size in units. A message that is wider than the form wraps at its spaces, and a word that is
  /// wider than a line breaks between its characters.
  pub fn parts(&self, scale: f64, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let label = bold("Login name :", [LABEL[0], LABEL[1] + 5.0], 10.0, Anchor::Centre);
    let mut parts = vec![Part { rect: [0.0, 0.0, SIZE[0], 10.0], marks: vec![label] }];
    let [x, y, w, h] = FIELD;
    let faulty = self.fault.is_some();
    let (line, colour) = if faulty { (2.0, FAULT_FRAME) } else { (1.0, RED) };
    let half = line / 2.0;
    let edge = outline([x + half, y + half, w - line, h - line], RADIUS);
    let mut field = Vec::new();
    if !faulty {
      field.push(glow(FIELD, FIELD_GLOW, scale));
    }
    field.push(Mark::Round { rect: FIELD, radius: RADIUS, colour: INPUT });
    field.push(Mark::Stroke { segments: edge, width: line, colour });
    let reach = if faulty { 0.0 } else { 1.5 * FIELD_GLOW.0 };
    parts.push(Part { rect: grown(FIELD, reach), marks: field });
    let inside = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
    if !self.value.is_empty() {
      let typed = text(&self.value, [x + 6.0, y + h / 2.0 + 0.5], 11.0, WHITE, Anchor::Middle);
      parts.push(Part {
        rect: inside,
        marks: vec![Mark::Clipped { rect: inside, marks: vec![typed] }],
      });
    }
    if self.blink < BLINK / 2 {
      let caret = (x + 6.0 + width(&self.value, Family::Arial.into(), 11.0) + 1.0).min(x + w - 4.0);
      let rect = [caret, y + 5.0, 1.0, h - 10.0];
      parts.push(Part { rect, marks: vec![Mark::Fill { rect, colour: WHITE }] });
    }
    let [bx, by, bw, bh] = BUTTON;
    let button = Some(Target::Button);
    let [top, bottom] = look(REDS, self.hover == button, self.pressed == button);
    let label = bold("LOGIN !", [bx + bw / 2.0, by + bh / 2.0 + 0.5], 11.0, Anchor::Centre);
    let marks = vec![
      glow(BUTTON, BUTTON_GLOW, scale),
      Mark::Gradient { rect: BUTTON, radius: RADIUS, top, bottom },
      label,
    ];
    parts.push(Part { rect: grown(BUTTON, 1.5 * BUTTON_GLOW.0), marks });
    for (at, line) in (0_u32..).zip(self.lines(&width)) {
      let top = FAULT_TEXT[1] + f64::from(at) * FAULT_LINE;
      let mark =
        text(&line, [FAULT_TEXT[0], top + FAULT_SIZE / 2.0], FAULT_SIZE, FAULT_INK, Anchor::Centre);
      parts.push(Part { rect: [0.0, top, SIZE[0], FAULT_LINE], marks: vec![mark] });
    }
    parts
  }

  /// The lines of the message of the fault, each as wide as the form, or none with no fault.
  fn lines(&self, width: &impl Fn(&str, Font, f64) -> f64) -> Vec<String> {
    self.fault.as_ref().map_or_else(Vec::new, |fault| {
      wrap(&fault.message(), |line| width(line, Family::Arial.into(), FAULT_SIZE) <= SIZE[0])
    })
  }

  /// Adds `character` to the field when the name that it makes keeps the rules of the names, and
  /// else shows the rule that it breaks.
  fn typed(&mut self, character: char) {
    let mut name = self.value.clone();
    name.push(character);
    self.fault = match named(&name) {
      Ok(()) => {
        self.value = name;
        None
      }
      Err(Misnamed::Long) => Some(Fault::Long),
      Err(Misnamed::Empty | Misnamed::Character) => Some(Fault::Character),
    };
  }

  fn send(&mut self) -> Option<Sent> {
    self.fault = self.value.is_empty().then_some(Fault::Empty);
    self.fault.is_none().then(|| Sent::Join(self.value.clone()))
  }
}

/// The rectangle of the logo on the stage, in units: the logo and the form under it stand
/// together at the middle of the stage.
pub fn logo_rect() -> [f64; 4] {
  let height = LOGO_W * LOGO.size[1] / LOGO.size[0];
  let top = (STAGE[1] - (height + LOGO_GAP + SIZE[1])) / 2.0;
  [(STAGE[0] - LOGO_W) / 2.0, top, LOGO_W, height]
}

/// The marks of the logo on the stage, in units, in the order of its file. Each shape of the file
/// is one polygon, in a [`Mark::Multiply`] when its group multiplies and in a [`Mark::Faded`] at
/// the opacity of its fill.
pub fn logo() -> Vec<Mark> {
  let [left, top, width, _] = logo_rect();
  let scale = width / LOGO.size[0];
  (LOGO.shapes.iter())
    .map(|shape| {
      let points = shape.points.iter().map(|[x, y]| [left + x * scale, top + y * scale]).collect();
      let mark = Mark::Polygon { points, colour: shape.colour };
      let mark = if shape.multiply { Mark::Multiply(vec![mark]) } else { mark };
      if shape.opacity < 1.0 {
        Mark::Faded { opacity: shape.opacity, marks: vec![mark] }
      } else {
        mark
      }
    })
    .collect()
}

/// The scale of the form on a window of `window` pixels, in pixels for each unit, and the pixel
/// of its top left corner: the form stands under the logo, on the stage that [`fit`] places.
pub fn placed(window: [u32; 2]) -> (f64, [f64; 2]) {
  let (scale, stage) = fit(window);
  let [_, top, _, height] = logo_rect();
  let corner = [(STAGE[0] - SIZE[0]) / 2.0, top + height + LOGO_GAP];
  (scale, [stage[0] + corner[0] * scale, stage[1] + corner[1] * scale])
}

/// The middle of the red glow of a window of `window` pixels and its radius, in pixels: the middle
/// of the stage at 35 percent of its height, and the distance from it to the far corner of the
/// window.
pub fn glowing(window: [u32; 2]) -> ([f64; 2], f64) {
  let (scale, stage) = fit(window);
  let centre = [stage[0] + STAGE[0] / 2.0 * scale, stage[1] + STAGE[1] * 0.35 * scale];
  let [width, height] = window.map(f64::from);
  let far = [centre[0].max(width - centre[0]), centre[1].max(height - centre[1])];
  (centre, far[0].hypot(far[1]))
}

/// The middle of the halo of the logo on a window of `window` pixels and its half width, in
/// pixels. The halo is half as high as it is wide.
pub fn halo(window: [u32; 2]) -> ([f64; 2], f64) {
  let (scale, stage) = fit(window);
  let [left, top, width, height] = logo_rect();
  let centre = [left + width / 2.0, top + height / 2.0];
  ([stage[0] + centre[0] * scale, stage[1] + centre[1] * scale], HALO_RADIUS * scale)
}

/// The top and the bottom colours of the gradient of a button of `looks`: over it while the
/// pointer stands `over` it, and down while the pointer also `pressed` it.
pub(crate) fn look(looks: Looks, over: bool, pressed: bool) -> [[u8; 3]; 2] {
  let [up, over_it, down] = looks;
  match (over, pressed) {
    (true, true) => down,
    (true, false) => over_it,
    (false, _) => up,
  }
}

/// The part of the form under `at`: the button first, then the field. Each holds its edges.
fn target(at: [f64; 2]) -> Option<Target> {
  let inside =
    |[x, y, w, h]: [f64; 4]| (x..=x + w).contains(&at[0]) && (y..=y + h).contains(&at[1]);
  if inside(BUTTON) {
    Some(Target::Button)
  } else if inside(FIELD) {
    Some(Target::Field)
  } else {
    None
  }
}

/// The red glow of `rect` with the blur in units and the opacity of `(blur, opacity)`, at `scale`
/// pixels for each unit.
fn glow(rect: [f64; 4], (blur, opacity): (f64, f64), scale: f64) -> Mark {
  Mark::Faded { opacity, marks: vec![Mark::Glow { rect, blur: blur * scale, colour: RED }] }
}

/// `rect` grown by `reach` on each side.
fn grown([x, y, w, h]: [f64; 4], reach: f64) -> [f64; 4] {
  [x - reach, y - reach, w + 2.0 * reach, h + 2.0 * reach]
}

/// The lines of `text`, each one that `fits`: it breaks at the spaces, and breaks a word between
/// its characters when the word alone does not fit. A character that does not fit alone stands
/// alone on its line. The result holds at least one line.
fn wrap(text: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
  let mut lines = Vec::new();
  let mut line = String::new();
  for word in text.split_whitespace() {
    let joined = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
    if fits(&joined) {
      line = joined;
      continue;
    }
    if !line.is_empty() {
      lines.push(mem::take(&mut line));
    }
    for character in word.chars() {
      line.push(character);
      if !fits(&line) && line.chars().count() > 1 {
        line.pop();
        lines.push(mem::replace(&mut line, character.to_string()));
      }
    }
  }
  lines.push(line);
  lines
}

fn text(text: &str, at: [f64; 2], size: f64, colour: [u8; 3], anchor: Anchor) -> Mark {
  Mark::Text(Line { text: text.to_owned(), at, font: Family::Arial.into(), size, colour, anchor })
}

/// A text in bold Arial.
fn bold(text: &str, at: [f64; 2], size: f64, anchor: Anchor) -> Mark {
  let font = Font { bold: true, ..Family::Arial.into() };
  Mark::Text(Line { text: text.to_owned(), at, font, size, colour: WHITE, anchor })
}

#[cfg(test)]
mod tests;
