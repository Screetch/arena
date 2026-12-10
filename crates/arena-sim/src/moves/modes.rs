//! The modes of a world, the sets of rules of its rounds, and the teams of its fighters. In a mode
//! of teams, each fighter is blue or red, a shot strikes no fighter of its own team, and a fighter
//! rises at a spawn of its team. Each mode ends a round as [`World::end_rounds_at`] says.

use serde::{Deserialize, Serialize};

use super::down::{BLUE_SPAWNS, RED_SPAWNS};
use super::{Chance, Fighter, World};

/// The seconds of the pause at the end of a round in each mode but [`Mode::LastManStanding`], and
/// of the pause that a change of the map starts in each mode.
pub(super) const PAUSE: u32 = 20;

/// The points of each team, which travel with the state of the world. A kill in
/// [`Mode::TeamDeathMatch`] and a round won in [`Mode::TeamDeathMatchNoRespawn`] give points to a
/// team, as [`World::end_rounds_at`] says, and a capture of a flag in [`Mode::CaptureTheFlag`]
/// gives 1, as [`Flag`] says.
///
/// [`Flag`]: super::Flag
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamPoints {
  /// The points of the blue team.
  pub blue: u32,
  /// The points of the red team.
  pub red: u32,
}

/// The set of rules of the rounds of a world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
  /// Each fighter plays alone, and the first fighter to the limit of kills wins the round.
  DeathMatch,
  /// The blue team plays against the red team, each kill gives points to the team of its killer,
  /// and the first team to 10 times the limit of kills wins the round.
  TeamDeathMatch,
  /// The blue team plays against the red team, a fighter that dies stays down until the next
  /// round, and the team that keeps the last fighters alive wins the round.
  TeamDeathMatchNoRespawn,
  /// The blue team plays against the red team, each capture of the flag of the other team gives 1
  /// point to the team of its carrier, as [`Flag`] says, and no round ends.
  ///
  /// [`Flag`]: super::Flag
  CaptureTheFlag,
  /// Each fighter plays alone, a fighter that dies stays down until the next round, and the last
  /// fighter alive wins the round.
  LastManStanding,
}

/// The team of a fighter in a mode of teams.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Team {
  /// The blue team, which rises at the left of the map.
  Blue,
  /// The red team, which rises at the right of the map.
  Red,
}

impl Mode {
  /// The name of the mode, as a player reads it.
  pub fn name(self) -> &'static str {
    match self {
      Self::DeathMatch => "DeathMatch",
      Self::TeamDeathMatch => "Team DeathMatch",
      Self::TeamDeathMatchNoRespawn => "Team DeathMatch w/ no respawn",
      Self::CaptureTheFlag => "Capture The Flag",
      Self::LastManStanding => "Last Man Standing",
    }
  }

  /// Says whether the fighters of the mode play in two teams.
  pub fn teams(self) -> bool {
    matches!(self, Self::TeamDeathMatch | Self::TeamDeathMatchNoRespawn | Self::CaptureTheFlag)
  }

  /// Says whether a fighter that dies in the mode stays down for the 100 steps of a rise, then
  /// becomes a [`Spectator`] until the next round, in place of its rise.
  ///
  /// [`Spectator`]: super::Spectator
  pub fn stays(self) -> bool {
    matches!(self, Self::TeamDeathMatchNoRespawn | Self::LastManStanding)
  }

  /// The seconds of the pause after the end of a round in the mode: 10 in
  /// [`Self::LastManStanding`], else 20, as after a change of the map.
  pub fn pause(self) -> u32 {
    if self == Self::LastManStanding { 10 } else { PAUSE }
  }
}

impl TeamPoints {
  /// The points of `team`, which a caller changes.
  pub(super) fn of(&mut self, team: Team) -> &mut u32 {
    match team {
      Team::Blue => &mut self.blue,
      Team::Red => &mut self.red,
    }
  }
}

impl Team {
  /// The name of the team, as a player reads it.
  pub fn name(self) -> &'static str {
    match self {
      Self::Blue => "Blue",
      Self::Red => "Red",
    }
  }

  /// The points of the map where a fighter of the team rises, at its feet.
  pub(super) fn spawns(self) -> &'static [[f64; 2]] {
    match self {
      Self::Blue => &BLUE_SPAWNS,
      Self::Red => &RED_SPAWNS,
    }
  }
}

impl<C: Chance> World<C> {
  /// Plays the rules of `mode` from now on. In a mode of teams, the fighters split in their order
  /// of entry: the first half, rounded down, is red, and the rest is blue. In another mode, no
  /// fighter has a team. The points of each team go back to 0, and the flags of the mode stand at
  /// their spots with no carrier, as [`Flag`] says. Each fighter stays where it stands,
  /// and rises at a spawn of its new team at its next rise. A spectator takes no team, and his
  /// fighter joins one when it enters, as a fighter that enters does. No spectator stays benched.
  /// The split takes away each team that a player asked, as [`World::intend`] says, so each
  /// fighter keeps the team of the split until its player asks again.
  ///
  /// [`Flag`]: super::Flag
  pub fn play(&mut self, mode: Mode) {
    self.state.mode = mode;
    self.state.team_points = TeamPoints::default();
    let mut order: Vec<&mut Fighter> = self.state.fighters.values_mut().collect();
    order.sort_by_key(|fighter| fighter.entry);
    let half = order.len() / 2;
    for (at, fighter) in order.into_iter().enumerate() {
      fighter.team = mode.teams().then_some(if at < half { Team::Red } else { Team::Blue });
      fighter.asked = None;
    }
    for spectator in self.state.spectators.values_mut() {
      (spectator.team, spectator.asked, spectator.benched) = (None, None, None);
    }
    self.plant();
  }

  /// The team of a fighter that enters the world: in a mode of teams, the team with fewer
  /// fighters, and blue on a tie.
  pub(super) fn joined(&self) -> Option<Team> {
    let count = |team| self.state.fighters.values().filter(|one| one.team == Some(team)).count();
    let blue = count(Team::Blue) <= count(Team::Red);
    self.state.mode.teams().then_some(if blue { Team::Blue } else { Team::Red })
  }
}

#[cfg(test)]
mod tests;
