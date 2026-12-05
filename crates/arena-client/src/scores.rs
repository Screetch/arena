//! The scores of a room: the button INFO at the top left of the view of the play, at the scale of
//! the interface of the player, and the board that it opens over the view while the pointer stands
//! over it or while the player holds Tab, over a veil, and during the pause at the end of a round
//! whatever the pointer and Tab do. The board holds the mode, the map, the time, or the seconds
//! left of the pause, the name of the room, and one row for each player of the room, with his
//! rank, his name, his kills, his deaths and his score. In a mode of teams, the points of the two
//! teams stand at the middle of its head, and the rows of the two teams stand in two columns face
//! to face, with the spectators under them. The scores hold no font and no device: they give the
//! parts that draw the button in its units and the board in its own, as the menu does.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::iter;

use arena_protocol::{Member, Settings};
use arena_sim::clip::FPS;
use arena_sim::moves::{Fighter, Flag, Id, Mode, Spectator, State, Team, TeamPoints};

use crate::creation::alone;
use crate::font::{Family, Font};
use crate::hud;
use crate::notes::Tally;
use crate::picture::{Anchor, Line, Mark, outline};
use crate::stage::Part;

/// The width and the height of the board, in its units.
const BOARD: [f64; 2] = [645.0, 500.0];
/// The part of the view that the board takes on its shorter side, at its centre.
const BOARD_SHARE: f64 = 0.9;
/// The back of the board, with its round corners.
const PANEL: [f64; 4] = [4.15, 5.0, BOARD[0] - 8.2, BOARD[1] - 8.05];
const PANEL_RADIUS: f64 = 3.0;
/// The lowest edge that the rows of the board reach.
const FOOT: f64 = BOARD[1] - 8.0;
/// The origin of the units of the button, in units of the interface from the top left corner of
/// the view.
const BUTTON_AT: [f64; 2] = [22.25, 23.9];
/// The square of the button, with its round corners.
const BUTTON: [f64; 4] = [-20.3, -21.9, 31.8, 31.8];
const BUTTON_RADIUS: f64 = 2.6;
/// The width of the edge of the button, whose square with its edge takes the pointer.
const BUTTON_EDGE: f64 = 2.0;
/// The middle of the word INFO and its baseline.
const INFO_AT: [f64; 2] = [-4.4, -1.7];
/// The left edge and the top of the first row, the step from a row to the next, and the size of
/// a row.
const ROWS: [f64; 2] = [12.4, 100.0];
const ROW_STEP: f64 = 25.0;
const ROW: [f64; 2] = [620.15, 23.0];
const ROW_RADIUS: f64 = 2.0;
/// The right edge of the rank, from the left edge of a row.
const RANK: f64 = 24.0;
/// The left edge of the name, from the left edge of a row.
const NAME_AT: f64 = COLUMNS[0].at;
/// The baseline of the texts of a row, from its top.
const ROW_BASE: f64 = 17.0;
/// The baseline of the headings, above the top of the first row.
const HEADS_ABOVE: f64 = 5.6;
/// The step from the bottom of the last row, or of the count of the players that a list does not
/// show, to the top of the first row of the spectators under the columns of the teams.
const SPECTATORS_DROP: f64 = 22.0;
/// The right edge of the scores, at which the name of the room ends, and the time of a head that
/// stands aside.
const RIGHT: f64 = ROWS[0] + COLUMNS[4].at;
/// The middle of the rows, on which the time of a head centres on the line of the title, and the
/// points of the teams on their colon.
const MIDDLE: f64 = ROWS[0] + ROW[0] / 2.0;
/// The most width of the name of the room.
const ROOM_MOST: f64 = 300.0;
/// The gap between the two columns of the teams, the width of a column, and the top of their
/// first rows.
const GAP: f64 = 6.0;
const COLUMN: f64 = (ROW[0] - GAP) / 2.0;
const FACED_TOP: f64 = ROWS[1] + 46.0;
/// The headings of the values of a column of a team, each with the right edge of its values from
/// the left edge of the column.
const FACED: [(&str, f64); 3] =
  [("Kills", COLUMN - 118.0), ("Deaths", COLUMN - 62.0), ("Score", COLUMN - 8.0)];
