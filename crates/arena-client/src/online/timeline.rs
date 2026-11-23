//! The world of the server that the client shows, about 100 ms in the past: each other fighter
//! between the two states about the shown step, the shots of the last state, and the effects and
//! the drops that the server started, which a world with no fighter plays.

use std::collections::{BTreeMap, VecDeque};

use arena_protocol::Shared;
use arena_sim::map::FIRST;
use arena_sim::moves::{Fighter, Id, Seeded, Start, Take, World};

/// The steps by which the shown step stays behind the last state, at least: about 100 ms. Past
/// twice as many, the shown step catches up at once.
const DELAY: u64 = 4;

pub(super) struct Timeline {
  /// The world of each state that the shown step still needs, the oldest first: the last state at
  /// or before the shown step, then each state after it. It holds one at least.
  states: VecDeque<World<Seeded>>,
  /// What each step after the shown step started.
  starts: BTreeMap<u64, Vec<Start>>,
  /// A world with no fighter, which plays the effects and the drops of each shown step. Its
  /// chance never draws, since it throws no shot and asks no burst.
  show: World<Seeded>,
  /// The shown step.
  step: u64,
}

impl Timeline {
  /// The timeline that shows the step of the first state that the client got. What started before
  /// that step does not show.
  pub(super) fn new(shared: Shared) -> Self {
    let step = shared.world.step();
    let show = World::new(FIRST, Seeded::new(0));
    let mut timeline = Self { states: VecDeque::new(), starts: BTreeMap::new(), show, step };
    timeline.take(shared);
    timeline
  }

  /// The step of the last state.
  pub(super) fn latest(&self) -> u64 {
    self.states.back().map_or(self.step, |world| world.state().step())
  }

  /// Takes a state that is newer than the last one.
  pub(super) fn take(&mut self, shared: Shared) {
    let last = shared.world.step();
    for (step, started) in (0..=last).rev().zip(shared.starts.into_iter().rev()) {
      if step > self.step {
        self.starts.insert(step, started);
      }
    }
    self.states.push_back(World::from_state(FIRST, shared.world));
  }

  /// Moves the shown step at a step of the client: one step while it stays from [`DELAY`] to twice
  /// [`DELAY`] behind the last state, none nearer, and to [`DELAY`] behind at once farther. Gives
  /// the takes of the packs that the steps that it showed played.
  pub(super) fn advance(&mut self) -> Vec<Take> {
    let behind = self.latest() - self.step;
    let steps = if behind < DELAY {
      0
    } else if behind <= 2 * DELAY {
      1
    } else {
      behind - DELAY
    };
    let mut takes = Vec::new();
    for _ in 0..steps {
      self.step += 1;
      self.show.frame();
      for start in self.starts.remove(&self.step).unwrap_or_default() {
        if let Start::Take(take) = start {
          takes.push(take);
        }
        self.show.start(&start);
      }
    }
    while self.states.get(1).is_some_and(|next| next.state().step() <= self.step) {
      self.states.pop_front();
    }
    takes
  }

  /// Each fighter but `except` at the shown step: its place between the two states about the step,
  /// and the rest from the state before it. A fighter that only the later state holds does not show
  /// yet.
  pub(super) fn fighters(&self, except: Id) -> BTreeMap<Id, Fighter> {
    let (before, after) = (self.state(), self.states.get(1));
    let at = before.state().step();
    let part = after.map_or(0.0, |after| part(self.step - at, after.state().step() - at));
    let mut fighters = BTreeMap::new();
    for (&id, fighter) in before.fighters().iter().filter(|&(&id, _)| id != except) {
      let mut shown = fighter.clone();
      if let Some(next) = after.and_then(|after| after.fighters().get(&id)) {
        shown.x += (next.x - fighter.x) * part;
        shown.y += (next.y - fighter.y) * part;
      }
      fighters.insert(id, shown);
    }
    fighters
  }

  /// The world of the last state at the shown step.
  pub(super) fn state(&self) -> &World<Seeded> {
    &self.states[0]
  }

  /// The world that plays the effects and the drops of the shown steps.
  pub(super) fn show(&self) -> &World<Seeded> {
    &self.show
  }
}

#[expect(
  clippy::cast_precision_loss,
  reason = "the steps between two states are few, far under the 2^52 that an f64 holds exactly"
)]
fn part(done: u64, whole: u64) -> f64 {
  done as f64 / whole as f64
}
