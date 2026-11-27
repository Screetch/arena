//! The screen that creates a room, which the lobby opens: the player gives the name and the
//! settings of his room, sees its row in the list of the rooms before the rooms of the server,
//! and starts it, or goes back to the lobby. The screen holds no font and no device: it gives the
//! parts that draw it on the stage, from its top left corner, in its units, as the lobby does.

use arena_protocol::{Declined, KILLS, LIMITS, MapId, Mode, ROOM_NAME_MOST, Settings};
use winit::keyboard::{Key, NamedKey};

use crate::font::Family;
use crate::lobby::{Asked, BUTTONS, Cursor, Hall, ROW, ROW_STEP, backdrop, dim, label, row, text};
use crate::login::{GREY, Looks, look};
use crate::picture::{Anchor, Line, Mark, outline};
use crate::stage::{Choice, Part, STAGE, sentence};

/// The name of a room that the player does not change.
const NAME: &str = "Come and join my room !";
/// The frames of a blink of the caret: it shows in the first half.
const BLINK: u32 = 40;
/// The blur of the glow of START, in pixels of the screen at each scale.
const GLOW: f64 = 4.0;
const START: [f64; 4] = BUTTONS[0];
const FIELD: [f64; 4] = [130.0, 64.0, 545.5, 21.05];
/// The labels of the settings and of the commands, each with its place and its size.
const LABELS: [(&str, [f64; 2], f64); 7] = [
  ("Room name:", [28.25, 79.2], 16.0),
  ("Players:", [28.25, 119.0], 13.5),
  ("Kills limit:", [28.25, 155.0], 13.5),
  ("Health packs:", [28.25, 191.0], 13.5),
  ("Mode:", [372.0, 119.0], 13.5),
  ("Map:", [372.0, 155.0], 13.5),
  ("Commands:", [372.0, 191.0], 13.5),
];
const COMMANDS: [f64; 2] = [475.0, 191.0];
const RULE: [f64; 2] = [28.25, 240.0];
const NOTE: [f64; 2] = [28.25, 262.0];
const PREVIEW: [f64; 2] = [28.25, 320.0];
/// The heads of the columns of the preview of the list of the rooms.
const HEADS: [(&str, [f64; 2]); 4] = [
  ("Room name:", [28.25, 345.0]),
  ("Type:", [408.65, 345.0]),
  ("Players:", [490.95, 345.0]),
  ("Map:", [570.95, 345.0]),
];
/// The top of the first row of the preview.
const ROWS_TOP: f64 = 352.0;
/// The rows of the preview: the room of the player, then the first rooms of the server.
const SHOWN: usize = 2;
const SUMMARY: [f64; 2] = [28.25, 428.0];
const HELP: [f64; 2] = [28.25, 450.0];
const HELP_LINE: &str = "START creates the room and puts you in it. Cancel goes back to the lobby.";
/// The height of a value of an open list.
const VALUE_ROW: f64 = 20.0;
/// The radius of the corners of a list.
const LIST_RADIUS: f64 = 3.0;

const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
const HEAD: [u8; 3] = [0xcc, 0xcc, 0xcc];
const NOTE_INK: [u8; 3] = [0x99, 0x99, 0x99];
const GREEN: Looks = [
  [[0x8c, 0xad, 0x62], [0x6c, 0x8d, 0x42]],
  [[0xa4, 0xc5, 0x7a], [0x6c, 0x8d, 0x42]],
  [[0x6c, 0x8d, 0x42], [0x9e, 0xbf, 0x74]],
];
const GLOW_INK: [u8; 3] = [0x00, 0xff, 0x00];
const MINE: [u8; 3] = [0x80, 0x55, 0x55];
const MINE_EDGE: [u8; 3] = [0xa8, 0x6a, 0x6a];
const FIELD_BACK: [u8; 3] = [0x14, 0x14, 0x14];
const FIELD_FOCUS: [u8; 3] = [0x8a, 0x8a, 0x8a];
const ERROR: [u8; 3] = [0xe0, 0x31, 0x31];
const LIST_TOP: [u8; 3] = [0x26, 0x26, 0x26];
const LIST_BOTTOM: [u8; 3] = [0x1b, 0x1b, 0x1b];
const LIST_EDGE: [u8; 3] = [0x55, 0x55, 0x55];
const LIST_OVER: [u8; 3] = [0x80, 0x55, 0x55];
const LIST_DOWN: [u8; 3] = [0x76, 0x34, 0x34];
const LIST_INK: [u8; 3] = [0xe6, 0xe6, 0xe6];
const FIXED_INK: [u8; 3] = [0x8a, 0x8a, 0x8a];
const ARROW_INK: [u8; 3] = [0xcc, 0xcc, 0xcc];
const VALUES_BACK: [u8; 3] = [0x1b, 0x1b, 0x1b];
const LIT: [u8; 3] = [0x76, 0x34, 0x34];
const CHOSEN: [u8; 3] = [0x2c, 0x2c, 0x2c];

