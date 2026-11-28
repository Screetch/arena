//! The menu that Escape opens in a room, over the view of the world, which goes on under it: the
//! buttons that close it and that take the player back to the lobby, the sound and the graphics,
//! the players of the room with the settings that its creator rules, and the help of the keys. The
//! menu holds no font and no device: it gives the parts that draw it on the stage, from its top
//! left corner, in its units, as the lobby does. The cards of the classes and the box of their
//! powers take the rectangles [`CARDS`] and [`POWERS`] of the top panel.

use std::f64::consts::TAU;

use arena_protocol::{Change, Declined, Member};
use arena_sim::moves::Id;
use winit::keyboard::{Key, NamedKey};

use crate::creation::{LIST_EDGE, MODES, alone, combo, maps, named, said};
use crate::font::Family;
use crate::lobby::{Cursor, GREEN, bars, dim, glowing, label, text};
use crate::login::{GREY, Looks, look};
use crate::picture::{Anchor, Line, Mark, curve, outline};
use crate::stage::{Part, STAGE, sentence};

/// The left edge, the top, the width and the height of the first card of a class, and the step
/// from a card to the next.
pub const CARDS: [f64; 5] = [28.0, 80.0, 48.0, 64.0, 54.0];
/// The box of the powers of a class.
pub const POWERS: [f64; 4] = [28.0, 161.0, 210.0, 72.0];

const HINT: &str = "Escape, or click CONTINUE !";
/// The opacity of the black veil of the stage over the view of the world.
const SHADE: f64 = 0.8118;
/// The x and the two ends in y of the line that splits the top panel.
const SPLIT: [[f64; 2]; 2] = [[250.5, 62.0], [250.5, 282.0]];
const CLASS: [f64; 2] = [28.25, 72.0];
const CAPTIONS: [(&str, [f64; 2]); 2] = [("Sound", [64.0, 252.0]), ("Graphics", [162.0, 252.0])];
/// The names of the ends of the slider of the quality, each centred on its baseline.
const ENDS: [(&str, [f64; 2]); 2] = [("Low", [234.0, 284.0]), ("High", [170.0, 284.0])];
const MUTE: [f64; 4] = [28.0, 249.3, 22.0, 16.0];
/// The centre of the speaker and its scale.
const SPEAKER: [f64; 3] = [38.6, 257.3, 0.35];
/// The length of a slider.
const RAIL: f64 = 64.0;
/// The size of the thumb of a slider for each unit of its shape.
const THUMB: f64 = 10.0 / 13.0;
const TITLE: [f64; 2] = [262.0, 72.0];
const MAP_HEAD: [f64; 2] = [262.0, 211.0];
const MODE_HEAD: [f64; 2] = [262.0, 245.0];
/// The left edge, the top, the width and the height of the first row of a player, the step from a
/// row to the next, and the rows that fit.
const ROWS: [f64; 4] = [262.0, 88.0, 290.0, 23.0];
const ROW_STEP: f64 = 25.0;
const ROWS_MOST: usize = 4;
const KICK: [f64; 4] = [562.0, 88.0, 110.0, 23.0];
const MAP: [f64; 4] = [310.0, 196.0, 242.0, 22.0];
const CHANGE_MAP: [f64; 4] = [562.0, 196.0, 110.0, 22.0];
const MODE: [f64; 4] = [310.0, 230.0, 242.0, 22.0];
const CHANGE_MODE: [f64; 4] = [562.0, 230.0, 110.0, 22.0];
const NOTE: [f64; 4] = [240.0, 200.0, 220.0, 40.0];
/// The frames for which the note shows, and the last frames, in which it fades.
const NOTE_FRAMES: u32 = 120;
const NOTE_FADE: u32 = 20;
/// The opacity of the part of the room for a player who is not its creator.
const GUEST: f64 = 0.45;
/// The height by which the help of the keys stands above the place of its marks.
const LIFT: f64 = -11.23;

