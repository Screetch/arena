//! The modes of a world and the teams of its fighters, with the values of the rules as plain
//! numbers, which the reference gives with the same steps and the same chance.

use super::{Mode, Team, TeamPoints};
use crate::map::FIRST;
use crate::moves::{Change, Fighter, Id, Intents, Line, PackKind, Placing, Seeded, Start, World};

const ME: Id = Id(1);
const BLUE: Option<Team> = Some(Team::Blue);
const RED: Option<Team> = Some(Team::Red);

fn placed(world: &mut World<Seeded>, id: Id, [x, y]: [f64; 2]) -> &mut Fighter {
  let fighter = world.state.fighters.get_mut(&id).expect("the fighter stands");
  (fighter.x, fighter.y) = (x, y);
  fighter.intents.aim = [x + 100.0, y - 60.0];
  fighter
}

fn teams(world: &World<Seeded>) -> Vec<(u32, Option<Team>)> {
  world.fighters().iter().map(|(id, fighter)| (id.0, fighter.team)).collect()
}

/// In a mode of teams, a fighter that enters joins the team with fewer fighters, and the blue team
/// on a tie, from the first fighter of a new world on.
#[test]
fn a_fighter_that_enters_joins_the_team_with_fewer_fighters() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::TeamDeathMatch);
  for id in [ME, Id(2), Id(3)] {
    assert!(world.add(id, 1));
  }
  assert_eq!(teams(&world), [(1, BLUE), (2, RED), (3, BLUE)]);
}

/// A change to a mode of teams splits the fighters in their order of entry, the first half red and
/// the rest blue, whatever their ids. A fighter that enters later joins the team with fewer
/// fighters, blue on a tie, and a leave moves nobody. A change to a mode with no team takes each
/// team away, and a fighter that enters then has none.
#[test]
fn a_change_to_a_mode_of_teams_splits_the_fighters_in_their_order_of_entry() {
  let mut world = World::new(FIRST, Seeded::new(1));
  for id in [3, 1, 2, 4, 5] {
    assert!(world.add(Id(id), 1));
  }
  assert_eq!(teams(&world), [(1, None), (2, None), (3, None), (4, None), (5, None)]);
  world.change(Id(3), Change::Mode(Mode::TeamDeathMatch));
  assert_eq!(teams(&world), [(1, RED), (2, BLUE), (3, RED), (4, BLUE), (5, BLUE)]);
  assert!(world.add(Id(6), 1) && world.add(Id(7), 1) && world.remove(ME) && world.add(Id(8), 1));
  let entered = [(2, BLUE), (3, RED), (4, BLUE), (5, BLUE), (6, RED), (7, BLUE), (8, RED)];
  assert_eq!(teams(&world), entered);
  let split = [(2, RED), (3, RED), (4, RED), (5, BLUE), (6, BLUE), (7, BLUE), (8, BLUE)];
  for (mode, teamed) in [
    (Mode::DeathMatch, false),
    (Mode::CaptureTheFlag, true),
    (Mode::LastManStanding, false),
    (Mode::TeamDeathMatchNoRespawn, true),
  ] {
    world.change(Id(3), Change::Mode(mode));
    let wanted = split.map(|(id, team)| (id, team.filter(|_| teamed)));
    assert_eq!(teams(&world), wanted, "{mode:?}");
  }
  world.change(Id(3), Change::Mode(Mode::LastManStanding));
  assert!(world.add(Id(9), 1));
  assert_eq!(world.fighters()[&Id(9)].team, None);
}

/// A change to a mode of teams starts a new round in which each fighter rises at a spawn of its
/// team, in the order of the ids, at the points that the reference gives.
#[test]
fn a_change_to_a_mode_of_teams_puts_each_fighter_at_a_spawn_of_its_team() {
  let mut world = World::new(FIRST, Seeded::new(1));
  for (id, role) in [(1, 1), (2, 2), (3, 3), (4, 1)] {
    assert!(world.add(Id(id), role));
  }
  for _ in 0..10 {
    world.frame();
  }
  world.change(ME, Change::Mode(Mode::TeamDeathMatch));
  let risen: Vec<_> = world
    .fighters()
    .values()
    .map(|fighter| (fighter.team, fighter.x, fighter.y, fighter.life))
    .collect();
  let wanted = [
    (RED, 3400.0, 1799.0, 100),
    (RED, 3250.0, 949.0, 150),
    (BLUE, 1140.0, 949.0, 100),
    (BLUE, 1800.0, 1219.0, 100),
  ];
  assert_eq!(risen, wanted);
}