/// The right edge of the flag of a carrier, before which his name ends, from the left edge of the
/// column, and the width that the flag takes from the name.
const NAME_END: f64 = COLUMN - 158.0;
const FLAG_ROOM: f64 = 18.0;
/// The step from the middle of the rows to the points of each team, at each side of their colon.
const POINTS_GAP: f64 = 14.0;
/// The gap between the unit of the points of the teams and the mode and the map, and the left edge
/// of the mode and the map.
const UNIT_GAP: f64 = 12.0;
const HEADING_AT: f64 = 18.0;
/// The gap between the label of the time, or of the pause, and its value.
const TIME_GAP: f64 = 6.0;
/// The size of the mode and of the map, and the least size to which they shrink to fit.
const HEADING: f64 = 13.0;
const HEADING_LEAST: f64 = 9.0;

const WHITE: [u8; 3] = [0xff; 3];
const BLACK: [u8; 3] = [0x00; 3];
const GREY: [u8; 3] = [0x66; 3];
const MINE: [u8; 3] = [0xca, 0x79, 0x02];
const RANKED: [u8; 3] = [0xbb; 3];
const TEAM_RANKED: [u8; 3] = [0xdd; 3];
const DEAD: [u8; 3] = [0x9a; 3];
const SOFT: [u8; 3] = [0x99; 3];
const COLON: [u8; 3] = [0x77; 3];
const TIME: [u8; 3] = [0x54; 3];
const HEAD: [u8; 3] = [0x62; 3];
const PAUSED: [u8; 3] = [0x8a; 3];
const COUNTDOWN: [u8; 3] = [0xff, 0xd2, 0x7a];
const BLUE_BACK: [u8; 3] = [51, 102, 255];
const RED_BACK: [u8; 3] = [255, 0, 0];
const BLUE_TITLE: [u8; 3] = [0x9b, 0xd7, 0xfd];
const RED_TITLE: [u8; 3] = [0xfe, 0xab, 0xab];
/// The ink of the blue and of the red team, on the board and on the line of the score.
pub(crate) const BLUE: [u8; 3] = [0x55, 0x88, 0xff];
pub(crate) const RED: [u8; 3] = [0xff, 0x55, 0x55];
/// The opacity of the veil over the view.
const VEIL: f64 = 0.35;
/// The opacity of the back of the board.
const BACK: f64 = 0.8;
/// The opacity of the back and of the edge of a row, and of the edge of the button.
const HALF: f64 = 0.5;
/// The opacity of the back of the button while the board is shut, black, and while it shows,
/// white.
const SHUT: f64 = 0.4;
const LIT: f64 = 0.16;

/// The names of the classes, from the role 0, the spectator, to the role 3.
const CLASSES: [&str; 4] = ["Spectator", "Ninja", "Warrior", "Mage"];

/// A column of the rows: its heading with the left edge of the heading, the edge of its values,
/// which they start at, or end at when `right`, the size of their font, and the most advance of
/// a value, past which it ends with "…".
struct Column {
  head: (&'static str, f64),
  at: f64,
  right: bool,
  size: f64,
  most: Option<f64>,
}

const COLUMNS: [Column; 5] = [
  Column { head: ("Name", 34.0), at: 34.0, right: false, size: 16.0, most: Some(291.0) },
  Column { head: ("Class", 330.5), at: 330.5, right: false, size: 15.0, most: Some(89.0) },
  Column { head: ("Kills", 442.85), at: 473.0, right: true, size: 15.0, most: None },
  Column { head: ("Deaths", 489.55), at: 512.5, right: true, size: 15.0, most: None },
  Column { head: ("Score", 572.35), at: 610.0, right: true, size: 15.0, most: None },
];

/// A player of a room on the board, in the world that the room plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
  /// Says whether the row is the row of the player himself.
  pub me: bool,
  /// Says whether his fighter is down, or whether a mode with no respawn benched it, as
  /// [`arena_sim::moves::Spectator::benched`] says.
  pub dead: bool,
  /// His name.
  pub name: String,
  /// The role of his fighter, or of the fighter that a mode with no respawn benched, from 1 to 3,
  /// or 0, the spectator, while he has no fighter.
  pub role: u8,
  /// His kills in the round, as [`arena_sim::moves::Fighter::kills`] counts them.
  pub kills: u32,
  /// His deaths in the round, as [`arena_sim::moves::Fighter::deaths`] counts them.
  pub deaths: u32,
  /// His score, as [`arena_sim::moves::Fighter::score`] gives it.
  pub score: i64,
  /// The team of his fighter, or of the fighter that a mode with no respawn benched, in a mode of
  /// teams, and none in another mode or for a spectator, since a spectator plays in no team.
  pub team: Option<Team>,
  /// The team of the flag that his fighter carries in Capture The Flag, and none while it carries
  /// no flag.
  pub flag: Option<Team>,
}

