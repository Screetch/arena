//! The lines of the log of the fights, which a step of the world makes as [`Start::Line`] for
//! each kill, each leave of the world, each take of a doom and each end of a round.
//!
//! [`Start::Line`]: super::Start::Line

use serde::{Deserialize, Serialize};

use super::Id;

/// A line of the log of the fights: a fighter, what it did, and the fighter that it killed, if
/// any.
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
  /// The kill of the fighter brought it to the limit of kills of its world, and ended the round.
  Won(Id),
}

impl Line {
  /// The fighter that the line names first.
  pub fn subject(self) -> Id {
    let (Self::Killed { by: id, .. }
    | Self::FellOffMap(id)
    | Self::FlewTooNearTheSun(id)
    | Self::Doomed(id)
    | Self::Won(id)) = self;
    id
  }

  /// What the first fighter did, as the log says it.
  pub fn verb(self) -> &'static str {
    match self {
      Self::Killed { .. } => "killed",
      Self::FellOffMap(_) => "fell off map",
      Self::FlewTooNearTheSun(_) => "flew too near the sun",
      Self::Doomed(_) => "may R.I.P",
      Self::Won(_) => "won the round",
    }
  }

  /// The fighter that the first one killed, if any.
  pub fn object(self) -> Option<Id> {
    match self {
      Self::Killed { of, .. } => Some(of),
      Self::FellOffMap(_) | Self::FlewTooNearTheSun(_) | Self::Doomed(_) | Self::Won(_) => None,
    }
  }
}
