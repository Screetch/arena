//! The lobby: the screen after the sign-in, on which the player sees the rooms of the server,
//! enters one, creates one, and talks with the players of the lobby in its chat. The screen holds
//! no font and no device: it gives the parts that draw it on the stage, from its top left corner,
//! in its units. [`Hall`] holds what the server said of the lobby, which the screen shows.

use std::collections::VecDeque;
use std::mem;

use arena_protocol::{Declined, LINE_MOST, Lobby as Listed, Mode, RoomId, Said, Settings};
use winit::keyboard::{Key, NamedKey};

use crate::font::{Family, Font};
use crate::login::{GREY, Looks, look};
use crate::picture::{Anchor, Line, Mark};
use crate::stage::{Choice, Part, STAGE, sentence};

/// The lines that the chat keeps.
pub const CHAT_KEEP: usize = 100;

/// The frames of a blink of the caret: it shows in the first half.
const BLINK: u32 = 40;
const RADIUS: f64 = 5.0;
const BAR: [f64; 4] = [9.95, 9.0, 679.0, 38.45];
const PANELS: [[f64; 4]; 2] = [[10.5, 53.45, 678.95, 237.0], [10.5, 296.9, 678.95, 193.0]];
const PANEL_OPACITY: f64 = 0.749;
const HINT: [f64; 2] = [26.0, 32.4];
/// The left end, the right end and the height of the arrow after the hint.
const ARROW: [f64; 3] = [313.0, 343.0, 28.0];
const QUICK: [f64; 4] = [350.55, 17.07, 156.8, 21.87];
const CREATE: [f64; 4] = [523.55, 17.07, 156.8, 21.87];
/// The button at the left end of the bar and the one at its right end.
pub(crate) const BUTTONS: [[f64; 4]; 2] = [QUICK, CREATE];
const HEADS: [(&str, [f64; 2], f64); 4] = [
  ("Room name:", [28.25, 79.2], 16.0),
  ("Type:", [408.65, 75.5], 13.5),
  ("Players:", [490.95, 75.7], 13.5),
  ("Map:", [570.95, 75.7], 13.5),
];
/// The left edge, the top and the width of the rows of the rooms.
const LIST: [f64; 3] = [24.0, 85.0, 647.95];
/// The left edge of the name, of the mode, of the count of the players and of the map of a row,
/// from its own.
const COLUMNS: [f64; 4] = [8.0, 412.95, 466.95, 546.95];
pub(crate) const ROW_STEP: f64 = 25.0;
const ROW_H: f64 = 23.0;
const ROW_RADIUS: f64 = 3.0;
/// The rows that fit in the panel of the rooms: the height of the panel under the top of the
/// list, in whole steps of a row.
const ROWS: usize = 8;
const CHAT: [f64; 4] = [20.75, 302.0, 503.2, 151.95];
const CHAT_LINE: f64 = 12.65;
/// The lines of the chat that fit in its height less 4 units, at least 1.
const CHAT_LINES: usize = 11;
/// The x and the two ends in y of the line between the chat and the players.
const SPLIT: [[f64; 2]; 2] = [[524.95, 305.45], [524.95, 483.25]];
const IN_LOBBY: [f64; 2] = [534.9, 310.6];
const PLAYERS: [f64; 4] = [533.5, 317.8, 146.0, 165.45];
const PLAYER_ROW: f64 = 20.0;
const FIELD: [f64; 4] = [18.0, 462.2, 497.0, 21.05];

const BLACK: [u8; 3] = [0x00, 0x00, 0x00];
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
const BAR_BACK: [u8; 3] = [0x22, 0x22, 0x22];
const PANEL: [u8; 3] = [0x33, 0x33, 0x33];
const HEAD: [u8; 3] = [0xcc, 0xcc, 0xcc];
const GLOW: [u8; 3] = [0x00, 0xff, 0x00];
/// The blur of the glow of a green button, in pixels of the screen at each scale.
const GLOW_BLUR: f64 = 4.0;
/// The top and the bottom colours of the gradient of a green button, up, over and down.
pub(crate) const GREEN: Looks = [
  [[0x8c, 0xad, 0x62], [0x6c, 0x8d, 0x42]],
  [[0xa4, 0xc5, 0x7a], [0x6c, 0x8d, 0x42]],
  [[0x6c, 0x8d, 0x42], [0x9e, 0xbf, 0x74]],
];
pub(crate) const ROW: [u8; 3] = [0x76, 0x34, 0x34];
const ROW_OVER: [u8; 3] = [0x80, 0x55, 0x55];
const SPLIT_INK: [u8; 3] = [0x66, 0x66, 0x66];
const LIST_BACK: [u8; 3] = [0x1b, 0x1b, 0x1b];
const LIST_FRAME: [u8; 3] = [0x55, 0x55, 0x55];
const LIST_INK: [u8; 3] = [0xe6, 0xe6, 0xe6];
const FIELD_BACK: [u8; 3] = [0x14, 0x14, 0x14];
const FIELD_FRAME: [u8; 3] = [0x66, 0x66, 0x66];
/// The grey of the line of the chat that tells the player that the creator of his room kicked him.
const KICKED: [u8; 3] = [0x99, 0x99, 0x99];