/// The fighter of the role 3 strikes with lightnings for 60 steps toward a fighter that stands
/// before it, while a third one stands far away: the shots pass through a fighter of its team, with
/// no hit and no point, and strike a fighter of the other team at the steps of the reference, to
/// its kill.
#[test]
fn a_shot_strikes_a_foe_and_passes_through_a_fighter_of_its_team() {
  let strike = |near: Id, far: Id| {
    let mut world = World::new(FIRST, Seeded::new(1));
    world.play(Mode::TeamDeathMatch);
    assert!(world.add(ME, 3) && world.add(Id(2), 1) && world.add(Id(3), 1));
    let me = placed(&mut world, ME, [820.0, 1750.0]);
    me.intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..me.intents };
    placed(&mut world, near, [900.0, 1749.0]);
    placed(&mut world, far, [4450.0, 1569.0]);
    assert_eq!(teams(&world), [(1, BLUE), (2, RED), (3, BLUE)]);
    let (mut changes, mut hits) = (Vec::new(), 0);
    for step in 1..=60 {
      let before: Vec<u32> = world.fighters().values().map(|fighter| fighter.life).collect();
      let started = world.frame();
      hits +=
        started.iter().filter(|start| matches!(start, Start::Effect(cue) if cue.hit())).count();
      for ((id, fighter), was) in world.fighters().iter().zip(before) {
        if fighter.life != was {
          changes.push((step, id.0, fighter.life));
        }
      }
    }
    let points: Vec<i64> = world.fighters().values().map(|fighter| fighter.points).collect();
    (changes, hits, points)
  };
  assert_eq!(strike(Id(3), Id(2)), (Vec::new(), 0, vec![0, 0, 0]));
  let struck = [5, 9, 13, 17, 21, 25, 29, 33, 37, 41].map(|step| (step, 2, (41 - step) / 4 * 10));
  assert_eq!(strike(Id(2), Id(3)), (struck.to_vec(), 10, vec![100, -50, 0]));
}

/// A blue and a red fighter leave the world through its bottom at the steps 1, 121 and 241: each
/// fall kills them, with its line, and each rises 100 steps later at a spawn of its team, at the
/// points that the reference gives. A world from a copy of the state at the step 150 gives the same
/// steps and the same state.
#[test]
fn a_fighter_of_a_team_falls_and_rises_at_a_spawn_of_its_team() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::TeamDeathMatch);
  assert!(world.add(ME, 1) && world.add(Id(2), 2));
  let (mut copy, mut rises, mut lines) = (None::<World<Seeded>>, Vec::new(), Vec::new());
  for step in 1..=360 {
    let fall = |world: &mut World<Seeded>| {
      if step % 120 == 1 {
        for fighter in world.state.fighters.values_mut() {
          fighter.y = 99_999.0;
        }
      }
      world.frame()
    };
    let down: Vec<bool> = world.fighters().values().map(Fighter::downed).collect();
    let started = fall(&mut world);
    if let Some(copy) = &mut copy {
      assert_eq!(fall(copy), started, "step {step}");
      assert_eq!(copy.state(), world.state(), "step {step}");
    } else if step == 150 {
      copy = Some(World::from_state(FIRST, world.state().clone()));
    }
    for start in started {
      if let Start::Line(line) = start {
        lines.push((step, line));
      }
    }
    for ((id, fighter), was) in world.fighters().iter().zip(down) {
      if was && !fighter.downed() {
        rises.push((step, id.0, fighter.x, fighter.y, fighter.life));
      }
    }
  }
  assert!(copy.is_some());
  let fell = [1, 121, 241]
    .into_iter()
    .flat_map(|step| [(step, Line::FellOffMap(ME)), (step, Line::FellOffMap(Id(2)))]);
  assert_eq!(lines, fell.collect::<Vec<_>>());
  let wanted = [
    (101, 1, 1140.0, 949.0, 100),
    (101, 2, 3250.0, 949.0, 150),
    (221, 1, 1140.0, 949.0, 100),
    (221, 2, 4500.0, 1619.0, 150),
    (341, 1, 1800.0, 1219.0, 100),
    (341, 2, 3650.0, 1199.0, 150),
  ];
  assert_eq!(rises, wanted);
}

