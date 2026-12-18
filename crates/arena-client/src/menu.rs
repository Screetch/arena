//! The menu that Escape opens in a room, over the view of the world, which goes on under it: the
//! buttons that close it and that take the player back to the lobby, the sound and the graphics,
//! the players of the room with the settings that its creator rules, and the help of the keys. The
//! menu holds no font and no device: it gives the parts that draw it on the stage, from its top
//! left corner, in its units, as the lobby does. Under "Class:", the cards of the classes, which
//! change the role of the fighter of the player, stand over the box of the powers of a class. In a
//! mode of teams, the button of the team on the bar asks the other team. The row of the limit
//! follows the mode that plays in the room.

use std::f64::consts::TAU;

use arena_protocol::{Change, Declined, KILLS, Member, Mode, SCORES};
use arena_sim::clip::Clip;
use arena_sim::map::Map;
use arena_sim::moves::{Id, Limits, Team};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

use crate::creation::{
  LIST_DOWN, LIST_EDGE, LIST_OVER, Limit, MODES, Shade, Steer, alone, combo, maps, said, steer,
  under, values,
};
use crate::font::{Family, Font};
use crate::lobby::{Cursor, GREEN, bars, dim, glowing, hinted, label, text};
use crate::login::{GREY, Looks, look};
use crate::picture::{Anchor, Line, Mark, curve, outline};
use crate::stage::{Part, STAGE, sentence};

/// The left edge, the top, the width and the height of the first card of a class, and the step
/// from a card to the next.
const CARDS: [f64; 5] = [28.0, 80.0, 48.0, 64.0, 54.0];
/// The box of the powers of a class.
const POWERS: [f64; 4] = [28.0, 161.0, 210.0, 72.0];
/// The scale of the figure of a card, and the turn of its weapon in degrees.
const FIGURE: [f64; 2] = [0.5, 140.0];
/// The opacity of the figure, the eye and the number of a card that is not lit.
const UNLIT: f64 = 0.4;
/// The radius of the corners of a card and of the box of the powers.
const CARD_RADIUS: f64 = 5.0;
/// The names of the classes on their cards, from the role 0, the spectator, to the role 3.
const CLASSES: [&str; 4] = ["SPECTATOR", "NINJA", "WARRIOR", "MAGE"];
/// The life of each class, and the line of each of its keys: its special, then its three weapons.
const SPELLS: [(&str, &[&str]); 4] = [
  (
    "No life, no weapon",
    &[
      "Watch the round from anywhere.",
      "The arrows move the view.",
      "Choose a class to fight again.",
    ],
  ),
  (
    "100 HP \u{b7} runs faster",
    &[
      "Space: teleport to where you aim.",
      "1 Shurikens: thrown stars, hold to charge.",
      "2 Dagger: quick cut, double-click: special.",
      "3 Smoke bomb: stuns the ones it hits.",
    ],
  ),
  (
    "150 HP",
    &[
      "Space in the air: double jump.",
      "1 Sword: fast cuts, double-click: special.",
      "2 Spears: thrown, stick in walls, hold to charge.",
      "3 Shield: blocks blows and bashes.",
    ],
  ),
  (
    "100 HP",
    &[
      "Space held: thrust flight.",
      "1 Fireball: hold to charge it.",
      "2 Lightning: a quick strike.",
      "3 Shockwave: pushes the others away.",
    ],
  ),
];

const HINT: &str = "Escape, or click CONTINUE !";
/// The hint of the bar in a mode of teams, where the button of the team stands left of CONTINUE.
const TEAM_HINT: &str = "Escape, or CONTINUE !";
const TEAM: [f64; 4] = [204.35, 17.07, 130.0, 21.87];
const TEAM_SIZE: f64 = 13.0;
/// The two arrows after the label of the button of the team, for each unit of the size of the
/// label: their width, the height from one to the other, the length of each head and the width of
/// their lines.
const SWAP: [f64; 4] = [0.8, 0.4, 0.22, 0.1];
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
const LIMIT_HEAD: [f64; 2] = [262.0, 279.0];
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
const LIMIT: [f64; 4] = [310.0, 264.0, 242.0, 22.0];
const CHANGE_LIMIT: [f64; 4] = [562.0, 264.0, 110.0, 22.0];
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
const CARD: [u8; 3] = [0x2b, 0x2b, 0x2b];
const CARD_OVER: [u8; 3] = [0x3c, 0x3c, 0x3c];
/// The edge of a card that is not chosen and of the box of the powers, at 50 percent.
const CARD_EDGE: [u8; 3] = [0x03, 0x03, 0x03];
const CARD_NAME: [u8; 3] = [0xbb, 0xbb, 0xbb];
const EYE: [u8; 3] = [0x9a, 0x9a, 0x9a];
const BOX: [u8; 3] = [0x1f, 0x1f, 0x1f];
const BLUE: Looks = [
  [[0x5a, 0x7f, 0xe0], [0x33, 0x52, 0xa8]],
  [[0x73, 0x94, 0xee], [0x33, 0x52, 0xa8]],
  [[0x33, 0x52, 0xa8], [0x6f, 0x8f, 0xe6]],
];
const RED: Looks = [
  [[0xd0, 0x50, 0x50], [0x96, 0x2c, 0x2c]],
  [[0xe0, 0x6a, 0x6a], [0x96, 0x2c, 0x2c]],
  [[0x96, 0x2c, 0x2c], [0xd7, 0x64, 0x64]],
];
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
  /// The quality that costs least.
  Low,
  /// The quality between the two others.
  Medium,
  /// The best quality.
  #[default]
  High,
}

impl Quality {
  /// What a frame draws at this quality. High draws each part, and measures each cell of a clip at
  /// 4 by 4 points. Medium measures each cell at 3 by 3 points and drops the shadows of the filters
  /// of the clips. Low measures each cell at 2 by 2 points, and drops these shadows and the glow of
  /// the word of the counter of the hits. On Dusk Valley, High and Medium draw the grass of each
  /// column and Low of one column in two, and only High draws the mist.
  pub(crate) const fn detail(self) -> Detail {
    match self {
      Self::High => Detail { points: 4, shadows: true, glow: true, grass: 1, mist: true },
      Self::Medium => Detail { points: 3, shadows: false, glow: true, grass: 1, mist: false },
      Self::Low => Detail { points: 2, shadows: false, glow: false, grass: 2, mist: false },
    }
  }
}