/// What the server said of the lobby: its rooms, its players, and the lines of its chat, of which
/// it keeps the last [`CHAT_KEEP`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hall {
  listed: Listed,
  chat: VecDeque<Note>,
}

/// A line of the chat.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Note {
  /// A line that a player said.
  Said(Said),
  /// The reason for which the server declined a request of the player.
  Declined(Declined),
  /// The creator of the room of the name kicked the player, which the chat tells him alone.
  Kicked(String),
}

/// The screen of the lobby: its field, and the parts of it under the pointer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lobby {
  value: String,
  hover: Option<Target>,
  pressed: Option<Target>,
  blink: u32,
}

/// A part of the screen that the pointer can press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
  Quick,
  Create,
  Room(RoomId),
  Field,
}

/// What the player asks the server from the lobby.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
  /// He enters a room that the server chooses.
  Quick,
  /// He creates a room with the settings.
  Create(Settings),
  /// He enters the room of the id.
  Join(RoomId),
  /// He says the line in the chat.
  Say(String),
}

/// The pointer of the system over a part of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
  /// The arrow, over no part that takes a press.
  Default,
  /// The caret of a text, over the field.
  Text,
  /// The hand, over a button or a row of a room.
  Hand,
}

impl Hall {
  /// Takes the rooms and the players of the lobby that the server sent.
  pub fn list(&mut self, listed: Listed) {
    self.listed = listed;
  }

  /// The rooms of the server, in the order in which it created them.
  pub(crate) fn rooms(&self) -> &[arena_protocol::Room] {
    &self.listed.rooms
  }

  /// Takes the lines of the chat that the server sent. On an `arrival` in the lobby, the server
  /// sends its last lines first, so the chat adds only those after the last lines that it holds.
  pub fn hear(&mut self, said: Vec<Said>, arrival: bool) {
    let heard: Vec<&Said> = self
      .chat
      .iter()
      .filter_map(|note| if let Note::Said(said) = note { Some(said) } else { None })
      .collect();
    let most = if arrival { said.len().min(heard.len()) } else { 0 };
    let known = (0..=most)
      .rev()
      .find(|&count| heard[heard.len() - count..].iter().copied().eq(&said[..count]))
      .unwrap_or_default();
    for one in said.into_iter().skip(known) {
      self.note(Note::Said(one));
    }
  }

  /// Shows in the chat why the server declined a request of the player.
  pub fn declined(&mut self, declined: Declined) {
    self.note(Note::Declined(declined));
  }

  /// Shows in the chat, in grey, that the creator of the room `room` kicked the player.
  pub fn kicked(&mut self, room: String) {
    self.note(Note::Kicked(room));
  }

  fn note(&mut self, note: Note) {
    self.chat.push_back(note);
    if self.chat.len() > CHAT_KEEP {
      self.chat.pop_front();
    }
  }

  /// The text and the colour of each line of the chat, the oldest first.
  pub(crate) fn lines(&self) -> impl DoubleEndedIterator<Item = (String, [u8; 3])> {
    self.chat.iter().map(|note| match note {
      Note::Said(Said { name, line }) => (format!("{name}: {line}"), WHITE),
      Note::Declined(declined) => (sentence(&declined.to_string()), WHITE),
      Note::Kicked(room) => (format!("You were kicked from {room}"), KICKED),
    })
  }
}