const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
const BLACK: [u8; 3] = [0x00, 0x00, 0x00];
const HEAD: [u8; 3] = [0xcc, 0xcc, 0xcc];
const DIM: [u8; 3] = [0x77, 0x77, 0x77];
const SOFT: [u8; 3] = [0x99, 0x99, 0x99];
const SPLIT_INK: [u8; 3] = [0x66, 0x66, 0x66];
const ROW: [u8; 3] = [0x76, 0x34, 0x34];
const ROW_OVER: [u8; 3] = [0x7a, 0x44, 0x44];
const ROW_ON: [u8; 3] = [0x80, 0x55, 0x55];
const ROW_EDGE: [u8; 3] = [0xa8, 0x6a, 0x6a];
const RAIL_EDGE: [u8; 3] = [0x55, 0x55, 0x55];
const RAIL_BACK: [u8; 3] = [0x1b, 0x1b, 0x1b];
const TICK: [u8; 3] = [0x77, 0x77, 0x77];
/// The outer and the inner gradients of a thumb, each from its bottom to its top: up, and while
/// the pointer is over it or drags it.
const THUMB_UP: [[u8; 3]; 4] = [[0x6a; 3], [0x9d; 3], [0x26; 3], [0x3a; 3]];
const THUMB_HOT: [[u8; 3]; 4] =
  [[0x76, 0x34, 0x34], [0xa8, 0x6a, 0x6a], [0x80, 0x55, 0x55], [0xa8, 0x6a, 0x6a]];
const SPEAKER_INK: [u8; 3] = [0xcc, 0xcc, 0xcc];
const HELP_SOFT: [u8; 3] = [0xcc, 0xcc, 0xcc];
const HELP_EDGE: [u8; 3] = [0x55, 0x55, 0x55];
const STAMINA: [u8; 3] = [0xee, 0x8e, 0x00];
const STAMINA_EDGE: [u8; 3] = [0xe2, 0x87, 0x00];
const DARK_RED: Looks = [
  [[0x87, 0x34, 0x34], [0x77, 0x23, 0x23]],
  [[0x94, 0x40, 0x40], [0x77, 0x23, 0x23]],
  [[0x77, 0x23, 0x23], [0x91, 0x3d, 0x3d]],
];

/// The sound and the graphics that the player chose, which the client keeps for the whole session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
  /// The volume of the sound, from 0 to 100.
  pub volume: u8,
  /// The quality of the graphics.
  pub quality: Quality,
}

/// The quality of the graphics, from the one that costs least.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
  /// The quality that costs least.
  Low,
  /// The quality between the two others.
  Medium,
  /// The best quality.
  High,
}

impl Default for Options {
  /// The sound at its full volume and the graphics at their best quality.
  fn default() -> Self {
    Self { volume: 100, quality: Quality::High }
  }
}

/// The players of the room of the player, its creator first, with the player.
#[derive(Clone, Copy, Debug)]
pub struct Roster<'a> {
  /// The player himself.
  pub me: Id,
  /// The players of the room, its creator first.
  pub players: &'a [Member],
}

impl Roster<'_> {
  /// Says whether the player is the creator of the room.
  fn host(&self) -> bool {
    self.players.first().is_some_and(|first| first.id == self.me)
  }
}

/// What a press or a key on the menu chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
  /// The menu closes.
  Continue,
  /// The player leaves the room for the lobby.
  Exit,
  /// The creator kicks the player of the id, and the menu stays open: its rows follow the players
  /// that the server sends next.
  Kick(Id),
  /// The creator changes the map or the mode of the room, and the menu closes.
  Change(Change),
}

/// The menu: the row that the player chose, the parts of it under the pointer, the slider that he
/// drags with the value under the pointer, and the refusal that the note shows with the frames for
/// which it still shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Menu {
  /// The player of the chosen row, or none for the first row. A row whose player leaves gives the
  /// choice back to the first row.
  chosen: Option<Id>,
  hover: Option<Target>,
  pressed: Option<Target>,
  drag: Option<(Slider, u8)>,
  note: Option<(Declined, u32)>,
}

/// A part of the menu that the pointer can press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
  Continue,
  Exit,
  Mute,
  Slider(Slider),
  /// The row of the player of the index in the roster.
  Player(usize),
  Kick,
  MapList,
  ChangeMap,
  ModeList,
  ChangeMode,
}

/// A slider of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slider {
  /// The volume, from 0 at its left end to 100.
  Volume,
  /// The quality, from High at its left end to Low.
  Quality,
}

impl Menu {
  /// Takes `key`: Escape closes the menu, and the menu keeps each other key from the play.
  pub fn key(&mut self, key: &Key) -> Option<Picked> {
    (*key == Key::Named(NamedKey::Escape)).then_some(Picked::Continue)
  }