/// The fighters, the spectators, the flags and the names of a world that a board shows.
pub(crate) struct Shown<'a> {
  pub(crate) fighters: &'a BTreeMap<Id, Fighter>,
  pub(crate) spectators: &'a BTreeMap<Id, Spectator>,
  pub(crate) flags: &'a [Flag],
  pub(crate) names: &'a BTreeMap<Id, String>,
}

/// What the board shows of a room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
  /// The mode and the map of the room, with a middle dot between them.
  pub heading: String,
  /// The name of the room.
  pub room: String,
  /// The step of the world of the room, which counts from the start of its game.
  pub step: u64,
  /// The mode of the world of the room, whose teams, if any, give the shape of the board.
  pub mode: Mode,
  /// The points of each team, which the board of a mode of teams alone shows.
  pub points: TeamPoints,
  /// The whole seconds left of the pause at the end of a round, or 0 while a round plays.
  pub pause: u32,
  /// The rows: the blue team, then the red team, then the players with no team, and in each group
  /// the fighters, then the spectators, each the most kills first, in the order of the roster for
  /// the same kills.
  pub rows: Vec<Row>,
}

/// What the view of a room shows of its scores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scores {
  /// The button alone, and the line of the score that the tally gives.
  Shut(Tally),
  /// The board over its veil, and the lit button over them.
  Open(Board),
}

impl Board {
  /// The board of the room of `settings` at the `state` of its world, whose `roster` holds the
  /// player `me`, with the fighters, the spectators, the flags and the names of the world that the
  /// client shows as the server decided it. In a mode of teams, the blue team comes first, then the
  /// red team, then the players with no team. In each group, the fighters come first, the most
  /// kills first, then the spectators, each with the kills, the deaths and the score that he holds
  /// in the round, the most kills first too. A player that a mode with no respawn benched shows as
  /// his fighter, down, until the next round. A player of the roster that the world does not hold
  /// yet shows as a spectator with nothing counted, and a player that no state named shows with
  /// his name in the roster.
  pub(crate) fn new<C>(
    settings: &Settings,
    state: &State<C>,
    (me, roster): (Id, &[Member]),
    shown: &Shown<'_>,
  ) -> Self {
    let mut rows: Vec<Row> = roster.iter().map(|member| shown.row(member, me)).collect();
    rows.sort_by_key(|row| {
      (row.team.is_none(), row.team == Some(Team::Red), row.role == 0, Reverse(row.kills))
    });
    let map = settings.map.map().map_or("", |(name, _)| name);
    let heading = format!("{} \u{b7} {map}", settings.mode.name());
    let (mode, points) = (state.mode(), state.team_points());
    let (room, step, pause) = (settings.name.clone(), state.step(), state.seconds_left());
    Self { heading, room, step, mode, points, pause, rows }
  }

  /// The parts that draw the board on a view of `size` pixels, in its units, which
  /// [`board_at`] places, in their order: the veil over the whole view, the back of the board,
  /// then the parts of a mode with no team, as [`Board::listed`] gives them, or of a mode of
  /// teams, as [`Board::faced`] gives them. `width` gives the advance in units of a text in a font
  /// and a size in units. Each text is a part of its own, so that a new second draws only its
  /// time, and a new value only its text.
  pub fn parts(&self, size: [u32; 2], width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let (scale, corner) = board_at(size);
    let [w, h] = size.map(f64::from);
    let view = [-corner[0] / scale, -corner[1] / scale, w / scale, h / scale];
    let veil = faded(VEIL, Mark::Fill { rect: view, colour: BLACK });
    let mut parts = vec![Part { rect: view, marks: vec![veil] }];
    parts.push(rounded(PANEL, PANEL_RADIUS, (BLACK, BACK), (BLACK, 1.0, 2.0)));
    parts.extend(if self.mode.teams() { self.faced(&width) } else { self.listed(&width) });
    parts
  }

