//! The flags of a world in Capture The Flag, with the values of the rules as plain numbers, which
//! the reference gives with the same steps and the same chance.

use super::super::tests::fighting;
use super::{Flag, Flagged};
use crate::map::FIRST;
use crate::moves::{Change, Id, Intents, Mode, Seeded, Start, Team, TeamPoints, World};

const BLUE: Team = Team::Blue;
const RED: Team = Team::Red;

/// Puts the fighter `id` at `feet`, aimed ahead of its head.
fn placed(world: &mut World<Seeded>, id: Id, [x, y]: [f64; 2]) {
  let fighter = world.state.fighters.get_mut(&id).expect("the fighter stands");
  (fighter.x, fighter.y) = (x, y);
  fighter.intents.aim = [x + 100.0, y - 60.0];
}

/// A world in `mode` with a fighter of each `(id, role, team, feet)`.
fn world(mode: Mode, fighters: &[(u32, u8, Team, [f64; 2])]) -> World<Seeded> {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(mode);
  for &(id, role, team, feet) in fighters {
    fighting(&mut world, Id(id), role);
    world.state.fighters.get_mut(&Id(id)).expect("it entered").team = Some(team);
    placed(&mut world, Id(id), feet);
  }
  world
}

/// The fighter that carries the blue flag and the fighter that carries the red one.
fn carriers(world: &World<Seeded>) -> Vec<Option<u32>> {
  world.flags().iter().map(|flag| flag.carrier.map(|id| id.0)).collect()
}

/// The frame of the flag on the back of each fighter, or none while it hides it.
fn backs(world: &World<Seeded>) -> Vec<Option<u16>> {
  let back = |fighter: &crate::moves::Fighter| {
    let flag = fighter.figure().named("flag").expect("the figure holds its flag");
    flag.visible.then(|| flag.frame())
  };
  world.fighters().values().map(back).collect()
}

fn flagged(started: &[Start]) -> Vec<Flagged> {
  started
    .iter()
    .filter_map(|start| if let Start::Flag(flagged) = start { Some(*flagged) } else { None })
    .collect()
}

/// The flags of a new world in Capture The Flag stand at their spots, the blue one first.
fn home() -> Vec<Flag> {
  vec![
    Flag { team: BLUE, x: 330, y: 1773, carrier: None },
    Flag { team: RED, x: 4600, y: 1593, carrier: None },
  ]
}

/// A red fighter runs to the blue flag and takes it at the step 18, while a blue fighter stands on
/// its own flag and a red fighter with no life lies on it, and neither takes it, nor does a
/// spectator. The carrier captures it in the red base at the step 60, which gives 1 point to the
/// red team. The blue fighter takes the red flag at the step 70, keeps it and its team when its
/// player asks another role and the red team, and its fall returns it at the step 80. The red
/// fighter takes the blue flag again at the step 90, and its leave returns it at the step 100. A
/// world from a copy of the state at the step 50 gives the same steps and the same state.
#[test]
fn a_foe_takes_carries_and_captures_the_flag_and_its_death_or_its_leave_returns_it() {
  let fighters =
    [(1, 1, RED, [560.0, 1750.0]), (2, 1, BLUE, [330.0, 1799.0]), (3, 2, RED, [340.0, 1799.0])];
  let mut world = world(Mode::CaptureTheFlag, &fighters);
  assert!(world.add(Id(9)));
  world.state.fighters.get_mut(&Id(3)).expect("it entered").life = 0;
  let run =
    Intents { keys: [false, false, true, false, false], ..world.fighters()[&Id(1)].intents() };
  assert!(world.intend(Id(1), run));
  assert_eq!(world.flags(), home());
  let act = |world: &mut World<Seeded>, step: u32| {
    match step {
      60 => {
        assert!(world.intend(Id(1), Intents { keys: [false; 5], ..run }));
        placed(world, Id(1), [4500.0, 1619.0]);
      }
      70 => placed(world, Id(2), [4600.0, 1619.0]),
      75 => {
        let asked = Intents { role: 3, team: Some(RED), ..world.fighters()[&Id(2)].intents() };
        assert!(world.intend(Id(2), asked));
      }
      79 => assert_eq!(world.fighters()[&Id(2)].team, Some(BLUE)),
      80 => world.state.fighters.get_mut(&Id(2)).expect("it stands").y = 99_999.0,
      90 => placed(world, Id(1), [330.0, 1799.0]),
      100 => assert!(world.remove(Id(1))),
      _ => {}
    }
    world.frame()
  };
  let (mut copy, mut seen) = (None::<World<Seeded>>, Vec::new());
  for step in 1..=110 {
    let started = act(&mut world, step);
    if let Some(copy) = &mut copy {
      assert_eq!(act(copy, step), started, "step {step}");
      assert_eq!(copy.state(), world.state(), "step {step}");
    } else if step == 50 {
      copy = Some(World::from_state(FIRST, world.state().clone()));
    }
    for one in flagged(&started) {
      seen.push((step, one, carriers(&world), backs(&world)));
    }
  }
  let taken = |team, by| Flagged::Taken { team, by: Id(by) };
  assert_eq!(
    seen,
    [
      (18, taken(BLUE, 1), vec![Some(1), None], vec![Some(2), None, None]),
      (60, Flagged::Captured(BLUE), vec![None, None], vec![None, None, None]),
      (70, taken(RED, 2), vec![None, Some(2)], vec![None, Some(3), None]),
      (80, Flagged::Returned(RED), vec![None, None], vec![None, None, None]),
      (90, taken(BLUE, 1), vec![Some(1), None], vec![Some(2), None, None]),
      (100, Flagged::Returned(BLUE), vec![None, None], vec![None, None]),
    ]
  );
  assert_eq!(world.state().team_points(), TeamPoints { blue: 0, red: 1 });
  assert_eq!(world.flags(), home());
  for _ in 110..190 {
    world.frame();
  }
  assert_eq!((world.fighters()[&Id(2)].role, world.fighters()[&Id(2)].life), (3, 100));
}

