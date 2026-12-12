//! The line of the score at the top of the view of a room, and the notes over the view.
//!
//! The line shows, at the scale of the interface of the player, in a mode of teams the points of
//! the blue and of the red team in their colours with the name of the mode and its goal under
//! them, and in another mode the name of the mode with its goal, or with the count of the fighters
//! alive in Last Man Standing. It shows while the board of the scores does not.
//!
//! A note is a text in bold Verdana with a black edge and a glow, over a bar of the colour of the
//! glow. In Capture The Flag, a take, a return and a capture of a flag show a note near the top of
//! the view, and the end of each round won shows a note at its middle, each as the world that the
//! client shows as the server decided it says. A note of a flag slides down to its place and a
//! note of a win shrinks to it, while each fades in and its bar grows, in 10 steps. A note then
//! shows whole up to its step 40 and fades out in 200 steps. A new note takes the place of the
//! note at its place. The processor draws the text and the bar of a note once, at its full
//! width, and the graphics adapter moves, stretches and fades them.

use std::collections::BTreeMap;

use arena_sim::moves::{Flagged, Id, Limits, Line as Logged, Mode, Team, TeamPoints};

use crate::font::{Family, Font, Writing, Written};
use crate::hud;
use crate::picture::{Anchor, Line, Picture, padded};
use crate::scores::{BLUE, RED};

/// The steps from the start of a note to the start of its fade, and the steps of its fade.
const HOLD: u32 = 40;
const FADE: u32 = 200;

/// The steps in which a note comes to its place and its bar grows to its full width.
const EASE: f64 = 10.0;

/// The most advance of the text of a note, in its units: a wider text takes a smaller font.
const WIDEST: f64 = 640.0;

/// The blur of the glow of the text of a note and of its bar, in pixels for each pixel of a unit.
const GLOW_BLUR: f64 = 14.0;
const BAR_BLUR: f64 = 6.0;

/// The opacity of the black edge of the text of a note.
const EDGE: f64 = 0.85;

/// The font of a note, and of the points of the teams and of a line alone on the line of the
/// score.
const BOLD: Font = Font { family: Family::Verdana, bold: true };

/// The font of the mode under the points of the teams.
const PLAIN: Font = Font { family: Family::Verdana, bold: false };

/// The colour of a line alone and of the dot between the points of the teams, and the colour of
/// the mode under them.
const LIGHT: [u8; 3] = [0xcf, 0xd6, 0xe4];
const DIM: [u8; 3] = [0xaa, 0xb2, 0xc2];

/// The top of the first and of the second row of the line, the size of their fonts, in units of
/// the interface, and the gap between the dot and the points of each team.
const ROWS: [(f64, f64); 2] = [(8.0, 14.0), (26.0, 11.0)];
const GAP: f64 = 12.0;

/// The black shadow of each text of the line: its blur and its offset, in pixels.
pub(crate) const SHADOW: (f64, [f64; 2]) = (3.0, [0.0, 1.0]);

/// The text of a note, its colour, and the colour of its glow and of its bar.
#[derive(Clone, Copy)]
struct Look {
  text: &'static str,
  colour: [u8; 3],
  glow: [u8; 3],
}

const TAKEN: Look =
  Look { text: "The enemy has your flag !", colour: [0xff, 0xff, 0x99], glow: [0xcc, 0x99, 0x00] };
const CARRIED: Look =
  Look { text: "You have the enemy flag !", colour: [0xb9, 0xff, 0x9e], glow: [0x33, 0x99, 0x00] };
const RETURNED: Look =
  Look { text: "Flag returned to its place", colour: [0xc6, 0xd1, 0xd2], glow: [0x64, 0xa2, 0xce] };
const SCORED: Look =
  Look { text: "+1 for your team !", colour: [0xff; 3], glow: [0x00, 0xff, 0x00] };
const STOLEN: Look =
  Look { text: "They stole your flag =(", colour: [0xff, 0x4a, 0x4a], glow: [0x99, 0x33, 0x00] };