  /// The parts of the board of a mode with no team after its back: its head, as [`Board::head`]
  /// gives it with the time at the middle of the rows, the headings, each row that it shows, its
  /// back then each of its texts, and the count of the players that it does not show, at least 2,
  /// since a board that does not show each row shows one row less than it holds.
  fn listed(&self, width: &impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let mut parts = self.head(None, width);
    let [left, top] = ROWS;
    let heads = top - HEADS_ABOVE;
    parts.push(ended("#", [left + RANK, heads], 12.0, HEAD, width));
    for Column { head: (words, at), .. } in &COLUMNS {
      parts.push(verdana(words, [left + at, heads], 12.0, HEAD, width));
    }
    let rows: Vec<&Row> = self.rows.iter().collect();
    let shown = fitted(&rows, fitting(FOOT - top));
    for (&(rank, row), row_top) in shown.iter().zip(tops(top)) {
      parts.extend(row.parts(Some(rank), row_top, width));
    }
    let hidden = rows.len() - shown.len();
    parts.extend(more(hidden, [left + NAME_AT, top + high(shown.len()) + 16.0], width));
    parts
  }

  /// The parts of the board of a mode of teams after its back: its head, as [`Board::head`] gives
  /// it aside of the unit of the points, the points of the blue team, a colon and the points of the
  /// red team at the middle of the rows, with their unit under them, the heads of the column of
  /// each team, as [`Board::column`] gives them, the rows of each team that fit above the
  /// spectators, with the count of the others, then the heading of the spectators and their rows on
  /// the whole width under the deeper column, as many as fit in the board.
  fn faced(&self, width: &impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let unit = unit(self.mode);
    let free = MIDDLE - width(unit, Family::Verdana.into(), 11.0) / 2.0 - UNIT_GAP - HEADING_AT;
    let mut parts = self.head(Some(free), width);
    let TeamPoints { blue, red } = self.points;
    parts.push(centred(":", [MIDDLE, 49.0], 30.0, COLON, width));
    parts.push(ended(&blue.to_string(), [MIDDLE - POINTS_GAP, 52.0], 34.0, BLUE, width));
    parts.push(verdana(&red.to_string(), [MIDDLE + POINTS_GAP, 52.0], 34.0, RED, width));
    parts.push(centred(unit, [MIDDLE, 70.0], 11.0, SOFT, width));
    let (fighters, watchers): (Vec<&Row>, Vec<&Row>) =
      self.rows.iter().partition(|row| row.team.is_some());
    let sides = [(Team::Blue, ROWS[0]), (Team::Red, ROWS[0] + COLUMN + GAP)].map(|(team, x)| {
      (team, x, fighters.iter().copied().filter(|row| row.team == Some(team)).collect::<Vec<_>>())
    });
    for (team, x, rows) in &sides {
      parts.extend(self.column(*team, rows, *x, width));
    }
    let below = if watchers.is_empty() { 0.0 } else { SPECTATORS_DROP + high(watchers.len()) };
    let most = fitting(FOOT - FACED_TOP - below);
    let mut deepest = 0;
    for (_, x, rows) in &sides {
      let shown = fitted(rows, most);
      for (&(rank, row), top) in shown.iter().zip(tops(FACED_TOP)) {
        parts.extend(row.faced(rank, [*x, top], width));
      }
      let hidden = rows.len() - shown.len();
      parts.extend(more(hidden, [x + NAME_AT, FACED_TOP + high(shown.len()) + 16.0], width));
      deepest = deepest.max(shown.len() + usize::from(hidden > 0));
    }
    if !watchers.is_empty() {
      let top = FACED_TOP + high(deepest) + SPECTATORS_DROP;
      parts.push(verdana("Spectators", [ROWS[0] + NAME_AT, top - HEADS_ABOVE], 12.0, HEAD, width));
      for (&(_, row), row_top) in fitted(&watchers, fitting(FOOT - top)).iter().zip(tops(top)) {
        parts.extend(row.parts(None, row_top, width));
      }
    }
    parts
  }