impl Lobby {
  /// Takes `key`, held with no modifier when `plain`: a character goes into the field while it
  /// holds fewer than [`LINE_MOST`], Backspace takes the last one out, and Enter says the field
  /// with no space at its ends, when it holds more, and empties it. Each key restarts the blink
  /// of the caret.
  pub fn key(&mut self, key: &Key, plain: bool) -> Option<Asked> {
    self.blink = 0;
    match key {
      Key::Named(NamedKey::Backspace) => {
        self.value.pop();
        None
      }
      Key::Named(NamedKey::Enter) => {
        let said = mem::take(&mut self.value).trim().to_owned();
        (!said.is_empty()).then_some(Asked::Say(said))
      }
      _ => {
        if let Some(typed) = character(key, plain) {
          self.typed(typed);
        }
        None
      }
    }
  }

  /// Moves the pointer to `at`, in the units of the stage.
  pub fn point(&mut self, hall: &Hall, at: [f64; 2]) {
    self.hover = target(hall, at);
  }

  /// Presses the button of the pointer at `at`.
  pub fn press(&mut self, hall: &Hall, at: [f64; 2]) {
    self.pressed = target(hall, at);
    self.blink = 0;
  }

  /// Lets go the button of the pointer at `at`: a press and a release on the same button or row
  /// choose what it does. "Create a new room" opens the screen that creates a room, and asks the
  /// server nothing.
  pub fn release(&mut self, hall: &Hall, at: [f64; 2]) -> Option<Choice> {
    let target = target(hall, at);
    let hit = self.pressed.take().filter(|&pressed| Some(pressed) == target);
    self.hover = target;
    match hit? {
      Target::Quick => Some(Choice::Ask(Asked::Quick)),
      Target::Create => Some(Choice::Create),
      Target::Room(room) => Some(Choice::Ask(Asked::Join(room))),
      Target::Field => None,
    }
  }

  /// The pointer of the system over the part under the pointer.
  pub fn cursor(&self) -> Cursor {
    match self.hover {
      None => Cursor::Default,
      Some(Target::Field) => Cursor::Text,
      Some(_) => Cursor::Hand,
    }
  }

  /// Plays one frame of the blink of the caret.
  pub fn tick(&mut self) {
    self.blink = (self.blink + 1) % BLINK;
  }

  /// The parts that draw the screen with what `hall` holds, in their order: the ground, the
  /// buttons, the rows of the rooms, the lines of the chat, the names of the players, the field,
  /// and its caret while it blinks on. `width` gives the advance in units of a text in a font of a
  /// family and a size in units.
  pub fn parts(&self, hall: &Hall, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let mut parts = vec![ground()];
    parts.extend(self.buttons());
    parts.extend(self.rows(hall));
    parts.extend(chat(hall, &width));
    parts.extend(players(hall, &width));
    parts.extend(self.field(&width));
    parts
  }

  /// The buttons Quick Join, with its green edge, and "Create a new room", each in its look.
  fn buttons(&self) -> [Part; 2] {
    let look = |target| look(GREY, self.hover == Some(target), self.pressed == Some(target));
    let [x, y, w, h] = QUICK;
    let (edge, line) = ([x - 0.375, y - 0.375, w + 0.75, h + 0.75], 0.75);
    let [top, bottom] = look(Target::Quick);
    let quick = vec![
      Mark::Faded {
        opacity: 0.45,
        marks: vec![Mark::Frame { rect: edge, width: line, colour: GLOW }],
      },
      Mark::Gradient { rect: QUICK, radius: 0.0, top, bottom },
      label("Quick Join", QUICK, 15.0),
    ];
    let reach = [x - line, y - line, w + 2.0 * line, h + 2.0 * line];
    [Part { rect: reach, marks: quick }, dim("Create a new room", 16.0, look(Target::Create))]
  }

  /// The parts of the rows of the rooms that fit in their panel, the back of each in the colour of
  /// a row under the pointer while it is.
  fn rows(&self, hall: &Hall) -> Vec<Part> {
    let rooms = hall.listed.rooms.iter().take(ROWS).zip(0_u32..);
    let shown = |(room, at): (&arena_protocol::Room, u32)| {
      let colour = if self.hover == Some(Target::Room(room.id)) { ROW_OVER } else { ROW };
      row(LIST[1] + f64::from(at) * ROW_STEP, &room.settings, room.players, colour)
    };
    rooms.flat_map(shown).collect()
  }