  /// Moves the pointer to `at`, in the units of the stage: a slider that the player drags takes
  /// the value under it.
  pub fn point(&mut self, at: [f64; 2], roster: Roster<'_>) {
    if let Some((slider, _)) = self.drag {
      self.drag = Some((slider, slider.value(at[0])));
    }
    self.hover = target(at, roster);
  }

  /// Presses the button of the pointer at `at`: a press on a slider drags it.
  pub fn press(&mut self, at: [f64; 2], roster: Roster<'_>) {
    self.hover = target(at, roster);
    self.pressed = self.hover;
    if let Some(Target::Slider(slider)) = self.pressed {
      self.drag = Some((slider, slider.value(at[0])));
    }
  }

  /// Lets go the button of the pointer at `at`: a drag sets the value under the pointer in
  /// `options`, and a press and a release on the same part do what it does. A part that only the
  /// creator rules shows the note to a player who is not the creator, and sends nothing. Kick picks
  /// the player of the chosen row, and Change map and Change mode the value that their list holds.
  pub fn release(
    &mut self,
    at: [f64; 2],
    roster: Roster<'_>,
    options: &mut Options,
  ) -> Option<Picked> {
    let target = target(at, roster);
    let pressed = self.pressed.take();
    self.hover = target;
    if let Some((slider, _)) = self.drag.take() {
      slider.set(options, slider.value(at[0]));
      return None;
    }
    let hit = pressed.filter(|&pressed| Some(pressed) == target)?;
    if self.dead(hit, roster) {
      if !roster.host() {
        self.refuse(Declined::NotCreator);
      }
      return None;
    }
    match hit {
      Target::Continue => return Some(Picked::Continue),
      Target::Exit => return Some(Picked::Exit),
      Target::Kick => return roster.players.get(self.row(roster)).map(|row| Picked::Kick(row.id)),
      Target::ChangeMap => return Some(Picked::Change(Change::Map(maps()[0].0))),
      Target::ChangeMode => return Some(Picked::Change(Change::Mode(MODES[0]))),
      Target::Mute => options.volume = if options.volume == 0 { 100 } else { 0 },
      Target::Player(row) => self.chosen = roster.players.get(row).map(|player| player.id),
      Target::Slider(_) | Target::MapList | Target::ModeList => {}
    }
    None
  }

  /// Shows why the server refused a kick or a change of the player in the note.
  pub fn refuse(&mut self, declined: Declined) {
    self.note = Some((declined, NOTE_FRAMES));
  }

  /// The pointer of the system: the hand over a part that the pointer can press, and the arrow
  /// elsewhere.
  pub fn cursor(&self) -> Cursor {
    if self.hover.is_some() { Cursor::Hand } else { Cursor::Default }
  }

  /// Plays one frame of the note.
  pub fn tick(&mut self) {
    self.note = self.note.filter(|&(_, frames)| frames > 1).map(|(why, frames)| (why, frames - 1));
  }

  /// The parts that draw the menu for `roster` and `options`, in their order: the ground, the
  /// buttons of the bar, the button of the sound with its speaker, the thumbs of the sliders, the
  /// title of the room and the heads of its lists, the rows of the players, the button Kick, the
  /// lists of the map and of the mode with their buttons, and the note while it shows. `scale`
  /// gives the pixels of a unit, and `width` the advance in units of a text in a font of a family
  /// and a size in units.
  pub fn parts(
    &self,
    roster: Roster<'_>,
    options: Options,
    scale: f64,
    width: impl Fn(&str, Family, f64) -> f64,
  ) -> Vec<Part> {
    let host = roster.host();
    let mut parts = vec![ground()];
    parts.push(glowing("CONTINUE", self.look(Target::Continue, GREEN), scale));
    parts.push(dim("Exit to the lobby", 15.0, self.look(Target::Exit, GREY)));
    parts.push(self.mute(options.volume));
    parts.extend([Slider::Volume, Slider::Quality].map(|slider| self.thumb(slider, options)));
    let (title, head) =
      if host { ("Room settings:", HEAD) } else { ("Room settings: for its creator alone", DIM) };
    parts.push(alone(said(title.to_owned(), TITLE, 16.0, HEAD), &width));
    for (words, at) in [("Map:", MAP_HEAD), ("Mode:", MODE_HEAD)] {
      parts.push(alone(said(words.to_owned(), at, 13.5, head), &width));
    }
    parts.extend(self.rows(roster, &width));
    parts.push(self.button(Target::Kick, roster));
    let lists =
      [(MAP, maps()[0].1, Target::ChangeMap), (MODE, named(MODES[0]), Target::ChangeMode)];
    for (rect, value, change) in lists {
      let list = combo(rect, value, true, (1.0, LIST_EDGE));
      parts.extend(list.map(|part| guest(part, host)));
      parts.push(self.button(change, roster));
    }
    if let Some((declined, frames)) = self.note {
      parts.push(note(declined, frames));
    }
    parts
  }

