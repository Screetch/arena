//! The modes of a world and the teams of its fighters, with the values of the rules as plain
//! numbers, which the reference gives with the same steps and the same chance.

use std::collections::BTreeMap;

use super::super::tests::fighting;
use super::{Mode, Team, TeamPoints};
use crate::clip::FPS;
use crate::map::FIRST;
use crate::moves::{
  Change, Fighter, Id, Intents, Key, Level, Limits, Line, PackKind, Placing, Pose, SPAWNS, START,
  Seeded, Start, World,
};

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

/// Asks `team` for the fighter `id` at the next step alone, as a client does.
fn ask(world: &mut World<Seeded>, id: Id, team: Team) {
  let intents = world.fighters()[&id].intents();
  assert!(world.intend(id, Intents { team: Some(team), ..intents }));
}

/// A world in `mode` with the fighters 1 and 2 of the role 1: blue and red in a mode of teams.
fn pair(mode: Mode) -> World<Seeded> {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(mode);
  fighting(&mut world, ME, 1);
  fighting(&mut world, Id(2), 1);
  world
}

/// Puts the fighter `id` out of the world through its bottom and plays steps until it rises:
/// gives its team at the step before its rise, and its team and its feet at its rise.
fn fall_and_rise(world: &mut World<Seeded>, id: Id) -> (Option<Team>, Option<Team>, [f64; 2]) {
  world.state.fighters.get_mut(&id).expect("the fighter stands").y = 99_999.0;
  let mut fell = false;
  for _ in 0..2000 {
    let before = world.fighters()[&id].team;
    world.frame();
    let fighter = &world.fighters()[&id];
    if fell && fighter.life != 0 {
      return (before, fighter.team, [fighter.x, fighter.y]);
    }
    fell |= fighter.life == 0;
  }
  panic!("the fighter {id:?} never rose");
}

/// In a mode of teams, a fighter that enters joins the team with fewer fighters, and the blue team
/// on a tie, from the first fighter of a new world on.
#[test]
fn a_fighter_that_enters_joins_the_team_with_fewer_fighters() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::TeamDeathMatch);
  for id in [ME, Id(2), Id(3)] {
    fighting(&mut world, id, 1);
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
    fighting(&mut world, Id(id), 1);
  }
  assert_eq!(teams(&world), [(1, None), (2, None), (3, None), (4, None), (5, None)]);
  world.change(Id(3), Change::Mode(Mode::TeamDeathMatch));
  assert_eq!(teams(&world), [(1, RED), (2, BLUE), (3, RED), (4, BLUE), (5, BLUE)]);
  fighting(&mut world, Id(6), 1);
  fighting(&mut world, Id(7), 1);
  assert!(world.remove(ME));
  fighting(&mut world, Id(8), 1);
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
  fighting(&mut world, Id(9), 1);
  assert_eq!(world.fighters()[&Id(9)].team, None);
}

/// The fighter of the role 3 strikes with lightnings for 60 steps toward a fighter that stands
/// before it, while a third one stands far away: the shots pass through a fighter of its team, with
/// no hit and no point, and strike a fighter of the other team at the steps of the reference, to
/// its kill.
#[test]
fn a_shot_strikes_a_foe_and_passes_through_a_fighter_of_its_team() {
  let strike = |near: Id, far: Id, asked: bool| {
    let mut world = World::new(FIRST, Seeded::new(1));
    world.play(Mode::TeamDeathMatch);
    fighting(&mut world, ME, 3);
    fighting(&mut world, Id(2), 1);
    fighting(&mut world, Id(3), 1);
    let me = placed(&mut world, ME, [820.0, 1750.0]);
    me.intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..me.intents };
    placed(&mut world, near, [900.0, 1749.0]);
    placed(&mut world, far, [4450.0, 1569.0]);
    if asked {
      ask(&mut world, ME, Team::Red);
    }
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
  let struck = [5, 9, 13, 17, 21, 25, 29, 33, 37, 41].map(|step| (step, 2, (41 - step) / 4 * 10));
  for asked in [false, true] {
    assert_eq!(strike(Id(3), Id(2), asked), (Vec::new(), 0, vec![0, 0, 0]), "{asked}");
    assert_eq!(strike(Id(2), Id(3), asked), (struck.to_vec(), 10, vec![100, -50, 0]), "{asked}");
  }
}

/// In [`Mode::TeamDeathMatch`], the blue fighter 1 asks the red team: it stays blue while it plays
/// and while it is down, and rises in the red team at a spawn of that team, with its death and its
/// points, while the points of each team stay with that team. Its player then asks the blue team,
/// then the red team, its own: that ask ends the ask before it, and its next rise keeps it red.
#[test]
fn an_asked_team_takes_the_fighter_at_its_next_rise_and_an_ask_of_its_own_team_ends_it() {
  let mut world = pair(Mode::TeamDeathMatch);
  world.state.team_points = TeamPoints { blue: 30, red: 10 };
  ask(&mut world, ME, Team::Red);
  for _ in 0..10 {
    world.frame();
  }
  assert_eq!((world.fighters()[&ME].team, world.rising(ME)), (BLUE, RED));
  assert_eq!(fall_and_rise(&mut world, ME), (BLUE, RED, [3400.0, 1799.0]));
  let me = &world.fighters()[&ME];
  assert_eq!((me.deaths, me.points), (1, -50));
  assert_eq!(world.state().team_points(), TeamPoints { blue: 30, red: 10 });
  ask(&mut world, ME, Team::Blue);
  assert_eq!(world.rising(ME), BLUE);
  ask(&mut world, ME, Team::Red);
  assert_eq!(world.rising(ME), RED);
  assert_eq!(fall_and_rise(&mut world, ME), (RED, RED, [3250.0, 949.0]));
}

/// During the pause that a change of the map starts, which splits the fighter 1 in the red team,
/// its player asks the blue team: the fighter stays red through the pause, and comes back blue at
/// a spawn of the blue team at the step that starts the next round.
#[test]
fn an_ask_during_the_pause_takes_the_fighter_to_its_team_at_the_next_round() {
  let mut world = pair(Mode::TeamDeathMatch);
  world.change(Id(2), Change::Map(FIRST));
  ask(&mut world, ME, Team::Blue);
  let mut steps = 0;
  loop {
    steps += 1;
    let before = world.fighters()[&ME].team;
    if world.frame().contains(&Start::Round) {
      break;
    }
    assert_eq!(before, RED, "step {steps}");
  }
  let me = &world.fighters()[&ME];
  assert_eq!((steps, me.team, [me.x, me.y]), (20 * FPS, BLUE, [1140.0, 949.0]));
}