/// The modes that a room can play.
const MODES: [Mode; 1] = [Mode::DeathMatch];

/// The screen that creates a room: the name and the settings that the player chose, and the
/// parts of it under the pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Creation {
  name: String,
  /// The value that the player chose in each list, by its index in [`List::ALL`].
  chosen: [usize; 5],
  /// The open list, with its lit value.
  open: Option<(List, usize)>,
  /// Says whether START found the name empty, which frames the field in red.
  empty: bool,
  /// Why the server refused the last create, until the player changes a setting.
  refusal: Option<Declined>,
  hover: Option<Target>,
  pressed: Option<Target>,
  blink: u32,
}

/// A list of the values of a setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
  Players,
  Kills,
  Packs,
  Mode,
  Map,
}

/// A part of the screen that the pointer can press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
  Start,
  Cancel,
  Field,
  List(List),
  /// The value of the index in the open list.
  Value(List, usize),
}

impl Default for Creation {
  /// The screen with the settings that a player gets when he changes none.
  fn default() -> Self {
    let settings = Settings::new(NAME.to_owned());
    let chosen = List::ALL.map(|list| {
      let shown = list.shown(&settings);
      list.values().iter().position(|value| *value == shown).unwrap_or_default()
    });
    let name = settings.name;
    let (open, empty, refusal, hover, pressed, blink) = (None, false, None, None, None, 0);
    Self { name, chosen, open, empty, refusal, hover, pressed, blink }
  }
}

impl Creation {
  /// Takes `key`, held with no modifier when `plain`. In an open list, the arrows move the light,
  /// Enter chooses the lit value and Escape closes the list. Else Enter starts the room, Escape
  /// goes back to the lobby, and the field of the name takes a character while it holds fewer
  /// than [`ROOM_NAME_MOST`] and gives one up to Backspace. Each key restarts the blink of the
  /// caret.
  pub fn key(&mut self, key: &Key, plain: bool) -> Option<Choice> {
    self.blink = 0;
    if let Some((list, lit)) = self.open {
      let last = list.values().len() - 1;
      match key {
        Key::Named(NamedKey::Escape) => self.open = None,
        Key::Named(NamedKey::ArrowDown) => self.open = Some((list, (lit + 1).min(last))),
        Key::Named(NamedKey::ArrowUp) => self.open = Some((list, lit.saturating_sub(1))),
        Key::Named(NamedKey::Enter) => return self.choose(Some(Target::Value(list, lit))),
        _ => {}
      }
      return None;
    }
    match key {
      Key::Named(NamedKey::Enter) => return self.start(),
      Key::Named(NamedKey::Escape) => return Some(Choice::Lobby),
      Key::Named(NamedKey::Backspace) => {
        self.name.pop();
        self.edited();
      }
      Key::Named(NamedKey::Space) if plain => self.typed(' '),
      Key::Character(text) if plain => {
        let mut characters = text.chars();
        if let (Some(character), None) = (characters.next(), characters.next()) {
          self.typed(character);
        }
      }
      _ => {}
    }
    None
  }

  /// Moves the pointer to `at`, in the units of the stage: it lights the value of an open list
  /// under it.
  pub fn point(&mut self, at: [f64; 2]) {
    self.hover = self.target(at);
    if let Some(Target::Value(list, value)) = self.hover {
      self.open = Some((list, value));
    }
  }

  /// Presses the button of the pointer at `at`.
  pub fn press(&mut self, at: [f64; 2]) {
    self.pressed = self.target(at);
    self.blink = 0;
  }

  /// Lets go the button of the pointer at `at`: a press and a release on the same part choose
  /// what it does, and a release out of each part closes the open list.
  pub fn release(&mut self, at: [f64; 2]) -> Option<Choice> {
    let target = self.target(at);
    self.hover = target;
    if self.pressed.take() == target {
      return self.choose(target);
    }
    if target.is_none() {
      self.open = None;
    }
    None
  }