const BLUE_WINS: Look =
  Look { text: "BLUE TEAM WINS", colour: [0x4d, 0x8d, 0xff], glow: [0x00, 0x66, 0xff] };
const RED_WINS: Look =
  Look { text: "RED TEAM WINS", colour: [0xff, 0x40, 0x40], glow: [0xff, 0x00, 0x00] };
const YOU_WIN: Look =
  Look { text: "YOU WIN", colour: [0xff, 0xd2, 0x7a], glow: [0xff, 0xcc, 0x00] };
const OTHER_WINS: Look = Look { text: " WINS", colour: [0xe6; 3], glow: [0xcc; 3] };
const ENDED: Look = Look { text: "ROUND ENDED", colour: [0xcc; 3], glow: [0x99; 3] };

/// The place of a note on the view, which holds one note at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
  /// The place of the notes of the flags, near the top of the view.
  Flag,
  /// The place of the notes of the end of a round, at the middle of the view.
  Win,
}

impl Place {
  /// The middle of a note of the place, in parts of the height of the view.
  fn height(self) -> f64 {
    match self {
      Self::Flag => 0.22,
      Self::Win => 0.5,
    }
  }

  /// The size of the font of a note of the place, in its units.
  fn size(self) -> f64 {
    match self {
      Self::Flag => 22.0,
      Self::Win => 46.0,
    }
  }

  /// The width of the black edge of the text of a note of the place, in its units.
  pub(crate) fn edge(self) -> f64 {
    match self {
      Self::Flag => 5.0,
      Self::Win => 8.0,
    }
  }

  /// The top of the bar of a note of the place, under the middle of its text, and its height, in
  /// its units.
  pub(crate) fn bar(self) -> [f64; 2] {
    match self {
      Self::Flag => [19.0, 2.0],
      Self::Win => [31.0, 3.0],
    }
  }
}

/// A note, with the steps since it started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Note {
  pub(crate) text: String,
  colour: [u8; 3],
  glow: [u8; 3],
  place: Place,
  age: u32,
}

/// The notes that show, one at most at each place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
  notes: Vec<Note>,
}

impl Notes {
  /// Shows the note of `flagged` for the player of the fighter `me` of `team`, if any: to the
  /// carrier, `You have the enemy flag !`, and to the team of a flag taken by another, `The enemy
  /// has your flag !`; to each player, `Flag returned to its place`; and at a capture, to the team
  /// of the flag, `They stole your flag =(`, and to the other team, `+1 for your team !`. A player
  /// with no team, as a spectator, sees no note of a capture, since no team of his scores or loses.
  pub fn flag(&mut self, flagged: Flagged, me: Id, team: Option<Team>) {
    let look = match (flagged, team) {
      (Flagged::Taken { by, .. }, _) if by == me => CARRIED,
      (Flagged::Taken { team: flag, .. }, Some(mine)) if flag == mine => TAKEN,
      (Flagged::Returned(_), _) => RETURNED,
      (Flagged::Captured(flag), Some(mine)) => {
        if flag == mine {
          STOLEN
        } else {
          SCORED
        }
      }
      (Flagged::Taken { .. } | Flagged::Captured(_), _) => return,
    };
    self.show(look.text.to_owned(), look, Place::Flag);
  }

  /// Shows the note of the end of a round that `line` logs, if any, for the player of the fighter
  /// `me`, a spectator when `watching`, with the names of `names`: `BLUE TEAM WINS` or `RED TEAM
  /// WINS`, which a spectator does not see, `YOU WIN`, `<NAME> WINS` with the name of the winner
  /// in capitals, or `ROUND ENDED` with no winner.
  pub fn line(&mut self, line: Logged, (me, watching): (Id, bool), names: &BTreeMap<Id, String>) {
    let (text, look) = match line {
      Logged::TeamWon(_) if watching => return,
      Logged::TeamWon(Team::Blue) => (BLUE_WINS.text.to_owned(), BLUE_WINS),
      Logged::TeamWon(Team::Red) => (RED_WINS.text.to_owned(), RED_WINS),
      Logged::Won(winner) if winner == me => (YOU_WIN.text.to_owned(), YOU_WIN),
      Logged::Won(winner) => {
        let name = names.get(&winner).map_or_else(String::new, |name| name.to_uppercase());
        (name + OTHER_WINS.text, OTHER_WINS)
      }
      Logged::Ended => (ENDED.text.to_owned(), ENDED),
      _ => return,
    };
    self.show(text, look, Place::Win);
  }