/// The split at a change of the mode and at a change of the map takes away each ask: the blue
/// fighter 3 asks the red team, the split keeps it blue, and its next rise, at the end of the
/// pause of the change of the map too, keeps it blue.
#[test]
fn the_split_of_the_fighters_takes_away_each_ask() {
  for (named, change) in [("mode", Change::Mode(Mode::CaptureTheFlag)), ("map", Change::Map(FIRST))]
  {
    let mut world = pair(Mode::TeamDeathMatch);
    fighting(&mut world, Id(3), 1);
    ask(&mut world, Id(3), Team::Red);
    world.frame();
    assert_eq!(world.rising(Id(3)), RED);
    world.change(ME, change);
    assert_eq!(teams(&world), [(1, RED), (2, BLUE), (3, BLUE)]);
    assert_eq!(world.rising(Id(3)), BLUE, "{named}");
    assert_eq!(fall_and_rise(&mut world, Id(3)), (BLUE, BLUE, [1140.0, 949.0]), "{named}");
  }
}

/// In [`Mode::DeathMatch`] and in [`Mode::LastManStanding`], an ask of a team changes nothing: the
/// fighter 1 rises with no team, after its fall in the first, and at the next round that its fall
/// ends in the second.
#[test]
fn an_ask_of_a_team_changes_nothing_in_a_mode_with_no_team() {
  for mode in [Mode::DeathMatch, Mode::LastManStanding] {
    let mut world = pair(mode);
    ask(&mut world, ME, Team::Red);
    assert_eq!(world.rising(ME), None, "{mode:?}");
    assert_eq!(fall_and_rise(&mut world, ME).1, None, "{mode:?}");
  }
}

/// A blue and a red fighter leave the world through its bottom at the steps 1, 121 and 241: each
/// fall kills them, with its line, and each rises 100 steps later at a spawn of its team, at the
/// points that the reference gives. A world from a copy of the state at the step 150 gives the same
/// steps and the same state.
#[test]
fn a_fighter_of_a_team_falls_and_rises_at_a_spawn_of_its_team() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::TeamDeathMatch);
  fighting(&mut world, ME, 1);
  fighting(&mut world, Id(2), 2);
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
  fighting(&mut world, ME, 1);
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
  let named: Vec<_> =
    modes.map(|mode| (mode.name(), mode.teams(), mode.stays(), mode.pause())).to_vec();
  let wanted = [
    ("DeathMatch", false, false, 20),
    ("Team DeathMatch", true, false, 20),
    ("Team DeathMatch w/ no respawn", true, true, 20),
    ("Capture The Flag", true, false, 20),
    ("Last Man Standing", false, true, 10),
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

/// The kills, the deaths and the points of each fighter and of each spectator, in the order of
/// the ids.
fn tally(world: &World<Seeded>) -> Vec<(u32, u32, i64)> {
  let fighters =
    world.fighters().iter().map(|(&id, one)| (id, (one.kills, one.deaths, one.points)));
  let spectators =
    world.spectators().iter().map(|(&id, one)| (id, (one.kills, one.deaths, one.points)));
  fighters.chain(spectators).collect::<BTreeMap<_, _>>().into_values().collect()
}

/// Puts the fighter 2 back before the fighter 1 at each of its rises, while it is a fighter.
fn foe_back(world: &mut World<Seeded>) {
  if let Some(foe) = world.state.fighters.get_mut(&Id(2))
    && foe.safe != 0
  {
    (foe.x, foe.y, foe.safe) = (900.0, 1749.0, 0);
  }
}

/// Says for each player whether he is down or a spectator, by his id.
fn down(world: &World<Seeded>) -> BTreeMap<Id, bool> {
  let fighters = world.fighters().iter().map(|(&id, one)| (id, one.downed()));
  fighters.chain(world.spectators().keys().map(|&id| (id, true))).collect()
}

/// A step of a bout: the red fighter 4 falls out of the world at the step 1, and a hand puts the
/// red fighter 2 back before the fighter with no protection at each of its rises.
fn bout_step(world: &mut World<Seeded>, step: u32) -> Vec<Start> {
  if step == 1 {
    placed(world, Id(4), [4450.0, 99_999.0]);
  }
  foe_back(world);
  world.frame()
}

/// A bout of `steps` steps in `mode` under `limits`: the blue fighter of the role
/// 3 strikes with lightnings the red fighter 2, while the blue fighter 3 stands far away. Gives
/// each line of the log with its step, and the world after the step of the last line. A world from
/// a copy of the state at the step 100 gives the same steps and the same state.
fn bout(mode: Mode, limits: Limits, steps: u32) -> (Vec<Logged>, World<Seeded>) {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(mode);
  world.end_rounds_at(limits);
  fighting(&mut world, ME, 3);
  fighting(&mut world, Id(2), 1);
  fighting(&mut world, Id(3), 1);
  fighting(&mut world, Id(4), 1);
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

/// In [`Mode::TeamDeathMatch`] under the limits of 1 kill and of 20 points, each kill gives 10
/// points to the blue team of its killer, and a fall out of the world gives none. The first kill
/// ends nothing, and the kill that brings the blue team to 20 points ends the round with its line
/// last, at the steps and the values that the reference gives.
#[test]
fn a_kill_in_team_deathmatch_gives_10_points_to_the_team_of_its_killer() {
  let (logged, world) = bout(Mode::TeamDeathMatch, Limits { kills: 1, score: 20 }, 300);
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
    Logged { step: 237, line: killed, teams: [20, 0], tally: won.clone() },
    Logged { step: 237, line: Line::TeamWon(Team::Blue), teams: [20, 0], tally: won },
  ];
  assert_eq!(logged, wanted);
  let teams: Vec<_> = world.fighters().values().map(|fighter| fighter.team).collect();
  assert_eq!(teams, [BLUE, RED, BLUE, RED]);
}

/// In Capture The Flag under the limits of 1 kill and of 10 points, no kill gives a point to a
/// team, and no kill ends the round, unlike in [`Mode::DeathMatch`]: the fighter counts its 3
/// kills, as the reference does.
#[test]
fn a_kill_in_capture_the_flag_ends_no_round() {
  let (logged, _) = bout(Mode::CaptureTheFlag, Limits { kills: 1, score: 10 }, 600);
  let killed = Line::Killed { by: ME, of: Id(2) };
  let said: Vec<_> = logged.iter().map(|logged| (logged.step, logged.line, logged.teams)).collect();
  let lines = [(1, Line::FellOffMap(Id(4))), (41, killed), (237, killed), (433, killed)];
  assert_eq!(said, lines.map(|(step, line)| (step, line, [0, 0])));
  let last = logged.last().map(|logged| logged.tally.clone());
  assert_eq!(last, Some(vec![(3, 0, 300), (0, 3, -150), (0, 0, 0), (0, 1, -50)]));
}

/// A new round with no winner, in each mode, sets to 0 what the reference sets to 0: the kills and
/// the deaths of each fighter in [`Mode::DeathMatch`] and in [`Mode::LastManStanding`], and the
/// points of the teams in [`Mode::TeamDeathMatch`]. The points of each fighter go on, and the step
/// starts the new round. A change of the mode sets the points of the teams to 0 in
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
    fighting(&mut world, ME, 1);
    fighting(&mut world, Id(2), 2);
    world.state.team_points = TeamPoints { blue: 30, red: 2 };
    world.play(mode);
    assert_eq!(world.state().team_points(), TeamPoints::default(), "{mode:?}");
    world.state.team_points = TeamPoints { blue: 30, red: 2 };
    for fighter in world.state.fighters.values_mut() {
      (fighter.kills, fighter.deaths, fighter.points) = (3, 2, 415);
    }
    world.restart();
    assert_eq!(world.started, [Start::Round], "{mode:?}");
    assert_eq!(tally(&world), [(kills, deaths, 415); 2], "{mode:?}");
    assert_eq!(world.state().team_points(), teams, "{mode:?}");
  }
}