  /// The top and the bottom colours of `target` in its look of `looks`.
  fn look(&self, target: Target, looks: Looks) -> [[u8; 3]; 2] {
    look(looks, self.hover == Some(target), self.pressed == Some(target))
  }

  /// The index in the roster of the chosen row.
  fn row(&self, roster: Roster<'_>) -> usize {
    let chosen = self.chosen.and_then(|id| roster.players.iter().position(|one| one.id == id));
    chosen.unwrap_or_default()
  }

  /// Says whether a press on `target` does nothing: each part of the room but the buttons of the
  /// bar for a player who is not its creator, and Kick on the row of the player himself.
  fn dead(&self, target: Target, roster: Roster<'_>) -> bool {
    match target {
      Target::Continue | Target::Exit | Target::Mute | Target::Slider(_) => false,
      Target::Kick => {
        let row = roster.players.get(self.row(roster));
        !roster.host() || row.is_none_or(|player| player.id == roster.me)
      }
      Target::Player(_)
      | Target::MapList
      | Target::ChangeMap
      | Target::ModeList
      | Target::ChangeMode => !roster.host(),
    }
  }

  /// The button of the sound in its look, at 40 percent, with its speaker over it, crossed while
  /// the `volume` is 0.
  fn mute(&self, volume: u8) -> Part {
    let [top, bottom] = self.look(Target::Mute, GREY);
    let fill = Mark::Gradient { rect: MUTE, radius: 0.0, top, bottom };
    let mut marks = vec![Mark::Faded { opacity: 0.4, marks: vec![fill] }];
    marks.extend(speaker(volume == 0));
    Part { rect: MUTE, marks }
  }

  /// The thumb of `slider` at its value in `options`, or at the value that the player drags it to,
  /// hot while the pointer is over it or drags it.
  fn thumb(&self, slider: Slider, options: Options) -> Part {
    let dragged = self.drag.filter(|&(dragged, _)| dragged == slider);
    let value = dragged.map_or_else(|| slider.get(options), |(_, value)| value);
    let hot = dragged.is_some() || self.hover == Some(Target::Slider(slider));
    let [outer, outer_top, inner, inner_top] = if hot { THUMB_HOT } else { THUMB_UP };
    let [x, y] = slider.origin();
    let x = x + slider.along(value);
    let at = |points: &[[f64; 2]]| -> Vec<[f64; 2]> {
      points.iter().map(|[across, down]| [x + across * THUMB, y + down * THUMB]).collect()
    };
    let shape = [[1.6, 0.0], [6.5, 10.0], [4.5, 13.0], [-4.5, 13.0], [-6.5, 10.0], [-1.6, 0.0]];
    let core = [[4.5, 10.0], [3.5, 11.0], [-3.5, 11.0], [-4.5, 10.0], [-0.55, 2.0], [0.55, 2.0]];
    let ends = |bottom, top| [(y + 13.0 * THUMB, bottom), (y, top)];
    let marks = vec![
      Mark::Slope { points: at(&shape), ends: ends(outer, outer_top) },
      Mark::Slope { points: at(&core), ends: ends(inner, inner_top) },
    ];
    Part { rect: [x - 6.5 * THUMB, y, 13.0 * THUMB, 13.0 * THUMB], marks }
  }

