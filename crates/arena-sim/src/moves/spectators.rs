//! The spectators of a world: the players of the world with no fighter in it, the role 0. A
//! spectator has no figure, takes no hit and no pack, falls out of nothing, counts no kill, no
//! death and no point, has no team, and no line of the log names him, since only a fighter does
//! these. So each mode counts only the fighters, and a spectator is never alive for the end of a
//! round.
//!
//! A spectator who asks a role enters the world as a fighter at the next step, in the team that he
//! asked last in a mode of teams, as
//! [`World::frame`] says, unless a round of a mode with no respawn plays or the pause at the end of
//! a round plays: then he enters at the start of the next round. In a mode with no respawn, a
//! fighter that was down for the steps of a rise becomes a spectator until the next round. In each
//! mode, a fighter whose intents ask the role 0 becomes a spectator in place of its next rise:
//! once it was down for the steps of a rise, or at the start of the next round.

use std::collections::BTreeMap;
use std::mem;

use serde::{Deserialize, Serialize};

use super::down::DOWN;
use super::{Chance, Fighter, Id, Intents, Mode, ROLES, State, Team, World};

/// A player of a world with no fighter in it, with the kills, the deaths and the points that he
/// holds in the round: those of his fighter before it became a spectator, else none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spectator {
  /// His kills, which a new round sets to 0 as for a fighter.
  pub kills: u32,
  /// His deaths, which a new round sets to 0 as for a fighter.
  pub deaths: u32,
  /// His points, in tenths of a point, as [`Fighter::points`] says.
  pub points: i64,
  /// The last intents that he got, whose role is the role of his next fighter.
  pub(super) intents: Intents,
  /// The team of the fighter that he was, which his fighter takes again when it enters, so that a
  /// fighter that a mode with no respawn benched rises at the next round in the team that the
  /// split gave it. He plays in no team: only his next fighter does. A change of the mode takes
  /// it away, and his fighter then joins a team as a fighter that enters does.
  pub(super) team: Option<Team>,
  /// The team that he asked last in a mode of teams, as [`World::intend`] says, in which his
  /// fighter enters in place of [`Spectator::team`] and of the team that a fighter that enters
  /// joins. A change of the mode or of the map takes it away.
  pub(super) asked: Option<Team>,
  /// The role of the fighter that a mode with no respawn benched, as [`Spectator::benched`] says.
  pub(super) benched: Option<u8>,
  /// His rank of entry in his world, as for a fighter.
  pub(super) entry: u64,
}

impl Spectator {
  /// A spectator whose intents ask the role 0, so that he stays one, who counts nothing, with the
  /// rank of entry `entry`.
  pub(super) fn new(entry: u64) -> Self {
    let intents =
      Intents { keys: [false; 5], aim: [0.0; 2], button: false, slot: 1, role: 0, team: None };
    Self { kills: 0, deaths: 0, points: 0, intents, team: None, asked: None, benched: None, entry }
  }

  /// The role of his next fighter, from 1 to 3, or 0 while he has none: his intents ask the role
  /// 0, the spectator, or a role over 3, which changes nothing, and he stays a spectator.
  pub fn role(&self) -> u8 {
    if ROLES.contains(&self.intents.role) { self.intents.role } else { 0 }
  }

  /// The team of the fighter that he was, which his next fighter takes again. He plays in no team
  /// himself.
  pub fn team(&self) -> Option<Team> {
    self.team
  }

  /// The role of his fighter that a mode with no respawn benched once it was down for the steps of
  /// a rise, until the next round, or until a change of the map or of the mode splits the fighters
  /// again, and none for each other spectator. So the board of the scores shows him as that
  /// fighter, down, though the world holds no fighter of his.
  pub fn benched(&self) -> Option<u8> {
    self.benched
  }

  /// His score: his [`Spectator::points`] truncated toward 0, as for a fighter.
  pub fn score(&self) -> i64 {
    self.points / 10
  }

  /// Takes `intents`, whose role is the role of his next fighter, and `asked`, the team that they
  /// ask in a mode of teams, as the team of his next fighter.
  pub(super) fn intend(&mut self, intents: Intents, asked: Option<Team>) {
    self.intents = intents;
    self.asked = asked.or(self.asked);
  }

  /// The spectator of `fighter`, with its counts, its intents, its team and the team that its
  /// player asked, and its role when a mode with no respawn `benched` it.
  fn of(fighter: &Fighter, benched: bool) -> Self {
    let Fighter { kills, deaths, points, intents, team, asked, entry, role, .. } = *fighter;
    let benched = benched.then_some(role);
    Self { kills, deaths, points, intents, team, asked, benched, entry }
  }