/// A round won by a team and a round with no winner name no fighter.
#[test]
fn the_lines_of_a_team_and_of_no_winner_name_no_fighter() {
  let said = |line: Line| (line.subject(), line.verb(), line.object(), line.fallen());
  assert_eq!(said(Line::TeamWon(Team::Red)), (None, "won the round", None, None));
  assert_eq!(said(Line::Ended), (None, "The round ended", None, None));
  assert_eq!([Team::Blue, Team::Red].map(Team::name), ["Blue", "Red"]);
}

/// In [`Mode::TeamDeathMatch`] with the limit of 1 kill, the first kill by a fighter of the red
/// team gives it 10 points and ends the round at its step, as the reference gives.
#[test]
fn a_kill_by_a_red_fighter_wins_the_round_for_the_red_team() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::TeamDeathMatch);
  world.end_rounds_at(Limits { kills: 1, score: 10 });
  fighting(&mut world, ME, 3);
  fighting(&mut world, Id(2), 1);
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
/// away, each `(step, id)` of `falls` puts the fighter `id` out of the world through its bottom at
/// that step, and the fighter 1 makes each `(step, change)` of `changes` before that step.
struct Bout<'a> {
  mode: Mode,
  teams: &'a [Option<Team>],
  falls: &'a [(u32, u32)],
  changes: &'a [(u32, Change)],
  steps: u32,
}

/// A rise of a fighter that was down: its step, its id and its point.
type Rise = (u32, u32, [f64; 2]);

/// Says whether each rise stands at a spawn of the team that `teams` gives to its fighter, by the
/// order of the ids, else at one of the [`SPAWNS`].
fn spawned(rises: &[Rise], teams: [Option<Team>; 4]) -> bool {
  let at = |id: u32| teams[usize::try_from(id - 1).expect("an id from 1 to 4")];
  rises.iter().all(|&(_, id, point)| at(id).map_or(&SPAWNS[..], Team::spawns).contains(&point))
}

impl Bout<'_> {
  /// Plays the bout, and gives each step and the world after it to `seen`. Gives each line of the
  /// log as [`bout`] does, and each rise of a fighter that was down. A change moves no fighter
  /// and keeps its life and its counts, and a change of the mode keeps the pause. A world from a
  /// copy of the state at the middle of the bout gives the same steps and the same state.
  fn play(&self, mut seen: impl FnMut(u32, &World<Seeded>)) -> (Vec<Logged>, Vec<Rise>) {
    let mut world = World::new(FIRST, Seeded::new(1));
    world.play(self.mode);
    let places = [[820.0, 1750.0], [900.0, 1749.0], [4450.0, 1569.0], [4450.0, 1569.0]];
    for ((id, &team), place) in (1..).zip(self.teams).zip(places) {
      fighting(&mut world, Id(id), if id == 1 { 3 } else { 1 });
      placed(&mut world, Id(id), place).team = team;
    }
    let me = world.state.fighters.get_mut(&ME).expect("the fighter 1 stands");
    me.intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..me.intents };
    let play = |world: &mut World<Seeded>, step: u32| {
      for &(_, change) in self.changes.iter().filter(|&&(at, _)| at == step) {
        let (fighters, seconds) = (world.fighters().clone(), world.state().seconds_left());
        world.change(ME, change);
        let teamed = fighters.into_iter().map(|(id, one)| {
          let team = world.fighters()[&id].team;
          (id, Fighter { team, ..one })
        });
        assert_eq!(&teamed.collect::<BTreeMap<_, _>>(), world.fighters(), "step {step}");
        if let Change::Mode(_) = change {
          assert_eq!(world.state().seconds_left(), seconds, "step {step}");
        }
      }
      for &(_, id) in self.falls.iter().filter(|&&(at, _)| at == step) {
        world.state.fighters.get_mut(&Id(id)).expect("the fighter stands").y = 99_999.0;
      }
      foe_back(world);
      world.frame()
    };
    let (mut copy, mut logged, mut rises) = (None::<World<Seeded>>, Vec::new(), Vec::new());
    for step in 1..=self.steps {
      let down = down(&world);
      let started = play(&mut world, step);
      if let Some(copy) = &mut copy {
        assert_eq!(play(copy, step), started, "step {step}");
        assert_eq!(copy.state(), world.state(), "step {step}");
      } else if step == self.steps / 2 {
        copy = Some(World::from_state(FIRST, world.state().clone()));
      }
      let TeamPoints { blue, red } = world.state().team_points();
      for start in started {
        if let Start::Line(line) = start {
          logged.push(Logged { step, line, teams: [blue, red], tally: tally(&world) });
        }
      }
      for (id, fighter) in world.fighters() {
        if down.get(id) == Some(&true) && !fighter.downed() {
          rises.push((step, id.0, [fighter.x, fighter.y]));
        }
      }
      seen(step, &world);
    }
    assert!(copy.is_some());
    (logged, rises)
  }
}

/// A [`Bout`] with no change, which gives the step and the id of each rise.
fn last_standing(
  mode: Mode,
  teams: &[Option<Team>],
  falls: &[(u32, u32)],
  steps: u32,
) -> (Vec<Logged>, Vec<(u32, u32)>) {
  let (logged, rises) = Bout { mode, teams, falls, changes: &[], steps }.play(|_, _| {});
  (logged, rises.into_iter().map(|(step, id, _)| (step, id)).collect())
}