  fn show(&mut self, text: String, look: Look, place: Place) {
    self.notes.retain(|note| note.place != place);
    let Look { colour, glow, .. } = look;
    self.notes.push(Note { text, colour, glow, place, age: 0 });
  }

  /// Ages each note by a step. A note goes after [`HOLD`] and [`FADE`] steps.
  pub fn step(&mut self) {
    for note in &mut self.notes {
      note.age += 1;
    }
    self.notes.retain(|note| note.age <= HOLD + FADE);
  }

  /// The notes that show, the oldest first.
  pub(crate) fn shown(&self) -> &[Note] {
    &self.notes
  }
}

/// What the processor draws of a note, once: its text in bold Verdana of `size` units, whose
/// advance is `width` units, in its colour, with its glow and the bar under it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Letters {
  pub(crate) text: String,
  pub(crate) size: f64,
  pub(crate) width: f64,
  pub(crate) colour: [u8; 3],
  pub(crate) glow: [u8; 3],
  pub(crate) place: Place,
}

/// Where a note shows at its step on a view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pose {
  /// The pixel of the middle of its text.
  pub(crate) at: [f64; 2],
  /// The pixels of a unit of the note.
  pub(crate) scale: f64,
  pub(crate) opacity: f64,
  /// The width of its bar, in units.
  pub(crate) bar: f64,
}

/// The cut of the bar of a note at its full width into its two ends and the column of its middle,
/// in pixels from the middle of its text: the left edge and the width of each end, the top and the
/// height of each, and the left and the right edge of the bar. The columns between the ends hold
/// the same colours, so the column of the middle stretches over them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cut {
  pub(crate) left: [f64; 2],
  pub(crate) right: [f64; 2],
  pub(crate) rows: [f64; 2],
  pub(crate) edges: [f64; 2],
}

impl Note {
  /// What the processor draws of the note, whose advance `width` measures in a font and a size in
  /// units. A text wider than [`WIDEST`] units takes the size, to a hundredth, at which it is that
  /// wide.
  pub(crate) fn letters(&self, width: impl Fn(&str, Font, f64) -> f64) -> Letters {
    let size = self.place.size();
    let wide = width(&self.text, BOLD, size);
    let (size, width) = if wide > WIDEST {
      ((size * WIDEST / wide * 100.0).round() / 100.0, WIDEST)
    } else {
      (size, wide)
    };
    let Self { text, colour, glow, place, .. } = self.clone();
    Letters { text, size, width, colour, glow, place }
  }

  /// Where the note shows on a view of `view` pixels, with the advance `width` of its text in
  /// units: its middle at the middle of the view in x and at the height of its place, at the scale
  /// of the interface of the player. While it comes, a note of a flag stands up to 16 units higher
  /// and a note of a win up to 1.35 times larger, and its bar takes from 30 percent of the advance
  /// of its text to the whole of it.
  pub(crate) fn pose(&self, view: [u32; 2], width: f64) -> Pose {
    let (scale, eased) = (hud::scale(view), self.eased());
    let [wide, high] = view.map(f64::from);
    let (lift, grown) = match self.place {
      Place::Flag => (-16.0 * (1.0 - eased), 1.0),
      Place::Win => (0.0, 1.35 - 0.35 * eased),
    };
    let at = [wide / 2.0, high * self.place.height() + lift * scale];
    Pose {
      at,
      scale: scale * grown,
      opacity: self.faded() * eased,
      bar: width * (0.3 + 0.7 * eased),
    }
  }