  /// Shows why the server refused the create, until the player changes a setting.
  pub fn refuse(&mut self, declined: Declined) {
    self.refusal = Some(declined);
  }

  /// The pointer of the system over the part under the pointer.
  pub fn cursor(&self) -> Cursor {
    match self.hover {
      Some(Target::Field) => Cursor::Text,
      Some(Target::List(list)) if list.fixed() => Cursor::Default,
      Some(_) => Cursor::Hand,
      None => Cursor::Default,
    }
  }

  /// Plays one frame of the blink of the caret.
  pub fn tick(&mut self) {
    self.blink = (self.blink + 1) % BLINK;
  }

  /// The parts that draw the screen, with the first rooms of `hall` in the preview, in their
  /// order: the ground, the buttons, the rule, the rows of the preview, the summary, the help or
  /// the refusal, the field and its caret while it blinks on, the lists, and the open list over
  /// them. `scale` gives the pixels of a unit, and `width` the advance in units of a text in a
  /// font of a family and a size in units.
  pub fn parts(
    &self,
    hall: &Hall,
    scale: f64,
    width: impl Fn(&str, Family, f64) -> f64,
  ) -> Vec<Part> {
    let settings = Settings { name: self.name.clone(), ..self.settings() };
    let cancel = Some(Target::Cancel);
    let cancel = dim("Cancel", look(GREY, self.hover == cancel, self.pressed == cancel));
    let mut parts = vec![ground(), self.start_button(scale), cancel];
    parts.push(alone(said(rule(settings.mode, settings.kills), RULE, 13.0, WHITE), &width));
    parts.extend(preview(&settings, hall));
    parts.push(alone(said(summary(&settings), SUMMARY, 12.0, HEAD), &width));
    let help = match self.refusal {
      Some(declined) => said(sentence(&declined.to_string()), HELP, 12.0, ERROR),
      None => said(HELP_LINE.to_owned(), HELP, 12.0, NOTE_INK),
    };
    parts.push(alone(help, &width));
    parts.extend(self.field(width));
    parts.extend(List::ALL.into_iter().flat_map(|list| self.list(list)));
    parts.extend(self.open.into_iter().flat_map(|(list, light)| self.values(list, light)));
    parts
  }

  /// The settings of the room, with no space at the ends of its name.
  fn settings(&self) -> Settings {
    let [players, kills, packs, mode, map] = self.chosen;
    Settings {
      name: self.name.trim().to_owned(),
      mode: MODES[mode],
      limit: LIMITS[players],
      kills: KILLS[kills],
      packs: packs == 0,
      map: maps()[map].0,
    }
  }

  /// Chooses what a press on `target` does: it chooses a value of the open list, opens a list
  /// that the press does not close, starts the room, or goes back to the lobby. Each press closes
  /// the open list.
  fn choose(&mut self, target: Option<Target>) -> Option<Choice> {
    let was = self.open.take().map(|(list, _)| list);
    match target? {
      Target::Value(list, value) => {
        self.chosen[list as usize] = value;
        self.refusal = None;
      }
      Target::List(list) if !list.fixed() && was != Some(list) => {
        self.open = Some((list, self.chosen[list as usize]));
      }
      Target::Start => return self.start(),
      Target::Cancel => return Some(Choice::Lobby),
      Target::List(_) | Target::Field => {}
    }
    None
  }

  /// Asks the server to create the room, unless its name holds only spaces, which frames the
  /// field in red.
  fn start(&mut self) -> Option<Choice> {
    self.empty = self.name.trim().is_empty();
    (!self.empty).then(|| Choice::Ask(Asked::Create(self.settings())))
  }

  fn typed(&mut self, character: char) {
    if self.name.chars().count() < ROOM_NAME_MOST {
      self.name.push(character);
    }
    self.edited();
  }

  /// Takes the red off the field and the refusal off the screen, since the name changed.
  fn edited(&mut self) {
    self.empty = false;
    self.refusal = None;
  }