/// A line of the log at its step, with the points of the teams and the tally after that step.
fn row(step: u32, line: Line, teams: [u32; 2], tally: &[(u32, u32, i64)]) -> Logged {
  Logged { step, line, teams, tally: tally.to_vec() }
}

/// In each mode with no respawn, a fighter that falls out of the world at the step 1 stays down on
/// the pose of its death until its 100th step down, at the step 100, and then becomes a spectator
/// with its death, and a role that its player asks while it is down or a spectator takes nothing
/// then. The next round, which the end of the pause of a change of the map starts here, makes its
/// fighter rise in the role that he asked last, with the full life of that role and with the deaths
/// that the mode keeps: 1 in [`Mode::TeamDeathMatchNoRespawn`] and 0 in
/// [`Mode::LastManStanding`].
#[test]
fn a_fighter_that_dies_in_a_mode_with_no_respawn_becomes_a_spectator_until_the_next_round() {
  for (mode, deaths) in [(Mode::TeamDeathMatchNoRespawn, 1), (Mode::LastManStanding, 0)] {
    let mut world = World::new(FIRST, Seeded::new(1));
    world.play(mode);
    for id in 1..=4 {
      fighting(&mut world, Id(id), 1);
    }
    placed(&mut world, Id(4), [4450.0, 99_999.0]);
    world.frame();
    let fallen = world.state.fighters.get_mut(&Id(4)).expect("the fighter stands");
    assert_eq!((fallen.life, fallen.down_time), (0, 0), "{mode:?}");
    fallen.intents.role = 2;
    for _ in 2..100 {
      world.frame();
    }
    let down = &world.fighters()[&Id(4)];
    assert_eq!((down.life, down.down_time, down.pose), (0, 99, Pose::Die), "{mode:?}");
    world.frame();
    assert!(!world.fighters().contains_key(&Id(4)), "{mode:?}");
    let benched = &world.spectators()[&Id(4)];
    assert_eq!((benched.role(), benched.deaths, benched.score()), (2, 1, -5), "{mode:?}");
    for _ in 0..250 {
      world.frame();
    }
    world.change(ME, Change::Map(FIRST));
    for _ in 1..20 * FPS {
      world.frame();
    }
    assert!(world.spectators().contains_key(&Id(4)), "{mode:?}");
    world.frame();
    let risen = &world.fighters()[&Id(4)];
    let seen = (risen.life, risen.down_time, risen.role, risen.deaths);
    assert_eq!(seen, (150, 0, 2, deaths), "{mode:?}");
    assert!(world.spectators().is_empty(), "{mode:?}");
  }
}

/// In [`Mode::TeamDeathMatchNoRespawn`], the death after which the red team has no fighter alive
/// gives 1 point to the blue team and ends the round. The fighter that fell at the step 1 stays
/// down until the pause of that round ends at the step 1099, far past the 100 steps of a rise. The
/// two deaths of the step 400, in the pause, leave the blue team with nobody alive, but count for
/// no mode: they end no round and give no point to the red team. The new round makes each fighter
/// that stayed down rise, at the values that the reference gives.
#[test]
fn the_death_that_leaves_the_other_team_with_nobody_alive_wins_the_round() {
  let falls = [(1, 4), (300, 3), (400, 1), (400, 2)];
  let teams = [BLUE, BLUE, RED, RED];
  let (logged, rises) = last_standing(Mode::TeamDeathMatchNoRespawn, &teams, &falls, 1100);
  let one = [(0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 1, -50)];
  let two = [(0, 0, 0), (0, 0, 0), (0, 1, -50), (0, 1, -50)];
  let all = [(0, 1, -50); 4];
  let wanted = [
    row(1, Line::FellOffMap(Id(4)), [0, 0], &one),
    row(300, Line::FellOffMap(Id(3)), [1, 0], &two),
    row(300, Line::TeamWon(Team::Blue), [1, 0], &two),
    row(400, Line::FellOffMap(ME), [1, 0], &all),
    row(400, Line::FellOffMap(Id(2)), [1, 0], &all),
  ];
  assert_eq!(logged, wanted);
  assert_eq!(rises, [(1099, 1), (1099, 2), (1099, 3), (1099, 4)]);
}