/// A pack of death kills a fighter of a team that takes it, with its line.
#[test]
fn a_pack_of_death_kills_a_fighter_of_a_team() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::CaptureTheFlag);
  assert!(world.add(ME, 1));
  world.place(Placing::Air(PackKind::Doom));
  while world.packs().is_empty() {
    world.frame();
  }
  let pack = world.packs()[0];
  placed(&mut world, ME, [f64::from(pack.x), f64::from(pack.y) + 50.0]);
  let started = world.frame();
  assert!(started.contains(&Start::Line(Line::Doomed(ME))), "{started:?}");
  assert_eq!((world.fighters()[&ME].team, world.fighters()[&ME].life), (BLUE, 0));
}

/// The name of each mode, as a player reads it, the modes that play in teams, and the modes in
/// which a fighter that dies stays down until the next round.
#[test]
fn each_mode_has_its_name_its_teams_and_its_rule_of_a_death() {
  let modes = [
    Mode::DeathMatch,
    Mode::TeamDeathMatch,
    Mode::TeamDeathMatchNoRespawn,
    Mode::CaptureTheFlag,
    Mode::LastManStanding,
  ];
  let named: Vec<_> = modes.map(|mode| (mode.name(), mode.teams(), mode.stays())).to_vec();
  let wanted = [
    ("DeathMatch", false, false),
    ("Team DeathMatch", true, false),
    ("Team DeathMatch w/ no respawn", true, true),
    ("Capture The Flag", true, false),
    ("Last Man Standing", false, true),
  ];
  assert_eq!(named, wanted);
}

/// A line of the log of a bout at its step, with the points of the blue and of the red team and
/// the kills, the deaths and the points of each fighter after that step.
#[derive(Debug, PartialEq)]
struct Logged {
  step: u32,
  line: Line,
  teams: [u32; 2],
  tally: Vec<(u32, u32, i64)>,
}

/// The kills, the deaths and the points of each fighter, in the order of the ids.
fn tally(world: &World<Seeded>) -> Vec<(u32, u32, i64)> {
  world.fighters().values().map(|fighter| (fighter.kills, fighter.deaths, fighter.points)).collect()
}

/// A step of a bout: the red fighter 4 falls out of the world at the step 1, and a hand puts the
/// red fighter 2 back before the fighter with no protection at each of its rises.
fn bout_step(world: &mut World<Seeded>, step: u32) -> Vec<Start> {
  if step == 1 {
    placed(world, Id(4), [4450.0, 99_999.0]);
  }
  let foe = world.state.fighters.get_mut(&Id(2)).expect("the foe stands");
  if foe.safe != 0 {
    (foe.x, foe.y, foe.safe) = (900.0, 1749.0, 0);
  }
  world.frame()
}

/// A bout of `steps` steps in `mode` with the limit of `limit` kills: the blue fighter of the role
/// 3 strikes with lightnings the red fighter 2, while the blue fighter 3 stands far away. Gives
/// each line of the log with its step, and the world after the step of the last line. A world from
/// a copy of the state at the step 100 gives the same steps and the same state.
fn bout(mode: Mode, limit: u32, steps: u32) -> (Vec<Logged>, World<Seeded>) {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(mode);
  world.end_rounds_at(limit);
  assert!(world.add(ME, 3) && world.add(Id(2), 1) && world.add(Id(3), 1) && world.add(Id(4), 1));
  let me = placed(&mut world, ME, [820.0, 1750.0]);
  me.intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..me.intents };
  placed(&mut world, Id(2), [900.0, 1749.0]);
  placed(&mut world, Id(3), [4450.0, 1569.0]);
  placed(&mut world, Id(4), [4450.0, 1569.0]);
  let (mut copy, mut logged, mut last) = (None::<World<Seeded>>, Vec::new(), None);
  for step in 1..=steps {
    let started = bout_step(&mut world, step);
    if let Some(copy) = &mut copy {
      assert_eq!(bout_step(copy, step), started, "step {step}");
      assert_eq!(copy.state(), world.state(), "step {step}");
    } else if step == 100 {
      copy = Some(World::from_state(FIRST, world.state().clone()));
    }
    let TeamPoints { blue, red } = world.state().team_points();
    for start in started {
      if let Start::Line(line) = start {
        logged.push(Logged { step, line, teams: [blue, red], tally: tally(&world) });
        last = Some(World::from_state(FIRST, world.state().clone()));
      }
    }
  }
  assert!(copy.is_some());
  (logged, last.expect("the bout logs a line"))
}