/// The parts of a frame that a quality draws, and how finely it measures a clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Detail {
  /// The points on each side of a cell at which a clip is measured.
  pub(crate) points: u16,
  /// Says whether a clip casts the shadows of its filters.
  pub(crate) shadows: bool,
  /// Says whether the word of the counter of the hits glows.
  pub(crate) glow: bool,
  /// The columns of the grass of Dusk Valley for each column that shows.
  pub(crate) grass: usize,
  /// Says whether the mist of Dusk Valley shows over its fog.
  pub(crate) mist: bool,
}

impl Default for Options {
  /// The sound at its full volume and the graphics at their best quality.
  fn default() -> Self {
    Self { volume: 100, quality: Quality::High }
  }
}

/// The players of the room of the player, its creator first, with the player and the role of his
/// fighter.
#[derive(Clone, Copy, Debug)]
pub struct Roster<'a> {
  /// The player himself.
  pub me: Id,
  /// The players of the room, its creator first.
  pub players: &'a [Member],
  /// The role that the player asked last, from 1 to 3, which his fighter takes at its next rise,
  /// or 0, the spectator, while he asked none or asked the spectator.
  pub role: u8,
  /// The team in which the fighter of the player rises next in a mode of teams, which the button
  /// of the team shows: the team that he asked last, else the team of his fighter, else the team
  /// in which the fighter of a spectator enters. It is none in a mode with no team, where the bar
  /// shows no button of the team.
  pub team: Option<Team>,
  /// The mode of the room.
  pub mode: Mode,
  /// The limits of the room, which the row of the limit shows.
  pub limits: Limits,
  /// The map of the room, which the list of the maps shows until the creator chooses another.
  pub map: Map,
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
  /// The creator changes the map, the mode or a limit of the room. A change of the mode keeps the
  /// menu open, whose row of the limit and button of the team follow the mode that the server
  /// gives next, and each other change closes it.
  Change(Change),
  /// The player asks the role for the next rise of his fighter: from 1 to 3, with its first weapon,
  /// or 0, the spectator. The menu closes.
  Role(u8),
  /// The player asks the team for the next rise of his fighter, in a mode of teams, and the menu
  /// stays open.
  Team(Team),
}

/// The figure of the card of a class, as the menu shows it.
#[derive(Clone, Copy, Debug)]
pub struct Figure<'a> {
  /// The clip of the figure, at its frame.
  pub clip: &'a Clip,
  /// The matrix from the units of the figure to the units of the stage.
  pub matrix: [f64; 6],
  /// The rectangle of its card, out of which no character of the figure shows.
  pub card: [f64; 4],
  /// Its opacity: full while its card is lit, else 40 percent.
  pub opacity: f64,
  /// The time in seconds of the last step that moved it, at which its characters breathe.
  pub time: f64,
  /// The steps that moved it since the menu opened.
  pub steps: u32,
}

/// The figure of the card of a role, which moves only while its card is lit.
#[derive(Clone, Debug, PartialEq)]
struct Posed {
  clip: Clip,
  steps: u32,
  time: f64,
}

impl Posed {
  /// The figure of `role`, from 1 to 3, with the body of the role and its first weapon held at
  /// the turn of [`FIGURE`], at the first frame of its idle pose.
  #[expect(clippy::expect_used, reason = "the clip of the figure holds its weapon")]
  fn new(role: u8) -> Self {
    let mut clip = Clip::figure();
    clip.wear(u16::from(role) + 1, (role - 1) * 3 + 1);
    clip.named_mut("weapon").expect("the figure holds its weapon").rotation = FIGURE[1];
    Self { clip, steps: 0, time: 0.0 }
  }
}

/// The menu: the row that the player chose, the mode and the limits that the creator chose, the
/// open list with its lit value, the parts of it under the pointer, the slider that he drags with
/// the value under the pointer, the refusal that the note shows with the frames for which it still
/// shows, and the figures of the cards of the roles 1 to 3.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
  /// The player of the chosen row, or none for the first row. A row whose player leaves gives the
  /// choice back to the first row.
  chosen: Option<Id>,
  /// The mode that the creator chose in the list of the modes, or none while he chose none, so
  /// that the list shows the mode of the room.
  mode: Option<Mode>,
  /// The index in [`KILLS`] of the limit of kills that the creator chose in the list of the
  /// limit, or none while he chose none, so that the list shows the limit of the room.
  kills: Option<usize>,
  /// The index in [`SCORES`] of the limit of score that the creator chose, as for `kills`.
  score: Option<usize>,
  /// The index in the maps of the game of the map that the creator chose in the list of the maps,
  /// or none while he chose none, so that the list shows the map of the room.
  map: Option<usize>,
  open: Option<(Drop, usize)>,
  hover: Option<Target>,
  pressed: Option<Target>,
  drag: Option<(Slider, u8)>,
  note: Option<(Declined, u32)>,
  figures: [Posed; 3],
}

impl Default for Menu {
  fn default() -> Self {
    let (chosen, mode, kills, score, map, open) = (None, None, None, None, None, None);
    let (hover, pressed, drag, note) = (None, None, None, None);
    let figures = [1, 2, 3].map(Posed::new);
    Self { chosen, mode, kills, score, map, open, hover, pressed, drag, note, figures }
  }
}

/// A part of the menu that the pointer can press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
  Continue,
  Exit,
  Team,
  /// The card of the class of the role, from 0, the spectator, to 3.
  Card(u8),
  Mute,
  Slider(Slider),
  /// The row of the player of the index in the roster.
  Player(usize),
  Kick,
  MapList,
  ChangeMap,
  ModeList,
  ChangeMode,
  LimitList,
  ChangeLimit,
  /// The value of the index in the open list.
  Value(Drop, usize),
}