/// The two deaths at the same step that leave the blue team with nobody alive, after the pause of
/// the round that the red team lost, give 1 point to the red team and end the round once.
#[test]
fn the_death_that_leaves_the_blue_team_with_nobody_alive_wins_the_round_for_the_red_team() {
  let falls = [(1, 4), (2, 3), (900, 1), (900, 2)];
  let teams = [BLUE, BLUE, RED, RED];
  let (logged, _) = last_standing(Mode::TeamDeathMatchNoRespawn, &teams, &falls, 900);
  let said: Vec<_> = logged.iter().map(|logged| (logged.step, logged.line, logged.teams)).collect();
  let wanted = [
    (1, Line::FellOffMap(Id(4)), [0, 0]),
    (2, Line::FellOffMap(Id(3)), [1, 0]),
    (2, Line::TeamWon(Team::Blue), [1, 0]),
    (900, Line::FellOffMap(ME), [1, 1]),
    (900, Line::FellOffMap(Id(2)), [1, 1]),
    (900, Line::TeamWon(Team::Red), [1, 1]),
  ];
  assert_eq!(said, wanted);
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
  let won = [(1, 0, 1100), (0, 1, -50), (0, 1, -50)];
  let wanted = [
    row(41, killed, [0, 0], &won),
    row(41, Line::FellOffMap(Id(3)), [0, 0], &won),
    row(41, Line::Won(ME), [0, 0], &won),
  ];
  assert_eq!(logged, wanted);
  assert_eq!(rises, []);
  let (logged, rises) = last_standing(Mode::LastManStanding, &none, &[(1, 4), (150, 3)], 560);
  let last = [(1, 0, 100), (0, 1, -50), (0, 1, -50), (0, 1, -50)];
  let wanted = [
    row(1, Line::FellOffMap(Id(4)), [0, 0], &[(0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 1, -50)]),
    row(41, killed, [0, 0], &[(1, 0, 100), (0, 1, -50), (0, 0, 0), (0, 1, -50)]),
    row(150, Line::FellOffMap(Id(3)), [0, 0], &last),
    row(150, Line::Won(ME), [0, 0], &last),
  ];
  assert_eq!(logged, wanted);
  assert_eq!(rises, [(549, 2), (549, 3), (549, 4)]);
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
  let tally = [(0, 1, 20), (0, 1, -50)];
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

/// The seconds left of the pause, the life and the steps down of each fighter, and the kills, the
/// deaths and the points of each fighter after a step.
#[derive(Debug, PartialEq)]
struct Paused {
  step: u32,
  seconds: u32,
  fighters: Vec<(u32, u32)>,
  tally: Vec<(u32, u32, i64)>,
}

/// In [`Mode::DeathMatch`] with the limit of 1 kill, the kill of the step 41 ends the round and
/// starts its pause of 20 seconds, whose seconds left the state gives, while the fighter 1 holds
/// the button of its lightnings: it strikes no more, the fighter 2 that it killed stays down, and
/// the fall of the fighter 3 at the step 300 counts a death for it and for no mode. The step 840,
/// the last of the pause, starts the new round: each fighter rises with its full life and with no
/// death counted, at the values that the reference gives. A world from a copy of the state at the
/// step 400 gives the same steps and the same state.
#[test]
fn a_round_won_pauses_20_seconds_and_the_next_round_starts_at_its_end() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.end_rounds_at(Limits { kills: 1, score: 10 });
  for (id, role) in [(1, 3), (2, 1), (3, 1)] {
    fighting(&mut world, Id(id), role);
  }
  let me = placed(&mut world, ME, [820.0, 1750.0]);
  me.intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..me.intents };
  placed(&mut world, Id(2), [900.0, 1749.0]);
  placed(&mut world, Id(3), [4450.0, 1569.0]);
  let play = |world: &mut World<Seeded>, step: u32| {
    if step == 300 {
      world.state.fighters.get_mut(&Id(3)).expect("the fighter 3 stands").y = 99_999.0;
    }
    world.frame()
  };
  let (mut copy, mut lines, mut hits, mut rounds, mut seen) =
    (None::<World<Seeded>>, Vec::new(), 0, Vec::new(), Vec::new());
  for step in 1..=840 {
    let started = play(&mut world, step);
    if let Some(copy) = &mut copy {
      assert_eq!(play(copy, step), started, "step {step}");
      assert_eq!(copy.state(), world.state(), "step {step}");
    } else if step == 400 {
      copy = Some(World::from_state(FIRST, world.state().clone()));
    }
    for start in started {
      match start {
        Start::Line(line) => lines.push((step, line)),
        Start::Effect(cue) if cue.hit() && step > 41 => hits += 1,
        Start::Round => rounds.push(step),
        _ => {}
      }
    }
    if [41, 42, 300, 839, 840].contains(&step) {
      let fighters = world.fighters().values().map(|one| (one.life, one.down_time)).collect();
      let seconds = world.state().seconds_left();
      seen.push(Paused { step, seconds, fighters, tally: tally(&world) });
    }
  }
  assert!(copy.is_some());
  let killed = Line::Killed { by: ME, of: Id(2) };
  assert_eq!(lines, [(41, killed), (41, Line::Won(ME)), (300, Line::FellOffMap(Id(3)))]);
  assert_eq!((hits, rounds), (0, vec![840]));
  let won = vec![(1, 0, 100), (0, 1, -50), (0, 0, 0)];
  let fell = vec![(1, 0, 100), (0, 1, -50), (0, 1, -50)];
  let paused = |step, seconds, fighters: [(u32, u32); 3], tally: &Vec<(u32, u32, i64)>| Paused {
    step,
    seconds,
    fighters: fighters.to_vec(),
    tally: tally.clone(),
  };
  let wanted = [
    paused(41, 20, [(100, 0), (0, 2), (100, 0)], &won),
    paused(42, 20, [(100, 0), (0, 2), (100, 0)], &won),
    paused(300, 14, [(100, 0), (0, 2), (0, 0)], &fell),
    paused(839, 1, [(100, 0), (0, 2), (0, 1)], &fell),
    paused(840, 0, [(100, 0), (100, 0), (100, 0)], &vec![(0, 0, 100), (0, 0, -50), (0, 0, -50)]),
  ];
  assert_eq!(seen, wanted);
  assert!(world.fighters().values().all(|one| SPAWNS.contains(&[one.x, one.y])));
}

/// In the pause at the end of a round, which the fall of the fighter 2 starts at the step 1 in
/// [`Mode::LastManStanding`], and in the pause that a change of the map starts at the step 1 in
/// [`Mode::DeathMatch`], the fighter 1 holds a key of a run, its special and its button, and asks
/// the role 2 and the key 3: it stays where it stands, starts nothing, and keeps its role and its
/// weapon. The pause of 10 or 20 seconds ends at the step 400 or 800, and the steps after take the
/// role that it asks and drop the key of the weapon that it asked in the pause, but its keys and
/// its button, which it held through the pause, start nothing until it lets them go and presses
/// them again.
#[test]
fn a_fighter_takes_no_action_in_the_pause() {
  for (mode, seconds) in [(Mode::LastManStanding, 10), (Mode::DeathMatch, 20)] {
    numb_through_the_pause(mode, seconds);
  }
}

/// Plays [`a_fighter_takes_no_action_in_the_pause`] in `mode`, whose pause lasts `seconds`: a win
/// in [`Mode::LastManStanding`], else a change of the map.
fn numb_through_the_pause(mode: Mode, seconds: u32) {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(mode);
  fighting(&mut world, ME, 1);
  fighting(&mut world, Id(2), 1);
  let line = if mode == Mode::LastManStanding {
    placed(&mut world, Id(2), [4450.0, 99_999.0]);
    Line::Won(ME)
  } else {
    world.change(ME, Change::Map(FIRST));
    Line::ChangedMap(ME)
  };
  assert_eq!(world.frame().last(), Some(&Start::Line(line)), "{mode:?}");
  assert_eq!(world.state().seconds_left(), seconds);
  let me = world.state.fighters.get_mut(&ME).expect("the fighter 1 stands");
  let mut keys = [false; 5];
  (keys[Key::Right as usize], keys[Key::Special as usize]) = (true, true);
  me.intents = Intents { keys, button: true, slot: 3, role: 2, ..me.intents };
  for step in 2..seconds * FPS {
    let started = world.frame();
    assert!(started.iter().all(|start| !matches!(start, Start::Effect(_))), "step {step}");
    let me = &world.fighters()[&ME];
    let held = (me.x, me.role, me.weapon, me.pressed);
    assert_eq!(held, (START[0], 1, 1, false), "step {step}");
  }
  assert_eq!(world.frame(), [Start::Round]);
  let (risen, seconds) = (world.fighters()[&ME].x, world.state().seconds_left());
  assert_eq!(seconds, 0);
  for _ in 0..20 {
    world.frame();
  }
  let me = &world.fighters()[&ME];
  assert_eq!((me.role, me.weapon, me.slot, me.pressed), (2, 4, 1, false));
  assert_eq!((me.held, me.x.to_bits()), ([false; 5], risen.to_bits()));
  let me = world.state.fighters.get_mut(&ME).expect("the fighter 1 stands");
  me.intents = Intents { keys: [false; 5], button: false, ..me.intents };
  world.frame();
  let me = world.state.fighters.get_mut(&ME).expect("the fighter 1 stands");
  me.intents = Intents { keys, button: true, ..me.intents };
  world.frame();
  let me = &world.fighters()[&ME];
  assert_eq!((me.pressed, me.held[Key::Right as usize]), (true, true));
  assert_ne!(me.x.to_bits(), risen.to_bits());
}