/// In [`Mode::TeamDeathMatch`] with the limit of 2 kills, each kill gives 10 points to the blue
/// team of its killer, and a fall out of the world gives none. The kill that brings the blue team
/// to 20 points ends the round with its line last. The new round sets the points of the teams to 0
/// and keeps the kills, the deaths and the points of each fighter, at the steps and the values that
/// the reference gives, and each fighter rises at a spawn of its team with its full life. The drops
/// of the hits draw the chance of the world at other steps than in the reference, so the spawn that
/// each fighter takes differs from it.
#[test]
fn a_kill_in_team_deathmatch_gives_10_points_to_the_team_of_its_killer() {
  let (logged, world) = bout(Mode::TeamDeathMatch, 2, 300);
  let killed = Line::Killed { by: ME, of: Id(2) };
  let fell = (0, 1, -50);
  let won = vec![(2, 0, 200), (0, 2, -100), (0, 0, 0), fell];
  let wanted = [
    Logged {
      step: 1,
      line: Line::FellOffMap(Id(4)),
      teams: [0, 0],
      tally: vec![(0, 0, 0), (0, 0, 0), (0, 0, 0), fell],
    },
    Logged {
      step: 41,
      line: killed,
      teams: [10, 0],
      tally: vec![(1, 0, 100), fell, (0, 0, 0), fell],
    },
    Logged { step: 237, line: killed, teams: [0, 0], tally: won.clone() },
    Logged { step: 237, line: Line::TeamWon(Team::Blue), teams: [0, 0], tally: won },
  ];
  assert_eq!(logged, wanted);
  let teams: Vec<_> = world.fighters().values().map(|fighter| fighter.team).collect();
  assert_eq!(teams, [BLUE, RED, BLUE, RED]);
  for fighter in world.fighters().values() {
    let spawns = fighter.team.map(Team::spawns).unwrap_or_default();
    assert!(spawns.contains(&[fighter.x, fighter.y]), "{fighter:?}");
    assert_eq!((fighter.life, fighter.down_time), (fighter.most(), 0), "{fighter:?}");
  }
}

/// In Capture The Flag with the limit of 1 kill, no kill gives a point to a team, and no kill ends
/// the round, unlike in [`Mode::DeathMatch`]: the fighter counts its 3 kills, as the reference
/// does.
#[test]
fn a_kill_in_capture_the_flag_ends_no_round() {
  let (logged, _) = bout(Mode::CaptureTheFlag, 1, 600);
  let killed = Line::Killed { by: ME, of: Id(2) };
  let said: Vec<_> = logged.iter().map(|logged| (logged.step, logged.line, logged.teams)).collect();
  let lines = [(1, Line::FellOffMap(Id(4))), (41, killed), (237, killed), (433, killed)];
  assert_eq!(said, lines.map(|(step, line)| (step, line, [0, 0])));
  let last = logged.last().map(|logged| logged.tally.clone());
  assert_eq!(last, Some(vec![(3, 0, 300), (0, 3, -150), (0, 0, 0), (0, 1, -50)]));
}

/// A new round with no winner, in each mode, sets to 0 what the reference sets to 0: the kills and
/// the deaths of each fighter in [`Mode::DeathMatch`] and in [`Mode::LastManStanding`], and the
/// points of the teams in [`Mode::TeamDeathMatch`]. The points of each fighter go on, and the line
/// of the end shows first in the log. A change of the mode sets the points of the teams to 0 in
/// each mode.
#[test]
fn a_new_round_sets_to_0_what_its_mode_says() {
  let wanted = [
    (Mode::DeathMatch, (0, 0), TeamPoints { blue: 30, red: 2 }),
    (Mode::TeamDeathMatch, (3, 2), TeamPoints::default()),
    (Mode::TeamDeathMatchNoRespawn, (3, 2), TeamPoints { blue: 30, red: 2 }),
    (Mode::CaptureTheFlag, (3, 2), TeamPoints { blue: 30, red: 2 }),
    (Mode::LastManStanding, (0, 0), TeamPoints { blue: 30, red: 2 }),
  ];
  for (mode, (kills, deaths), teams) in wanted {
    let mut world = World::new(FIRST, Seeded::new(1));
    assert!(world.add(ME, 1) && world.add(Id(2), 2));
    world.state.team_points = TeamPoints { blue: 30, red: 2 };
    world.play(mode);
    assert_eq!(world.state().team_points(), TeamPoints::default(), "{mode:?}");
    world.state.team_points = TeamPoints { blue: 30, red: 2 };
    for fighter in world.state.fighters.values_mut() {
      (fighter.kills, fighter.deaths, fighter.points) = (3, 2, 415);
    }
    world.restart(Line::Ended);
    assert_eq!(world.started, [Start::Line(Line::Ended)], "{mode:?}");
    assert_eq!(tally(&world), [(kills, deaths, 415); 2], "{mode:?}");
    assert_eq!(world.state().team_points(), teams, "{mode:?}");
  }
}