  /// The text of the field of the chat, pushed left as far as it passes the field, and its caret
  /// while it blinks on, a part of its own, since it blinks.
  fn field(&self, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let [x, y, w, h] = FIELD;
    let typed = width(&self.value, Family::Arial.into(), 13.0);
    let shift = (typed - (w - 8.0)).max(0.0);
    let inside = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
    let typed_text =
      text(&self.value, [x + 2.0 - shift, y + 2.0 + 11.77], 13.0, WHITE, Anchor::Baseline);
    let marks = vec![Mark::Clipped { rect: inside, marks: vec![typed_text] }];
    let mut parts = vec![Part { rect: inside, marks }];
    if self.blink < BLINK / 2 {
      let rect = [(x + 2.0 + typed - shift + 1.0).min(x + w - 3.0), y + 3.0, 1.0, h - 6.0];
      let caret = Mark::Fill { rect, colour: WHITE };
      parts.push(Part { rect, marks: vec![Mark::Clipped { rect: inside, marks: vec![caret] }] });
    }
    parts
  }

  fn typed(&mut self, character: char) {
    if self.value.chars().count() < LINE_MOST {
      self.value.push(character);
    }
  }
}

/// The marks of the stage that no state changes, with the backs of the list of the players and of
/// the field, under each other part. No mark of it touches a part that it draws under, so it draws
/// first with no change of a pixel.
fn ground() -> Part {
  let mut marks = backdrop("No time to choose ? Click QUICK JOIN !");
  marks.extend(HEADS.map(|(head, at, size)| text(head, at, size, HEAD, Anchor::Baseline)));
  marks.push(Mark::Stroke { segments: vec![SPLIT], width: 1.0, colour: SPLIT_INK });
  marks.push(text("Players in lobby:", IN_LOBBY, 12.0, HEAD, Anchor::Baseline));
  for (rect, colour, edge) in [(PLAYERS, LIST_BACK, LIST_FRAME), (FIELD, FIELD_BACK, FIELD_FRAME)] {
    let [x, y, w, h] = rect;
    marks.push(Mark::Fill { rect, colour });
    marks.push(Mark::Frame {
      rect: [x + 0.5, y + 0.5, w - 1.0, h - 1.0],
      width: 1.0,
      colour: edge,
    });
  }
  Part { rect: [0.0, 0.0, STAGE[0], STAGE[1]], marks }
}

/// The marks under each screen of the stage: its black back, its bar with `hint` and the arrow
/// after it, and its two panels.
pub(crate) fn backdrop(hint: &str) -> Vec<Mark> {
  let mut marks = vec![Mark::Fill { rect: [0.0, 0.0, STAGE[0], STAGE[1]], colour: BLACK }];
  marks.extend(bars(hint).into_iter().flat_map(|part| part.marks));
  marks
}

/// The parts of the bar with `hint` and the arrow after it, and of the two panels, which each
/// screen of the stage draws over its back. The bar and each panel are a plain rectangle alone,
/// which a screen draws in slices.
pub(crate) fn bars(hint: &str) -> Vec<Part> {
  let [left, right, y] = ARROW;
  let arrow = vec![
    [[left, y], [right, y]],
    [[right - 7.0, y - 5.5], [right, y]],
    [[right, y], [right - 7.0, y + 5.5]],
  ];
  let mut parts = hinted(hint);
  let stroke = Mark::Stroke { segments: arrow, width: 2.0, colour: WHITE };
  parts.push(Part { rect: [left - 1.0, y - 6.5, right - left + 2.0, 13.0], marks: vec![stroke] });
  parts
}

/// The parts of the bar with `hint` and no arrow after it, and of the two panels, as [`bars`]
/// gives them.
pub(crate) fn hinted(hint: &str) -> Vec<Part> {
  let bar = Mark::Round { rect: BAR, radius: RADIUS, colour: BAR_BACK };
  let mut parts = vec![Part { rect: BAR, marks: vec![bar] }];
  parts.extend(PANELS.map(|rect| {
    let panel = Mark::Round { rect, radius: RADIUS, colour: PANEL };
    Part { rect, marks: vec![Mark::Faded { opacity: PANEL_OPACITY, marks: vec![panel] }] }
  }));
  parts.push(Part { rect: BAR, marks: vec![text(hint, HINT, 15.5, WHITE, Anchor::Baseline)] });
  parts
}