fn lines(started: Vec<Start>) -> impl Iterator<Item = Line> {
  started
    .into_iter()
    .filter_map(|start| if let Start::Line(line) = start { Some(line) } else { None })
}

/// In [`Mode::TeamDeathMatch`] with the limit of 1 kill, the red fighter 2 takes a pack of death,
/// and then the blue fighter 1 of the role 3 flies up, takes a pack of death in the air, rises and
/// flies out of the top of the world: each death logs its line, and none gives a point to a team
/// or ends the round.
#[test]
fn a_flight_out_of_the_top_and_a_pack_of_death_give_no_point_to_a_team() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::TeamDeathMatch);
  world.end_rounds_at(Limits { kills: 1, score: 10 });
  fighting(&mut world, ME, 3);
  fighting(&mut world, Id(2), 1);
  assert_eq!(teams(&world), [(1, BLUE), (2, RED)]);
  world.place(Placing::Air(PackKind::Doom));
  while world.packs().is_empty() {
    world.frame();
  }
  let pack = world.packs()[0];
  placed(&mut world, Id(2), [f64::from(pack.x), f64::from(pack.y) + 50.0]);
  let mut keys = [false; 5];
  keys[Key::Special as usize] = true;
  let me = world.state.fighters.get_mut(&ME).expect("the fighter 1 stands");
  me.intents = Intents { keys, aim: [START[0], -2000.0], ..me.intents };
  let mut logged = Vec::new();
  while !logged.contains(&Line::FlewTooNearTheSun(ME)) {
    assert!(logged.len() < 4 && world.state().seconds_left() == 0, "{logged:?}");
    logged.extend(lines(world.frame()));
  }
  assert_eq!(logged, [Line::Doomed(Id(2)), Line::Doomed(ME), Line::FlewTooNearTheSun(ME)]);
  assert_eq!(world.state().team_points(), TeamPoints::default());
  assert_eq!((world.fighters()[&ME].life, world.state().seconds_left()), (0, 0));
}

/// The fighter 1 of the role 3 strikes the fighter 2 with lightnings in `mode` under `limits`,
/// until its third kill, and `second` changes the world at its second kill. Gives each line of the
/// log, the seconds left of the pause and the points of the teams.
fn three_kills(
  mode: Mode,
  limits: Limits,
  second: impl FnOnce(&mut World<Seeded>),
) -> (Vec<Line>, u32, TeamPoints) {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(mode);
  world.end_rounds_at(limits);
  fighting(&mut world, ME, 3);
  fighting(&mut world, Id(2), 1);
  let me = placed(&mut world, ME, [820.0, 1750.0]);
  me.intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..me.intents };
  placed(&mut world, Id(2), [900.0, 1749.0]);
  let (mut logged, mut steps, mut second) = (Vec::new(), 0, Some(second));
  while world.fighters()[&ME].kills < 3 {
    steps += 1;
    assert!(steps < 2000, "{logged:?}");
    if world.fighters()[&ME].kills == 2
      && let Some(change) = second.take()
    {
      change(&mut world);
    }
    let foe = world.state.fighters.get_mut(&Id(2)).expect("the foe stands");
    if foe.safe != 0 {
      (foe.x, foe.y, foe.safe) = (900.0, 1749.0, 0);
    }
    logged.extend(lines(world.frame()));
  }
  (logged, world.state().seconds_left(), world.state().team_points())
}

/// In [`Mode::DeathMatch`], the kill that brings a fighter to the limit of kills, or past it, ends
/// the round. Under the limit of 5 kills, the fighter 1 makes three kills, and at its second kill
/// the limit stays, falls to 3, or falls to 1, which its kills passed already: the change ends
/// nothing, and the third kill ends the round and starts the pause under each lower limit. The
/// limit of score ends nothing there. A change from [`Mode::CaptureTheFlag`], which ends no round
/// at a kill, to [`Mode::DeathMatch`] keeps the limits of the world.
#[test]
fn deathmatch_ends_a_round_at_the_limit_of_kills_or_past_it() {
  let limits = |kills| Limits { kills, score: 10 };
  let lowered = |kills| move |world: &mut World<Seeded>| world.end_rounds_at(limits(kills));
  let (killed, none) = (Line::Killed { by: ME, of: Id(2) }, TeamPoints::default());
  let won = vec![killed, killed, killed, Line::Won(ME)];
  assert_eq!(three_kills(Mode::DeathMatch, limits(5), |_| ()), (vec![killed; 3], 0, none));
  assert_eq!(three_kills(Mode::DeathMatch, limits(5), lowered(3)), (won.clone(), 20, none));
  assert_eq!(three_kills(Mode::DeathMatch, limits(5), lowered(1)), (won, 20, none));
  let to_deathmatch = |world: &mut World<Seeded>| world.change(ME, Change::Mode(Mode::DeathMatch));
  let changed = vec![killed, killed, Line::ChangedMode(ME), killed, Line::Won(ME)];
  assert_eq!(three_kills(Mode::CaptureTheFlag, limits(3), to_deathmatch), (changed, 20, none));
  assert_eq!(world_limits(limits(3)), Some(limits(3)));
}

/// The limits of a world under `limits` after a change of the mode and of the map.
fn world_limits(limits: Limits) -> Option<Limits> {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.end_rounds_at(limits);
  world.change(ME, Change::Mode(Mode::TeamDeathMatch));
  world.change(ME, Change::Map(FIRST));
  world.state().limits()
}

