//! The lines of the log of the fights, which a step of the world makes as [`Start::Line`] for
//! each kill, each leave of the world, each take of a doom, each end of a round, by the win of a
//! fighter or of a team, with no winner, or by a change of the map, and each change of the mode.
//!
//! The level of a kill, which a step starts as [`Start::Streak`] right after its line, also lives
//! here.
//!
//! [`Start::Line`]: super::Start::Line
//! [`Start::Streak`]: super::Start::Streak

use serde::{Deserialize, Serialize};

use super::{Id, Team};

/// A line of the log of the fights: a fighter, what it did, and the fighter that it killed, if
/// any, or the end of a round that no fighter made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Line {
  /// A shot of `by` put the life of `of` at 0 from more than 0.
  Killed {
    /// The fighter that threw the shot.
    by: Id,
    /// The fighter that the shot killed.
    of: Id,
  },
  /// The fighter left the world through its bottom.
  FellOffMap(Id),
  /// The fighter left the world through its top.
  FlewTooNearTheSun(Id),
  /// The fighter took a doom.
  Doomed(Id),
  /// The fighter won the round, and ended it: its kill brought it to the limit of kills of its
  /// world, or in [`Mode::LastManStanding`] it stood last, or killed the last one to fall.
  ///
  /// [`Mode::LastManStanding`]: super::Mode::LastManStanding
  Won(Id),
  /// The team won the round, and ended it: a kill brought it to the points that win, or the other
  /// team has no fighter alive.
  TeamWon(Team),
  /// The round ended with no winner.
  Ended,
  /// The fighter, the creator of the room of the world, changed its map, and ended the round with
  /// no winner.
  ChangedMap(Id),
  /// The fighter, the creator of the room of the world, changed its mode, which ends no round.
  ChangedMode(Id),
}

impl Line {
  /// The fighter that the line names first, if any.
  pub fn subject(self) -> Option<Id> {
    match self {
      Self::Killed { by: id, .. }
      | Self::FellOffMap(id)
      | Self::FlewTooNearTheSun(id)
      | Self::Doomed(id)
      | Self::Won(id)
      | Self::ChangedMap(id)
      | Self::ChangedMode(id) => Some(id),
      Self::TeamWon(_) | Self::Ended => None,
    }
  }

  /// What the first fighter or the team did, as the log says it, or the whole line when it names
  /// neither.
  pub fn verb(self) -> &'static str {
    match self {
      Self::Killed { .. } => "killed",
      Self::FellOffMap(_) => "fell off map",
      Self::FlewTooNearTheSun(_) => "flew too near the sun",
      Self::Doomed(_) => "may R.I.P",
      Self::Won(_) | Self::TeamWon(_) => "won the round",
      Self::Ended => "The round ended",
      Self::ChangedMap(_) => "changed the map",
      Self::ChangedMode(_) => "changed the mode",
    }
  }

  /// The fighter that the first one killed, if any.
  pub fn object(self) -> Option<Id> {
    match self {
      Self::Killed { of, .. } => Some(of),
      Self::FellOffMap(_)
      | Self::FlewTooNearTheSun(_)
      | Self::Doomed(_)
      | Self::Won(_)
      | Self::TeamWon(_)
      | Self::Ended
      | Self::ChangedMap(_)
      | Self::ChangedMode(_) => None,
    }
  }

  /// The fighter whose life the line puts at 0, if any: the one that a shot killed, that left the
  /// world or that took a doom.
  pub fn fallen(self) -> Option<Id> {
    match self {
      Self::Killed { of: id, .. }
      | Self::FellOffMap(id)
      | Self::FlewTooNearTheSun(id)
      | Self::Doomed(id) => Some(id),
      Self::Won(_)
      | Self::TeamWon(_)
      | Self::Ended
      | Self::ChangedMap(_)
      | Self::ChangedMode(_) => None,
    }
  }
}
/// The level of a kill, which [`Start::Streak`] gives with its killer: [`Level::First`] for the
/// first kill of a round, whoever makes it, else the level of the streak of its killer, the count
/// of its kills since its last death with that kill, as [`Level::STEPS`] says. A kill whose streak
/// is 3 or less, after the first kill of its round, has no level.
///
/// [`Start::Streak`]: super::Start::Streak
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
  /// The first kill of a round, which comes before each other level.
  First,
  /// A streak of more than 3 kills.
  Awesome,
  /// A streak of more than 6 kills.
  Kicking,
  /// A streak of more than 9 kills.
  Insane,
  /// A streak of more than 13 kills.
  Owning,
  /// A streak of more than 16 kills.
  Ripping,
  /// A streak of more than 18 kills.
  Devil,
}

impl Level {
  /// The level of a streak past each count of kills, from the highest count to the lowest.
  pub const STEPS: [(u32, Self); 6] = [
    (18, Self::Devil),
    (16, Self::Ripping),
    (13, Self::Owning),
    (9, Self::Insane),
    (6, Self::Kicking),
    (3, Self::Awesome),
  ];

  /// The level of a kill that brings the streak of its killer to `streak`, when it is not the
  /// first kill of its round, or none at 3 or less.
  pub fn of(streak: u32) -> Option<Self> {
    Self::STEPS.iter().find(|(past, _)| streak > *past).map(|&(_, level)| level)
  }

  /// The phrase that follows the name of the killer, which begins with a space, or none for
  /// [`Level::First`].
  pub fn phrase(self) -> Option<&'static str> {
    match self {
      Self::First => None,
      Self::Awesome => Some(" is awesome"),
      Self::Kicking => Some(" is kicking your asses"),
      Self::Insane => Some(" is insanely awesome"),
      Self::Owning => Some(" is owning you all"),
      Self::Ripping => Some(" is ripping you all apart"),
      Self::Devil => Some(" is a freaking devil"),
    }
  }
}
