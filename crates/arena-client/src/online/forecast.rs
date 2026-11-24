//! What the fighter of the player starts, as the client predicts it. Each start shows from the step
//! at which the client predicts it, and the server then decides it at the shown step: a start that
//! the server confirms goes on and shows once, and one that the server did not make ends at once.

use arena_sim::clip::Effect;
use arena_sim::map::FIRST;
use arena_sim::moves::{Id, Seeded, Spawn, Start, Take, Taking, World};

/// The starts of the fighter of the player that the client predicted, the oldest first.
#[derive(Default)]
pub(super) struct Forecast {
  foreseen: Vec<Foreseen>,
}

/// What a start is, by which the server confirms a start that the client predicted: an effect of a
/// fighter but the hit of a shot, or a take of a pack.
#[derive(Clone, Copy, PartialEq)]
enum Made {
  Effect(Id, Effect),
  Take(Take),
}

/// A start that the client predicted.
struct Foreseen {
  /// The step of the predicted world that started it.
  step: u64,
  made: Made,
  /// A world with no fighter that plays this start alone, so that its end ends nothing else. Its
  /// chance never draws, since it throws no shot and asks no burst.
  world: World<Seeded>,
  /// Says whether the shown step passed its step and kept it: the server made it, or the client
  /// lost the state that held what the server made at that step.
  kept: bool,
}

impl Forecast {
  /// Plays one step of the predicted world, the step `step`, which started `started`, after the
  /// shown step reached the step of the state `shown`. Each start of the fighter `me` starts at
  /// once, but the hits of its shots and their drops, which the server alone decides. A kept start
  /// stays while it plays, and until `shown` passes its step, so that a pack that it took never
  /// shows again before the shown state no longer holds it.
  pub(super) fn step(&mut self, me: Id, step: u64, started: &[Start], shown: u64) {
    for foreseen in &mut self.foreseen {
      foreseen.world.frame();
    }
    self.foreseen.retain(|foreseen| foreseen.needed(shown));
    for start in started {
      let Some(made) = made(start).filter(|made| made.by() == me) else { continue };
      let mut world = World::new(FIRST, Seeded::new(0));
      world.start(start);
      self.foreseen.push(Foreseen { step, made, world, kept: false });
    }
  }

  /// Decides the predicted starts at the shown step `step` with what the server started at that
  /// step, `starts`, which is none when the client lost the state that held them: a start that the
  /// client lost stays. A predicted start that the server made at that step by the same fighter, of
  /// the same kind, stays, and any other ends, as does a take of a pack that the server gives to
  /// another fighter or at another step. Gives what the client did not predict, which the shown
  /// world plays.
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
      match self.foreseen.iter_mut().find(confirms) {
        Some(foreseen) => foreseen.kept = true,
        None => fresh.push(*start),
      }
    }
    let given =
      |id: u32| fresh.iter().any(|start| matches!(start, Start::Take(take) if take.pack.id == id));
    self.foreseen.retain(|foreseen| {
      let refused = !foreseen.kept && foreseen.step <= step;
      !refused && !matches!(foreseen.made, Made::Take(take) if given(take.pack.id))
    });
    fresh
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
}

impl Foreseen {
  fn needed(&self, shown: u64) -> bool {
    let playing = !self.world.effects().is_empty() || !self.world.takes().is_empty();
    !self.kept || playing || self.step > shown
  }
}

impl Made {
  /// The fighter that made it.
  fn by(self) -> Id {
    let (Self::Effect(by, _) | Self::Take(Take { by, .. })) = self;
    by
  }
}

/// What `start` is, when the client predicts it of the fighter that made it: each effect but the
/// hits of the shots, and each take of a pack. The server alone decides a hit, the drops of a
/// burst, which come from a hit or from a caller of the server, and each line of the log.
fn made(start: &Start) -> Option<Made> {
  match start {
    Start::Effect(cue) if !cue.hit() => Some(Made::Effect(cue.by, cue.effect)),
    Start::Take(take) => Some(Made::Take(*take)),
    Start::Effect(_) | Start::Burst { .. } | Start::Line(_) => None,
  }
}
