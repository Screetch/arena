//! The streaks of the fighters and the levels of the kills, with the values of the rules as plain
//! numbers.

use super::super::tests::fighting;
use crate::map::FIRST;
use crate::moves::{
  Fighter, Id, Intents, Level, Limits, Line, Mode, PackKind, Placing, Seeded, Start, World,
};

const ME: Id = Id(1);

/// Where the killer stands, where it aims, and where its foe stands.
const KILLER: [f64; 2] = [820.0, 1750.0];
const AIM: [f64; 2] = [950.0, 1700.0];
const FOE: [f64; 2] = [900.0, 1749.0];
const FAR: [f64; 2] = [4450.0, 1569.0];

/// A world in `mode` where the fighter `by` of the role 3 strikes with lightnings the fighter
/// `of` of the role 1, while the fighter 3 of the role 3 and the fighter 4 stand far away, with a
/// copy of its state from the step 100 that a client predicts with.
struct Duel {
  world: World<Seeded>,
  copy: Option<World<Seeded>>,
  by: Id,
  of: Id,
  step: u32,
}

impl Duel {
  fn new(mode: Mode, by: Id, of: Id) -> Self {
    let mut world = World::new(FIRST, Seeded::new(1));
    world.play(mode);
    for id in 1..=4 {
      fighting(&mut world, Id(id), if Id(id) == by || id == 3 { 3 } else { 1 });
    }
    for (id, [x, y]) in [(by, KILLER), (of, FOE), (Id(3), FAR), (Id(4), FAR)] {
      let fighter = world.state.fighters.get_mut(&id).expect("the fighter stands");
      (fighter.x, fighter.y) = (x, y);
    }
    Self { world, copy: None, by, of, step: 0 }
  }

  /// Puts the killer and its foe back at their places at each of their rises, and lets the killer
  /// strike once its protection ends, on `world`.
  fn hand(world: &mut World<Seeded>, by: Id, of: Id) {
    if let Some(foe) = world.state.fighters.get_mut(&of)
      && (foe.safe != 0 || foe.x == FAR[0])
    {
      (foe.x, foe.y, foe.safe) = (FOE[0], FOE[1], 0);
    }
    if let Some(me) = world.state.fighters.get_mut(&by) {
      let (slot, button) = if me.safe == 0 && me.life != 0 { (2, true) } else { (1, false) };
      if me.safe != 0 || me.x == FAR[0] || me.down_time != 0 {
        (me.x, me.y) = (KILLER[0], KILLER[1]);
      }
      me.intents = Intents { slot, button, aim: AIM, ..me.intents };
    }
  }

  /// Plays a step on the world and on its copy, which start the same and hold the same state.
  fn frame(&mut self) -> Vec<Start> {
    self.step += 1;
    assert!(self.step < 6000, "the duel never ends");
    Self::hand(&mut self.world, self.by, self.of);
    let started = self.world.frame();
    if let Some(copy) = &mut self.copy {
      Self::hand(copy, self.by, self.of);
      assert_eq!(copy.frame(), started, "step {}", self.step);
      assert!(copy.state() == self.world.state(), "step {}", self.step);
    } else if self.step == 100 {
      self.copy = Some(World::from_state(FIRST, self.world.state().clone()));
    }
    started
  }

  /// Plays steps until the killer makes `kills` more kills, and gives the level of each kill, as
  /// its step starts it right after its line.
  fn kills(&mut self, kills: usize) -> Vec<Option<Level>> {
    let mut levels = Vec::new();
    while levels.len() < kills {
      levels.extend(levels_of(&self.frame(), self.by));
    }
    levels
  }

  /// Changes the world and its copy with the same hand.
  fn apply(&mut self, hand: impl Fn(&mut World<Seeded>)) {
    hand(&mut self.world);
    if let Some(copy) = &mut self.copy {
      hand(copy);
    }
  }