/// In [`Mode::TeamDeathMatch`], each kill gives 10 points to the blue team of the fighter 1, and
/// the kill that brings the team to the limit of score, or past it, ends the round, while the
/// limit of 1 kill of a fighter ends nothing. Under the limit of 100 points, at the second kill the
/// limit stays, falls to 30, or falls to 20, which the team holds already: the change ends nothing,
/// and the third kill, at 30 points, ends the round and starts the pause under each lower limit.
#[test]
fn team_deathmatch_ends_a_round_at_the_limit_of_score_or_past_it() {
  let limits = |score| Limits { kills: 1, score };
  let lowered = |score| move |world: &mut World<Seeded>| world.end_rounds_at(limits(score));
  let (killed, thirty) = (Line::Killed { by: ME, of: Id(2) }, TeamPoints { blue: 30, red: 0 });
  let won = vec![killed, killed, killed, Line::TeamWon(Team::Blue)];
  let mode = Mode::TeamDeathMatch;
  assert_eq!(three_kills(mode, limits(100), |_| ()), (vec![killed; 3], 0, thirty));
  assert_eq!(three_kills(mode, limits(100), lowered(30)), (won.clone(), 20, thirty));
  assert_eq!(three_kills(mode, limits(100), lowered(20)), (won, 20, thirty));
}

/// In [`Mode::TeamDeathMatchNoRespawn`], [`Mode::CaptureTheFlag`] and [`Mode::LastManStanding`],
/// under the limits of 1 kill and of 10 points, the kill of the red fighter 2 by the blue fighter
/// 1, while two fighters of each team stay alive, ends no round and gives no point to a team: the
/// step starts its line and the level of the first kill of the round alone.
#[test]
fn no_limit_ends_a_round_in_the_other_modes() {
  for mode in [Mode::TeamDeathMatchNoRespawn, Mode::CaptureTheFlag, Mode::LastManStanding] {
    let mut world = World::new(FIRST, Seeded::new(1));
    world.play(mode);
    world.end_rounds_at(Limits { kills: 1, score: 10 });
    for id in 1..=5 {
      fighting(&mut world, Id(id), 1);
    }
    world.state.fighters.get_mut(&Id(2)).expect("the fighter 2 stands").life = 0;
    world.started = vec![Start::Line(Line::Killed { by: ME, of: Id(2) })];
    world.score();
    let first = Start::Streak { by: ME, level: Level::First };
    assert_eq!(world.started, [Start::Line(Line::Killed { by: ME, of: Id(2) }), first], "{mode:?}");
    assert_eq!(world.fighters()[&ME].kills, 1, "{mode:?}");
    assert_eq!(world.state().seconds_left(), 0, "{mode:?}");
    assert_eq!(world.state().team_points(), TeamPoints::default(), "{mode:?}");
  }
}

/// In [`Mode::DeathMatch`] under the limit of 1 kill, the first kill of the fighter 1 ends the
/// round, and the limit rises to 2 kills during the pause: a kill of the pause ends nothing, and
/// in the next round the first kill ends nothing, while the second ends the round.
#[test]
fn a_limit_that_changes_during_the_pause_holds_for_the_next_round() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.end_rounds_at(Limits { kills: 1, score: 10 });
  fighting(&mut world, ME, 1);
  fighting(&mut world, Id(2), 1);
  let kill = |world: &mut World<Seeded>| {
    world.state.fighters.get_mut(&Id(2)).expect("the fighter 2 stands").life = 0;
    world.started = vec![Start::Line(Line::Killed { by: ME, of: Id(2) })];
    world.score();
    world.started.iter().skip(1).find(|start| matches!(start, Start::Line(_))).copied()
  };
  assert_eq!(kill(&mut world), Some(Start::Line(Line::Won(ME))));
  world.end_rounds_at(Limits { kills: 2, score: 10 });
  assert_eq!(kill(&mut world), None);
  world.restart();
  assert_eq!(kill(&mut world), None);
  assert_eq!(kill(&mut world), Some(Start::Line(Line::Won(ME))));
}

/// In [`Mode::TeamDeathMatch`] with the limit of 1 kill, the lightning of the blue fighter 1 kills
/// the two red fighters that stand at the same point at the same step: the first kill gives 10
/// points to the blue team and wins the round, and the second counts for its killer and for its
/// victim, but for no mode, as the reference gives.
#[test]
fn a_kill_after_the_win_of_its_step_counts_for_no_mode() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::TeamDeathMatch);
  world.end_rounds_at(Limits { kills: 1, score: 10 });
  for (id, role, team) in [(1, 3, BLUE), (2, 1, RED), (3, 1, RED)] {
    fighting(&mut world, Id(id), role);
    world.state.fighters.get_mut(&Id(id)).expect("the fighter stands").team = team;
  }
  let me = placed(&mut world, ME, [820.0, 1750.0]);
  me.intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..me.intents };
  placed(&mut world, Id(2), [900.0, 1749.0]);
  placed(&mut world, Id(3), [900.0, 1749.0]);
  let mut logged = Vec::new();
  for step in 1..=60 {
    let started = world.frame();
    let TeamPoints { blue, red } = world.state().team_points();
    for start in started {
      if let Start::Line(line) = start {
        logged.push(row(step, line, [blue, red], &tally(&world)));
      }
    }
  }
  let both = [(2, 0, 200), (0, 1, -50), (0, 1, -50)];
  let wanted = [
    row(41, Line::Killed { by: ME, of: Id(2) }, [10, 0], &both),
    row(41, Line::Killed { by: ME, of: Id(3) }, [10, 0], &both),
    row(41, Line::TeamWon(Team::Blue), [10, 0], &both),
  ];
  assert_eq!(logged, wanted);
}

/// The modes in the order of their codes.
const MODES: [Mode; 5] = [
  Mode::DeathMatch,
  Mode::TeamDeathMatch,
  Mode::TeamDeathMatchNoRespawn,
  Mode::CaptureTheFlag,
  Mode::LastManStanding,
];

/// The teams of the four fighters of a bout in `mode`: blue, red, blue and red in a mode of teams.
fn sides(mode: Mode) -> [Option<Team>; 4] {
  if mode.teams() { [BLUE, RED, BLUE, RED] } else { [None; 4] }
}

/// The teams of the four fighters after a change to `mode`: the first half red and the rest blue
/// in a mode of teams.
fn new_teams(mode: Mode) -> [Option<Team>; 4] {
  if mode.teams() { [RED, RED, BLUE, BLUE] } else { [None; 4] }
}

/// After a step, the seconds left of the pause, the points of the teams, the team, the life and
/// the steps down of each fighter, and its point when it stands.
#[derive(Debug, PartialEq)]
struct Split {
  step: u32,
  seconds: u32,
  teams: [u32; 2],
  fighters: Vec<(Option<Team>, u32, u32)>,
}

