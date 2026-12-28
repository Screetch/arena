//! The log of the fights at the top right of the view of the player, and the message of his last
//! kill or of the last streak of any fighter at the top of the view, in its middle, which fades.
//!
//! The server decides each line, and the log keeps the last 4 lines, each with the names that its
//! fighters had at its step and the colour that it has for the player: yellow when his fighter
//! killed another, won the round or changed the map or the mode of the room, or when his team won
//! the round, red when his fighter is the second fighter of the line, or the first with no second,
//! and grey else, as for a round that another team won or that ended with no winner. A level of a
//! kill that the server sends with a phrase takes the place of the message, for each player and
//! for each spectator, and a later kill of the player or a later phrase takes its place. The log
//! and the message stand on stages of 700 by 500 units at one scale, the least of the two
//! stretches of the view: the stage of the log at the top right of the view, and the stage of the
//! message at its top, in its middle.

use std::collections::{BTreeMap, VecDeque};

use arena_sim::moves::{Id, Level, Line, Team};

use crate::font::{Family, Font};
use crate::veil::STAGE;

/// The lines that the log holds at most. A new line takes the place of the oldest.
const SHOWN: usize = 4;

/// The rows of the log. The newest line stands on the last, and each older line on the row above.
const ROWS: u32 = 6;

/// The steps that the message of a kill shows at full opacity.
const HOLD: u32 = 120;

/// The steps in which the message of a kill then fades.
const FADE: u32 = 160;

/// The colour of a line in which the fighter of the player killed another.
const MINE: [u8; 3] = [0xfb, 0xf0, 0x9d];

/// The colour of a line in which the fighter of the player died.
const HURT: [u8; 3] = [0xff, 0x81, 0x81];

/// The colour of each other line.
const OTHER: [u8; 3] = [0xcc; 3];

/// The colour of the words of the message of a kill before the name.
const WHITE: [u8; 3] = [0xff; 3];

/// The colour of the phrase of a streak.
const PHRASE: [u8; 3] = [0xff, 0x00, 0x00];

/// The words of the message of a kill before the name.
const YOU_KILLED: &str = "You killed ";

/// The depth of the baseline under the top of the em box, and of the bottom of the line under the
/// baseline, for each unit of the size of the font.
const ASCENT: f64 = 0.905;
const DESCENT: f64 = 0.212;

/// The size of the font of the log, in units of its stage.
const LOG_SIZE: f64 = 10.0;

/// The right edge of each line of the log, in units of its stage.
const RIGHT: f64 = 500.95 + 196.0 - 2.0;

/// The baseline of the first row of the log, in units of its stage.
const TOP: f64 = 5.0 + -2.0 + 2.0 + LOG_SIZE * ASCENT;

/// The space between the baselines of two rows of the log, in units of its stage.
const PITCH: f64 = LOG_SIZE * (ASCENT + DESCENT) + -2.0;

/// The length of the shadow of the log, in units of its stage, and its angle, in degrees.
const SHADOW: (f64, f64) = (1.0, 44.999);

/// The size of the font of the message of a kill, in units of its stage.
const SAID_SIZE: f64 = 19.0;

/// The middle of the message of a kill, and its baseline, in units of its stage.
const SAID_AT: [f64; 2] =
  [7.0 + f64::midpoint(-2.0, 689.95), 66.75 + -2.0 + 2.0 + SAID_SIZE * ASCENT];

/// The log of the fights that the player sees, and the message of his last kill or of the last
/// streak of any fighter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feed {
  lines: VecDeque<Logged>,
  said: Option<Said>,
}

/// A line of the log, as the player sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Logged {
  /// The name of the first fighter, as it was at the step of the line, or of the team that won the
  /// round, if any.
  pub(crate) subject: Option<String>,
  pub(crate) verb: &'static str,
  /// The name of the second fighter, if any, as it was at the step of the line.
  pub(crate) object: Option<String>,
  pub(crate) colour: [u8; 3],
}

/// The message of a kill: the name of the fighter that the player killed, or the name of the
/// killer of a streak with its phrase, and the steps since the kill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
  pub(crate) name: String,
  /// The phrase of the level of a streak, which follows the name of its killer, if any.
  pub(crate) phrase: Option<&'static str>,
  pub(crate) age: u32,
}