  fn streak(&self, id: Id) -> u32 {
    self.world.fighters()[&id].streak
  }
}

/// The level of each kill of `by` in `started`, which comes right after the line of its kill,
/// and no level of another fighter.
fn levels_of(started: &[Start], by: Id) -> Vec<Option<Level>> {
  let mut levels = Vec::new();
  for (at, start) in started.iter().enumerate() {
    match start {
      Start::Line(Line::Killed { by: killer, .. }) => {
        let level = match started.get(at + 1) {
          Some(&Start::Streak { by: leveled, level }) => {
            assert_eq!(leveled, *killer);
            Some(level)
          }
          _ => None,
        };
        if *killer == by {
          levels.push(level);
        }
      }
      Start::Streak { .. } => {
        assert!(at > 0 && matches!(started[at - 1], Start::Line(Line::Killed { .. })));
      }
      _ => {}
    }
  }
  levels
}

/// The first kill of a round has the level 1, then the 4th, 7th, 10th, 14th, 17th and 19th kills
/// with no death have the levels 2 to 7, and the kills between keep the level of their step,
/// right after the line of each kill, at the same step in the world and in its copy.
#[test]
fn the_kills_with_no_death_have_the_levels_of_their_streak() {
  use Level::{Awesome, Devil, First, Insane, Kicking, Owning, Ripping};
  let mut duel = Duel::new(Mode::DeathMatch, ME, Id(2));
  let levels = duel.kills(19);
  let expected = [
    Some(First),
    None,
    None,
    Some(Awesome),
    Some(Awesome),
    Some(Awesome),
    Some(Kicking),
    Some(Kicking),
    Some(Kicking),
    Some(Insane),
    Some(Insane),
    Some(Insane),
    Some(Insane),
    Some(Owning),
    Some(Owning),
    Some(Owning),
    Some(Ripping),
    Some(Ripping),
    Some(Devil),
  ];
  assert_eq!(levels, expected);
  assert_eq!((duel.streak(ME), duel.streak(Id(2))), (19, 0));
  assert_eq!(duel.kills(1), [Some(Devil)]);
  assert!(duel.copy.is_some());
}

/// The first kill of a round has the level 1 in each mode, whoever makes it, also a red fighter
/// that kills a blue one, and the next kill, with a streak of 2, has none.
#[test]
fn the_first_kill_of_a_round_has_the_level_1_in_each_mode_whoever_makes_it() {
  let modes = [
    Mode::DeathMatch,
    Mode::TeamDeathMatch,
    Mode::TeamDeathMatchNoRespawn,
    Mode::CaptureTheFlag,
    Mode::LastManStanding,
  ];
  for mode in modes {
    for (by, of) in [(ME, Id(2)), (Id(2), ME)] {
      let mut duel = Duel::new(mode, by, of);
      assert_eq!(duel.kills(1), [Some(Level::First)], "{mode:?} {by:?}");
    }
  }
  let mut duel = Duel::new(Mode::DeathMatch, Id(2), ME);
  assert_eq!(duel.kills(2), [Some(Level::First), None]);
}

/// A change of a world that a test makes, as a hand would.
type Hand = fn(&mut World<Seeded>);

fn me(world: &mut World<Seeded>) -> &mut Fighter {
  world.state.fighters.get_mut(&ME).expect("the fighter 1 stands")
}

