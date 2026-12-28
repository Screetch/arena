//! What the fighter of the player starts, as the client predicts it. Each start shows from the step
//! at which the client predicts it, and the server then decides it at the shown step: a start that
//! the server confirms goes on and shows once, and one that the server did not make ends at once.
//! A hit of a shot of that fighter on another fighter, a parried shot too, plays the counter of
//! the hits at the step at which the client predicts it, and a hit of the server that the client
//! did not predict plays it when its state comes.

use arena_sim::clip::{Clip, Effect};
use arena_sim::map::Map;
use arena_sim::moves::{Flagged, Id, Seeded, Spawn, Start, Take, Taking, Team, World};

use crate::hit::Counter;

/// The starts of the fighter of the player that the client predicted, the oldest first, and the
/// counter of the hits of its shots.
pub(super) struct Forecast {
  /// The fighter of the player.
  me: Id,
  foreseen: Vec<Foreseen>,
  hit: Counter,
}

/// What a start is, by which the server confirms a start that the client predicted: an effect of a
/// fighter but the hit of a shot, the hit of a shot of a fighter, a take of a pack, or a take of
/// the flag of a team by a fighter.
#[derive(Clone, Copy, PartialEq)]
enum Made {
  Effect(Id, Effect),
  Hit(Id),
  Take(Take),
  Flag(Team, Id),
}

/// A start that the client predicted, or a hit that the server made and that the client did not
/// predict, until the server decides it.
struct Foreseen {
  /// The step of the predicted world, or of the server, that started it.
  step: u64,
  made: Made,
  /// A world with no fighter that plays this start alone, so that its end ends nothing else. It
  /// plays no hit, whose impact the shown world plays as the server decided it. Its chance never
  /// draws, since it throws no shot and asks no burst.
  world: World<Seeded>,
  /// Says whether the shown step passed its step and kept it: the server made it, or the client
  /// lost the state that held what the server made at that step.
  kept: bool,
}

impl Forecast {
  /// The forecast of the fighter `me`, which predicted nothing yet.
  pub(super) fn new(me: Id) -> Self {
    Self { me, foreseen: Vec::new(), hit: Counter::default() }
  }

  /// Plays one step of the predicted world, the step `step`, which started `started`, after the
  /// shown step reached the step of the state `shown`. Each start of the fighter of the player
  /// starts at once, but the drops of its hits, which the server alone decides, and a hit of its
  /// shots plays the counter, as [`Forecast::strike`] says. A kept start stays while it plays, and
  /// until `shown` passes its step, so that a pack that it took never shows again before the
  /// shown state no longer holds it. The counter then plays a step. Each start plays on `map`.
  pub(super) fn step(&mut self, step: u64, started: &[Start], shown: u64, map: Map) {
    for foreseen in &mut self.foreseen {
      foreseen.world.frame();
    }
    let showing = self.hit.shown().is_some();
    self.foreseen.retain(|foreseen| foreseen.needed(shown, showing));
    let me = self.me;
    for start in started {
      let Some(made) = made(start).filter(|made| made.by() == me && *made != Made::Hit(me)) else {
        continue;
      };
      let mut world = World::new(map, Seeded::new(0));
      world.start(start);
      self.foreseen.push(Foreseen { step, made, world, kept: false });
    }
    self.strike(struck(self.me, started).then_some(step), map);
    self.hit.step();
  }

  /// Takes what a new state of the server gives: `starts`, what the server started at each step
  /// until the step `last` of the state, the oldest first, then `predicted`, what the predicted
  /// world from that state started at each of its steps, the oldest first, with its step. Its hits
  /// play the counter as [`Forecast::strike`] says, each on `map`.
  pub(super) fn hear(
    &mut self,
    last: u64,
    starts: &[Vec<Start>],
    predicted: &[(u64, Vec<Start>)],
    map: Map,
  ) {
    let me = self.me;
    let server = (0..=last).rev().zip(starts.iter().rev());
    let server = server.filter(|(_, started)| struck(me, started)).map(|(step, _)| step);
    let server: Vec<u64> = server.collect();
    let predicted = predicted.iter().filter(|(_, started)| struck(me, started));
    self.strike(server.into_iter().chain(predicted.map(|&(step, _)| step)), map);
  }