/// A list of the part of the room that opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drop {
  Map,
  Mode,
  /// The list of the limit of a mode, as it stood when it opened.
  Limit(Limit),
}

impl Drop {
  /// The box of the list, closed.
  fn rect(self) -> [f64; 4] {
    match self {
      Self::Map => MAP,
      Self::Mode => MODE,
      Self::Limit(_) => LIMIT,
    }
  }

  /// The values of the list, as it shows them.
  fn values(self) -> Vec<String> {
    match self {
      Self::Map => maps().into_iter().map(|(_, name)| name.to_owned()).collect(),
      Self::Mode => MODES.map(|mode| mode.name().to_owned()).to_vec(),
      Self::Limit(Limit::Kills) => KILLS.map(|kills| format!("{kills} kills")).to_vec(),
      Self::Limit(Limit::Score) => SCORES.map(|score| format!("{score} points")).to_vec(),
    }
  }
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
  /// Takes a key that the window gives at `place` on the keyboard as `key`. While a list is open,
  /// the arrows move its light, Enter chooses the lit value and Escape closes the list. Else Escape
  /// closes the menu, and 0, 1, 2 and 3 of the row or of the numpad take the role of their card, by
  /// their place, 0 for the spectator, as 1, 2 and 3 take a weapon in the play.
  /// The menu keeps each key from the play.
  pub fn key(&mut self, place: PhysicalKey, key: &Key) -> Option<Picked> {
    if let Some((drop, light)) = self.open.take() {
      match steer(key, light, drop.values().len()) {
        Steer::Close => {}
        Steer::Light(light) => self.open = Some((drop, light)),
        Steer::Choose(value) => self.pick(drop, value),
      }
      return None;
    }
    if *key == Key::Named(NamedKey::Escape) {
      return Some(Picked::Continue);
    }
    match place {
      PhysicalKey::Code(KeyCode::Digit0 | KeyCode::Numpad0) => Some(Picked::Role(0)),
      PhysicalKey::Code(KeyCode::Digit1 | KeyCode::Numpad1) => Some(Picked::Role(1)),
      PhysicalKey::Code(KeyCode::Digit2 | KeyCode::Numpad2) => Some(Picked::Role(2)),
      PhysicalKey::Code(KeyCode::Digit3 | KeyCode::Numpad3) => Some(Picked::Role(3)),
      _ => None,
    }
  }

  /// Moves the pointer to `at`, in the units of the stage: a slider that the player drags takes
  /// the value under it.
  pub fn point(&mut self, at: [f64; 2], roster: Roster<'_>) {
    if let Some((slider, _)) = self.drag {
      self.drag = Some((slider, slider.value(at[0])));
    }
    self.hover = self.target(at, roster);
    if let Some(Target::Value(drop, value)) = self.hover {
      self.open = Some((drop, value));
    }
  }

  /// Presses the button of the pointer at `at`: a press on a slider drags it.
  pub fn press(&mut self, at: [f64; 2], roster: Roster<'_>) {
    self.hover = self.target(at, roster);
    self.pressed = self.hover;
    if let Some(Target::Slider(slider)) = self.pressed {
      self.drag = Some((slider, slider.value(at[0])));
    }
  }

  /// Lets go the button of the pointer at `at`: a drag sets the value under the pointer in
  /// `options`, and a press and a release on the same part do what it does. A part that only the
  /// creator rules shows the note to a player who is not the creator, and sends nothing. Kick picks
  /// the player of the chosen row, Change map, Change mode and Change limit the value that their
  /// list holds, and the button of the team the other team. A list opens at a press on it, and each
  /// other press, or a release out of each part, closes it.
  pub fn release(
    &mut self,
    at: [f64; 2],
    roster: Roster<'_>,
    options: &mut Options,
  ) -> Option<Picked> {
    let target = self.target(at, roster);
    let pressed = self.pressed.take();
    self.hover = target;
    let off = self.drag.take().filter(|&(slider, _)| target != Some(Target::Slider(slider)));
    if let Some((slider, _)) = off {
      slider.set(options, slider.value(at[0]));
      return None;
    }
    if target.is_none() {
      self.open = None;
    }
    let hit = pressed.filter(|&pressed| Some(pressed) == target)?;
    let was = self.open.take().map(|(drop, _)| drop);
    if self.dead(hit, roster) {
      if !roster.host() {
        self.refuse(Declined::NotCreator);
      }
      return None;
    }
    match hit {
      Target::Continue => return Some(Picked::Continue),
      Target::Exit => return Some(Picked::Exit),
      Target::Team => return roster.team.map(|team| Picked::Team(other(team))),
      Target::Kick => return roster.players.get(self.row(roster)).map(|row| Picked::Kick(row.id)),
      Target::ChangeMap => {
        let held = self.held(Drop::Map, roster);
        return maps().get(held).map(|&(map, _)| Picked::Change(Change::Map(map)));
      }
      Target::ChangeMode => return Some(Picked::Change(Change::Mode(self.mode(roster)))),
      Target::ChangeLimit => {
        return Limit::of(roster.mode).map(|limit| Picked::Change(self.limit(limit, roster)));
      }
      Target::Card(role) => return Some(Picked::Role(role)),
      Target::Mute => options.volume = if options.volume == 0 { 100 } else { 0 },
      Target::Player(row) => self.chosen = roster.players.get(row).map(|player| player.id),
      Target::MapList | Target::ModeList | Target::LimitList => {
        let limit = Limit::of(roster.mode).filter(|_| hit == Target::LimitList);
        let drop = match (hit, limit) {
          (Target::MapList, _) => Drop::Map,
          (_, Some(limit)) => Drop::Limit(limit),
          _ => Drop::Mode,
        };
        if was != Some(drop) {
          self.open = Some((drop, self.held(drop, roster)));
        }
      }
      Target::Value(drop, value) => self.pick(drop, value),
      Target::Slider(slider) => slider.set(options, slider.value(at[0])),
    }
    None
  }

