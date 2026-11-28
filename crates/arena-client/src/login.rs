//! The sign-in screen: a box in which the player types his name, then sends it with Enter or with
//! the button. The screen holds no font and no device: it gives the parts that draw it, in the
//! pixels of its box, from its top left corner.

use std::mem;

use arena_protocol::{Misnamed, NAME_MOST, named};
use winit::keyboard::{Key, NamedKey};

use crate::font::{Family, Font};
use crate::picture::{Anchor, Line, Mark};
use crate::stage::{Part, STAGE, fit};

/// The width and the height of the box, with no fault.
pub const SIZE: [f64; 2] = [288.0, 122.9];

const RADIUS: f64 = 4.5;
const LABEL: [f64; 2] = [15.0, 24.0];
const FIELD: [f64; 4] = [14.85, 42.5, 256.0, 20.8];
const BUTTON: [f64; 4] = [(SIZE[0] - 171.5) / 2.0, 86.3, 171.5, 21.0];
/// The part that the box grows down by when it shows a fault of one line.
const FAULT_BOX: [f64; 4] = [0.0, SIZE[1] - 10.0, SIZE[0], 32.0];
const FAULT_TEXT: [f64; 2] = [LABEL[0], SIZE[1] + 2.0];
/// The height that each further line of a fault adds to the box.
const FAULT_LINE: f64 = 14.0;
/// The width of a line of a fault: the box less the margin of the label on each side.
const FAULT_WIDTH: f64 = SIZE[0] - 2.0 * LABEL[0];
/// The frames of a blink of the caret: it shows in the first half.
const BLINK: u32 = 40;

const BACK: [u8; 3] = [0x22, 0x22, 0x22];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
const BLACK: [u8; 3] = [0x00, 0x00, 0x00];
const FAULT_FRAME: [u8; 3] = [0xe0, 0x31, 0x31];
const FAULT_INK: [u8; 3] = [0xff, 0x6b, 0x6b];
/// The top and the bottom colours of the gradient of a grey button, up, over and down.
pub(crate) const GREY: Looks = [
  [[0x9d, 0x9d, 0x9d], [0x6a, 0x6a, 0x6a]],
  [[0xc4, 0xc4, 0xc4], [0x6a, 0x6a, 0x6a]],
  [[0x6a, 0x6a, 0x6a], [0xbb, 0xbb, 0xbb]],
];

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

/// A part of the box that the pointer can press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
  Field,
  Button,
}

/// Why the screen does not let the player play yet. The box shows it under the button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
  /// The player sent no name.
  Empty,
  /// The player typed a character that a name does not hold.
  Character,
  /// The player typed a character past the [`NAME_MOST`] of a name.
  Long,
  /// A fighter of the game holds the name `asked`, so the server gives the player `given`.
  Taken {
    /// The name that the player sent.
    asked: String,
    /// The name that the server gives.
    given: String,
  },
  /// The server refused the player, or the client lost it, for this reason.
  Server(String),
}

/// What the player asks when he sends the box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
  /// He joins the game under this name.
  Join(String),
  /// He plays under the name that the server gave in place of a name that a fighter holds.
  Accept,
}