  /// Decides the predicted starts at the shown step `step` with what the server started at that
  /// step, `starts`, which is none when the client lost the state that held them: a start that the
  /// client lost stays. A predicted start that the server made at that step by the same fighter, of
  /// the same kind, stays, and any other ends, as does a take of a pack that the server gives to
  /// another fighter or at another step. A hit that ends ends the counter, unless another hit that
  /// the server made or that waits for its decision plays it. The end of a round ends the effects
  /// and the takes of each predicted start of its step or before. Gives what the client did not
  /// predict, and each hit, which the shown world plays.
  pub(super) fn decide(&mut self, step: u64, starts: Option<&[Start]>) -> Vec<Start> {
    let Some(starts) = starts else {
      for foreseen in self.foreseen.iter_mut().filter(|foreseen| foreseen.step <= step) {
        foreseen.kept = true;
      }
      return Vec::new();
    };
    let mut fresh = Vec::new();
    for start in starts {
      let made = made(start);
      let confirms = |foreseen: &&mut Foreseen| {
        !foreseen.kept && foreseen.step == step && made == Some(foreseen.made)
      };
      if let Some(foreseen) = self.foreseen.iter_mut().find(confirms) {
        foreseen.kept = true;
        if !foreseen.hit() {
          continue;
        }
      }
      fresh.push(*start);
    }
    for end in starts.iter().filter(|start| matches!(start, Start::Round)) {
      for foreseen in self.foreseen.iter_mut().filter(|foreseen| foreseen.step <= step) {
        foreseen.world.start(end);
      }
    }
    let given =
      |id: u32| fresh.iter().any(|start| matches!(start, Start::Take(take) if take.pack.id == id));
    let mut missed = false;
    self.foreseen.retain(|foreseen| {
      let refused = !foreseen.kept && foreseen.step <= step;
      missed |= refused && foreseen.hit();
      !refused && !matches!(foreseen.made, Made::Take(take) if given(take.pack.id))
    });
    if missed && !self.foreseen.iter().any(Foreseen::hit) {
      self.hit.end();
    }
    fresh
  }

  /// Ages the counter by `steps` steps that the shown step passed after a gap, so that a hit of the
  /// time that the window did not show shows nothing when it shows again.
  pub(super) fn age(&mut self, steps: usize) {
    for _ in 0..steps {
      self.hit.step();
    }
  }

  /// The effects that the predicted starts play.
  pub(super) fn effects(&self) -> impl Iterator<Item = &Spawn> {
    self.foreseen.iter().flat_map(|foreseen| foreseen.world.effects())
  }

  /// The takes of packs that the predicted starts play.
  pub(super) fn takes(&self) -> impl Iterator<Item = &Taking> {
    self.foreseen.iter().flat_map(|foreseen| foreseen.world.takes())
  }

  /// Says whether a predicted start took the pack `id`, whose take may play no more.
  pub(super) fn took(&self, id: u32) -> bool {
    self
      .foreseen
      .iter()
      .any(|foreseen| matches!(foreseen.made, Made::Take(take) if take.pack.id == id))
  }

  /// Says whether a predicted start took the flag of `team`, which may stand at its spot no more.
  pub(super) fn bore(&self, team: Team) -> bool {
    self
      .foreseen
      .iter()
      .any(|foreseen| matches!(foreseen.made, Made::Flag(flag, _) if flag == team))
  }

  /// The clip of the counter of the hits of the shots of the fighter of the player, while it shows.
  pub(super) fn hit(&self) -> Option<&Clip> {
    self.hit.shown()
  }

  /// Takes the steps `steps` of the predicted world or of the server at which a shot of the
  /// fighter of the player struck: each hit at a step where no hit waits plays the counter, and
  /// waits for the decision of the server, on `map`.
  fn strike(&mut self, steps: impl IntoIterator<Item = u64>, map: Map) {
    let hit = Made::Hit(self.me);
    for step in steps {
      let waits =
        |foreseen: &Foreseen| foreseen.made == hit && !foreseen.kept && foreseen.step == step;
      if self.foreseen.iter().any(waits) {
        continue;
      }
      self.hit.play();
      let world = World::new(map, Seeded::new(0));
      self.foreseen.push(Foreseen { step, made: hit, world, kept: false });
    }
  }
}

impl Foreseen {
  /// Says whether it still waits for the server, still plays, or stands after the shown step
  /// `shown`. A hit plays while the counter shows, as `showing` says.
  fn needed(&self, shown: u64, showing: bool) -> bool {
    let effects = !self.world.effects().is_empty() || !self.world.takes().is_empty();
    !self.kept || effects || self.hit() && showing || self.step > shown
  }

  fn hit(&self) -> bool {
    matches!(self.made, Made::Hit(_))
  }
}

impl Made {
  /// The fighter that made it.
  fn by(self) -> Id {
    let (Self::Effect(by, _) | Self::Hit(by) | Self::Take(Take { by, .. }) | Self::Flag(_, by)) =
      self;
    by
  }
}

/// Says whether `started` holds a hit of a shot of the fighter `me`.
fn struck(me: Id, started: &[Start]) -> bool {
  started.iter().any(|start| made(start) == Some(Made::Hit(me)))
}

/// What `start` is, when the client predicts it of the fighter that made it: each effect, each hit
/// of a shot, each take of a pack and each take of a flag. The server alone decides the drops of a
/// burst, which come from a hit or from a caller of the server, each line of the log, each level
/// of a kill, and each return and each capture of a flag.
fn made(start: &Start) -> Option<Made> {
  match start {
    Start::Effect(cue) if cue.hit() => Some(Made::Hit(cue.by)),
    Start::Effect(cue) => Some(Made::Effect(cue.by, cue.effect)),
    Start::Take(take) => Some(Made::Take(*take)),
    Start::Flag(Flagged::Taken { team, by }) => Some(Made::Flag(*team, *by)),
    Start::Burst { .. } | Start::Line(_) | Start::Flag(_) | Start::Streak { .. } | Start::Round => {
      None
    }
  }
}