  /// The parts of the heads of the column of `team`, whose rows are `rows` and whose left edge
  /// lies at `x`: the name of the team in its ink, centred over the column, in
  /// [`Mode::TeamDeathMatchNoRespawn`] the count of its fighters alive over the count of its rows
  /// under it, then the headings of the rank, of the name and of the values.
  fn column(
    &self,
    team: Team,
    rows: &[&Row],
    x: f64,
    width: &impl Fn(&str, Font, f64) -> f64,
  ) -> Vec<Part> {
    let (name, ink) = match team {
      Team::Blue => ("BLUE TEAM", BLUE_TITLE),
      Team::Red => ("RED TEAM", RED_TITLE),
    };
    let middle = x + COLUMN / 2.0;
    let mut parts = vec![centred(name, [middle, 106.0], 17.0, ink, width)];
    if self.mode == Mode::TeamDeathMatchNoRespawn {
      let alive = rows.iter().filter(|row| !row.dead).count();
      let count = format!("{alive} / {} alive", rows.len());
      parts.push(centred(&count, [middle, 122.0], 11.0, SOFT, width));
    }
    let heads = FACED_TOP - HEADS_ABOVE;
    parts.push(ended("#", [x + RANK, heads], 12.0, HEAD, width));
    parts.push(verdana("Name", [x + NAME_AT, heads], 12.0, HEAD, width));
    for (words, at) in FACED {
      parts.push(ended(words, [x + at, heads], 12.0, HEAD, width));
    }
    parts
  }

  /// The parts of the head of the board, in their order: its title, "Scores", or "Round ended"
  /// during the pause at the end of a round, the mode and the map under it, the label and the
  /// value of the time, or of the seconds left of the pause, and the name of the room, which ends
  /// at [`RIGHT`] on the line of the title, cut with "…" past [`ROOM_MOST`]. With no `aside`, the
  /// label and the value stand together at the middle of the rows on the line of the title. With
  /// `aside`, the width that the mode and the map do not pass, the value ends at [`RIGHT`] on the
  /// line of the mode, with its label before it, and the mode and the map that would pass that
  /// width take the size that fits it, rounded down to a half unit, and [`HEADING_LEAST`] units at
  /// least.
  fn head(&self, aside: Option<f64>, width: &impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let advance = |words: &str, size| width(words, Family::Verdana.into(), size);
    let text = |words: &str, at, size, colour| verdana(words, at, size, colour, width);
    let right = |words: &str, at, size, colour| ended(words, at, size, colour, width);
    let (title, label, value, inks) = if self.pause > 0 {
      ("Round ended", "Next round in", format!("{} s", self.pause), (PAUSED, COUNTDOWN))
    } else {
      ("Scores", "Time", clock(self.step), (TIME, SOFT))
    };
    let wide = advance(&self.heading, HEADING);
    let size = aside
      .filter(|&free| wide > free)
      .map_or(HEADING, |free| ((HEADING * free / wide * 2.0).floor() / 2.0).max(HEADING_LEAST));
    let mut parts = vec![
      text(title, [HEADING_AT, 46.0], 24.0, WHITE),
      text(&self.heading, [HEADING_AT, 70.0], size, SOFT),
    ];
    let valued = advance(&value, 16.0);
    if aside.is_some() {
      parts.push(right(&value, [RIGHT, 70.0], 16.0, inks.1));
      parts.push(right(label, [RIGHT - valued - TIME_GAP, 70.0], 12.0, inks.0));
    } else {
      let labelled = advance(label, 12.0);
      let left = MIDDLE - (labelled + TIME_GAP + valued) / 2.0;
      parts.push(text(label, [left, 46.0], 12.0, inks.0));
      parts.push(text(&value, [left + labelled + TIME_GAP, 46.0], 16.0, inks.1));
    }
    let room = cut(&self.room, ROOM_MOST, |words| advance(words, 13.0));
    parts.push(right(&room, [RIGHT, 46.0], 13.0, SOFT));
    parts
  }
}