  /// The part of the screen under `at`: the open list first, then the buttons, the field and the
  /// lists. Each holds its edges.
  fn target(&self, at: [f64; 2]) -> Option<Target> {
    let inside =
      |[x, y, w, h]: [f64; 4]| (x..=x + w).contains(&at[0]) && (y..=y + h).contains(&at[1]);
    if let Some((list, _)) = self.open
      && inside(list.dropped())
    {
      let top = list.dropped()[1];
      let values = list.values();
      let below = (1_u32..).take_while(|&row| at[1] >= top + VALUE_ROW * f64::from(row));
      return Some(Target::Value(list, below.count().min(values.len() - 1)));
    }
    if inside(START) {
      Some(Target::Start)
    } else if inside(BUTTONS[1]) {
      Some(Target::Cancel)
    } else if inside(FIELD) {
      Some(Target::Field)
    } else {
      List::ALL.into_iter().find(|list| inside(list.rect())).map(Target::List)
    }
  }

  /// START in its look, green with its glow, which a canvas draws under each of its two fills.
  /// The glow reaches 3 sigma, `1.5 * GLOW` pixels, out of the button.
  fn start_button(&self, scale: f64) -> Part {
    let hit = Some(Target::Start);
    let [top, bottom] = look(GREEN, self.hover == hit, self.pressed == hit);
    let glow = Mark::Glow { rect: START, blur: GLOW, colour: GLOW_INK };
    let fill = Mark::Gradient { rect: START, radius: 0.0, top, bottom };
    let marks = vec![glow.clone(), fill.clone(), glow, fill, label("START", START, 15.0)];
    let [x, y, w, h] = START;
    let reach = (1.5 * GLOW / scale).ceil();
    Part { rect: [x - reach, y - reach, w + 2.0 * reach, h + 2.0 * reach], marks }
  }

  /// The frame of the field of the name, red while START found it empty, the text of the field
  /// pushed left as far as it passes the field, and its caret while it blinks on, each a part of
  /// its own, so that a key draws only the text and the caret. The back of the field lies in the
  /// ground.
  fn field(&self, width: impl Fn(&str, Family, f64) -> f64) -> Vec<Part> {
    let [x, y, w, h] = FIELD;
    let (edge, colour) = if self.empty { (2.0, ERROR) } else { (1.0, FIELD_FOCUS) };
    let typed = width(&self.name, Family::Arial, 13.0);
    let shift = (typed - (w - 8.0)).max(0.0);
    let inside = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
    let name = text(&self.name, [x + 3.0 - shift, y + h / 2.0 + 0.5], 13.0, WHITE, Anchor::Middle);
    let frame = Mark::Frame {
      rect: [x + edge / 2.0, y + edge / 2.0, w - edge, h - edge],
      width: edge,
      colour,
    };
    let mut parts = vec![
      Part { rect: FIELD, marks: vec![frame] },
      Part { rect: inside, marks: vec![Mark::Clipped { rect: inside, marks: vec![name] }] },
    ];
    if self.blink < BLINK / 2 {
      let rect = [(x + 3.0 + typed - shift + 1.0).min(x + w - 3.0), y + 3.0, 1.0, h - 6.0];
      let caret = Mark::Fill { rect, colour: WHITE };
      parts.push(Part { rect, marks: vec![Mark::Clipped { rect: inside, marks: vec![caret] }] });
    }
    parts
  }

  /// The parts of `list`: its box, with the line and the arrow at its right end, faded for a list
  /// that holds one value alone, its edge in its look, and its chosen value, grey for a list that
  /// holds one value alone. Each is a part of its own, so that a look draws only the edge and a
  /// choice only the value. The line and the arrow lie apart from the edge.
  fn list(&self, list: List) -> [Part; 3] {
    let rect @ [x, y, w, h] = list.rect();
    let target = Some(Target::List(list));
    let (fixed, open) = (list.fixed(), self.open.is_some_and(|(shown, _)| shown == list));
    let (edge, colour) = match (fixed, open, self.hover == target, self.pressed == target) {
      (true, ..) | (false, false, false, _) => (1.0, LIST_EDGE),
      (false, true, ..) | (false, false, true, true) => (1.5, LIST_DOWN),
      (false, false, true, false) => (1.5, LIST_OVER),
    };
    let arrow = x + w - 22.0;
    let opener = vec![
      Mark::Fill { rect: [arrow, y + 4.0, 1.0, h - 8.0], colour: LIST_EDGE },
      Mark::Polygon {
        points: vec![
          [arrow + 7.0, y + h / 2.0 - 2.5],
          [arrow + 15.0, y + h / 2.0 - 2.5],
          [arrow + 11.0, y + h / 2.0 + 2.5],
        ],
        colour: ARROW_INK,
      },
    ];
    let value = &list.values()[self.chosen[list as usize]];
    let ink = if fixed { FIXED_INK } else { LIST_INK };
    let back = vec![
      Mark::Gradient { rect, radius: LIST_RADIUS, top: LIST_TOP, bottom: LIST_BOTTOM },
      Mark::Faded { opacity: if fixed { 0.3 } else { 1.0 }, marks: opener },
    ];
    let line = Mark::Stroke {
      segments: outline([x + 0.5, y + 0.5, w - 1.0, h - 1.0], LIST_RADIUS),
      width: edge,
      colour,
    };
    let shown = [x + 1.0, y, w - 24.0, h];
    let value = text(value, [x + 6.0, y + h / 2.0 + 0.5], 12.0, ink, Anchor::Middle);
    [
      Part { rect, marks: back },
      Part { rect: [x - 0.25, y - 0.25, w + 0.5, h + 0.5], marks: vec![line] },
      Part { rect: shown, marks: vec![Mark::Clipped { rect: shown, marks: vec![value] }] },
    ]
  }

