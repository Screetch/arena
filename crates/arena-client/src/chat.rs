//! The chat of a room, at the top left of the view: the lines that the server sent to the player
//! on the channels that he hears, and the field in which he writes a line, which Enter opens.
//!
//! The chat holds no font and no device: it gives the parts that draw it on the stage of 700 by
//! 500 units that [`crate::feed::scale`] fits to the view, from its top left corner, in its units.
//! The lines of the log lie in one layer, each with a shadow, and the tabs and the field in
//! another, with no shadow.

use std::collections::VecDeque;
use std::mem;

use arena_protocol::{Channel, Declined, Heard, ROOM_LINE_MOST, Talk};
use arena_sim::moves::Team;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::font::{Family, Font};
use crate::lobby::character;
use crate::picture::{Anchor, Line, Mark};
use crate::stage::{Part, plain, sentence};

/// The lines that the chat keeps.
const KEEP: usize = 100;

/// The steps of each half of a blink of the caret: it shows in the first.
const BLINK: u32 = 21;

/// The depth of the baseline under the top of the em box, and of the bottom of the line under the
/// baseline, for each unit of the size of the font.
const ASCENT: f64 = 0.905;
const DESCENT: f64 = 0.212;

/// The space between the edge of the log or of the field and its text.
const GUTTER: f64 = 2.0;

/// The left edge of the lines of the log, and their width with its two gutters.
const LOG: [f64; 2] = [54.0, 480.95];

/// The top of the log and its height, while the field is closed, then while it is open.
const LOG_AT: [[f64; 2]; 2] = [[1.0, 65.0], [37.0, 160.5]];

/// The rows of the log that fit in its height less its two gutters, while the field is closed,
/// then while it is open.
const ROWS: [usize; 2] = [5, 13];

/// The size of the font of the log and of the field.
const SIZE: f64 = 11.0;

/// The space between the baselines of two rows of the log.
const PITCH: f64 = SIZE * (ASCENT + DESCENT) - 0.5;

/// The length of the shadow of each line of the log at 45 degrees, and its blur, in units.
const SHADOW: (f64, f64) = (1.0, 1.0);

/// The colour of a text of the log or of the field that the colour of a team does not take.
const INK: [u8; 3] = [0xff; 3];

/// The colour of the name of a speaker of the blue team and of the red team.
const BLUE: [u8; 3] = [0x89, 0xad, 0xfe];
const RED: [u8; 3] = [0xfe, 0x89, 0x89];

/// The field, `[x, y, width, height]`.
const FIELD: [f64; 4] = [52.75, 16.15, 300.0, 17.7];

/// The colour of the back of the field and of the tab of the channel, and its opacity there, and on
/// the other tab.
const BACK: [u8; 3] = [20, 22, 30];
const BACK_ON: f64 = 0.88;
const BACK_OFF: f64 = 0.45;

/// The colour of the edge of the field and of the tab of the channel All, and its opacity on the
/// tab of the other channel.
const EDGE: [u8; 3] = [0x6a, 0x74, 0x90];
const EDGE_OFF: f64 = 0.5;

/// The colour of the name of the tab of the other channel, and of the hint.
const QUIET: [u8; 3] = [0x7d, 0x86, 0x9c];

/// The left edge of the first tab, its top and the height of each.
const TABS: [f64; 3] = [52.75, 2.0, 14.0];

/// The space between the name of a tab and each of its sides, and between two tabs.
const TAB_PAD: f64 = 8.0;
const TAB_GAP: f64 = 2.0;

/// The size of the font of the tabs and of the hint, and the baseline of the name of a tab under
/// its top.
const SMALL: f64 = 10.0;
const TAB_BASE: f64 = 10.5;

/// The opacity of the tab Team while the player has no team.
const IDLE: f64 = 0.4;

/// The hint at the right of the field, which shows while the text leaves it room.
const HINT: &str = "Tab: switch \u{b7} Enter: send \u{b7} Esc: cancel";

/// The chat of the room of the player: the last [`KEEP`] lines that the server sent, the field
/// while it is open, the channel of the next line and the team of the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
  lines: VecDeque<Talked>,
  /// The text of the field while it is open.
  field: Option<String>,
  channel: Channel,
  /// The steps since the last key of the field, which blink its caret.
  blink: u32,
  /// The team of the fighter of the player in the last state of the world that the client shows
  /// as the server decided it.
  team: Option<Team>,
}

/// A line of the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Talked {
  /// A line that a player of the room said, as the server sent it.
  Heard(Heard),
  /// The reason for which the server declined a line of the player.
  Declined(Declined),
}