  /// The parts of the rows of the players that fit, each its back, with the edge of the chosen row,
  /// and its name, with "(you)" after the name of the player himself.
  fn rows(&self, roster: Roster<'_>, width: impl Fn(&str, Family, f64) -> f64) -> Vec<Part> {
    let (host, chosen) = (roster.host(), self.row(roster));
    let players = roster.players.iter().take(ROWS_MOST).enumerate().zip(0_u32..);
    let mut parts = Vec::new();
    for ((index, player), at) in players {
      let [x, top, w, h] = ROWS;
      let rect = [x, top + ROW_STEP * f64::from(at), w, h];
      let over = host && self.hover == Some(Target::Player(index));
      let colour = if index == chosen {
        ROW_ON
      } else if over {
        ROW_OVER
      } else {
        ROW
      };
      let mut back = vec![Mark::Round { rect, radius: 3.0, colour }];
      if index == chosen {
        let segments = outline([rect[0] + 0.5, rect[1] + 0.5, w - 1.0, h - 1.0], 3.0);
        back.push(Mark::Stroke { segments, width: 1.0, colour: ROW_EDGE });
      }
      let you = if player.id == roster.me { "  (you)" } else { "" };
      let name = said(format!("{}{you}", player.name), [x + 8.0, rect[1] + 14.9], 12.0, WHITE);
      parts.push(guest(Part { rect, marks: back }, host));
      parts.push(guest(alone(name, &width), host));
    }
    parts
  }

  /// Kick, Change map or Change mode in its look, or up at 40 percent with its label at 50 percent
  /// while a press on it does nothing.
  fn button(&self, target: Target, roster: Roster<'_>) -> Part {
    let (rect, words, looks) = match target {
      Target::Kick => (KICK, "Kick", DARK_RED),
      Target::ChangeMap => (CHANGE_MAP, "Change map", GREY),
      _ => (CHANGE_MODE, "Change mode", GREY),
    };
    let dead = self.dead(target, roster);
    let [top, bottom] = if dead { looks[0] } else { self.look(target, looks) };
    let fill = Mark::Gradient { rect, radius: 0.0, top, bottom };
    let words = label(words, rect, 13.0);
    let marks = if dead {
      vec![
        Mark::Faded { opacity: 0.4, marks: vec![fill] },
        Mark::Faded { opacity: 0.5, marks: vec![words] },
      ]
    } else {
      vec![fill, words]
    };
    Part { rect, marks }
  }
}

impl Slider {
  /// The point of the left end of the slider.
  fn origin(self) -> [f64; 2] {
    match self {
      Self::Volume => [72.0, 259.0],
      Self::Quality => [170.0, 259.0],
    }
  }

  /// The rectangle in which a press drags the slider.
  fn rect(self) -> [f64; 4] {
    match self {
      Self::Volume => [64.0, 249.0, 80.0, 24.0],
      Self::Quality => [162.0, 249.0, 80.0, 24.0],
    }
  }

  /// The most value of the slider and the step between its ticks.
  fn most(self) -> (u8, u8) {
    match self {
      Self::Volume => (100, 10),
      Self::Quality => (2, 1),
    }
  }

  /// The distance from the left end of the slider to the place of `value`.
  fn along(self, value: u8) -> f64 {
    let part = f64::from(value) / f64::from(self.most().0);
    RAIL * if self == Self::Quality { 1.0 - part } else { part }
  }

  /// The value at the unit `x`, to the nearest whole value, at an end past it.
  fn value(self, x: f64) -> u8 {
    let part = ((x - self.origin()[0]) / RAIL).clamp(0.0, 1.0);
    let part = if self == Self::Quality { 1.0 - part } else { part };
    whole(part * f64::from(self.most().0))
  }

  /// The value of the slider in `options`.
  fn get(self, options: Options) -> u8 {
    match self {
      Self::Volume => options.volume,
      Self::Quality => options.quality as u8,
    }
  }

  /// Sets `value` as the value of the slider in `options`.
  fn set(self, options: &mut Options, value: u8) {
    match self {
      Self::Volume => options.volume = value,
      Self::Quality => {
        options.quality = [Quality::Low, Quality::Medium, Quality::High][usize::from(value)];
      }
    }
  }

  /// The marks of the slider that no value changes: its rail and its ticks.
  fn rail(self) -> Vec<Mark> {
    let [x, y] = self.origin();
    let (most, step) = self.most();
    let mut marks = vec![
      Mark::Fill { rect: [x, y, RAIL, 2.0], colour: RAIL_EDGE },
      Mark::Fill { rect: [x + 1.0, y + 0.5, RAIL - 2.0, 1.0], colour: RAIL_BACK },
    ];
    for value in (0..=most).step_by(usize::from(step)) {
      let rect = [x + self.along(value) - 0.5, y - 3.0, 1.0, 2.0];
      marks.push(Mark::Fill { rect, colour: TICK });
    }
    marks
  }
}