impl Shown<'_> {
  /// The row of `member`, the row of the player himself when he is `me`, with the fighter that a
  /// mode with no respawn benched, down, in place of his spectator, and the flag that his fighter
  /// carries.
  fn row(&self, member: &Member, me: Id) -> Row {
    let fighter = self.fighters.get(&member.id);
    let watcher = self.spectators.get(&member.id);
    let benched = watcher.and_then(|one| Some((one.benched()?, one.team())));
    let counted = fighter.map(|one| (one.kills, one.deaths, one.score()));
    let (kills, deaths, score) = counted
      .or_else(|| watcher.map(|one| (one.kills, one.deaths, one.score())))
      .unwrap_or_default();
    let (role, team) = fighter.map(|one| (one.role, one.team)).or(benched).unwrap_or((0, None));
    let carried = self.flags.iter().find(|flag| flag.carrier == Some(member.id));
    Row {
      me: member.id == me,
      dead: fighter.map_or(benched.is_some(), Fighter::downed),
      name: self.names.get(&member.id).unwrap_or(&member.name).clone(),
      role,
      kills,
      deaths,
      score,
      team,
      flag: carried.map(|flag| flag.team),
    }
  }
}

impl Row {
  /// The parts of the row on the whole width whose top lies at `top`: its back, orange for the
  /// player, else grey, with its edge, then its `rank`, if any, in white for the player, its name,
  /// as [`Row::named`] gives it, its class, its kills, its deaths and its score, in their ink, as
  /// [`Row::ink`] gives it. A name or a class too long for its column ends with "…".
  fn parts(
    &self,
    rank: Option<usize>,
    top: f64,
    width: &impl Fn(&str, Font, f64) -> f64,
  ) -> Vec<Part> {
    let left = ROWS[0];
    let back = if self.me { MINE } else { GREY };
    let rect = [left, top, ROW[0], ROW[1]];
    let mut parts = vec![rounded(rect, ROW_RADIUS, (back, HALF), (BLACK, HALF, 1.0))];
    let base = top + ROW_BASE;
    if let Some(rank) = rank {
      let ranked = if self.me { WHITE } else { RANKED };
      parts.push(ended(&rank.to_string(), [left + RANK, base], 13.0, ranked, width));
    }
    let class = CLASSES.get(usize::from(self.role)).unwrap_or(&CLASSES[0]);
    let values = [
      self.named(),
      (*class).to_owned(),
      self.kills.to_string(),
      self.deaths.to_string(),
      self.score.to_string(),
    ];
    for (column, value) in COLUMNS.iter().zip(values) {
      let font = Family::Verdana.into();
      let value = column.most.map_or_else(
        || value.clone(),
        |most| cut(&value, most, |words| width(words, font, column.size)),
      );
      let at = [left + column.at, base];
      parts.push(if column.right {
        ended(&value, at, column.size, self.ink(), width)
      } else {
        verdana(&value, at, column.size, self.ink(), width)
      });
    }
    parts
  }

  /// The parts of the row of a column of a team whose top left corner lies at `at`: its back, blue
  /// or red at half its opacity, with its edge, and for the player a second edge in orange inside
  /// it, then its `rank` in its team, in white for the player, its name, as [`Row::named`] gives
  /// it, cut with "…" before the flag of a carrier, the flag that he carries, in the ink of the
  /// team of the flag, and his kills, his deaths and his score, in their ink, as [`Row::ink`] gives
  /// it.
  fn faced(
    &self,
    rank: usize,
    [x, top]: [f64; 2],
    width: &impl Fn(&str, Font, f64) -> f64,
  ) -> Vec<Part> {
    let back = if self.team == Some(Team::Red) { RED_BACK } else { BLUE_BACK };
    let rect = [x, top, COLUMN, ROW[1]];
    let mut first = rounded(rect, ROW_RADIUS, (back, HALF), (BLACK, HALF, 1.0));
    if self.me {
      let segments = outline([x + 1.0, top + 1.0, COLUMN - 2.0, ROW[1] - 2.0], ROW_RADIUS);
      first.marks.push(Mark::Stroke { segments, width: 2.0, colour: MINE });
    }
    let (base, ink) = (top + ROW_BASE, self.ink());
    let ranked = if self.me { WHITE } else { TEAM_RANKED };
    let most = NAME_END - NAME_AT - if self.flag.is_some() { FLAG_ROOM } else { 0.0 };
    let name = cut(&self.named(), most, |words| width(words, Family::Verdana.into(), 15.0));
    let mut parts = vec![
      first,
      ended(&rank.to_string(), [x + RANK, base], 13.0, ranked, width),
      verdana(&name, [x + NAME_AT, base], 15.0, ink, width),
    ];
    if let Some(flag) = self.flag {
      let flagged = if flag == Team::Red { RED } else { BLUE };
      parts.push(ended("\u{2691}", [x + NAME_END, base], 15.0, flagged, width));
    }
    let values = [self.kills.to_string(), self.deaths.to_string(), self.score.to_string()];
    for ((_, at), value) in FACED.iter().zip(values) {
      parts.push(ended(&value, [x + at, base], 15.0, ink, width));
    }
    parts
  }