/// A text of the log or of the message of a kill.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Piece {
  pub(crate) text: String,
  /// The left edge of the text and its baseline, in units of its stage.
  pub(crate) at: [f64; 2],
  pub(crate) font: Font,
  /// The size of its font, in units of its stage.
  pub(crate) size: f64,
  pub(crate) colour: [u8; 3],
}

/// The texts of a stage on the view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Block {
  /// The pixel of the top left corner of the stage.
  pub(crate) origin: [f64; 2],
  /// The pixels of a unit of the stage, in x and in y.
  pub(crate) scale: f64,
  pub(crate) pieces: Vec<Piece>,
  /// The offset in pixels of the black shadow, with no blur, that each piece casts, if any.
  pub(crate) shadow: Option<[f64; 2]>,
}

/// A row of texts, each at the advance of the one before it: each text, whether it is bold, and
/// its colour.
struct Row {
  parts: Vec<(String, bool, [u8; 3])>,
  /// The point that the row aligns on, in units of its stage.
  at: [f64; 2],
  /// Says whether the middle of the row stands on `at`, or else its right edge.
  centred: bool,
  /// The size of its font, in units of its stage.
  size: f64,
  family: Family,
}

impl Feed {
  /// Adds `line`, with the names of `names`, as the player of the fighter `me` of the team `team`
  /// sees it. A fighter with no name shows an empty name. A kill by `me` starts its message again
  /// with the name of the fighter that it killed.
  pub(crate) fn add(
    &mut self,
    line: Line,
    me: Id,
    team: Option<Team>,
    names: &BTreeMap<Id, String>,
  ) {
    let name = |id: Id| names.get(&id).cloned().unwrap_or_default();
    let (subject, object) = (line.subject(), line.object());
    let colour = match (line, object) {
      (Line::TeamWon(won), _) if team == Some(won) => MINE,
      (_, Some(object)) if subject == Some(me) => {
        self.said = Some(Said { name: name(object), phrase: None, age: 0 });
        MINE
      }
      _ if subject == Some(me) && line.fallen().is_none() => MINE,
      _ if object.or(subject) == Some(me) => HURT,
      _ => OTHER,
    };
    let subject = match line {
      Line::TeamWon(won) => Some(format!("{} team", won.name())),
      _ => subject.map(name),
    };
    let (verb, object) = (line.verb(), object.map(name));
    self.lines.push_back(Logged { subject, verb, object, colour });
    if self.lines.len() > SHOWN {
      self.lines.pop_front();
    }
  }

  /// Takes the level `level` of a kill by the fighter `by`, with the names of `names`: a level
  /// with a phrase starts the message again with the name of `by` and that phrase, in place of
  /// the message before it, whoever the player is.
  pub(crate) fn streak(&mut self, by: Id, level: Level, names: &BTreeMap<Id, String>) {
    if let Some(phrase) = level.phrase() {
      let name = names.get(&by).cloned().unwrap_or_default();
      self.said = Some(Said { name, phrase: Some(phrase), age: 0 });
    }
  }

  /// Ages the message of a kill by a step. It goes after [`HOLD`] and [`FADE`] steps.
  pub(crate) fn step(&mut self) {
    if let Some(said) = &mut self.said {
      said.age += 1;
    }
    self.said.take_if(|said| said.age >= HOLD + FADE);
  }

  /// The lines of the log, the oldest first.
  #[cfg_attr(not(test), expect(dead_code, reason = "only the tests read the log apart"))]
  pub(crate) fn lines(&self) -> &VecDeque<Logged> {
    &self.lines
  }

  /// The message of the last kill of the player, while it shows.
  #[cfg_attr(not(test), expect(dead_code, reason = "only the tests read the message apart"))]
  pub(crate) fn said(&self) -> Option<&Said> {
    self.said.as_ref()
  }

  /// The opacity of the message of a kill: 1 for [`HOLD`] steps, then `1 - t (2 - t)` while `t`
  /// goes from 0 to 1 over [`FADE`] steps, and 0 with no message.
  pub(crate) fn opacity(&self) -> f64 {
    let Some(said) = &self.said else { return 0.0 };
    if said.age < HOLD {
      return 1.0;
    }
    let t = (f64::from(said.age - HOLD) / f64::from(FADE)).min(1.0);
    1.0 - t * (2.0 - t)
  }

