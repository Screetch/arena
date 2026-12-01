//! The world of the server that the client shows, about 100 ms in the past: each other fighter
//! between the two states about the shown step, the shots of the last state, and the effects, the
//! drops and the takes that the server started and that the client did not predict, which a world
//! with no fighter plays.

use std::collections::{BTreeMap, VecDeque};

use arena_protocol::Shared;
use arena_sim::clip::Effect;
use arena_sim::map::Map;
use arena_sim::moves::{Fighter, Id, Seeded, Start, World};

use super::forecast::Forecast;

/// The steps by which the shown step stays behind the last state, at least: about 100 ms. Past
/// twice as many, the shown step catches up at once.
const DELAY: u64 = 4;

pub(super) struct Timeline {
  /// The world of each state that the shown step still needs, the oldest first: the last state at
  /// or before the shown step, then each state after it. It holds one at least.
  states: VecDeque<World<Seeded>>,
  /// What each step after the shown step started.
  starts: BTreeMap<u64, Vec<Start>>,
  /// The step of the last warp of each fighter of the last state, which the simulation makes in one
  /// step, or of the last end of a round, at which each fighter rises at once.
  jumped: BTreeMap<Id, u64>,
  /// A world with no fighter, which plays the effects and the drops of each shown step. Its
  /// chance never draws, since it throws no shot and asks no burst.
  show: World<Seeded>,
  /// The shown step.
  step: u64,
  /// The map of the world of the room.
  map: Map,
}

impl Timeline {
  /// The timeline that shows the step of the first state that the client got. What started before
  /// that step does not show. Each state is a world on `map`.
  pub(super) fn new(map: Map, shared: Shared) -> Self {
    let step = shared.world.step();
    let show = World::new(map, Seeded::new(0));
    let (states, starts, jumped) = (VecDeque::new(), BTreeMap::new(), BTreeMap::new());
    let mut timeline = Self { states, starts, jumped, show, step, map };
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
    let world = World::from_state(self.map, shared.world);
    for (step, started) in (0..=last).rev().zip(shared.starts.into_iter().rev()) {
      let mut jump = |id: Id| {
        let at = self.jumped.entry(id).or_insert(step);
        *at = (*at).max(step);
      };
      for start in &started {
        match start {
          Start::Effect(cue) if cue.effect == Effect::WarpTrail => jump(cue.by),
          Start::Round => {
            world.fighters().keys().copied().for_each(&mut jump);
          }
          _ => {}
        }
      }
      if step > self.step {
        self.starts.insert(step, started);
      }
    }
    self.jumped.retain(|id, _| world.fighters().contains_key(id));
    self.states.push_back(world);
  }

  /// Moves the shown step at a step of the client: one step while it stays from [`DELAY`] to twice
  /// [`DELAY`] behind the last state, none nearer, and to [`DELAY`] behind at once farther. The
  /// server decides each start of `forecast` at its step, and the shown world plays what the client
  /// did not predict. Gives what each step that it showed started, one list for each step, in their
  /// order.
  pub(super) fn advance(&mut self, forecast: &mut Forecast) -> Vec<Vec<Start>> {
    let behind = self.latest() - self.step;
    let steps = if behind < DELAY {
      0
    } else if behind <= 2 * DELAY {
      1
    } else {
      behind - DELAY
    };
    let mut shown = Vec::new();
    for _ in 0..steps {
      self.step += 1;
      self.show.frame();
      let started = self.starts.remove(&self.step);
      for start in forecast.decide(self.step, started.as_deref()) {
        self.show.start(&start);
      }
      shown.push(started.unwrap_or_default());
    }
    while self.states.get(1).is_some_and(|next| next.state().step() <= self.step) {
      self.states.pop_front();
    }
    shown
  }

  /// Each fighter but `except` at the shown step: its place between the two states about the step,
  /// and the rest from the state before it. A fighter that warped between the two states shows
  /// whole at the state before its warp until the shown step reaches that step, and whole at the
  /// state after it from that step, so that it jumps at the step of its warp, with its pose and its
  /// effects. A fighter that only the later state holds does not show yet.
  pub(super) fn fighters(&self, except: Id) -> BTreeMap<Id, Fighter> {
    let (before, after) = (self.state(), self.states.get(1));
    let at = before.state().step();
    let part = after.map_or(0.0, |after| part(self.step - at, after.state().step() - at));
    let mut fighters = BTreeMap::new();
    for (&id, fighter) in before.fighters().iter().filter(|&(&id, _)| id != except) {
      let next = after.and_then(|after| after.fighters().get(&id));
      let between =
        |jump: u64| jump > at && after.is_some_and(|after| jump <= after.state().step());
      let warped = self.jumped.get(&id).copied().filter(|&jump| between(jump));
      let mut shown = match (warped, next) {
        (Some(jump), Some(next)) if jump <= self.step => next.clone(),
        _ => fighter.clone(),
      };
      if let (None, Some(next)) = (warped, next) {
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

  /// The world that plays the effects, the drops and the takes of the shown steps that the client
  /// did not predict.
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