  /// His name, with " *dead*" after it while his fighter is down.
  fn named(&self) -> String {
    format!("{}{}", self.name, if self.dead { " *dead*" } else { "" })
  }

  /// The ink of the texts of the row: grey while his fighter is down, else white.
  fn ink(&self) -> [u8; 3] {
    if self.dead { DEAD } else { WHITE }
  }
}

/// The unit of the points of the teams in `mode`, as the board shows it under them.
fn unit(mode: Mode) -> &'static str {
  match mode {
    Mode::TeamDeathMatchNoRespawn => "rounds won",
    Mode::CaptureTheFlag => "captures",
    Mode::TeamDeathMatch | Mode::DeathMatch | Mode::LastManStanding => "points \u{b7} 10 per kill",
  }
}

/// The rows of `rows` that `most` rows hold, each with its rank from 1 in `rows`: each row while
/// they fit, else the first `most` - 1, with the row of the player in place of the last one when
/// he is not among them, so that the count of the others takes the last place.
fn fitted<'a>(rows: &[&'a Row], most: usize) -> Vec<(usize, &'a Row)> {
  let ranked = rows.iter().copied().zip(1..).map(|(row, rank)| (rank, row));
  if rows.len() <= most {
    return ranked.collect();
  }
  let mut shown: Vec<(usize, &Row)> = ranked.clone().take(most - 1).collect();
  let mine = ranked.skip(most - 1).find(|(_, row)| row.me);
  if let (Some(mine), Some(last)) = (mine, shown.last_mut()) {
    *last = mine;
  }
  shown
}

/// The count of the rows that `height` units hold, one at least.
fn fitting(height: f64) -> usize {
  (2..=u16::MAX).take_while(|&rows| f64::from(rows) * ROW_STEP <= height).count() + 1
}

/// The height of `rows` rows, from the top of the first to the top of the next.
fn high(rows: usize) -> f64 {
  iter::repeat_n(ROW_STEP, rows).sum()
}

/// The tops of the rows from the top of the first, `top`.
fn tops(top: f64) -> impl Iterator<Item = f64> {
  iter::successors(Some(top), |above| Some(above + ROW_STEP))
}

/// The count of the `hidden` players that a list does not show, as "+ 2 players", from the left
/// edge and on the baseline of `at`, or none when it shows each player.
fn more(hidden: usize, at: [f64; 2], width: &impl Fn(&str, Font, f64) -> f64) -> Option<Part> {
  (hidden > 0).then(|| verdana(&format!("+ {hidden} players"), at, 13.0, SOFT, width))
}

/// The part of `words` alone in Verdana of `size` units in `colour`, on its baseline at `at`, at
/// its middle.
fn centred(
  words: &str,
  [x, y]: [f64; 2],
  size: f64,
  colour: [u8; 3],
  width: &impl Fn(&str, Font, f64) -> f64,
) -> Part {
  let advance = width(words, Family::Verdana.into(), size);
  verdana(words, [x - advance / 2.0, y], size, colour, width)
}

/// The parts of the button in its units, which [`button_at`] places: its back, black at 40
/// percent, or white at 16 percent while the board is `open`, with its edge of black at 50
/// percent, and the word INFO in white Arial of 12 units in its middle. `width` gives the advance
/// in units of a text in a font and a size in units.
pub fn button(open: bool, width: impl Fn(&str, Font, f64) -> f64) -> [Part; 2] {
  let back = if open { (WHITE, LIT) } else { (BLACK, SHUT) };
  let info = Line {
    text: "INFO".to_owned(),
    at: INFO_AT,
    font: Family::Arial.into(),
    size: 12.0,
    colour: WHITE,
    anchor: Anchor::Foot,
  };
  [rounded(BUTTON, BUTTON_RADIUS, back, (BLACK, HALF, BUTTON_EDGE)), alone(info, width)]
}