  /// His fighter in the role that he asked, in `team`, with his counts and his intents, which
  /// takes the weapon that it asks only once it asks another, as after a death.
  fn fighter(&self, team: Option<Team>) -> Fighter {
    let Self { kills, deaths, points, intents, entry, .. } = *self;
    let dropped = Some(intents.slot);
    Fighter { kills, deaths, points, team, intents, dropped, entry, ..Fighter::new(self.role()) }
  }
}

impl<C: Chance> World<C> {
  /// The spectators, in the order of their ids.
  pub fn spectators(&self) -> &BTreeMap<Id, Spectator> {
    &self.state.spectators
  }

  /// Puts in the world, in the order of the ids, the fighter of each spectator who asked a role,
  /// at a spawn of its team, else of the map, unless the pause at the end of a round plays or the
  /// fighters of a mode with no respawn still fight for the round.
  pub(super) fn seat(&mut self) {
    if self.state.pause != 0 || self.state.fought() {
      return;
    }
    for id in self.asked() {
      let mut fighter = self.entering(id);
      fighter.rise(&mut self.state.chance);
      self.state.fighters.insert(id, fighter);
    }
  }

  /// Makes each fighter that its mode keeps down, or whose intents ask the role 0, once it was
  /// down for the steps of a rise, a spectator with its counts, and ends its shots in flight.
  pub(super) fn bench(&mut self) {
    let stays = self.state.mode.stays();
    self.retire(|one| one.down_time >= DOWN && (stays || one.intents.role == 0), stays);
  }

  /// Makes each fighter for which `out` holds a spectator with its counts, and with its role when
  /// its mode `stays` it, and ends its shots in flight.
  pub(super) fn retire(&mut self, out: impl Fn(&Fighter) -> bool, stays: bool) {
    let State { fighters, shots, spectators, .. } = &mut self.state;
    let (benched, kept): (BTreeMap<Id, Fighter>, _) =
      mem::take(fighters).into_iter().partition(|(_, one)| out(one));
    *fighters = kept;
    for (id, fighter) in benched {
      shots.retain(|shot| shot.by != id);
      spectators.insert(id, Spectator::of(&fighter, stays));
    }
  }

  /// The ids of the spectators who asked a role.
  pub(super) fn asked(&self) -> Vec<Id> {
    let asked = self.state.spectators.iter().filter(|(_, one)| one.role() != 0);
    asked.map(|(&id, _)| id).collect()
  }

  /// Takes the spectator `id` out of the world, and gives his fighter, in the team of
  /// [`World::rising`], for the caller to put in the world.
  #[expect(clippy::expect_used, reason = "the caller gives the id of a spectator")]
  pub(super) fn entering(&mut self, id: Id) -> Fighter {
    let team = self.rising(id);
    let spectator = self.state.spectators.remove(&id).expect("a spectator of the world");
    spectator.fighter(team)
  }

  /// The team in which the fighter of the player `id` rises next in a mode of teams: the team that
  /// he asked last, else the team of his fighter, else, for a spectator, the team of the fighter
  /// that he was, else the team that a fighter that enters joins, as [`World::intend`] says. It is
  /// none in another mode, and for an id that the world does not hold.
  pub fn rising(&self, id: Id) -> Option<Team> {
    if let Some(fighter) = self.state.fighters.get(&id) {
      return fighter.asked.or(fighter.team);
    }
    let spectator = self.state.spectators.get(&id)?;
    spectator.asked.or(spectator.team).or_else(|| self.joined())
  }
}

impl<C> State<C> {
  /// Says whether the fighters of a mode with no respawn still fight for the round: in
  /// [`Mode::TeamDeathMatchNoRespawn`] a fighter of each team is alive, and in
  /// [`Mode::LastManStanding`] two fighters are, so that a death can still end the round. With
  /// fewer, no death ends the round, so no next round would start for a spectator to enter at:
  /// he enters at once, as in a mode with respawn.
  fn fought(&self) -> bool {
    let mut alive = self.fighters.values().filter(|one| one.life != 0);
    match self.mode {
      Mode::TeamDeathMatchNoRespawn => {
        let teams: Vec<Option<Team>> = alive.map(|one| one.team).collect();
        [Team::Blue, Team::Red].iter().all(|&team| teams.contains(&Some(team)))
      }
      Mode::LastManStanding => alive.nth(1).is_some(),
      Mode::DeathMatch | Mode::TeamDeathMatch | Mode::CaptureTheFlag => false,
    }
  }
}

#[cfg(test)]
mod tests;
