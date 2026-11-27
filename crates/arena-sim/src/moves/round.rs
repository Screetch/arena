//! The rounds of a world: each fighter counts the kills of the round that the log of the fights
//! gives to him, and in a world with a limit of kills, the kill that brings a fighter to the limit
//! ends the round.

use super::{Chance, Fighter, Id, Line, Start, State, World};

impl<C: Chance> World<C> {
  /// Ends a round at the step where a kill brings a fighter to `kills` kills, from now on. That
  /// step logs [`Line::Won`] last. Then each fighter rises at one of the [`SPAWNS`] as after a
  /// death, with its full life and no kill, the shots, the effects, the drops in flight and the
  /// takes of packs end, and the packs place again at that step, as the first check of a new
  /// world does, so that the round starts at the next step with its packs, whatever the step
  /// of the end is among the syncs. Only a kill counts: a flight out of the top, a fall out of
  /// the world and a take of a pack of death count for nobody. The stuck shots and the stains
  /// stay: they are marks of the map that no fighter owns, as a fighter that leaves leaves its
  /// stuck shots, so the next round plays on the map as the last one left it.
  ///
  /// [`SPAWNS`]: super::SPAWNS
  pub fn end_rounds_at(&mut self, kills: u32) {
    self.state.limit = Some(kills);
  }

  /// Counts each kill of the step for its killer, and ends the round at the first kill that
  /// brings a fighter to the limit.
  #[expect(clippy::expect_used, reason = "a fighter that leaves takes its shots in flight")]
  pub(super) fn score(&mut self) {
    let State { fighters, limit, .. } = &mut self.state;
    let mut won = None;
    for start in &self.started {
      let Start::Line(Line::Killed { by, .. }) = start else { continue };
      let killer = fighters.get_mut(by).expect("a fighter that leaves takes its shots in flight");
      killer.kills += 1;
      if limit.is_some_and(|limit| killer.kills >= limit) {
        won = Some(*by);
        break;
      }
    }
    if let Some(winner) = won {
      self.end(winner);
    }
  }

  /// Ends the round that `winner` won.
  fn end(&mut self, winner: Id) {
    self.started.push(Start::Line(Line::Won(winner)));
    let State { fighters, chance, shots, bursts, packs, .. } = &mut self.state;
    for fighter in fighters.values_mut() {
      fighter.renew(&mut *chance);
    }
    shots.clear();
    bursts.clear();
    packs.again(&self.map, chance);
    self.calm();
  }

  /// Ends the effects, the drops in flight and the takes of packs that play.
  pub(super) fn calm(&mut self) {
    self.effects.clear();
    self.drops.live.clear();
    self.takes.clear();
  }
}

impl Fighter {
  /// Comes back as a new fighter of its role that rises, with no kill. It keeps its intents, so a
  /// key that it holds plays nothing again, and it takes the weapon that it asks only once it asks
  /// another, as after a death.
  fn renew(&mut self, chance: &mut impl Chance) {
    let (intents, held) = (self.intents, self.held);
    *self = Self::new(self.role);
    (self.intents, self.held, self.dropped) = (intents, held, Some(intents.slot));
    self.rise(chance);
  }
}