  /// The parts of the values of the open `list`: their back, each value in its row, the chosen
  /// value in its own colour and the value `light` lit, and their frame over the rows. Each row is
  /// a part of its own, so that a move of the light draws only the two rows that it changes.
  fn values(&self, list: List, light: usize) -> Vec<Part> {
    let rect @ [x, top, w, h] = list.dropped();
    let mut parts = vec![Part { rect, marks: vec![Mark::Fill { rect, colour: VALUES_BACK }] }];
    for ((index, value), row) in list.values().iter().enumerate().zip(0_u32..) {
      let y = top + VALUE_ROW * f64::from(row);
      let back = if index == light {
        Some(LIT)
      } else {
        (index == self.chosen[list as usize]).then_some(CHOSEN)
      };
      let shown = [x, y, w, VALUE_ROW];
      let mut marks: Vec<Mark> =
        back.map(|colour| Mark::Fill { rect: shown, colour }).into_iter().collect();
      let ink = if index == light { WHITE } else { LIST_INK };
      marks.push(text(value, [x + 6.0, y + VALUE_ROW / 2.0 + 0.5], 12.0, ink, Anchor::Middle));
      parts.push(Part { rect: shown, marks });
    }
    let frame =
      Mark::Frame { rect: [x + 0.5, top + 0.5, w - 1.0, h - 1.0], width: 1.0, colour: LIST_EDGE };
    parts.push(Part { rect, marks: vec![frame] });
    parts
  }
}

impl List {
  /// The lists, in the order of [`Creation::chosen`].
  const ALL: [Self; 5] = [Self::Players, Self::Kills, Self::Packs, Self::Mode, Self::Map];

  /// The box of the list, closed.
  fn rect(self) -> [f64; 4] {
    match self {
      Self::Players => [130.0, 104.0, 150.0, 22.0],
      Self::Kills => [130.0, 140.0, 150.0, 22.0],
      Self::Packs => [130.0, 176.0, 150.0, 22.0],
      Self::Mode => [475.0, 104.0, 200.0, 22.0],
      Self::Map => [475.0, 140.0, 200.0, 22.0],
    }
  }

  /// The rectangle of the values of the open list.
  fn dropped(self) -> [f64; 4] {
    dropped(self.rect(), self.values().len())
  }

  /// The values of the list, as it shows them.
  fn values(self) -> Vec<String> {
    match self {
      Self::Players => LIMITS.map(|limit| limit.to_string()).to_vec(),
      Self::Kills => KILLS.map(|kills| kills.to_string()).to_vec(),
      Self::Packs => vec!["Health packs".to_owned(), "No".to_owned()],
      Self::Mode => MODES.map(|mode| named(mode).to_owned()).to_vec(),
      Self::Map => maps().into_iter().map(|(_, name)| name.to_owned()).collect(),
    }
  }

  /// The value of the list that `settings` hold, as it shows.
  fn shown(self, settings: &Settings) -> String {
    match self {
      Self::Players => settings.limit.to_string(),
      Self::Kills => settings.kills.to_string(),
      Self::Packs => if settings.packs { "Health packs" } else { "No" }.to_owned(),
      Self::Mode => named(settings.mode).to_owned(),
      Self::Map => settings.map.map().map_or("", |(name, _)| name).to_owned(),
    }
  }