/// The part of the menu under `at` for `roster`: the buttons of the bar, the button of the sound,
/// the sliders, the rows of the players, Kick, and the lists with their buttons. Each holds its
/// edges.
fn target(at: [f64; 2], roster: Roster<'_>) -> Option<Target> {
  let inside =
    |[x, y, w, h]: [f64; 4]| (x..=x + w).contains(&at[0]) && (y..=y + h).contains(&at[1]);
  let [x, top, w, h] = ROWS;
  let rows = (0..roster.players.len().min(ROWS_MOST)).zip(0_u32..);
  let row =
    rows.map(|(index, at)| (Target::Player(index), [x, top + ROW_STEP * f64::from(at), w, h]));
  let fixed = [
    (Target::Continue, crate::lobby::BUTTONS[0]),
    (Target::Exit, crate::lobby::BUTTONS[1]),
    (Target::Mute, MUTE),
    (Target::Slider(Slider::Volume), Slider::Volume.rect()),
    (Target::Slider(Slider::Quality), Slider::Quality.rect()),
  ];
  let room = [
    (Target::Kick, KICK),
    (Target::MapList, MAP),
    (Target::ChangeMap, CHANGE_MAP),
    (Target::ModeList, MODE),
    (Target::ChangeMode, CHANGE_MODE),
  ];
  fixed.into_iter().chain(row).chain(room).find(|&(_, rect)| inside(rect)).map(|(target, _)| target)
}

/// `part`, at the opacity of the part of the room for a player who is not its creator, unless the
/// player is the `host`.
fn guest(part: Part, host: bool) -> Part {
  if host {
    return part;
  }
  Part { rect: part.rect, marks: vec![Mark::Faded { opacity: GUEST, marks: part.marks }] }
}

/// The marks that no state changes: the veil of the stage, its bar with the hint, its panels, the
/// line that splits the top panel, the head of the classes, the names of the sliders and of the
/// ends of the quality, the rails of the sliders, and the help of the keys.
fn ground() -> Part {
  let veil = Mark::Fill { rect: [0.0, 0.0, STAGE[0], STAGE[1]], colour: BLACK };
  let mut marks = vec![Mark::Faded { opacity: SHADE, marks: vec![veil] }];
  marks.extend(bars(HINT));
  marks.push(Mark::Stroke { segments: vec![SPLIT], width: 1.0, colour: SPLIT_INK });
  marks.push(text("Class:", CLASS, 16.0, HEAD, Anchor::Baseline));
  marks.extend(CAPTIONS.map(|(words, at)| text(words, at, 9.0, SOFT, Anchor::Baseline)));
  marks.extend(ENDS.map(|(words, at)| text(words, at, 9.0, SOFT, Anchor::Foot)));
  marks.extend([Slider::Volume, Slider::Quality].into_iter().flat_map(Slider::rail));
  marks.extend(help());
  Part { rect: [0.0, 0.0, STAGE[0], STAGE[1]], marks }
}

/// The speaker of the button of the sound, crossed when `muted`.
fn speaker(muted: bool) -> Vec<Mark> {
  let [x, y, scale] = SPEAKER;
  let at = |[across, down]: [f64; 2]| [x + across * scale, y + down * scale];
  let colour = SPEAKER_INK;
  let body = [[-6.75, -4.65], [-0.1, -10.3], [-0.1, 10.2], [-6.75, 3.2]];
  let waves = [
    [[10.3, 12.0], [19.4, -1.0], [10.3, -12.0]],
    [[3.15, -5.15], [6.5, -0.25], [2.95, 5.35]],
    [[6.6, -8.5], [12.8, -0.2], [6.6, 8.45]],
  ];
  let segments = waves
    .iter()
    .flat_map(|&[from, control, to]| {
      let points = curve(at(from), at(control), at(to));
      (0..8).map(move |step| [points[step], points[step + 1]])
    })
    .collect();
  let mut marks = vec![
    Mark::Fill { rect: [x - 14.8 * scale, y - 4.65 * scale, 6.65 * scale, 7.85 * scale], colour },
    Mark::Polygon { points: body.map(at).to_vec(), colour },
    Mark::Stroke { segments, width: 3.0 * scale, colour },
  ];
  if muted {
    let cross = [[14.15, -16.35], [17.0, -13.55], [-12.65, 16.35], [-15.5, 13.55]];
    marks.push(Mark::Polygon { points: cross.map(at).to_vec(), colour });
  }
  marks
}