/// A round won by a team and a round with no winner name no fighter, and end the round.
#[test]
fn the_lines_of_a_team_and_of_no_winner_end_the_round() {
  let said =
    |line: Line| (line.subject(), line.verb(), line.object(), line.fallen(), line.ends_round());
  assert_eq!(said(Line::TeamWon(Team::Red)), (None, "won the round", None, None, true));
  assert_eq!(said(Line::Ended), (None, "The round ended", None, None, true));
  assert_eq!([Team::Blue, Team::Red].map(Team::name), ["Blue", "Red"]);
}

/// In [`Mode::TeamDeathMatch`] with the limit of 1 kill, the first kill by a fighter of the red
/// team gives it 10 points and ends the round at its step, as the reference gives.
#[test]
fn a_kill_by_a_red_fighter_wins_the_round_for_the_red_team() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::TeamDeathMatch);
  world.end_rounds_at(1);
  assert!(world.add(ME, 3) && world.add(Id(2), 1));
  world
    .state
    .fighters
    .values_mut()
    .zip([RED, BLUE])
    .for_each(|(fighter, team)| fighter.team = team);
  let me = placed(&mut world, ME, [820.0, 1750.0]);
  me.intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..me.intents };
  placed(&mut world, Id(2), [900.0, 1749.0]);
  let mut lines = Vec::new();
  for step in 1..=60 {
    for start in world.frame() {
      if let Start::Line(line) = start {
        lines.push((step, line));
      }
    }
  }
  let killed = Line::Killed { by: ME, of: Id(2) };
  assert_eq!(lines, [(41, killed), (41, Line::TeamWon(Team::Red))]);
}

/// A bout of `steps` steps in `mode`, with no limit of kills, between one fighter of each of
/// `teams` in the order of the ids: the fighter 1, of the role 3, strikes with lightnings the
/// fighter 2 before it, which a hand puts back before it at each of its rises, the others stand far
/// away, and each `(step, id)` of `falls` puts the fighter `id` out of the world through its bottom
/// at that step. Gives each line of the log as [`bout`] does, and each rise of a fighter that was
/// down, with its step and its id. A world from a copy of the state at the middle of the bout gives
/// the same steps and the same state.
fn last_standing(
  mode: Mode,
  teams: &[Option<Team>],
  falls: &[(u32, u32)],
  steps: u32,
) -> (Vec<Logged>, Vec<(u32, u32)>) {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(mode);
  let places = [[820.0, 1750.0], [900.0, 1749.0], [4450.0, 1569.0], [4450.0, 1569.0]];
  for ((id, &team), place) in (1..).zip(teams).zip(places) {
    assert!(world.add(Id(id), if id == 1 { 3 } else { 1 }));
    placed(&mut world, Id(id), place).team = team;
  }
  let me = world.state.fighters.get_mut(&ME).expect("the fighter 1 stands");
  me.intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..me.intents };
  let play = |world: &mut World<Seeded>, step: u32| {
    for &(_, id) in falls.iter().filter(|&&(at, _)| at == step) {
      world.state.fighters.get_mut(&Id(id)).expect("the fighter stands").y = 99_999.0;
    }
    let foe = world.state.fighters.get_mut(&Id(2)).expect("the foe stands");
    if foe.safe != 0 {
      (foe.x, foe.y, foe.safe) = (900.0, 1749.0, 0);
    }
    world.frame()
  };
  let (mut copy, mut logged, mut rises) = (None::<World<Seeded>>, Vec::new(), Vec::new());
  for step in 1..=steps {
    let down: Vec<bool> = world.fighters().values().map(Fighter::downed).collect();
    let started = play(&mut world, step);
    if let Some(copy) = &mut copy {
      assert_eq!(play(copy, step), started, "step {step}");
      assert_eq!(copy.state(), world.state(), "step {step}");
    } else if step == steps / 2 {
      copy = Some(World::from_state(FIRST, world.state().clone()));
    }
    let TeamPoints { blue, red } = world.state().team_points();
    for start in started {
      if let Start::Line(line) = start {
        logged.push(Logged { step, line, teams: [blue, red], tally: tally(&world) });
      }
    }
    for ((id, fighter), was) in world.fighters().iter().zip(down) {
      if was && !fighter.downed() {
        rises.push((step, id.0));
      }
    }
  }
  assert!(copy.is_some());
  (logged, rises)
}