  /// How far the note came to its place, from 0 to 1, as a cube eases out.
  fn eased(&self) -> f64 {
    1.0 - (1.0 - (f64::from(self.age) / EASE).min(1.0)).powi(3)
  }

  /// The opacity of its fade: 1 up to the step [`HOLD`], then `1 - t (2 - t)` while `t` goes from
  /// 0 to 1 over [`FADE`] steps.
  fn faded(&self) -> f64 {
    let t = ((f64::from(self.age) - f64::from(HOLD)) / f64::from(FADE)).clamp(0.0, 1.0);
    1.0 - t * (2.0 - t)
  }
}

impl Letters {
  /// The picture of the text at `scale` pixels for each unit, as `writing` draws it: its black
  /// edge, then its glow, then its glyphs, with the pixel of the middle of the text in it.
  pub(crate) fn picture(&self, scale: f64, writing: &impl Writing) -> (Picture, [f64; 2]) {
    let written = writing.write(&self.text, BOLD, self.size * scale);
    let (edge, sigma) = (self.place.edge() * scale, GLOW_BLUR * scale / 2.0);
    let written: Written = padded(&written, whole((3.0 * sigma).max(edge / 2.0).ceil()));
    let mut picture = Picture::new(written.size, 1.0, [0.0; 2]);
    let at = written.origin;
    picture.outline(&written, at, edge, [0; 3], EDGE);
    picture.shadow(&written, at, sigma, self.glow, 1.0);
    picture.text(&written, at, self.colour);
    (picture, [at[0] + written.width / 2.0, at[1] + self.size * scale / 2.0])
  }

  /// The cut of the bar at `scale` pixels for each unit, as [`Cut`] says.
  pub(crate) fn cut(&self, scale: f64) -> Cut {
    let [top, high] = self.place.bar();
    let reach = (3.0 * BAR_BLUR * scale / 2.0).ceil();
    let inner = reach + 2.0;
    let edges = [-self.width / 2.0 * scale, self.width / 2.0 * scale];
    let rows = [(top * scale).floor() - reach, ((top + high) * scale).ceil() + reach];
    let left = [edges[0].floor() - reach, reach + inner];
    let right = [edges[1].ceil() - inner, inner + reach];
    Cut { left, right, rows: [rows[0], rows[1] - rows[0]], edges }
  }

  /// The pictures of the left end, of the column of the middle and of the right end of the bar at
  /// its full width at `scale` pixels for each unit, as [`Letters::cut`] cuts them: the glow of the
  /// bar under the bar, both in the colour of the glow.
  pub(crate) fn bar(&self, scale: f64) -> [Picture; 3] {
    let Cut { left, right, rows: [top, tall], .. } = self.cut(scale);
    let [y, high] = self.place.bar();
    let rect = [-self.width / 2.0, y, self.width, high];
    let piece = |[x, wide]: [f64; 2]| {
      let mut picture = Picture::new([whole(wide), whole(tall)], scale, [-x, -top]);
      picture.glow(rect, BAR_BLUR * scale, self.glow);
      picture.fill(rect, self.glow);
      picture
    };
    [piece(left), piece([0.0, 1.0]), piece(right)]
  }
}

impl Pose {
  /// The pixel of the top left corner of the text and the pixels that it shows on, when its
  /// picture of `size` pixels, whose middle is `middle`, was drawn at `drawn` pixels for each
  /// unit.
  pub(crate) fn text(&self, drawn: f64, middle: [f64; 2], size: [u32; 2]) -> ([i32; 2], [u32; 2]) {
    let grown = self.scale / drawn;
    let corner = [0, 1].map(|axis| self.at[axis] - middle[axis] * grown);
    (corner.map(|at| pixel(at.round())), size.map(|side| whole((f64::from(side) * grown).round())))
  }