/// What the chat did with a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Keyed {
  /// The chat takes no key while its field is closed, but Enter, which opens it.
  Passed,
  /// Enter opened the field.
  Opened,
  /// The open field took the key.
  Taken,
  /// Enter sent the line of the field, and closed it.
  Said(Talk),
}

impl Talked {
  /// Says whether the server declines a line of the chat of a room for `declined`.
  pub(crate) fn refused(declined: Declined) -> bool {
    matches!(
      declined,
      Declined::EmptyLine | Declined::LongTalk | Declined::TalkControl | Declined::NoTeam
    )
  }
}

impl Default for Chat {
  fn default() -> Self {
    Self { lines: VecDeque::new(), field: None, channel: Channel::All, blink: 0, team: None }
  }
}

impl Chat {
  /// Adds each line of `talked` to the log, which keeps the last [`KEEP`].
  pub(crate) fn hear(&mut self, talked: impl IntoIterator<Item = Talked>) {
    self.lines.extend(talked);
    let extra = self.lines.len().saturating_sub(KEEP);
    self.lines.drain(..extra);
  }

  /// Takes the team of the fighter of the player, or none.
  pub(crate) fn hold(&mut self, team: Option<Team>) {
    self.team = team;
  }

  /// Says whether the field is open.
  pub(crate) fn open(&self) -> bool {
    self.field.is_some()
  }

  /// Counts one step of the blink of the caret.
  pub(crate) fn step(&mut self) {
    self.blink = (self.blink + 1) % (2 * BLINK);
  }

  /// Takes `key`, held with `held`. While the field is closed, Enter opens it, unless Shift,
  /// Command or Control is held, and the channel goes back to All while the player has no team.
  /// While it is open, it takes each key: a character adds to the text while it holds fewer than
  /// [`ROOM_LINE_MOST`], Backspace takes off the last one, Tab switches the channel while the
  /// player has a team, Enter sends a text that holds a character and closes the field, and Escape
  /// closes it. A key held with Command or Control changes nothing, and each other key restarts
  /// the blink of the caret.
  pub(crate) fn key(&mut self, key: &Key, held: ModifiersState) -> Keyed {
    let Some(text) = &mut self.field else {
      if *key != Key::Named(NamedKey::Enter)
        || held.shift_key()
        || held.super_key()
        || held.control_key()
      {
        return Keyed::Passed;
      }
      (self.field, self.blink) = (Some(String::new()), 0);
      if self.team.is_none() {
        self.channel = Channel::All;
      }
      return Keyed::Opened;
    };
    if held.super_key() || held.control_key() {
      return Keyed::Taken;
    }
    self.blink = 0;
    match key {
      Key::Named(NamedKey::Enter) => {
        let line = mem::take(text);
        self.field = None;
        let channel = if self.team.is_some() { self.channel } else { Channel::All };
        if line.is_empty() { Keyed::Taken } else { Keyed::Said(Talk { channel, line }) }
      }
      Key::Named(NamedKey::Escape) => {
        self.field = None;
        Keyed::Taken
      }
      Key::Named(NamedKey::Backspace) => {
        text.pop();
        Keyed::Taken
      }
      Key::Named(NamedKey::Tab) => {
        if self.team.is_some() {
          self.channel = match self.channel {
            Channel::All => Channel::Team,
            Channel::Team => Channel::All,
          };
        }
        Keyed::Taken
      }
      _ => {
        let typed = character(key, plain(held));
        if let Some(typed) = typed.filter(|_| text.chars().count() < ROOM_LINE_MOST) {
          text.push(typed);
        }
        Keyed::Taken
      }
    }
  }

  /// The parts of the log: the newest lines that fit in its rows, the newest at the top, each
  /// wrapped to the width of the log, as [`wrap`] says, at its place while the field is closed or
  /// while it is open. Each text of one colour of a row is a part of its own, so that a line that
  /// moves draws nothing. A row passes the log only by the spaces at its end, which draw nothing,
  /// so no row needs to be cut to the log. `width` gives the advance in units of a text in a font
  /// of a size in units.
  pub(crate) fn log(&self, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let open = usize::from(self.open());
    let ([top, _], rows) = (LOG_AT[open], ROWS[open]);
    let measure = |text: &str| width(text, Family::SansSerif.into(), SIZE);
    let mut shown = Vec::new();
    for line in self.lines.iter().rev() {
      if shown.len() >= rows {
        break;
      }
      shown.extend(wrap(&said(line), LOG[1] - 2.0 * GUTTER, &measure));
    }
    shown.truncate(rows);
    let mut parts = Vec::new();
    for (row, at) in shown.into_iter().zip(0_u32..) {
      let (mut x, base) = (LOG[0], top + SIZE * ASCENT + f64::from(at) * PITCH);
      for (text, colour) in row {
        let advance = measure(&text);
        parts.push(text_part(text, [x, base], (SIZE, colour), advance));
        x += advance;
      }
    }
    parts
  }