/// A line of the log at its step, with the points of the teams and the tally after that step.
fn row(step: u32, line: Line, teams: [u32; 2], tally: &[(u32, u32, i64)]) -> Logged {
  Logged { step, line, teams, tally: tally.to_vec() }
}

/// In each mode with no respawn, a fighter that dies stays down, with no life, past the 100 steps
/// of a rise, and a change of its role while it is down takes nothing then. The next round, which
/// a change of the map starts here, makes it rise with the role and the full life that it had, and
/// it takes the role that it asked at the step after, as a fighter that rises does.
#[test]
fn a_fighter_that_dies_in_a_mode_with_no_respawn_stays_down_until_the_next_round() {
  for mode in [Mode::TeamDeathMatchNoRespawn, Mode::LastManStanding] {
    let mut world = World::new(FIRST, Seeded::new(1));
    world.play(mode);
    for id in 1..=4 {
      assert!(world.add(Id(id), 1));
    }
    placed(&mut world, Id(4), [4450.0, 99_999.0]);
    world.frame();
    let fallen = world.state.fighters.get_mut(&Id(4)).expect("the fighter stands");
    assert_eq!((fallen.life, fallen.down_time), (0, 0), "{mode:?}");
    fallen.intents.role = 2;
    for _ in 0..250 {
      world.frame();
    }
    let down = &world.fighters()[&Id(4)];
    assert_eq!((down.life, down.down_time, down.role), (0, 100, 1), "{mode:?}");
    world.change(ME, Change::Map(FIRST));
    let risen = &world.fighters()[&Id(4)];
    assert_eq!((risen.life, risen.down_time, risen.role), (100, 0, 1), "{mode:?}");
    world.frame();
    let took = &world.fighters()[&Id(4)];
    assert_eq!((took.life, took.down_time, took.role), (150, 0, 2), "{mode:?}");
  }
}

/// In [`Mode::TeamDeathMatchNoRespawn`], the death after which the red team has no fighter alive
/// gives 1 point to the blue team and ends the round, which makes each fighter that stayed down
/// rise, and the death after which the blue team has none gives 1 point to the red team. The
/// fighter that fell at the step 1 stays down until the round ends at the step 300, far past the
/// 100 steps of a rise, and the two deaths of the step 400 end the round once, at the values that
/// the reference gives.
#[test]
fn the_death_that_leaves_the_other_team_with_nobody_alive_wins_the_round() {
  let falls = [(1, 4), (300, 3), (400, 1), (400, 2)];
  let teams = [BLUE, BLUE, RED, RED];
  let (logged, rises) = last_standing(Mode::TeamDeathMatchNoRespawn, &teams, &falls, 400);
  let one = [(0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 1, -50)];
  let two = [(0, 0, 0), (0, 0, 0), (0, 1, -50), (0, 1, -50)];
  let all = [(0, 1, -50); 4];
  let wanted = [
    row(1, Line::FellOffMap(Id(4)), [0, 0], &one),
    row(300, Line::FellOffMap(Id(3)), [1, 0], &two),
    row(300, Line::TeamWon(Team::Blue), [1, 0], &two),
    row(400, Line::FellOffMap(ME), [1, 1], &all),
    row(400, Line::FellOffMap(Id(2)), [1, 1], &all),
    row(400, Line::TeamWon(Team::Red), [1, 1], &all),
  ];
  assert_eq!(logged, wanted);
  assert_eq!(rises, [(300, 4)]);
}