  /// The pixel of the top left corner of the left end, of the middle and of the right end of the
  /// bar, as `cut` cut them at `drawn` pixels for each unit, and the pixels that each shows on.
  pub(crate) fn bar(&self, drawn: f64, cut: &Cut) -> [([i32; 2], [u32; 2]); 3] {
    let grown = self.scale / drawn;
    let ends = [-1.0, 1.0].map(|side| side * self.bar * self.scale / 2.0);
    let [top, tall] = cut.rows.map(|at| at * grown);
    let place = |[x, wide]: [f64; 2], end: usize| {
      let left = self.at[0] + ends[end] + (x - cut.edges[end]) * grown;
      [left.round(), (left + wide * grown).round()]
    };
    let ([left, inner], [outer, right]) = (place(cut.left, 0), place(cut.right, 1));
    let y = (self.at[1] + top).round();
    let high = whole((self.at[1] + top + tall).round() - y);
    let piece = |from: f64, to: f64| ([pixel(from), pixel(y)], [whole((to - from).max(0.0)), high]);
    [piece(left, inner), piece(inner, outer), piece(outer, right)]
  }
}

/// What the line of the score shows of a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tally {
  /// The mode of the world that the client shows as the server decided it.
  pub mode: Mode,
  /// The limits of the room, which the line names in the mode where each ends a round.
  pub limits: Limits,
  /// The points of each team.
  pub points: TeamPoints,
  /// The fighters alive.
  pub alive: usize,
}

impl Tally {
  /// The texts of the line in the units of the interface of the player from the middle of the top
  /// of the view, each with its black shadow, as [`SHADOW`] says: in a mode of teams, `Blue` and
  /// its points in blue, a dot, and the points of the red team and `Red` in red, in bold Verdana of
  /// 14 units, then under them the name of the mode and its goal in Verdana of 11 units; in another
  /// mode, the name of the mode and its goal, or the fighters alive in Last Man Standing, in bold
  /// Verdana of 14 units. `width` measures the advance of a text in a font and a size in units.
  pub(crate) fn lines(&self, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Line> {
    let line = |text: String, x: f64, row: usize, (font, colour): (Font, [u8; 3]), align: f64| {
      let (top, size) = ROWS[row];
      let left = x - width(&text, font, size) * align;
      Line { text, at: [left, top], font, size, colour, anchor: Anchor::Top }
    };
    let alone =
      |goal: String| vec![line(format!("{}{goal}", self.mode.name()), 0.0, 0, (BOLD, LIGHT), 0.5)];
    let teams = |goal: String| {
      let TeamPoints { blue, red } = self.points;
      vec![
        line(format!("{} {blue}", Team::Blue.name()), -GAP, 0, (BOLD, BLUE), 1.0),
        line("\u{b7}".to_owned(), 0.0, 0, (BOLD, LIGHT), 0.5),
        line(format!("{red} {}", Team::Red.name()), GAP, 0, (BOLD, RED), 0.0),
        line(format!("{}{goal}", self.mode.name()), 0.0, 1, (PLAIN, DIM), 0.5),
      ]
    };
    match self.mode {
      Mode::DeathMatch => alone(format!(" \u{b7} first to {} kills", self.limits.kills)),
      Mode::LastManStanding => alone(format!(" \u{b7} {} alive", self.alive)),
      Mode::TeamDeathMatch => teams(format!(" \u{b7} first to {}", self.limits.score)),
      Mode::TeamDeathMatchNoRespawn => teams(" \u{b7} rounds won".to_owned()),
      Mode::CaptureTheFlag => teams(" \u{b7} captures".to_owned()),
    }
  }
}

/// The scale of the units of the line on a view of `size` pixels, the scale of the interface of
/// the player, and the pixel of their origin, at the middle of the top of the view.
pub(crate) fn line_at(size: [u32; 2]) -> (f64, [f64; 2]) {
  (hud::scale(size), [f64::from(size[0]) / 2.0, 0.0])
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "a side of a picture of a note is a whole number of pixels from 0, far under 2^32"
)]
fn whole(value: f64) -> u32 {
  value as u32
}

#[expect(
  clippy::cast_possible_truncation,
  reason = "a pixel of a note on the screen is a whole number far under 2^31"
)]
fn pixel(value: f64) -> i32 {
  value as i32
}

#[cfg(test)]
mod tests;