  /// The parts of the field while it is open: the tabs, as [`Chat::tabs`] gives them, the field
  /// with its edge, the hint while the text leaves it room, the text, pushed left as far as it
  /// passes the field, and the caret while it blinks on. The tab of the channel and the edge of
  /// the field take the colour of the team of the player while the channel is Team. `width` gives
  /// advances as for [`Chat::log`].
  pub(crate) fn field(&self, width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let Some(text) = &self.field else { return Vec::new() };
    let teamed = self.team.is_some() && self.channel == Channel::Team;
    let accent = if teamed { side(self.team) } else { EDGE };
    let font = Font::from(Family::SansSerif);
    let mut parts = self.tabs(accent, &width);
    let [x, y, w, h] = FIELD;
    let back = faded(BACK_ON, Mark::Fill { rect: FIELD, colour: BACK });
    let edge = edged([x + 0.5, y + 0.5, w - 1.0, h - 1.0], accent);
    parts.push(Part { rect: FIELD, marks: vec![back, edge] });
    let (left, base, room) = (x + GUTTER, y + GUTTER + SIZE * ASCENT, w - 2.0 * GUTTER - 4.0);
    let typed = width(text, font, SIZE);
    let hint = width(HINT, font, SMALL);
    if typed + 16.0 < room - hint {
      parts.push(text_part(HINT.to_owned(), [left + room - hint, base], (SMALL, QUIET), hint));
    }
    let inside = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
    let shift = (typed + 4.0 - room).max(0.0);
    if !text.is_empty() && shift > 0.0 {
      let (words, anchor) = (text.clone(), Anchor::Baseline);
      let line =
        Line { text: words, at: [left - shift, base], font, size: SIZE, colour: INK, anchor };
      let marks = vec![Mark::Clipped { rect: inside, marks: vec![Mark::Text(line)] }];
      parts.push(Part { rect: inside, marks });
    } else if !text.is_empty() {
      parts.push(text_part(text.clone(), [left, base], (SIZE, INK), typed));
    }
    if self.blink < BLINK {
      let caret = [left - shift + typed + 0.5, base];
      parts.push(text_part("|".to_owned(), caret, (SIZE, INK), width("|", font, SIZE)));
    }
    parts
  }

  /// The parts of the tabs All and Team, each a part of its own: its back, its edge and its name,
  /// the tab of the channel in full, with its edge and its name in `accent` for Team, and the
  /// other faded. The tab Team shows at [`IDLE`] while the player has no team.
  fn tabs(&self, accent: [u8; 3], width: impl Fn(&str, Font, f64) -> f64) -> Vec<Part> {
    let font = Font::from(Family::SansSerif);
    let [mut x, top, high] = TABS;
    let mut parts = Vec::new();
    for (name, channel) in [("All", Channel::All), ("Team", Channel::Team)] {
      let wide = width(name, font, SMALL) + 2.0 * TAB_PAD;
      let shown = if channel == Channel::Team && self.team.is_none() { IDLE } else { 1.0 };
      let ink = if channel == Channel::Team { accent } else { INK };
      let edge = if channel == Channel::Team { accent } else { EDGE };
      let (back, (edging, edge), words) = if self.channel == channel {
        (BACK_ON, (1.0, edge), ink)
      } else {
        (BACK_OFF, (EDGE_OFF, EDGE), QUIET)
      };
      let (text, at, anchor) = (name.to_owned(), [x + TAB_PAD, top + TAB_BASE], Anchor::Baseline);
      let name = Line { text, at, font, size: SMALL, colour: words, anchor };
      let marks = vec![
        faded(shown * back, Mark::Fill { rect: [x, top, wide, high], colour: BACK }),
        faded(shown * edging, edged([x + 0.5, top + 0.5, wide - 1.0, high], edge)),
        faded(shown, Mark::Text(name)),
      ];
      parts.push(Part { rect: [x, top, wide, high + 1.0], marks });
      x += wide + TAB_GAP;
    }
    parts
  }
}

/// The black shadow of each line of the log on a stage of `scale` pixels for each unit: its blur
/// and its offset, in pixels.
pub(crate) fn shadow(scale: f64) -> (f64, [f64; 2]) {
  let (length, blur) = SHADOW;
  let along = length * std::f64::consts::FRAC_PI_4.cos() * scale;
  (blur * scale, [along; 2])
}