impl Fault {
  /// The message that the box shows.
  pub fn message(&self) -> String {
    match self {
      Self::Empty => "Type a name first.".to_owned(),
      Self::Character => "Only letters A to Z and digits.".to_owned(),
      Self::Long => format!("A name has {NAME_MOST} characters at most."),
      Self::Taken { asked, given } => format!("{asked} is taken: you play as {given}."),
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

  /// The fault that the box shows.
  pub fn fault(&self) -> Option<&Fault> {
    self.fault.as_ref()
  }

  /// Shows `fault` in the box, until the next key that the field takes.
  pub fn show(&mut self, fault: Fault) {
    self.fault = Some(fault);
  }

  /// Takes `key`, held with no modifier when `plain`: a letter or a digit goes into the field,
  /// Backspace takes the last character out, and Enter sends the box. Each key restarts the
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

  /// Moves the pointer to `at`, in the pixels of the box.
  pub fn point(&mut self, at: [f64; 2]) {
    self.hover = target(at);
  }

  /// Presses the button of the pointer at `at`.
  pub fn press(&mut self, at: [f64; 2]) {
    self.pressed = target(at);
    self.blink = 0;
  }

  /// Lets go the button of the pointer at `at`: a press and a release on the button send the box.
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

  /// The parts that draw the box, in their order: the ground, the button, the fault when the box
  /// shows one, the frame of the field, which a fault turns red, the text of the field, and its
  /// caret while it blinks on. `width` gives the advance in units of
  /// a text in a font and a size in units. The box grows down when it shows a fault, by
  /// one line for each line that the message wraps to: a message that is wider than the box wraps
  /// at its spaces, and a word that is wider than a line breaks between its characters.
  pub fn parts(&self, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let lines = self.lines(&width);
    let [x, y, w, h] = FIELD;
    let ground = vec![
      Mark::Round { rect: [0.0, 0.0, SIZE[0], SIZE[1]], radius: RADIUS, colour: BACK },
      text("Login name :", LABEL, 13.0, WHITE, Anchor::Top),
      Mark::Fill { rect: FIELD, colour: WHITE },
    ];
    let [bx, by, bw, bh] = BUTTON;
    let button = Some(Target::Button);
    let [top, bottom] = look(GREY, self.hover == button, self.pressed == button);
    let label = text("LOGIN !", [bx + bw / 2.0, by + bh / 2.0 + 0.5], 16.0, WHITE, Anchor::Centre);
    let mut parts = vec![
      Part { rect: [0.0, 0.0, SIZE[0], SIZE[1]], marks: ground },
      Part {
        rect: BUTTON,
        marks: vec![Mark::Gradient { rect: BUTTON, radius: 0.0, top, bottom }, label],
      },
    ];
    parts.extend((!lines.is_empty()).then(|| fault(&lines)));
    let (line, colour) = if lines.is_empty() { (1.0, BLACK) } else { (2.0, FAULT_FRAME) };
    let half = line / 2.0;
    let frame = Mark::Frame { rect: [x + half, y + half, w - line, h - line], width: line, colour };
    let typed = text(&self.value, [x + 4.0, y + 2.0], 15.0, BLACK, Anchor::Top);
    parts.push(Part { rect: FIELD, marks: vec![frame] });
    parts.push(Part { rect: [x + 1.0, y + 1.0, w - 2.0, h - 2.0], marks: vec![typed] });
    if self.blink < BLINK / 2 {
      let caret = (x + 4.0 + width(&self.value, Family::Arial.into(), 15.0) + 1.0).min(x + w - 3.0);
      let rect = [caret, y + 3.0, 1.0, h - 6.0];
      parts.push(Part { rect, marks: vec![Mark::Fill { rect, colour: BLACK }] });
    }
    parts
  }

  /// The lines of the message of the fault, each as wide as the box allows, or none with no fault.
  fn lines(&self, width: &impl Fn(&str, Font, f64) -> f64) -> Vec<String> {
    self.fault.as_ref().map_or_else(Vec::new, |fault| {
      wrap(&fault.message(), |line| width(line, Family::Arial.into(), 12.0) <= FAULT_WIDTH)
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
    match self.fault.take() {
      Some(Fault::Taken { .. }) => Some(Sent::Accept),
      _ if self.value.is_empty() => {
        self.fault = Some(Fault::Empty);
        None
      }
      _ => Some(Sent::Join(self.value.clone())),
    }
  }
}

/// The scale of the box on a window of `window` pixels, in pixels for each unit, and the pixel of
/// its top left corner: the box stands at the centre of the stage that [`fit`] places.
pub fn placed(window: [u32; 2]) -> (f64, [f64; 2]) {
  let (scale, stage) = fit(window);
  let corner = [(STAGE[0] - SIZE[0]) / 2.0, (STAGE[1] - SIZE[1]) / 2.0];
  (scale, [stage[0] + corner[0] * scale, stage[1] + corner[1] * scale])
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

/// The part of the box under `at`: the button first, then the field. Each holds its edges.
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

/// The part that the box grows down by to show `lines`, the lines of a fault, with the lines.
fn fault(lines: &[String]) -> Part {
  let [x, y, w, _] = FAULT_BOX;
  let rect = [x, y, w, grown(lines)];
  let mut marks = vec![Mark::Round { rect, radius: RADIUS, colour: BACK }];
  let mut at = FAULT_TEXT[1];
  for line in lines {
    marks.push(text(line, [FAULT_TEXT[0], at], 12.0, FAULT_INK, Anchor::Top));
    at += FAULT_LINE;
  }
  Part { rect, marks }
}

/// The height of the part that the box grows by to hold `lines`.
fn grown(lines: &[String]) -> f64 {
  lines.iter().skip(1).fold(FAULT_BOX[3], |height, _| height + FAULT_LINE)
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

#[cfg(test)]
mod tests;