/// The scale of the units of the button on a view of `size` pixels, the scale of the interface of
/// the player, and the pixel of their origin.
pub fn button_at(size: [u32; 2]) -> (f64, [f64; 2]) {
  let scale = hud::scale(size);
  (scale, BUTTON_AT.map(|at| at * scale))
}

/// The scale of the units of the board on a view of `size` pixels, 90 percent of the scale at
/// which it fills the view on its shorter side, and the pixel of their origin, so that the board
/// stands at the centre of the view.
pub fn board_at(size: [u32; 2]) -> (f64, [f64; 2]) {
  let [w, h] = size.map(f64::from);
  let scale = (w / BOARD[0]).min(h / BOARD[1]) * BOARD_SHARE;
  (scale, [(w - BOARD[0] * scale) / 2.0, (h - BOARD[1] * scale) / 2.0])
}

/// Says whether the pixel `at` of a view of `size` pixels lies on the button or on its edge.
pub(crate) fn over(at: [f64; 2], size: [u32; 2]) -> bool {
  let (scale, origin) = button_at(size);
  let [x, y, w, h] = BUTTON;
  let half = BUTTON_EDGE / 2.0;
  let [left, top] = [origin[0] + (x - half) * scale, origin[1] + (y - half) * scale];
  let [wide, high] = [(w + BUTTON_EDGE) * scale, (h + BUTTON_EDGE) * scale];
  (left..=left + wide).contains(&at[0]) && (top..=top + high).contains(&at[1])
}

/// The time of `step` since the start of the game, in minutes and seconds, as "1:05".
fn clock(step: u64) -> String {
  let seconds = step / u64::from(FPS);
  format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// `words`, or as much of its start as fits with "…" after it when its advance, which `advance`
/// gives, passes `most`.
fn cut(words: &str, most: f64, advance: impl Fn(&str) -> f64) -> String {
  if advance(words) <= most {
    return words.to_owned();
  }
  let mut kept = words.to_owned();
  while !kept.is_empty() && advance(&format!("{kept}\u{2026}")) > most {
    kept.pop();
  }
  format!("{kept}\u{2026}")
}

/// The part of `words` alone in Verdana of `size` units in `colour`, on its baseline at `at`, at
/// its left edge.
fn verdana(
  words: &str,
  at: [f64; 2],
  size: f64,
  colour: [u8; 3],
  width: &impl Fn(&str, Font, f64) -> f64,
) -> Part {
  let (text, font, anchor) = (words.to_owned(), Family::Verdana.into(), Anchor::Baseline);
  alone(Line { text, at, font, size, colour, anchor }, width)
}

/// The part of `words` alone in Verdana of `size` units in `colour`, on its baseline at `at`, at
/// its right edge.
fn ended(
  words: &str,
  [x, y]: [f64; 2],
  size: f64,
  colour: [u8; 3],
  width: &impl Fn(&str, Font, f64) -> f64,
) -> Part {
  let advance = width(words, Family::Verdana.into(), size);
  verdana(words, [x - advance, y], size, colour, width)
}

/// The part of the rectangle `rect` with round corners of `radius`, filled with a colour at an
/// opacity, and stroked along its edge with a colour at an opacity, in a width of units. The part
/// holds the half of the stroke out of the rectangle.
fn rounded(
  rect: [f64; 4],
  radius: f64,
  (colour, opacity): ([u8; 3], f64),
  (edge, seen, wide): ([u8; 3], f64, f64),
) -> Part {
  let fill = faded(opacity, Mark::Round { rect, radius, colour });
  let segments = outline(rect, radius);
  let stroke = faded(seen, Mark::Stroke { segments, width: wide, colour: edge });
  let [x, y, w, h] = rect;
  let half = wide / 2.0;
  Part { rect: [x - half, y - half, w + wide, h + wide], marks: vec![fill, stroke] }
}

/// `mark` at `opacity`, or `mark` itself at full opacity.
fn faded(opacity: f64, mark: Mark) -> Mark {
  if opacity >= 1.0 { mark } else { Mark::Faded { opacity, marks: vec![mark] } }
}

#[cfg(test)]
mod tests;