/// The texts of `talked` and their colours: `[team] ` on the channel Team, the name and ` : ` and
/// the line, or the reason of a refusal as a sentence.
fn said(talked: &Talked) -> Vec<(String, [u8; 3])> {
  match talked {
    Talked::Heard(Heard { name, team, talk }) => {
      let colour = side(*team);
      let head = (talk.channel == Channel::Team).then(|| ("[team] ".to_owned(), colour));
      let rest = [(name.clone(), colour), (" : ".to_owned(), INK), (talk.line.clone(), INK)];
      head.into_iter().chain(rest).collect()
    }
    Talked::Declined(declined) => vec![(sentence(&declined.to_string()), INK)],
  }
}

/// The colour of a speaker of `team`, or of a speaker with no team.
fn side(team: Option<Team>) -> [u8; 3] {
  match team {
    Some(Team::Blue) => BLUE,
    Some(Team::Red) => RED,
    None => INK,
  }
}

/// The rows of the texts of `parts`, each with its colour, wrapped to `width` as `measure` gives
/// the advance of a text: each run of white space and each word of a text goes on the row, and a
/// word that passes the width starts the next row. A word wider than the width breaks before each
/// character that passes it. White space starts no row, and stays at the end of its row. Two
/// texts of one colour that stand together on a row join.
fn wrap(
  parts: &[(String, [u8; 3])],
  width: f64,
  measure: &dyn Fn(&str) -> f64,
) -> Vec<Vec<(String, [u8; 3])>> {
  let (mut rows, mut row, mut used) = (Vec::new(), Vec::new(), 0.0);
  for (text, colour) in parts {
    for word in runs(text) {
      let advance = measure(word);
      if word.chars().all(char::is_whitespace) {
        if !row.is_empty() {
          join(&mut row, word, *colour);
          used += advance;
        }
        continue;
      }
      if used + advance > width && !row.is_empty() {
        rows.push(mem::take(&mut row));
        used = 0.0;
      }
      if advance <= width {
        join(&mut row, word, *colour);
        used += advance;
        continue;
      }
      let mut chunk = String::new();
      for one in word.chars() {
        let longer = format!("{chunk}{one}");
        if measure(&longer) > width && !chunk.is_empty() {
          join(&mut row, &chunk, *colour);
          rows.push(mem::take(&mut row));
          chunk = one.to_string();
        } else {
          chunk = longer;
        }
      }
      used = measure(&chunk);
      join(&mut row, &chunk, *colour);
    }
  }
  if !row.is_empty() {
    rows.push(row);
  }
  rows
}

/// The runs of `text`, in their order, each all white space or all of other characters.
fn runs(text: &str) -> Vec<&str> {
  let mut runs = Vec::new();
  let mut start = 0;
  let mut spaced = None;
  for (at, one) in text.char_indices() {
    let space = one.is_whitespace();
    if spaced.is_some_and(|was| was != space) {
      runs.push(&text[start..at]);
      start = at;
    }
    spaced = Some(space);
  }
  if start < text.len() {
    runs.push(&text[start..]);
  }
  runs
}

/// Adds `text` in `colour` at the end of `row`, to its last text when that one has the colour.
fn join(row: &mut Vec<(String, [u8; 3])>, text: &str, colour: [u8; 3]) {
  match row.last_mut() {
    Some((last, ink)) if *ink == colour => last.push_str(text),
    _ => row.push((text.to_owned(), colour)),
  }
}

/// A part that is the text `text` alone in the sans-serif font, with its left edge and its
/// baseline at `at`, in its size and its colour, whose advance is `advance`.
fn text_part(text: String, at: [f64; 2], (size, colour): (f64, [u8; 3]), advance: f64) -> Part {
  let rect = [at[0], at[1] - size * ASCENT, advance, size * (ASCENT + DESCENT)];
  let font = Family::SansSerif.into();
  Part {
    rect,
    marks: vec![Mark::Text(Line { text, at, font, size, colour, anchor: Anchor::Baseline })],
  }
}

/// The edge of one unit in `colour` whose middle runs round the rectangle `rect`.
fn edged([x, y, w, h]: [f64; 4], colour: [u8; 3]) -> Mark {
  let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
  let segments = (0..4).map(|at| [corners[at], corners[(at + 1) % 4]]).collect();
  Mark::Stroke { segments, width: 1.0, colour }
}

/// `mark` at `opacity`, or alone at full opacity.
fn faded(opacity: f64, mark: Mark) -> Mark {
  if opacity < 1.0 { Mark::Faded { opacity, marks: vec![mark] } } else { mark }
}

#[cfg(test)]
mod tests;
