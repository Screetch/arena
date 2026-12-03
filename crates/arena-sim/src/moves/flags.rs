//! The flags of [`Mode::CaptureTheFlag`], the one mode that has them. The flag of each team stands
//! at its spot. A fighter alive takes the flag of the other team when it comes near its spot, and
//! carries it on its back. It captures that flag when it stands alive in the base of its own team,
//! which gives 1 point to its team. A flag goes back to its spot at its capture, and when its
//! carrier dies or leaves the world. Both flags go back to their spots, with no carrier, at each
//! change of the map or of the mode and at the start of each round. While the pause at the end of a
//! round plays, no flag moves.

use serde::{Deserialize, Serialize};

use super::{Chance, Fighter, Id, Mode, Start, State, Team, World};
use crate::clip::{At, Book, Clip};

/// A flag of a team, in [`Mode::CaptureTheFlag`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flag {
  /// The team of the flag, which only a fighter of the other team takes.
  pub team: Team,
  /// The x of its spot, where it stands while no fighter carries it.
  pub x: i32,
  /// The y of its spot.
  pub y: i32,
  /// The fighter that carries it on its back, or none while it stands at its spot. The carrier is
  /// a fighter of the world, alive after each step.
  pub carrier: Option<Id>,
}

/// The clip of a flag in the book of the figure, whose frame 2 is the blue flag and whose frame 3
/// is the red one.
const FLAG: u16 = 53;

impl Flag {
  /// The clip of the flag at its spot, stopped on the frame of its team, as it stands while no
  /// fighter carries it.
  pub fn clip(&self) -> Clip {
    let mut clip = Clip::new(Book::Figure, FLAG);
    clip.stop_at(At::Frame(self.team.frame()));
    (clip.x, clip.y) = (self.x.into(), self.y.into());
    clip
  }
}

/// What a step did to a flag. It reaches each client among the starts of the step, as a line of
/// the log does, but the log of the fights does not show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flagged {
  /// A fighter took the flag of the team at its spot.
  Taken {
    /// The team of the flag.
    team: Team,
    /// The fighter that took it and carries it.
    by: Id,
  },
  /// The flag of the team went back to its spot, since its carrier died or left the world.
  Returned(Team),
  /// The carrier of the flag of the team brought it to the base of its own team, which got 1
  /// point, and the flag went back to its spot.
  Captured(Team),
}

impl Team {
  /// The spot of the flag of the team.
  fn spot(self) -> [i32; 2] {
    match self {
      Self::Blue => [330, 1773],
      Self::Red => [4600, 1593],
    }
  }

  /// The base of the team, where a fighter of the team captures the flag that it carries: the
  /// points strictly inside the box from its left, its top, its right and its bottom.
  fn base(self) -> [f64; 4] {
    match self {
      Self::Blue => [150.0, 1650.0, 520.0, 1801.0],
      Self::Red => [4420.0, 1470.0, 4760.0, 1621.0],
    }
  }

  /// The frame of the flag of the team on the back of the figure.
  fn frame(self) -> u16 {
    match self {
      Self::Blue => 2,
      Self::Red => 3,
    }
  }
}

impl Fighter {
  /// Shows the flag of `team` on the back of the figure, or hides the flag for none.
  #[expect(clippy::expect_used, reason = "the figure holds its flag")]
  fn bear(&mut self, team: Option<Team>) {
    let flag = self.figure.named_mut("flag").expect("the figure holds its flag");
    flag.visible = team.is_some();
    if let Some(team) = team {
      flag.stop_at(At::Frame(team.frame()));
    }
  }

  /// Says whether the feet stand strictly inside the base of `team`.
  fn based(&self, team: Team) -> bool {
    let [left, top, right, bottom] = team.base();
    left < self.x && self.x < right && top < self.y && self.y < bottom
  }
}

impl<C: Chance> World<C> {
  /// The flags of the world, the blue one first, in [`Mode::CaptureTheFlag`], and none in each
  /// other mode.
  pub fn flags(&self) -> &[Flag] {
    &self.state.flags
  }

  /// Puts the flags of the mode of the world at their spots, carried by no fighter, with no start:
  /// two in [`Mode::CaptureTheFlag`], else none.
  #[expect(
    clippy::expect_used,
    reason = "a fighter that leaves gives back the flag that it carries"
  )]
  pub(super) fn plant(&mut self) {
    let State { fighters, flags, mode, .. } = &mut self.state;
    for id in flags.iter().filter_map(|flag| flag.carrier) {
      fighters.get_mut(&id).expect("the carrier of a flag stands in the world").bear(None);
    }
    *flags = if *mode == Mode::CaptureTheFlag {
      [Team::Blue, Team::Red]
        .map(|team| {
          let [x, y] = team.spot();
          Flag { team, x, y, carrier: None }
        })
        .into()
    } else {
      Vec::new()
    };
  }

  /// Moves the flags at a step, unless the pause at the end of a round plays. Each fighter alive,
  /// in the order of the ids, captures the flag of the other team that it carries when it stands
  /// in its own base, then takes the flag of the other team when it reaches its spot and nobody
  /// carries it, as [`Fighter::reaches`] says. Then the flag of each fighter with no life goes back
  /// to its spot, in the order of the ids.
  pub(super) fn carry(&mut self) {
    let State { fighters, flags, team_points, pause, .. } = &mut self.state;
    if *pause != 0 {
      return;
    }
    for (&id, fighter) in fighters.iter_mut() {
      let Some(team) = fighter.team.filter(|_| fighter.life != 0) else { continue };
      for flag in flags.iter_mut().filter(|flag| flag.team != team) {
        if flag.carrier == Some(id) && fighter.based(team) {
          *team_points.of(team) += 1;
          flag.carrier = None;
          fighter.bear(None);
          self.started.push(Start::Flag(Flagged::Captured(flag.team)));
        }
        if flag.carrier.is_none() && fighter.reaches(flag.x.into(), flag.y.into()) {
          flag.carrier = Some(id);
          fighter.bear(Some(flag.team));
          self.started.push(Start::Flag(Flagged::Taken { team: flag.team, by: id }));
        }
      }
    }
    for (&id, fighter) in fighters.iter_mut().filter(|(_, fighter)| fighter.life == 0) {
      if back(flags, id, &mut self.started) {
        fighter.bear(None);
      }
    }
  }
}

/// Puts back at its spot the flag that the fighter `id` carries, and lists its return. Says
/// whether `id` carried a flag.
pub(super) fn back(flags: &mut [Flag], id: Id, started: &mut Vec<Start>) -> bool {
  let Some(flag) = flags.iter_mut().find(|flag| flag.carrier == Some(id)) else { return false };
  flag.carrier = None;
  started.push(Start::Flag(Flagged::Returned(flag.team)));
  true
}

#[cfg(test)]
mod tests;