fn split(step: u32, world: &World<Seeded>) -> Split {
  let TeamPoints { blue, red } = world.state().team_points();
  let fighters = world.fighters().values().map(|one| (one.team, one.life, one.down_time));
  Split {
    step,
    seconds: world.state().seconds_left(),
    teams: [blue, red],
    fighters: fighters.collect(),
  }
}

/// In each mode, the fighter 1 kills the fighter 2 at the step 41, after the fall of the fighter 4
/// at the step 1, which wins the round for the blue team in [`Mode::TeamDeathMatchNoRespawn`], and
/// changes the map at the step 60, also during the pause of that win. The change moves no fighter
/// and keeps the counts, the fighters split again in teams, the first half red, and the points of
/// the teams go back to 0, and a pause of 20 seconds with no winner starts, in each mode. At its
/// last step, the step 859, the next round starts as after a win: each fighter rises at a spawn
/// of its team, and the kills and the deaths go back to 0 in [`Mode::DeathMatch`] and
/// [`Mode::LastManStanding`] alone, at the steps and the values that the reference gives. The
/// reference draws its chance also for what only shows, so the spawn that each fighter takes is
/// not one of its values.
#[test]
fn a_change_of_the_map_pauses_20_seconds_with_no_winner_and_the_next_round_starts_at_its_end() {
  for mode in MODES {
    let teams = sides(mode);
    let changes = [(60, Change::Map(FIRST))];
    let bout = Bout { mode, teams: &teams, falls: &[(1, 4)], changes: &changes, steps: 900 };
    let (mut seen, mut rounds) = (Vec::new(), Vec::new());
    let (logged, rises) = bout.play(|step, world| {
      if [60, 858].contains(&step) {
        seen.push(split(step, world));
      }
      if step == 859 {
        let risen = world.fighters().iter().map(|(id, one)| (859, id.0, [one.x, one.y]));
        rounds.push((spawned(&risen.collect::<Vec<_>>(), new_teams(mode)), tally(world)));
      }
    });
    let won = mode == Mode::TeamDeathMatchNoRespawn;
    let mut lines = vec![(1, Line::FellOffMap(Id(4))), (41, Line::Killed { by: ME, of: Id(2) })];
    lines.extend(won.then_some((41, Line::TeamWon(Team::Blue))));
    lines.push((60, Line::ChangedMap(ME)));
    let said: Vec<_> = logged.iter().map(|logged| (logged.step, logged.line)).collect();
    assert_eq!(said, lines, "{mode:?}");
    let new = new_teams(mode);
    let down = if won { [2, 41] } else { [20, 59] };
    let fighters =
      vec![(new[0], 100, 0), (new[1], 0, down[0]), (new[2], 100, 0), (new[3], 0, down[1])];
    let paused = |step, seconds| Split { step, seconds, teams: [0, 0], fighters: fighters.clone() };
    assert_eq!(seen, [paused(60, 20), paused(858, 1)], "{mode:?}");
    let tally = if matches!(mode, Mode::DeathMatch | Mode::LastManStanding) {
      vec![(0, 0, 100), (0, 0, -50), (0, 0, 0), (0, 0, -50)]
    } else {
      vec![(1, 0, 100), (0, 1, -50), (0, 0, 0), (0, 1, -50)]
    };
    assert_eq!(rounds, [(true, tally)], "{mode:?}");
    let came: Vec<_> = rises.iter().map(|&(step, id, _)| (step, id)).collect();
    assert_eq!(came, [(859, 2), (859, 4)], "{mode:?}");
  }
}

/// In each mode, the fighter 1 kills the fighter 2 at the step 41, after the fall of the fighter 4
/// at the step 1, and changes the mode at the step 60 to each mode. The change starts no round:
/// it moves no fighter and keeps the counts and a pause that plays, as after the win of the blue
/// team in [`Mode::TeamDeathMatchNoRespawn`], the fighters split again in teams, the first half
/// red, and the points of the teams go back to 0. Each fighter then plays the rule of a rise of
/// the new mode, and rises at a spawn of its new team: the fighter 4, red before and blue after,
/// rises at a blue spawn, and the fighter 1, now red as the fighter 2, kills it no more, at the
/// steps that the reference gives.
#[test]
fn a_change_of_the_mode_starts_no_round_and_splits_the_teams_again() {
  for from in MODES {
    for to in MODES {
      let teams = sides(from);
      let changes = [(60, Change::Mode(to))];
      let bout =
        Bout { mode: from, teams: &teams, falls: &[(1, 4)], changes: &changes, steps: 900 };
      let mut seen = Vec::new();
      let (logged, rises) = bout.play(|step, world| {
        if step == 60 {
          seen.push(split(step, world));
        }
      });
      let won = from == Mode::TeamDeathMatchNoRespawn;
      let killed = Line::Killed { by: ME, of: Id(2) };
      let mut lines = vec![(1, Line::FellOffMap(Id(4))), (41, killed)];
      lines.extend(won.then_some((41, Line::TeamWon(Team::Blue))));
      lines.push((60, Line::ChangedMode(ME)));
      if to == Mode::DeathMatch && !won {
        lines.extend([237, 433, 633, 829].map(|step| (step, killed)));
      }
      let said: Vec<_> = logged.iter().map(|logged| (logged.step, logged.line)).collect();
      assert_eq!(said, lines, "{from:?} to {to:?}");
      let new = new_teams(to);
      let down = if won { [2, 41] } else { [21, 60] };
      let fighters =
        vec![(new[0], 100, 0), (new[1], 0, down[0]), (new[2], 100, 0), (new[3], 0, down[1])];
      let seconds = if won { 20 } else { 0 };
      assert_eq!(
        seen,
        [Split { step: 60, seconds, teams: [0, 0], fighters }],
        "{from:?} to {to:?}"
      );
      let wanted: &[(u32, u32)] = match (won, to) {
        (false, Mode::DeathMatch) => &[(101, 4), (140, 2), (336, 2), (532, 2), (732, 2)],
        (false, Mode::TeamDeathMatch | Mode::CaptureTheFlag) => &[(101, 4), (140, 2)],
        (false, Mode::TeamDeathMatchNoRespawn | Mode::LastManStanding) => &[],
        (true, _) => &[(840, 2), (840, 4)],
      };
      let came: Vec<_> = rises.iter().map(|&(step, id, _)| (step, id)).collect();
      assert_eq!(came, wanted, "{from:?} to {to:?}");
      assert!(spawned(&rises, new), "{from:?} to {to:?}: {rises:?}");
    }
  }
}
