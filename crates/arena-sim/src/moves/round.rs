//! The rounds of a world: each fighter counts the kills, the deaths and the points of the round
//! that the log of the fights and the hits of its shots give to him, and in a world with a limit
//! of kills, the kill that brings a fighter to the limit ends the round. A change of the map or of
//! the mode starts a new round at once.

use super::{Chance, Fighter, Id, Line, Mode, Start, State, World};
use crate::map::Map;

/// The tenths of a point that a fighter loses at each death.
const DEATH: i64 = 50;

/// What the creator of the room of a world changes, which starts a new round at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
  /// The map of the world, on which the new round plays.
  Map(Map),
  /// The mode of the world, whose rules the new round plays, as [`World::play`] says.
  Mode(Mode),
}

impl<C: Chance> World<C> {
  /// Ends a round at the step where a kill brings a fighter to `kills` kills, from now on. That
  /// step logs [`Line::Won`] last. Then each fighter rises as after a death, at a spawn of its
  /// team, else at one of the [`SPAWNS`], with its full life and no kill, no death and no point,
  /// the shots, the effects, the drops in flight and the takes of packs end, and the packs place
  /// again at that step, as the first check of a new world does, so that the round starts at the
  /// next step with its packs, whatever the step of the end is among the syncs. Only a kill counts
  /// toward the limit: a flight out of the top, a fall out of the world and a take of a pack of
  /// death count for nobody. The stuck shots and the stains stay: they are marks of the map that no
  /// fighter owns, as a fighter that leaves leaves its stuck shots, so the next round plays on the
  /// map as the last one left it.
  ///
  /// [`SPAWNS`]: super::SPAWNS
  pub fn end_rounds_at(&mut self, kills: u32) {
    self.state.limit = Some(kills);
  }

  /// Starts a new round at once for the `change` of the fighter `by`, as the end of a round does
  /// after the step that ends it, also when the world plays that map already: the next step logs
  /// [`Line::ChangedMap`] or [`Line::ChangedMode`] first. A new map takes the place of the old
  /// one with no mark: the stuck shots and the stains of the old map end.
  pub fn change(&mut self, by: Id, change: Change) {
    let line = match change {
      Change::Map(map) => {
        self.map = map;
        Line::ChangedMap(by)
      }
      Change::Mode(mode) => {
        self.play(mode);
        Line::ChangedMode(by)
      }
    };
    self.restart(line);
  }

  /// Counts each line of the step for the round: a death, and [`DEATH`] tenths of a point less, for
  /// the fighter whose life it put at 0, and a kill for its killer. Ends the round at the first
  /// kill that brings a fighter to the limit.
  #[expect(clippy::expect_used, reason = "a fighter stands in the world at the step of its lines")]
  pub(super) fn score(&mut self) {
    let State { fighters, limit, .. } = &mut self.state;
    let mut won = None;
    for start in &self.started {
      let Start::Line(line) = start else { continue };
      if let Some(fallen) = line.fallen() {
        let fighter = fighters.get_mut(&fallen).expect("a fighter stands at the step of its death");
        fighter.deaths += 1;
        fighter.points -= DEATH;
      }
      let Line::Killed { by, .. } = line else { continue };
      let killer = fighters.get_mut(by).expect("a fighter that leaves takes its shots in flight");
      killer.kills += 1;
      if limit.is_some_and(|limit| killer.kills >= limit) {
        won = Some(*by);
        break;
      }
    }
    if let Some(winner) = won {
      self.restart(Line::Won(winner));
    }
  }

  /// Logs `line`, which ends the round, and starts the next one.
  fn restart(&mut self, line: Line) {
    self.started.push(Start::Line(line));
    let State { fighters, chance, shots, bursts, packs, .. } = &mut self.state;
    for fighter in fighters.values_mut() {
      fighter.renew(&mut *chance);
    }
    shots.clear();
    bursts.clear();
    packs.again(&self.map, chance);
    self.calm(line);
  }

  /// Ends the effects, the drops in flight and the takes of packs that play at the end of a round
  /// that `line` logs, and also the stuck shots and the stains when it changed the map.
  pub(super) fn calm(&mut self, line: Line) {
    self.effects.clear();
    self.drops.live.clear();
    self.takes.clear();
    if let Line::ChangedMap(_) = line {
      self.state.stuck.clear();
      self.drops.stamps.clear();
    }
  }
}

impl Fighter {
  /// Comes back as a new fighter of its role and of its team that rises, with no kill, no death and
  /// no point. It keeps its intents, so a key that it holds plays nothing again, and it takes the
  /// weapon that it asks only once it asks another, as after a death.
  fn renew(&mut self, chance: &mut impl Chance) {
    let (intents, held, team, entry) = (self.intents, self.held, self.team, self.entry);
    *self =
      Self { intents, held, team, entry, dropped: Some(intents.slot), ..Self::new(self.role) };
    self.rise(chance);
  }
}