/// A death of the killer by a shot, a fall out of the world, a flight out of its top or a take
/// of a doom sets its streak to 0: its next kill after 4 kills has no level.
#[test]
fn a_death_of_the_killer_sets_its_streak_to_0() {
  let shot = |world: &mut World<Seeded>| {
    let foe = world.state.fighters.get_mut(&Id(3)).expect("it stands");
    (foe.x, foe.y) = (740.0, 1750.0);
    foe.intents = Intents { slot: 2, button: true, aim: AIM, ..foe.intents };
  };
  let fall = |world: &mut World<Seeded>| me(world).y = 99_999.0;
  let flight = |world: &mut World<Seeded>| me(world).y = -99_999.0;
  let doom = |world: &mut World<Seeded>| world.place(Placing::Air(PackKind::Doom));
  let deaths: [(Line, Hand); 4] = [
    (Line::Killed { by: Id(3), of: ME }, shot),
    (Line::FellOffMap(ME), fall),
    (Line::FlewTooNearTheSun(ME), flight),
    (Line::Doomed(ME), doom),
  ];
  for (line, death) in deaths {
    let mut duel = Duel::new(Mode::DeathMatch, ME, Id(2));
    assert_eq!(duel.kills(4)[3], Some(Level::Awesome), "{line:?}");
    duel.apply(death);
    let mut fallen = Vec::new();
    while duel.world.fighters()[&ME].life != 0 {
      if let Some(pack) = duel.world.packs().first().copied() {
        duel.apply(|world| {
          (me(world).x, me(world).y) = (f64::from(pack.x), f64::from(pack.y) + 50.0);
        });
      }
      let started = duel.frame();
      fallen.extend(started.iter().filter_map(|start| match start {
        Start::Line(line) if line.fallen() == Some(ME) => Some(*line),
        _ => None,
      }));
    }
    assert_eq!(fallen, [line]);
    assert_eq!(duel.streak(ME), 0, "{line:?}");
    duel.apply(|world| {
      let foe = world.state.fighters.get_mut(&Id(3)).expect("it stands");
      (foe.x, foe.y, foe.intents.button) = (FAR[0], FAR[1], false);
    });
    assert_eq!(duel.kills(1), [None], "{line:?}");
    assert_eq!(duel.streak(ME), 1, "{line:?}");
  }
}

/// A new round sets each streak to 0 and gives the level 1 again to its first kill: under the
/// limit of 5 kills, the fifth kill wins the round, and the first kill of the next round has the
/// level 1.
#[test]
fn a_new_round_sets_each_streak_to_0_and_gives_the_level_1_again() {
  let mut duel = Duel::new(Mode::DeathMatch, ME, Id(2));
  duel.world.end_rounds_at(Limits { kills: 5, score: 10 });
  let five = duel.kills(5);
  assert_eq!(five, [Some(Level::First), None, None, Some(Level::Awesome), Some(Level::Awesome)]);
  assert_eq!(duel.streak(ME), 5);
  while !duel.frame().contains(&Start::Round) {}
  assert!(duel.world.fighters().values().all(|one| one.streak == 0));
  assert_eq!(duel.kills(2), [Some(Level::First), None]);
}

/// Each level has its phrase, which follows the name of the killer, and the level 1 has none, and
/// a streak has the level of the highest count of kills that it passes.
#[test]
fn each_level_has_its_phrase() {
  let phrases = [
    Level::First,
    Level::Awesome,
    Level::Kicking,
    Level::Insane,
    Level::Owning,
    Level::Ripping,
    Level::Devil,
  ]
  .map(Level::phrase);
  let expected = [
    None,
    Some(" is awesome"),
    Some(" is kicking your asses"),
    Some(" is insanely awesome"),
    Some(" is owning you all"),
    Some(" is ripping you all apart"),
    Some(" is a freaking devil"),
  ];
  assert_eq!(phrases, expected);
  let steps = [0, 3, 4, 6, 7, 9, 10, 13, 14, 16, 17, 18, 19, 99].map(Level::of);
  let levels = [
    None,
    None,
    Some(Level::Awesome),
    Some(Level::Awesome),
    Some(Level::Kicking),
    Some(Level::Kicking),
    Some(Level::Insane),
    Some(Level::Insane),
    Some(Level::Owning),
    Some(Level::Owning),
    Some(Level::Ripping),
    Some(Level::Ripping),
    Some(Level::Devil),
    Some(Level::Devil),
  ];
  assert_eq!(steps, levels);
}