  /// Chooses the value of the index `value` in the list `drop`.
  fn pick(&mut self, drop: Drop, value: usize) {
    match drop {
      Drop::Map => self.map = Some(value),
      Drop::Mode => self.mode = Some(MODES[value]),
      Drop::Limit(Limit::Kills) => self.kills = Some(value),
      Drop::Limit(Limit::Score) => self.score = Some(value),
    }
  }

  /// The index of the value that `drop` holds: the one that the creator chose, else the one of the
  /// room of `roster`.
  fn held(&self, drop: Drop, roster: Roster<'_>) -> usize {
    let Limits { kills, score } = roster.limits;
    let held = match drop {
      Drop::Map => self.map.or_else(|| {
        maps().iter().position(|(id, _)| id.map().is_some_and(|(_, map)| map == roster.map))
      }),
      Drop::Mode => Some(rank(self.mode(roster))),
      Drop::Limit(Limit::Kills) => {
        self.kills.or_else(|| KILLS.iter().position(|&one| u32::from(one) == kills))
      }
      Drop::Limit(Limit::Score) => {
        self.score.or_else(|| SCORES.iter().position(|&one| u32::from(one) == score))
      }
    };
    held.unwrap_or_default()
  }

  /// The change of `limit` of the room of `roster` to the value that its list holds.
  fn limit(&self, limit: Limit, roster: Roster<'_>) -> Change {
    let held = self.held(Drop::Limit(limit), roster);
    match limit {
      Limit::Kills => Change::Kills(KILLS[held]),
      Limit::Score => Change::Score(SCORES[held]),
    }
  }

  /// The open list, unless it is the list of the limit of a mode that no longer plays in the room
  /// of `roster`, which then neither shows nor takes the pointer.
  fn opened(&self, roster: Roster<'_>) -> Option<(Drop, usize)> {
    let live = Limit::of(roster.mode).map(Drop::Limit);
    self.open.filter(|&(drop, _)| matches!(drop, Drop::Map | Drop::Mode) || Some(drop) == live)
  }

  /// The mode that the list of the modes shows: the one that the creator chose, else the mode of
  /// the room.
  fn mode(&self, roster: Roster<'_>) -> Mode {
    self.mode.unwrap_or(roster.mode)
  }