/// The green button with `words` at the left end of the bar, with the gradient from the top to the
/// bottom colour of its look and its glow, which a canvas draws under each of its two fills, at
/// `scale` pixels for each unit. The glow reaches 3 sigma, `1.5 * GLOW_BLUR` pixels, out of the
/// button.
pub(crate) fn glowing(words: &str, [top, bottom]: [[u8; 3]; 2], scale: f64) -> Part {
  let glow = Mark::Glow { rect: QUICK, blur: GLOW_BLUR, colour: GLOW };
  let fill = Mark::Gradient { rect: QUICK, radius: 0.0, top, bottom };
  let marks = vec![glow.clone(), fill.clone(), glow, fill, label(words, QUICK, 15.0)];
  let [x, y, w, h] = QUICK;
  let reach = (1.5 * GLOW_BLUR / scale).ceil();
  Part { rect: [x - reach, y - reach, w + 2.0 * reach, h + 2.0 * reach], marks }
}

/// The grey button at 40 percent at the right end of the bar, with `words` of `size`, and its
/// gradient from the top to the bottom colour of its look.
pub(crate) fn dim(words: &str, size: f64, [top, bottom]: [[u8; 3]; 2]) -> Part {
  let gradient = Mark::Gradient { rect: CREATE, radius: 0.0, top, bottom };
  let marks = vec![Mark::Faded { opacity: 0.4, marks: vec![gradient] }, label(words, CREATE, size)];
  Part { rect: CREATE, marks }
}

/// The parts of the row of a room of `settings` with `players` players in `colour` at the height
/// `top`, as the lists of the rooms show it: its back, its name clipped before the column of the
/// mode, the short name of its mode, its count of players over its limit, and the name of its map
/// clipped before the end of the row. Each is a part of its own, so that a new colour, a new name
/// or a new count draws only its part.
pub(crate) fn row(top: f64, settings: &Settings, players: u8, colour: [u8; 3]) -> [Part; 5] {
  let [x, w] = [LIST[0], LIST[2]];
  let white = |words: &str, column: usize, down: f64| {
    text(words, [x + COLUMNS[column], top + down], 12.0, WHITE, Anchor::Baseline)
  };
  let clipped = |right: f64, mark: Mark| {
    let rect = [x, top, right, ROW_H];
    Part { rect, marks: vec![Mark::Clipped { rect, marks: vec![mark] }] }
  };
  let alone = |column: usize, mark: Mark| {
    let rect = [x + COLUMNS[column], top, COLUMNS[column + 1] - COLUMNS[column], ROW_H];
    Part { rect, marks: vec![mark] }
  };
  let rect = [x, top, w, ROW_H];
  let count = format!("{players}/{}", settings.limit);
  let map = settings.map.map().map_or("", |(map, _)| map);
  [
    Part { rect, marks: vec![Mark::Round { rect, radius: ROW_RADIUS, colour }] },
    clipped(COLUMNS[1] - 6.0, white(&settings.name, 0, 14.9)),
    alone(1, white(short(settings.mode), 1, 13.4)),
    alone(2, white(&count, 2, 13.4)),
    clipped(w - 6.0, white(map, 3, 13.4)),
  ]
}

/// The last lines of the chat that fit in it, each line of the chat wrapped to its width, each a
/// part of its own, so that a new line draws only itself. A line holds its row and the 4 units
/// under it, which hold the descent of its font. Only the last lines of the chat that fill it
/// wrap, since each frame gives the parts.
fn chat(hall: &Hall, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
  let [x, y, w, _] = CHAT;
  let fits = |line: &str| width(line, Family::Arial.into(), 11.0) <= w - 4.0;
  let mut lines: Vec<(String, [u8; 3])> = Vec::new();
  for (said, colour) in hall.lines().rev() {
    if lines.len() >= CHAT_LINES {
      break;
    }
    let mut earlier: Vec<_> = wrapped(&said, fits).into_iter().map(|one| (one, colour)).collect();
    earlier.append(&mut lines);
    lines = earlier;
  }
  let shown = lines[lines.len().saturating_sub(CHAT_LINES)..].iter().zip(0_u32..);
  let line = |((line, colour), row): (&(String, [u8; 3]), u32)| {
    let at = [x + 2.0, y + 2.0 + 9.95 + f64::from(row) * CHAT_LINE];
    let said = text(line, at, 11.0, *colour, Anchor::Baseline);
    let rect = [x, y + f64::from(row) * CHAT_LINE, w, CHAT_LINE + 4.0];
    Part { rect, marks: kept(CHAT, fits(line), said) }
  };
  shown.map(line).collect()
}