/// The note of `declined` at the opacity of its last `frames`: "You're not the host" when the
/// player is not the creator, else the reason of the server.
fn note(declined: Declined, frames: u32) -> Part {
  let reason = match declined {
    Declined::NotCreator => "You're not the host".to_owned(),
    _ => sentence(&declined.to_string()),
  };
  let opacity = f64::from(frames.min(NOTE_FADE)) / f64::from(NOTE_FADE);
  let back = Mark::Faded { opacity: 0.85, marks: vec![Mark::Fill { rect: NOTE, colour: BLACK }] };
  let [x, y, w, h] = NOTE;
  let words = text(&reason, [x + w / 2.0, y + h / 2.0], 14.0, WHITE, Anchor::Centre);
  Part { rect: NOTE, marks: vec![Mark::Faded { opacity, marks: vec![back, words] }] }
}

/// The marks of the help of the keys, lifted by [`LIFT`]: the keys of a move, of the special and of
/// the weapons, the mouse, the bar of the stamina, and the box of the wall run and the stamina.
fn help() -> Vec<Mark> {
  [keys(), mouse(), notes()].concat()
}

/// The keys of a move, of the special and of the weapons, with their names.
fn keys() -> Vec<Mark> {
  let mut marks = vec![white("Movement :", [51.0, 336.0])];
  for rect in [
    [133.75, 324.2, 20.0, 20.0],
    [110.75, 347.45, 20.0, 20.0],
    [133.75, 347.45, 20.0, 20.0],
    [156.25, 347.45, 20.0, 20.0],
  ] {
    marks.push(key(rect));
  }
  for points in [
    &[[139.0, 332.95], [144.0, 328.45], [148.75, 332.95]][..],
    &[[144.0, 328.45], [144.0, 339.45]],
    &[[119.5, 362.2], [115.0, 357.2], [119.5, 352.45]],
    &[[115.0, 357.2], [126.0, 357.2]],
    &[[167.5, 352.7], [172.0, 357.7], [167.5, 362.45]],
    &[[172.0, 357.7], [161.0, 357.7]],
    &[[138.75, 358.7], [143.5, 363.2], [148.5, 358.7]],
    &[[143.5, 363.2], [143.5, 352.2]],
  ] {
    marks.push(line(points, WHITE, false));
  }
  marks.push(white("or", [91.0, 381.0]));
  for (rect, words, size) in [
    ([133.0, 372.9, 20.0, 20.0], "Z/W", 9.0),
    ([110.0, 395.45, 20.0, 20.0], "Q/A", 9.0),
    ([133.0, 395.45, 20.0, 20.0], "S", 10.0),
    ([155.5, 395.45, 20.0, 20.0], "D", 10.0),
  ] {
    marks.extend(cap(rect, words, size));
  }
  marks.push(white("Special ability :", [36.0, 452.0]));
  marks.extend(cap([110.85, 439.25, 55.5, 20.0], "Space", 10.0));
  marks.push(white("or", [171.0, 451.0]));
  marks.extend(cap([186.45, 439.25, 55.5, 20.0], "0 Numpad", 10.0));
  marks.push(white("or", [246.0, 451.0]));
  marks.extend(cap([259.4, 439.25, 55.5, 20.0], "SHIFT", 10.0));
  marks.push(white("Weapons :", [357.0, 465.0]));
  marks.extend(cap([358.05, 469.3, 20.0, 20.0], "1", 10.0));
  marks.extend(cap([381.05, 469.35, 20.0, 20.0], "2", 10.0));
  marks.extend(cap([403.55, 469.3, 20.0, 20.0], "3", 10.0));
  marks.push(white("or Numpad numbers", [431.0, 484.0]));
  marks
}