/// In [`Mode::LastManStanding`], the death after which one fighter is alive ends the round: the
/// fighter that killed the one that fell first of that step gets 100 points of its own, as
/// [`LAST_KILL`] says, and the one alive wins the round. A death with no killer gives these points
/// to nobody, and the new round sets to 0 the kills and the deaths of each fighter and makes each
/// one that stayed down rise, at the values that the reference gives.
///
/// [`LAST_KILL`]: super::super::round::LAST_KILL
#[test]
fn the_last_fighter_alive_wins_the_round_and_the_killer_of_the_last_death_gets_100_points() {
  let none = [None; 4];
  let (logged, rises) = last_standing(Mode::LastManStanding, &none[..3], &[(41, 3)], 60);
  let killed = Line::Killed { by: ME, of: Id(2) };
  let won = [(0, 0, 1100), (0, 0, -50), (0, 0, -50)];
  let wanted = [
    row(41, killed, [0, 0], &won),
    row(41, Line::FellOffMap(Id(3)), [0, 0], &won),
    row(41, Line::Won(ME), [0, 0], &won),
  ];
  assert_eq!(logged, wanted);
  assert_eq!(rises, []);
  let (logged, rises) = last_standing(Mode::LastManStanding, &none, &[(1, 4), (150, 3)], 200);
  let last = [(0, 0, 100), (0, 0, -50), (0, 0, -50), (0, 0, -50)];
  let wanted = [
    row(1, Line::FellOffMap(Id(4)), [0, 0], &[(0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 1, -50)]),
    row(41, killed, [0, 0], &[(1, 0, 100), (0, 1, -50), (0, 0, 0), (0, 1, -50)]),
    row(150, Line::FellOffMap(Id(3)), [0, 0], &last),
    row(150, Line::Won(ME), [0, 0], &last),
  ];
  assert_eq!(logged, wanted);
  assert_eq!(rises, [(150, 2), (150, 4)]);
}

/// Two fighters that die at the same step, after which nobody is alive, end the round once: in
/// [`Mode::TeamDeathMatchNoRespawn`] the blue team wins it, since the red team has nobody alive
/// first, and in [`Mode::LastManStanding`] nobody wins it, since no shot killed the one that fell
/// first, as the reference gives.
#[test]
fn two_deaths_at_the_same_step_that_leave_nobody_alive_end_the_round_once() {
  let falls = [(30, 1), (30, 2)];
  let (logged, rises) = last_standing(Mode::TeamDeathMatchNoRespawn, &[BLUE, RED], &falls, 60);
  let tally = [(0, 1, 20), (0, 1, -50)];
  let wanted = [
    row(30, Line::FellOffMap(ME), [1, 0], &tally),
    row(30, Line::FellOffMap(Id(2)), [1, 0], &tally),
    row(30, Line::TeamWon(Team::Blue), [1, 0], &tally),
  ];
  assert_eq!(logged, wanted);
  assert_eq!(rises, []);
  let (logged, _) = last_standing(Mode::LastManStanding, &[None, None], &falls, 60);
  let tally = [(0, 0, 20), (0, 0, -50)];
  let wanted = [
    row(30, Line::FellOffMap(ME), [0, 0], &tally),
    row(30, Line::FellOffMap(Id(2)), [0, 0], &tally),
    row(30, Line::Ended, [0, 0], &tally),
  ];
  assert_eq!(logged, wanted);
}

/// In [`Mode::CaptureTheFlag`], a step at which the red team loses its last fighter alive ends no
/// round, and each fighter that died rises 100 steps later, while the same step in
/// [`Mode::TeamDeathMatchNoRespawn`] ends the round, as the reference gives.
#[test]
fn a_team_with_nobody_alive_ends_no_round_in_capture_the_flag() {
  let falls = [(30, 3), (30, 4)];
  let teams = [BLUE, BLUE, RED, RED];
  let tally = [(0, 0, 0), (0, 0, 0), (0, 1, -50), (0, 1, -50)];
  let (logged, rises) = last_standing(Mode::CaptureTheFlag, &teams, &falls, 200);
  let fell = [
    row(30, Line::FellOffMap(Id(3)), [0, 0], &tally),
    row(30, Line::FellOffMap(Id(4)), [0, 0], &tally),
  ];
  assert_eq!(logged, fell);
  assert_eq!(rises, [(130, 3), (130, 4)]);
  let (logged, rises) = last_standing(Mode::TeamDeathMatchNoRespawn, &teams, &falls, 200);
  let wanted = [
    row(30, Line::FellOffMap(Id(3)), [1, 0], &tally),
    row(30, Line::FellOffMap(Id(4)), [1, 0], &tally),
    row(30, Line::TeamWon(Team::Blue), [1, 0], &tally),
  ];
  assert_eq!(logged, wanted);
  assert_eq!(rises, []);
}