/// The names of the players of the lobby in their list, each in its row while the row fits, each a
/// part of its own, as the lines of the chat are.
fn players(hall: &Hall, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
  let [x, y, w, h] = PLAYERS;
  let inside = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
  let mut parts = Vec::new();
  for (name, row) in hall.listed.players.iter().zip(0_u32..) {
    let top = y + f64::from(row) * PLAYER_ROW;
    if top + PLAYER_ROW > y + h + 0.5 {
      break;
    }
    let at = [x + 5.0, top + PLAYER_ROW / 2.0];
    let (font, colour, anchor) = (Family::Verdana.into(), LIST_INK, Anchor::Middle);
    let named = Mark::Text(Line { text: name.clone(), at, font, size: 11.0, colour, anchor });
    let fits = 5.0 + width(name, font, 11.0) <= w - 1.0;
    parts
      .push(Part { rect: [x + 1.0, top, w - 2.0, PLAYER_ROW], marks: kept(inside, fits, named) });
  }
  parts
}

/// The text `said` alone when it `fits` in the rectangle `clip`, and else clipped to it.
fn kept(clip: [f64; 4], fits: bool, said: Mark) -> Vec<Mark> {
  if fits { vec![said] } else { vec![Mark::Clipped { rect: clip, marks: vec![said] }] }
}

/// The part of the screen under `at`: the buttons, then the rows, then the field. Each holds its
/// edges.
fn target(hall: &Hall, at: [f64; 2]) -> Option<Target> {
  let inside =
    |[x, y, w, h]: [f64; 4]| (x..=x + w).contains(&at[0]) && (y..=y + h).contains(&at[1]);
  let [x, top, w] = LIST;
  let row = |row: u32| [x, top + f64::from(row) * ROW_STEP, w, ROW_H];
  let mut rooms = hall.listed.rooms.iter().take(ROWS).zip(0_u32..);
  if inside(QUICK) {
    Some(Target::Quick)
  } else if inside(CREATE) {
    Some(Target::Create)
  } else if let Some((room, _)) = rooms.find(|&(_, at)| inside(row(at))) {
    Some(Target::Room(room.id))
  } else {
    inside(FIELD).then_some(Target::Field)
  }
}

/// The lines of `said`: each of its lines, broken at its spaces before each word that does not
/// fit. A word that does not fit alone stands alone on its line.
fn wrapped(said: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
  let mut lines = Vec::new();
  for paragraph in said.split('\n') {
    let mut line = String::new();
    for word in paragraph.split(' ') {
      let next = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
      if line.is_empty() || fits(&next) {
        line = next;
      } else {
        lines.push(mem::replace(&mut line, word.to_owned()));
      }
    }
    lines.push(line);
  }
  lines
}

/// The character that `key` types, held with no modifier when `plain`: a space for Space, else the
/// one character of the key, as each field of the lobby, of the screen that creates a room and of
/// the chat of a room takes it.
pub(crate) fn character(key: &Key, plain: bool) -> Option<char> {
  match key {
    Key::Named(NamedKey::Space) if plain => Some(' '),
    Key::Character(text) if plain => {
      let mut characters = text.chars();
      characters.next().filter(|_| characters.next().is_none())
    }
    _ => None,
  }
}

/// The short name of a mode in a row of a room.
pub(crate) fn short(mode: Mode) -> &'static str {
  match mode {
    Mode::DeathMatch => "DM",
    Mode::TeamDeathMatch => "TDM",
    Mode::TeamDeathMatchNoRespawn => "TDMNR",
    Mode::CaptureTheFlag => "CTF",
    Mode::LastManStanding => "LMS",
  }
}

/// The label of a button, at its middle.
pub(crate) fn label(label: &str, [x, y, w, h]: [f64; 4], size: f64) -> Mark {
  text(label, [x + w / 2.0, y + h / 2.0 + 0.5], size, WHITE, Anchor::Centre)
}

pub(crate) fn text(text: &str, at: [f64; 2], size: f64, colour: [u8; 3], anchor: Anchor) -> Mark {
  Mark::Text(Line { text: text.to_owned(), at, font: Family::Arial.into(), size, colour, anchor })
}

#[cfg(test)]
mod tests;