  /// The part of the menu under `at` for `roster`: the value of the open list, else the part that
  /// [`target`] gives.
  fn target(&self, at: [f64; 2], roster: Roster<'_>) -> Option<Target> {
    let value = self.opened(roster).and_then(|(drop, _)| {
      under(drop.rect(), drop.values().len(), at).map(|value| Target::Value(drop, value))
    });
    value.or_else(|| target(at, roster))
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

  /// Plays one step of the world at `time` seconds while the player asks `role`: the figure of each
  /// lit card moves, and the others stay still.
  pub fn step(&mut self, role: u8, time: f64) {
    let hover = self.hover;
    for (posed, one) in self.figures.iter_mut().zip(1..) {
      if lit(one, role, hover) {
        posed.clip.advance();
        posed.steps += 1;
        posed.time = time;
      }
    }
  }

  /// The figures of the cards of the roles 1 to 3 while the player asks `role`, each at the scale
  /// of [`FIGURE`], with its middle 8 units left of the middle of its card and its feet 6 units
  /// over the bottom of the card at that scale, in full light while its card is lit.
  pub fn figures(&self, role: u8) -> [Figure<'_>; 3] {
    let [left, y, w, h, step] = CARDS;
    let scale = FIGURE[0];
    [1, 2, 3].map(|one: u8| {
      let posed = &self.figures[usize::from(one - 1)];
      let x = left + step * f64::from(one);
      let at = [x + w / 2.0 - 8.0 * scale, y + h - 6.0 * scale / 0.7];
      let opacity = if lit(one, role, self.hover) { 1.0 } else { UNLIT };
      Figure {
        clip: &posed.clip,
        matrix: [scale, 0.0, 0.0, scale, at[0], at[1]],
        card: [x, y, w, h],
        opacity,
        time: posed.time,
        steps: posed.steps,
      }
    })
  }

  /// The parts that draw the menu for `roster` and `options`, in their order: the ground, the
  /// buttons of the bar, with the button of the team in a mode of teams, the button of the sound
  /// with its speaker, the thumbs of the sliders, the cards of the classes, the box of the powers,
  /// the title of the room and the heads of its lists, the rows of the players, the button Kick,
  /// the lists of the map, of the mode and of the limit with their buttons, the open list, and the
  /// note while it shows. `scale` gives the pixels of a unit, and `width` the advance in units of a
  /// text in a font and a size in units.
  pub fn parts(
    &self,
    roster: Roster<'_>,
    options: Options,
    scale: f64,
    width: impl Fn(&str, Font, f64) -> f64,
  ) -> Vec<Part> {
    let host = roster.host();
    let mut parts = ground(roster.team.is_some(), &width);
    parts.push(glowing("CONTINUE", self.look(Target::Continue, GREEN), scale));
    parts.push(dim("Exit to the lobby", 15.0, self.look(Target::Exit, GREY)));
    if let Some(team) = roster.team {
      parts.push(self.team(team, &width));
    }
    parts.push(self.mute(options.volume));
    parts.extend([Slider::Volume, Slider::Quality].map(|slider| self.thumb(slider, options)));
    for role in 0..4 {
      parts.extend(self.card(role, roster.role, &width));
    }
    parts.extend(self.powers(roster.role, &width));
    let (title, head) =
      if host { ("Room settings:", HEAD) } else { ("Room settings: for its creator alone", DIM) };
    parts.push(alone(said(title.to_owned(), TITLE, 16.0, HEAD), &width));
    let limited = if host && Limit::of(roster.mode).is_some() { HEAD } else { DIM };
    for (words, at, head) in
      [("Map:", MAP_HEAD, head), ("Mode:", MODE_HEAD, head), ("Limit:", LIMIT_HEAD, limited)]
    {
      parts.push(alone(said(words.to_owned(), at, 13.5, head), &width));
    }
    parts.extend(self.rows(roster, &width));
    parts.push(self.button(Target::Kick, roster));
    parts.extend(self.lists(roster));
    if let Some((declined, frames)) = self.note {
      parts.push(note(declined, frames));
    }
    parts
  }

  /// The parts of the lists of the map, of the mode and of the limit of the mode that plays, each
  /// with its button, and of the open list over them. A list that a press does not change shows at
  /// the opacity of a guest: each list for a player who is not the creator, and the list of the
  /// limit, "None", in a mode with no limit.
  fn lists(&self, roster: Roster<'_>) -> Vec<Part> {
    let host = roster.host();
    let opened = self.opened(roster);
    let edge = |drop: Drop, list: Target, live: bool| {
      if opened.is_some_and(|(open, _)| open == drop) {
        (1.5, LIST_DOWN)
      } else if live && self.hover == Some(list) {
        (1.5, LIST_OVER)
      } else {
        (1.0, LIST_EDGE)
      }
    };
    let limit = Limit::of(roster.mode).map(Drop::Limit);
    let held = limit.map_or_else(|| "None".to_owned(), |drop| self.shown(drop, roster));
    let limited = host && limit.is_some();
    let limit_edge = limit.map_or((1.0, LIST_EDGE), |drop| edge(drop, Target::LimitList, limited));
    let lists = [
      (
        MAP,
        self.shown(Drop::Map, roster),
        (!host, edge(Drop::Map, Target::MapList, host)),
        host,
        Target::ChangeMap,
      ),
      (
        MODE,
        self.shown(Drop::Mode, roster),
        (!host, edge(Drop::Mode, Target::ModeList, host)),
        host,
        Target::ChangeMode,
      ),
      (LIMIT, held, (!limited, limit_edge), limited, Target::ChangeLimit),
    ];
    let mut parts = Vec::new();
    for (rect, value, (fixed, edge), live, change) in lists {
      let list = combo(rect, &value, Shade { faded: true, fixed, edge });
      parts.extend(list.map(|part| guest(part, live)));
      parts.push(self.button(change, roster));
    }
    if let Some((drop, light)) = opened {
      parts.extend(values(drop.rect(), &drop.values(), self.held(drop, roster), light));
    }
    parts
  }

  /// The value that `drop` holds, as it shows it.
  fn shown(&self, drop: Drop, roster: Roster<'_>) -> String {
    drop.values().swap_remove(self.held(drop, roster))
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
  /// bar for a player who is not its creator, Kick on the row of the player himself, and the list
  /// of the limit and Change limit in a mode with no limit.
  fn dead(&self, target: Target, roster: Roster<'_>) -> bool {
    match target {
      Target::Continue
      | Target::Exit
      | Target::Team
      | Target::Card(_)
      | Target::Mute
      | Target::Slider(_) => false,
      Target::Kick => {
        let row = roster.players.get(self.row(roster));
        !roster.host() || row.is_none_or(|player| player.id == roster.me)
      }
      Target::LimitList | Target::ChangeLimit => !roster.host() || Limit::of(roster.mode).is_none(),
      Target::Player(_)
      | Target::MapList
      | Target::ChangeMap
      | Target::ModeList
      | Target::Value(..)
      | Target::ChangeMode => !roster.host(),
    }
  }

  /// The button of `team` in its look in the colours of that team, with its label in bold and the
  /// two arrows after it, centred together. Strokes draw the arrows, since the bold Arial of macOS
  /// and of Windows holds no glyph for them, and the native client draws a text in one font.
  fn team(&self, team: Team, width: impl Fn(&str, Font, f64) -> f64) -> Part {
    let looks = match team {
      Team::Blue => BLUE,
      Team::Red => RED,
    };
    let [top, bottom] = self.look(Target::Team, looks);
    let words = format!("TEAM: {}", team.name().to_uppercase());
    let font = Font { family: Family::Arial, bold: true };
    let ahead = width(&format!("{words}  "), font, TEAM_SIZE);
    let [wide, apart, head, stroke] = SWAP.map(|one| one * TEAM_SIZE);
    let [x, y, w, h] = TEAM;
    let (left, middle) = (x + (w - ahead - wide) / 2.0, y + h / 2.0 + 0.5);
    let (from, to) = (left + ahead, left + ahead + wide);
    let (high, low, barb) = (middle - apart / 2.0, middle + apart / 2.0, head * 0.6);
    let segments = vec![
      [[from, high], [to, high]],
      [[to - head, high - barb], [to, high]],
      [[to, high], [to - head, high + barb]],
      [[to, low], [from, low]],
      [[from + head, low - barb], [from, low]],
      [[from, low], [from + head, low + barb]],
    ];
    let (colour, anchor) = (WHITE, Anchor::Middle);
    let line = Line { text: words, at: [left, middle], font, size: TEAM_SIZE, colour, anchor };
    let marks = vec![
      Mark::Gradient { rect: TEAM, radius: 0.0, top, bottom },
      Mark::Text(line),
      Mark::Stroke { segments, width: stroke, colour },
    ];
    Part { rect: TEAM, marks }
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

  /// The parts of the card of `role` when the player asks `chosen`: its back with its edge, and the
  /// eye of the spectator, its number and its name. The chosen card has the red edge and the white
  /// name, and the card under the pointer the lighter back. Only these two show in full light: the
  /// eye and the number of each other card show at 40 percent and in grey.
  fn card(&self, role: u8, chosen: u8, width: impl Fn(&str, Font, f64) -> f64) -> [Part; 3] {
    let [left, y, w, h, step] = CARDS;
    let x = left + step * f64::from(role);
    let rect = [x, y, w, h];
    let (on, over) = (role == chosen, self.hover == Some(Target::Card(role)));
    let back = if over { CARD_OVER } else { CARD };
    let mut marks = vec![Mark::Round { rect, radius: CARD_RADIUS, colour: back }];
    marks.push(if on { edge(rect, 1.5, ROW_EDGE) } else { edge(rect, 1.2, CARD_EDGE) });
    if role == 0 {
      let opacity = if on || over { 1.0 } else { 0.4 };
      marks.push(Mark::Faded { opacity, marks: eye([x + w / 2.0, y + h * 0.45]) });
    }
    let number =
      bold(role.to_string(), [x + 5.0, y + 11.0], 9.0, if on || over { WHITE } else { DIM });
    let named = bold(
      CLASSES[usize::from(role)].to_owned(),
      [x + w / 2.0, y + h + 11.0],
      9.0,
      if on { WHITE } else { CARD_NAME },
    );
    let named = Line { anchor: Anchor::Foot, ..named };
    [Part { rect, marks }, alone(number, &width), alone(named, &width)]
  }

  /// The parts of the box of the powers of the class of the card under the pointer, else of the
  /// `chosen` class: its back with its edge, the mark at its left edge, lighter while it shows a
  /// class that is not the chosen one, its name, its life, and the line of each key, the name of
  /// the key in bold, each line cut at the right edge of the box. Each text is a part of its own,
  /// so that a look at another card draws only the texts of the box.
  fn powers(&self, chosen: u8, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let hovered = match self.hover {
      Some(Target::Card(role)) => Some(role),
      _ => None,
    };
    let shown = hovered.unwrap_or(chosen);
    let (name, (life, lines)) = (CLASSES[usize::from(shown)], SPELLS[usize::from(shown)]);
    let [x, y, w, h] = POWERS;
    let back = [
      Mark::Round { rect: POWERS, radius: CARD_RADIUS, colour: BOX },
      edge(POWERS, 1.2, CARD_EDGE),
    ];
    let mark = [x + 1.0, y + 6.0, 3.0, h - 12.0];
    let colour = if hovered.is_some_and(|role| role != chosen) { ROW_ON } else { ROW };
    let head = bold(name.to_owned(), [x + 10.0, y + 13.0], 10.5, WHITE);
    let info = [x + 16.0 + width(name, head.font, head.size), y + 13.0];
    let mut parts = vec![
      Part { rect: POWERS, marks: back.to_vec() },
      Part { rect: mark, marks: vec![Mark::Fill { rect: mark, colour }] },
      alone(head, &width),
      alone(said(life.to_owned(), info, 9.0, HEAD), &width),
    ];
    let right = x + w - 4.0;
    for (line, at) in lines.iter().zip(0_u32..) {
      let top = y + 26.0 + 12.0 * f64::from(at);
      let key = keyed(line);
      let mut left = x + 10.0;
      if !key.is_empty() {
        let key = bold(key.to_owned(), [left, top], 9.0, WHITE);
        left += width(&format!("{} ", key.text), key.font, key.size);
        parts.push(alone(key, &width));
      }
      let rest = said(line[key.len()..].trim().to_owned(), [left, top], 9.0, CARD_NAME);
      let mut part = alone(rest, &width);
      if part.rect[0] + part.rect[2] > right {
        let clip = [x + 6.0, y, w - 10.0, h];
        part = Part {
          rect: [left, part.rect[1], right - left, part.rect[3]],
          marks: vec![Mark::Clipped { rect: clip, marks: part.marks }],
        };
      }
      parts.push(part);
    }
    parts
  }

  /// The parts of the rows of the players that fit, each its back, with the edge of the chosen row,
  /// and its name, with "(you)" after the name of the player himself.
  fn rows(&self, roster: Roster<'_>, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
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

  /// Kick, Change map, Change mode or Change limit in its look, or up at 40 percent with its label
  /// at 50 percent while a press on it does nothing.
  fn button(&self, target: Target, roster: Roster<'_>) -> Part {
    let (rect, words, looks) = match target {
      Target::Kick => (KICK, "Kick", DARK_RED),
      Target::ChangeMap => (CHANGE_MAP, "Change map", GREY),
      Target::ChangeLimit => (CHANGE_LIMIT, "Change limit", GREY),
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

  /// The part of the slider that no value changes: its rail and its ticks.
  fn rail(self) -> Part {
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
    Part { rect: [x - 0.5, y - 3.0, RAIL + 1.0, 5.0], marks }
  }
}

/// The part of the menu under `at` for `roster`: the buttons of the bar, with the button of the
/// team in a mode of teams, the button of the sound, the sliders, the rows of the players, Kick,
/// and the lists with their buttons. Each holds its edges.
fn target(at: [f64; 2], roster: Roster<'_>) -> Option<Target> {
  let inside =
    |[x, y, w, h]: [f64; 4]| (x..=x + w).contains(&at[0]) && (y..=y + h).contains(&at[1]);
  let [x, top, w, h] = ROWS;
  let rows = (0..roster.players.len().min(ROWS_MOST)).zip(0_u32..);
  let row =
    rows.map(|(index, at)| (Target::Player(index), [x, top + ROW_STEP * f64::from(at), w, h]));
  let [left, top_card, card_w, card_h, step] = CARDS;
  let cards = (0..4)
    .map(|role| (Target::Card(role), [left + step * f64::from(role), top_card, card_w, card_h]));
  let bar =
    [(Target::Continue, crate::lobby::BUTTONS[0]), (Target::Exit, crate::lobby::BUTTONS[1])];
  let team = roster.team.map(|_| (Target::Team, TEAM));
  let fixed = [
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
    (Target::LimitList, LIMIT),
    (Target::ChangeLimit, CHANGE_LIMIT),
  ];
  let mut all = bar.into_iter().chain(team).chain(cards).chain(fixed).chain(row).chain(room);
  all.find(|&(_, rect)| inside(rect)).map(|(target, _)| target)
}

/// The team that the button of the team asks when it shows `team`.
fn other(team: Team) -> Team {
  match team {
    Team::Blue => Team::Red,
    Team::Red => Team::Blue,
  }
}

/// The index of `mode` in [`MODES`].
fn rank(mode: Mode) -> usize {
  MODES.iter().position(|&one| one == mode).unwrap_or_default()
}

/// `part`, at the opacity of the part of the room for a player who is not its creator, unless the
/// player is the `host`.
fn guest(part: Part, host: bool) -> Part {
  if host {
    return part;
  }
  Part { rect: part.rect, marks: vec![Mark::Faded { opacity: GUEST, marks: part.marks }] }
}

/// The parts that no state but the teams of the mode changes: the veil of the stage, its bar with
/// the hint, and its arrow unless the mode has `teams`, its panels, the line that splits the top
/// panel, the head of the classes, the names of the sliders and of the
/// ends of the quality, the rails of the sliders, and the help of the keys. The veil, the bar and
/// each panel are a plain rectangle alone, which a screen draws in slices, and each other part
/// holds its marks closely, so that the processor draws few pixels that no mark touches.
fn ground(teams: bool, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
  let stage = [0.0, 0.0, STAGE[0], STAGE[1]];
  let veil = Mark::Fill { rect: stage, colour: BLACK };
  let mut parts =
    vec![Part { rect: stage, marks: vec![Mark::Faded { opacity: SHADE, marks: vec![veil] }] }];
  parts.extend(if teams { hinted(TEAM_HINT) } else { bars(HINT) });
  let [[x, top], [_, bottom]] = SPLIT;
  let split = Mark::Stroke { segments: vec![SPLIT], width: 1.0, colour: SPLIT_INK };
  parts.push(Part { rect: [x - 0.5, top - 0.5, 1.0, bottom - top + 1.0], marks: vec![split] });
  parts.push(alone(said("Class:".to_owned(), CLASS, 16.0, HEAD), &width));
  for (words, at) in CAPTIONS {
    parts.push(alone(said(words.to_owned(), at, 9.0, SOFT), &width));
  }
  for (words, at) in ENDS {
    let end = Line { anchor: Anchor::Foot, ..said(words.to_owned(), at, 9.0, SOFT) };
    parts.push(alone(end, &width));
  }
  parts.extend([Slider::Volume, Slider::Quality].map(Slider::rail));
  parts.extend(help(&width));
  parts
}

/// Says whether the card of `role` is lit: chosen, as the player asks `chosen`, or under the
/// pointer at `hover`.
fn lit(role: u8, chosen: u8, hover: Option<Target>) -> bool {
  role == chosen || hover == Some(Target::Card(role))
}

/// The edge of a card or of the box of the powers on `rect`, of `width` units in `colour`, inside
/// its round corners. The edge of a card that is not chosen and of the box shows at 50 percent.
fn edge([x, y, w, h]: [f64; 4], width: f64, colour: [u8; 3]) -> Mark {
  let segments = outline([x + 0.6, y + 0.6, w - 1.2, h - 1.2], CARD_RADIUS);
  let stroke = Mark::Stroke { segments, width, colour };
  if colour == CARD_EDGE { Mark::Faded { opacity: 0.5, marks: vec![stroke] } } else { stroke }
}

/// The eye of the card of the spectator, centred on `at`: its lids and its pupil.
fn eye([x, y]: [f64; 2]) -> Vec<Mark> {
  let scale = 0.55;
  let at = |[across, down]: [f64; 2]| [x + across * scale, y + down * scale];
  let lids = [[[-14.0, 0.0], [0.0, -13.0], [14.0, 0.0]], [[14.0, 0.0], [0.0, 13.0], [-14.0, 0.0]]];
  let segments = lids
    .iter()
    .flat_map(|&[from, control, to]| {
      let points = curve(at(from), at(control), at(to));
      (0..8).map(move |step| [points[step], points[step + 1]])
    })
    .collect();
  let pupil = (0..32)
    .map(|step| {
      let angle = TAU * f64::from(step) / 32.0;
      at([4.5 * angle.cos(), 4.5 * angle.sin()])
    })
    .collect();
  vec![
    Mark::Stroke { segments, width: 2.0 * scale, colour: EYE },
    Mark::Polygon { points: pupil, colour: EYE },
  ]
}

/// The name of the key at the start of a line of the powers: "Space" and the words up to its
/// colon, or the digit of a weapon, or nothing.
fn keyed(line: &str) -> &str {
  if line.starts_with("Space") {
    return line.find(':').map_or("", |colon| &line[..=colon]);
  }
  line.get(..1).filter(|first| first.chars().all(|digit| digit.is_ascii_digit())).unwrap_or("")
}

/// The line of `words` of `size` in bold Arial in `colour`, on its baseline at `at`.
fn bold(words: String, at: [f64; 2], size: f64, colour: [u8; 3]) -> Line {
  let font = Font { family: Family::Arial, bold: true };
  Line { text: words, at, font, size, colour, anchor: Anchor::Baseline }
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

/// The parts of the help of the keys, lifted by [`LIFT`]: the keys of a move, of the special and of
/// the weapons, the mouse, the bar of the stamina, and the box of the wall run and the stamina.
fn help(width: &impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
  [keys(width), mouse(width), notes(width)].concat()
}

/// The keys of a move, of the special and of the weapons, with their names.
fn keys(width: &impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
  let mut parts = vec![white("Movement :", [51.0, 336.0], width)];
  for rect in [
    [133.75, 324.2, 20.0, 20.0],
    [110.75, 347.45, 20.0, 20.0],
    [133.75, 347.45, 20.0, 20.0],
    [156.25, 347.45, 20.0, 20.0],
  ] {
    parts.push(key(rect, None));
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
    parts.push(line(points, WHITE, false));
  }
  parts.push(white("or", [91.0, 381.0], width));
  for (rect, words, size) in [
    ([133.0, 372.9, 20.0, 20.0], "Z/W", 9.0),
    ([110.0, 395.45, 20.0, 20.0], "Q/A", 9.0),
    ([133.0, 395.45, 20.0, 20.0], "S", 10.0),
    ([155.5, 395.45, 20.0, 20.0], "D", 10.0),
  ] {
    parts.push(key(rect, Some((words, size))));
  }
  parts.push(white("Special ability :", [36.0, 452.0], width));
  parts.push(key([110.85, 439.25, 55.5, 20.0], Some(("Space", 10.0))));
  parts.push(white("or", [171.0, 451.0], width));
  parts.push(key([186.45, 439.25, 55.5, 20.0], Some(("0 Numpad", 10.0))));
  parts.push(white("or", [246.0, 451.0], width));
  parts.push(key([259.4, 439.25, 55.5, 20.0], Some(("SHIFT", 10.0))));
  parts.push(white("Weapons :", [357.0, 465.0], width));
  parts.push(key([358.05, 469.3, 20.0, 20.0], Some(("1", 10.0))));
  parts.push(key([381.05, 469.35, 20.0, 20.0], Some(("2", 10.0))));
  parts.push(key([403.55, 469.3, 20.0, 20.0], Some(("3", 10.0))));
  parts.push(white("or Numpad numbers", [431.0, 484.0], width));
  parts
}

/// The mouse with its buttons and their names, and the bar of the stamina with its names.
fn mouse(width: &impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
  let ellipse: Vec<[f64; 2]> = (0..=32)
    .map(|step| {
      let angle = TAU * f64::from(step) / 32.0;
      [377.25 + 12.0 * angle.cos(), 435.9 + 17.5 * angle.sin()]
    })
    .collect();
  let mut parts = vec![
    line(&ellipse, WHITE, false),
    line(&[[365.3, 436.9], [389.25, 436.9]], WHITE, false),
    line(&[[377.25, 418.4], [377.3, 424.65]], WHITE, false),
    key([374.8, 424.65, 5.0, 9.25], None),
    line(&[[370.3, 421.6], [376.05, 409.9], [412.05, 410.15]], WHITE, false),
    line(&[[379.8, 429.25], [412.55, 429.25]], WHITE, false),
    white("Attack", [418.0, 412.0], width),
    white("Next / Previous", [418.0, 431.0], width),
    white("weapon", [418.0, 444.0], width),
  ];
  let rect = [551.25, 445.4 + LIFT, 56.0, 9.5];
  let stamina = Mark::Fill { rect, colour: STAMINA };
  parts.push(Part { rect, marks: vec![Mark::Faded { opacity: 0.95, marks: vec![stamina] }] });
  let bar = [[551.25, 445.4], [621.25, 445.4], [621.25, 454.9], [551.25, 454.9]];
  parts.push(line(&bar, STAMINA_EDGE, true));
  let weapon = [[635.1, 409.5], [620.1, 409.5], [612.35, 417.25], [612.35, 432.5]];
  parts.push(line(&weapon, WHITE, false));
  let pointer = [[629.1, 450.5], [650.35, 451.0], [656.35, 445.5], [656.35, 428.35]];
  parts.push(line(&pointer, STAMINA_EDGE, false));
  parts.push(white("Sword", [593.0, 441.0], width));
  parts.push(white("Weapon", [639.0, 411.0], width));
  parts.push(lifted("Stamina", [639.0, 424.0], (10.0, STAMINA), width));
  parts
}

/// The box of the wall run and of the stamina.
fn notes(width: &impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
  let frame = [[360.25, 319.9], [669.45, 319.9], [669.45, 389.85], [360.25, 389.85]];
  let mut parts = vec![line(&frame, HELP_EDGE, true)];
  for (said, at, size) in [
    ("Wall run :", [366.0, 334.0], 10.0),
    ("Hold LEFT or RIGHT until you hit a wall, then while you keep", [418.0, 334.0], 9.0),
    ("pressing that button hold UP", [418.0, 346.0], 9.0),
    ("Stamina :", [366.0, 363.0], 10.0),
    ("Don't use up your stamina too much or else you", [418.0, 363.0], 9.0),
    ("won't be able to defend yourself properly.", [418.0, 376.0], 9.0),
  ] {
    parts.push(lifted(said, at, (size, HELP_SOFT), width));
  }
  parts
}

/// The text of the help `words` in its size and its colour, alone, on its baseline at `at` lifted
/// by [`LIFT`].
fn lifted(
  words: &str,
  [x, y]: [f64; 2],
  (size, colour): (f64, [u8; 3]),
  width: &impl Fn(&str, Font, f64) -> f64,
) -> Part {
  alone(said(words.to_owned(), [x, y + LIFT], size, colour), width)
}

/// The white text of the help `words` of 10 units, alone, on its baseline at `at` lifted by
/// [`LIFT`].
fn white(words: &str, at: [f64; 2], width: &impl Fn(&str, Font, f64) -> f64) -> Part {
  lifted(words, at, (10.0, WHITE), width)
}

/// The line of 1 unit in `colour` through `points` lifted by [`LIFT`], back to the first when
/// `closed`, in a part that holds its round ends.
fn line(points: &[[f64; 2]], colour: [u8; 3], closed: bool) -> Part {
  let points: Vec<[f64; 2]> = points.iter().map(|&[x, y]| [x, y + LIFT]).collect();
  let mut segments: Vec<[[f64; 2]; 2]> = points.windows(2).map(|pair| [pair[0], pair[1]]).collect();
  if closed {
    segments.push([points[points.len() - 1], points[0]]);
  }
  let low = [0, 1].map(|axis| points.iter().map(|at| at[axis]).fold(f64::INFINITY, f64::min));
  let high = [0, 1].map(|axis| points.iter().map(|at| at[axis]).fold(f64::NEG_INFINITY, f64::max));
  let rect = [low[0] - 0.5, low[1] - 0.5, high[0] - low[0] + 1.0, high[1] - low[1] + 1.0];
  Part { rect, marks: vec![Mark::Stroke { segments, width: 1.0, colour }] }
}

/// The white frame of a key of the help on `rect` lifted by [`LIFT`], with its `words` of their
/// size in Verdana at its middle when it has any.
fn key([x, y, w, h]: [f64; 4], words: Option<(&str, f64)>) -> Part {
  let mut marks = vec![Mark::Frame { rect: [x, y + LIFT, w, h], width: 1.0, colour: WHITE }];
  if let Some((words, size)) = words {
    let at = [x + w / 2.0, y + LIFT + h / 2.0 + 0.5];
    let (text, font, colour, anchor) =
      (words.to_owned(), Family::Verdana.into(), WHITE, Anchor::Centre);
    marks.push(Mark::Text(Line { text, at, font, size, colour, anchor }));
  }
  Part { rect: [x - 0.5, y + LIFT - 0.5, w + 1.0, h + 1.0], marks }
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