  /// Says whether the list holds one value alone, so that it does not open.
  fn fixed(self) -> bool {
    self.values().len() == 1
  }
}

/// The rectangle of `count` values of a list whose box is `rect`: under the box, or over it when
/// they do not fit 4 units above the bottom of the stage.
fn dropped([x, y, w, h]: [f64; 4], count: usize) -> [f64; 4] {
  let tall: f64 = (0..count).map(|_| VALUE_ROW).sum();
  [x, if y + h + tall <= STAGE[1] - 4.0 { y + h } else { y - tall }, w, tall]
}

/// The marks that no state changes: the stage, the labels, the commands, the note, the heads of
/// the preview, and the back of the field.
fn ground() -> Part {
  let mut marks = backdrop("Set up your room, then click START !");
  marks.extend(LABELS.map(|(words, at, size)| text(words, at, size, HEAD, Anchor::Baseline)));
  marks.push(text("Escape: back to the lobby", COMMANDS, 13.0, WHITE, Anchor::Baseline));
  marks.push(text("One mode and one map for now.", NOTE, 12.0, NOTE_INK, Anchor::Baseline));
  marks.push(text("Your room in the list:", PREVIEW, 13.5, HEAD, Anchor::Baseline));
  marks.extend(HEADS.map(|(words, at)| text(words, at, 13.5, HEAD, Anchor::Baseline)));
  marks.push(Mark::Fill { rect: FIELD, colour: FIELD_BACK });
  Part { rect: [0.0, 0.0, STAGE[0], STAGE[1]], marks }
}

/// The parts of the rows of the preview: the room of `settings`, with its player alone and its own
/// look and edge on its back, then the first rooms of `hall`.
fn preview(settings: &Settings, hall: &Hall) -> Vec<Part> {
  let mut mine = row(ROWS_TOP, settings, 1, MINE);
  let back = &mut mine[0];
  let [x, y, w, h] = back.rect;
  let edge = outline([x + 0.5, y + 0.5, w - 1.0, h - 1.0], 3.0);
  back.marks.push(Mark::Stroke { segments: edge, width: 1.0, colour: MINE_EDGE });
  let rooms = hall.rooms().iter().take(SHOWN - 1).zip(1_u32..);
  let others = rooms.flat_map(|(room, at)| {
    row(ROWS_TOP + ROW_STEP * f64::from(at), &room.settings, room.players, ROW)
  });
  mine.into_iter().chain(others).collect()
}

/// The rule of `mode` with its limit of `kills`.
fn rule(mode: Mode, kills: u8) -> String {
  match mode {
    Mode::DeathMatch => {
      format!(
        "DeathMatch: each fighter plays alone, and the first to {kills} kills wins the round."
      )
    }
  }
}

/// The settings in one line, under the preview.
fn summary(settings: &Settings) -> String {
  let packs = if settings.packs { "yes" } else { "no" };
  let map = settings.map.map().map_or("", |(name, _)| name);
  format!(
    "Players {}   ·   Kills {}   ·   Health packs {packs}   ·   {map}",
    settings.limit, settings.kills
  )
}

/// The full name of `mode`.
fn named(mode: Mode) -> &'static str {
  match mode {
    Mode::DeathMatch => "DeathMatch",
  }
}

/// Each map of the game, with its name.
fn maps() -> Vec<(MapId, &'static str)> {
  (0..=u8::MAX).map(MapId).map_while(|id| Some((id, id.map()?.0))).collect()
}

/// The line of `words` in Arial of `size` in `colour`, on its baseline at `at`.
fn said(words: String, at: [f64; 2], size: f64, colour: [u8; 3]) -> Line {
  Line { text: words, at, family: Family::Arial, size, colour, anchor: Anchor::Baseline }
}

/// The part of `line` alone: its box holds its advance, which `width` gives, from a size above its
/// baseline to a quarter of a size under it, which hold the ascent and the descent of its font.
fn alone(line: Line, width: impl Fn(&str, Family, f64) -> f64) -> Part {
  let [x, y] = line.at;
  let rect = [x, y - line.size, width(&line.text, line.family, line.size), 1.25 * line.size];
  Part { rect, marks: vec![Mark::Text(line)] }
}

#[cfg(test)]
mod tests;
