//! The lines of the log of the fights, which a step of the world makes as [`Start::Line`] for
//! each kill, each leave of the world, each take of a doom and each end of a round, by the win of
//! a fighter or of a team, with no winner, or by a change of the map or of the mode.
//!
//! [`Start::Line`]: super::Start::Line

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
  /// The fighter, the creator of the room of the world, changed its map, and ended the round.
  ChangedMap(Id),
  /// The fighter, the creator of the room of the world, changed its mode, and ended the round.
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

  /// Says whether the line ends the round: a win or an end with no winner, after which the pause of
  /// the round plays, or a change, after which the next round starts at once.
  pub fn ends_round(self) -> bool {
    matches!(
      self,
      Self::Won(_) | Self::TeamWon(_) | Self::Ended | Self::ChangedMap(_) | Self::ChangedMode(_)
    )
  }
}