/// The mouse with its buttons and their names, and the bar of the stamina with its names.
fn mouse() -> Vec<Mark> {
  let ellipse: Vec<[f64; 2]> = (0..=32)
    .map(|step| {
      let angle = TAU * f64::from(step) / 32.0;
      [377.25 + 12.0 * angle.cos(), 435.9 + 17.5 * angle.sin()]
    })
    .collect();
  let mut marks = vec![
    line(&ellipse, WHITE, false),
    line(&[[365.3, 436.9], [389.25, 436.9]], WHITE, false),
    line(&[[377.25, 418.4], [377.3, 424.65]], WHITE, false),
    key([374.8, 424.65, 5.0, 9.25]),
    line(&[[370.3, 421.6], [376.05, 409.9], [412.05, 410.15]], WHITE, false),
    line(&[[379.8, 429.25], [412.55, 429.25]], WHITE, false),
    white("Attack", [418.0, 412.0]),
    white("Next / Previous", [418.0, 431.0]),
    white("weapon", [418.0, 444.0]),
  ];
  let stamina = Mark::Fill { rect: [551.25, 445.4 + LIFT, 56.0, 9.5], colour: STAMINA };
  marks.push(Mark::Faded { opacity: 0.95, marks: vec![stamina] });
  let bar = [[551.25, 445.4], [621.25, 445.4], [621.25, 454.9], [551.25, 454.9]];
  marks.push(line(&bar, STAMINA_EDGE, true));
  let weapon = [[635.1, 409.5], [620.1, 409.5], [612.35, 417.25], [612.35, 432.5]];
  marks.push(line(&weapon, WHITE, false));
  let pointer = [[629.1, 450.5], [650.35, 451.0], [656.35, 445.5], [656.35, 428.35]];
  marks.push(line(&pointer, STAMINA_EDGE, false));
  marks.push(white("Sword", [593.0, 441.0]));
  marks.push(white("Weapon", [639.0, 411.0]));
  marks.push(lifted("Stamina", [639.0, 424.0], 10.0, STAMINA));
  marks
}

/// The box of the wall run and of the stamina.
fn notes() -> Vec<Mark> {
  let frame = [[360.25, 319.9], [669.45, 319.9], [669.45, 389.85], [360.25, 389.85]];
  let mut marks = vec![line(&frame, HELP_EDGE, true)];
  for (said, at, size) in [
    ("Wall run :", [366.0, 334.0], 10.0),
    ("Hold LEFT or RIGHT until you hit a wall, then while you keep", [418.0, 334.0], 9.0),
    ("pressing that button hold UP", [418.0, 346.0], 9.0),
    ("Stamina :", [366.0, 363.0], 10.0),
    ("Don't use up your stamina too much or else you", [418.0, 363.0], 9.0),
    ("won't be able to defend yourself properly.", [418.0, 376.0], 9.0),
  ] {
    marks.push(lifted(said, at, size, HELP_SOFT));
  }
  marks
}

/// The text of the help `words` of `size` in `colour`, on its baseline at `at` lifted by [`LIFT`].
fn lifted(words: &str, [x, y]: [f64; 2], size: f64, colour: [u8; 3]) -> Mark {
  text(words, [x, y + LIFT], size, colour, Anchor::Baseline)
}

/// The white text of the help `words` of 10 units, on its baseline at `at` lifted by [`LIFT`].
fn white(words: &str, at: [f64; 2]) -> Mark {
  lifted(words, at, 10.0, WHITE)
}

/// The line of 1 unit in `colour` through `points` lifted by [`LIFT`], back to the first when
/// `closed`.
fn line(points: &[[f64; 2]], colour: [u8; 3], closed: bool) -> Mark {
  let points: Vec<[f64; 2]> = points.iter().map(|&[x, y]| [x, y + LIFT]).collect();
  let mut segments: Vec<[[f64; 2]; 2]> = points.windows(2).map(|pair| [pair[0], pair[1]]).collect();
  if closed {
    segments.push([points[points.len() - 1], points[0]]);
  }
  Mark::Stroke { segments, width: 1.0, colour }
}

/// The white frame of a key of the help on `rect` lifted by [`LIFT`].
fn key([x, y, w, h]: [f64; 4]) -> Mark {
  Mark::Frame { rect: [x, y + LIFT, w, h], width: 1.0, colour: WHITE }
}

/// The key of the help on `rect` with `words` of `size` in Verdana at its middle.
fn cap(rect @ [x, y, w, h]: [f64; 4], words: &str, size: f64) -> [Mark; 2] {
  let at = [x + w / 2.0, y + LIFT + h / 2.0 + 0.5];
  let (text, family, colour, anchor) = (words.to_owned(), Family::Verdana, WHITE, Anchor::Centre);
  [key(rect), Mark::Text(Line { text, at, family, size, colour, anchor })]
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "a value of a slider lies from 0 to 100"
)]
fn whole(value: f64) -> u8 {
  value.round() as u8
}

#[cfg(test)]
mod tests;