  /// The log on a view of `size` pixels, on the stage at the top right of the view: each line in
  /// Arial at 10 units, the names of the fighters and of the teams in bold, aligned right, with a
  /// shadow. `width` measures a text
  /// in a font of a size, in units of the stage.
  pub(crate) fn log(&self, size: [u32; 2], width: impl Fn(&str, Font, f64) -> f64) -> Block {
    let mut rows: Vec<(u32, &Logged)> = (0..ROWS).rev().zip(self.lines.iter().rev()).collect();
    rows.reverse();
    let pieces = rows.into_iter().flat_map(|(row, line)| {
      let mut parts = match &line.subject {
        Some(subject) => vec![(subject.clone(), true), (format!(" {}", line.verb), false)],
        None => vec![(line.verb.to_owned(), false)],
      };
      if let Some(object) = &line.object {
        parts.extend([(" ".to_owned(), false), (object.clone(), true)]);
      }
      let parts = parts.into_iter().map(|(text, bold)| (text, bold, line.colour)).collect();
      let at = [RIGHT, TOP + f64::from(row) * PITCH];
      placed(Row { parts, at, centred: false, size: LOG_SIZE, family: Family::Arial }, &width)
    });
    let (scale, (length, angle)) = (scale(size), SHADOW);
    let shadow = [angle.to_radians().cos(), angle.to_radians().sin()].map(|at| length * at * scale);
    let [left, _] = corners(size);
    Block { origin: [left, 0.0], scale, pieces: pieces.collect(), shadow: Some(shadow) }
  }

  /// The message of a kill on a view of `size` pixels, while it shows, on the stage at the top of
  /// the view, in its middle: `You killed ` in white, then the name in bold in [`MINE`], or the
  /// name of the killer of a streak and its phrase as one text in [`PHRASE`], not bold, in the
  /// sans-serif font at 19 units, centred, with no shadow. `width` measures as for
  /// [`Feed::log`].
  pub(crate) fn message(
    &self,
    size: [u32; 2],
    width: impl Fn(&str, Font, f64) -> f64,
  ) -> Option<Block> {
    let said = self.said.as_ref()?;
    let parts = match said.phrase {
      Some(phrase) => vec![(format!("{}{phrase}", said.name), false, PHRASE)],
      None => vec![(YOU_KILLED.to_owned(), false, WHITE), (said.name.clone(), true, MINE)],
    };
    let row = Row { parts, at: SAID_AT, centred: true, size: SAID_SIZE, family: Family::SansSerif };
    let [_, middle] = corners(size);
    let pieces = placed(row, &width);
    Some(Block { origin: [middle, 0.0], scale: scale(size), pieces, shadow: None })
  }
}

/// The pixels of a unit of the stages on a view of `size` pixels: the least of its two stretches.
pub(crate) fn scale(size: [u32; 2]) -> f64 {
  (f64::from(size[0]) / STAGE[0]).min(f64::from(size[1]) / STAGE[1])
}

/// The left edge of the stage at the right of a view of `size` pixels, and of the stage in its
/// middle.
fn corners(size: [u32; 2]) -> [f64; 2] {
  let left = f64::from(size[0]) - STAGE[0] * scale(size);
  [left, left / 2.0]
}

/// The pieces of `row`, each measured by `width` in its own font.
fn placed(row: Row, width: &impl Fn(&str, Font, f64) -> f64) -> Vec<Piece> {
  let Row { parts, at, centred, size, family } = row;
  let font = |bold: bool| Font { family, bold };
  let whole: f64 = parts.iter().map(|(text, bold, _)| width(text, font(*bold), size)).sum();
  let mut x = if centred { at[0] - whole / 2.0 } else { at[0] - whole };
  let piece = |(text, bold, colour): (String, bool, [u8; 3])| {
    let piece = Piece { at: [x, at[1]], font: font(bold), size, colour, text };
    x += width(&piece.text, piece.font, size);
    piece
  };
  parts.into_iter().map(piece).collect()
}

#[cfg(test)]
mod tests;