/// No mode but Capture The Flag has a flag: a red fighter at the spot of the blue flag takes
/// nothing there. A change to Capture The Flag puts both flags at their spots, and the fighter
/// takes the blue one at the next step. A change to another mode takes the flags away, with the
/// flag on the back of the carrier, and lists no return.
#[test]
fn no_mode_but_capture_the_flag_has_a_flag() {
  for mode in
    [Mode::DeathMatch, Mode::TeamDeathMatch, Mode::TeamDeathMatchNoRespawn, Mode::LastManStanding]
  {
    let mut world = world(mode, &[(1, 1, RED, [330.0, 1799.0])]);
    let started: Vec<Start> = (0..10).flat_map(|_| world.frame()).collect();
    assert_eq!((world.flags(), flagged(&started), backs(&world)), (&[][..], vec![], vec![None]));
    world.change(Id(1), Change::Mode(Mode::CaptureTheFlag));
    world.state.fighters.get_mut(&Id(1)).expect("it stands").team = Some(RED);
    assert_eq!(world.flags(), home());
    assert_eq!(flagged(&world.frame()), [Flagged::Taken { team: BLUE, by: Id(1) }]);
    world.change(Id(1), Change::Mode(mode));
    let started = world.frame();
    assert_eq!((world.flags(), flagged(&started), backs(&world)), (&[][..], vec![], vec![None]));
  }
}

/// A change of the mode or of the map puts both flags back at their spots, with no carrier, no
/// flag on a back and no return listed. No flag moves through the pause that a change of the map
/// starts, and the flags stand at their spots in the new round, whose first step lets the fighter
/// take the blue flag again.
#[test]
fn a_change_and_a_new_round_put_the_flags_back_at_their_spots() {
  let mut world =
    world(Mode::CaptureTheFlag, &[(1, 1, RED, [330.0, 1799.0]), (2, 1, BLUE, [4600.0, 1619.0])]);
  assert_eq!(flagged(&world.frame()).len(), 2);
  assert_eq!((carriers(&world), backs(&world)), (vec![Some(1), Some(2)], vec![Some(2), Some(3)]));
  world.change(Id(1), Change::Mode(Mode::CaptureTheFlag));
  assert_eq!((world.flags(), backs(&world)), (&home()[..], vec![None, None]));
  assert_eq!(
    flagged(&world.frame()),
    [Flagged::Taken { team: BLUE, by: Id(1) }, Flagged::Taken { team: RED, by: Id(2) }]
  );
  world.change(Id(1), Change::Map(FIRST));
  assert_eq!((world.flags(), backs(&world)), (&home()[..], vec![None, None]));
  let mut started = Vec::new();
  for step in 1..=800 {
    if step == 400 || step == 800 {
      placed(&mut world, Id(1), [330.0, 1799.0]);
    }
    started.extend(world.frame());
  }
  assert_eq!((flagged(&started), world.flags()), (vec![], &home()[..]));
  assert!(started.contains(&Start::Round));
  placed(&mut world, Id(1), [330.0, 1799.0]);
  assert_eq!(flagged(&world.frame()), [Flagged::Taken { team: BLUE, by: Id(1) }]);
}

/// The clip of a flag at its spot stands there, stopped on the frame of its team, the same frame
/// that the back of its carrier shows: 2 for the blue flag and 3 for the red one.
#[test]
fn the_clip_of_a_flag_stands_at_its_spot_on_the_frame_of_its_team() {
  let shown = |flag: &Flag| {
    let clip = flag.clip();
    (clip.x, clip.y, clip.frame(), clip.frames(), clip.playing())
  };
  let clips: Vec<_> = home().iter().map(shown).collect();
  assert_eq!(clips, [(330.0, 1773.0, 2, 3, false), (4600.0, 1593.0, 3, 3, false)]);
}
