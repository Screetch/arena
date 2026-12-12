//! The spectators of a world: their entry, their first role, and what they change in a round.

use super::super::tests::fighting;
use super::super::{
  Change, Id, Intents, Limits, Line, Mode, Placing, SPAWNS, Seeded, Start, Team, World,
};
use crate::clip::FPS;
use crate::map::FIRST;

const WATCHER: Id = Id(9);

fn asking(role: u8) -> Intents {
  Intents { keys: [false; 5], aim: [0.0; 2], button: false, slot: 1, role, team: None }
}

/// A world in `mode` with the fighters `fighters`, each of the role 1, then the spectator
/// [`WATCHER`].
fn world(mode: Mode, fighters: u32) -> World<Seeded> {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(mode);
  for id in 1..=fighters {
    fighting(&mut world, Id(id), 1);
  }
  assert!(world.add(WATCHER));
  world
}

/// Puts the fighter `id` out of the world through its bottom, while it is a fighter.
fn fall(world: &mut World<Seeded>, id: u32) {
  if let Some(fighter) = world.state.fighters.get_mut(&Id(id)) {
    fighter.y = 99_999.0;
  }
}

/// Plays steps until the step that starts a new round, and gives the count of steps and whether
/// the spectator stood at each step before it.
fn to_the_next_round(world: &mut World<Seeded>) -> (u32, bool) {
  let (mut steps, mut stood) = (0, true);
  loop {
    steps += 1;
    if world.frame().contains(&Start::Round) {
      return (steps, stood);
    }
    stood &= world.spectators().contains_key(&WATCHER) && !world.fighters().contains_key(&WATCHER);
  }
}

/// A player that enters is a spectator, with no fighter, no team and nothing counted, and an id
/// that a player holds adds nothing. While he asks no role, or a role over 3, the steps leave him
/// a spectator. At the step after he asks the role 2, his fighter
/// enters in that role with its first weapon, its full life, the protection and the energy of a
/// rise and no death counted, at a spawn of the team with fewer fighters, from which it falls in
/// that step, and the spectator ends.
#[test]
#[expect(clippy::float_cmp, reason = "a fighter that rises stands at the x of its spawn exactly")]
fn a_player_enters_as_a_spectator_and_his_first_role_enters_at_once() {
  let mut world = world(Mode::TeamDeathMatch, 3);
  assert!(!world.add(WATCHER));
  let watcher = &world.spectators()[&WATCHER];
  assert_eq!((watcher.role(), watcher.kills, watcher.deaths, watcher.score()), (0, 0, 0, 0));
  assert!(!world.fighters().contains_key(&WATCHER));
  for _ in 0..49 {
    world.frame();
  }
  assert!(world.intend(WATCHER, asking(4)) && world.spectators().contains_key(&WATCHER));
  world.frame();
  assert_eq!(world.spectators()[&WATCHER].role(), 0);
  assert!(world.intend(WATCHER, asking(2)));
  assert_eq!(world.spectators()[&WATCHER].role(), 2);
  world.frame();
  assert!(world.spectators().is_empty());
  let fighter = &world.fighters()[&WATCHER];
  let seen = (fighter.role, fighter.weapon, fighter.life, fighter.safe, fighter.energy);
  assert_eq!(seen, (2, 4, 150, 10, 99.0));
  assert_eq!((fighter.team, fighter.deaths, fighter.points), (Some(Team::Red), 0, 0));
  assert!(Team::Red.spawns().iter().any(|&[x, _]| x == fighter.x), "{fighter:?}");
}

/// In [`Mode::LastManStanding`] and [`Mode::TeamDeathMatchNoRespawn`], a spectator that asks a
/// role while the fighters still fight for the round stays a spectator through the round and the
/// pause at its end, and his fighter enters at the step that starts the next round. With fewer
/// fighters than a death needs to end the round, as one alone in [`Mode::LastManStanding`] or no
/// fighter of the red team in [`Mode::TeamDeathMatchNoRespawn`], no round plays, and he enters
/// at once.
#[test]
fn a_spectator_waits_for_the_next_round_in_a_mode_with_no_respawn() {
  for (mode, teams, ended) in [
    (Mode::LastManStanding, None, Line::Won(Id(1))),
    (Mode::TeamDeathMatchNoRespawn, Some(Team::Red), Line::TeamWon(Team::Blue)),
  ] {
    let mut world = world(mode, 3);
    assert!(world.intend(WATCHER, asking(3)));
    world.frame();
    assert!(world.spectators().contains_key(&WATCHER), "{mode:?}");
    fall(&mut world, 2);
    if mode == Mode::LastManStanding {
      fall(&mut world, 3);
    }
    let lines: Vec<Start> = world.frame();
    assert_eq!(lines.last(), Some(&Start::Line(ended)), "{mode:?}");
    assert_eq!(to_the_next_round(&mut world), (mode.pause() * FPS - 1, true), "{mode:?}");
    let fighter = &world.fighters()[&WATCHER];
    assert_eq!((fighter.role, fighter.life, fighter.team), (3, 100, teams), "{mode:?}");
  }
  for mut world in [world(Mode::LastManStanding, 1), world(Mode::TeamDeathMatchNoRespawn, 1)] {
    assert!(world.intend(WATCHER, asking(1)));
    world.frame();
    assert!(world.spectators().is_empty() && world.fighters()[&WATCHER].life == 100);
  }
}

/// In [`Mode::DeathMatch`], a spectator that asks a role during the pause that a change of the
/// map starts stays a spectator until the step that starts the next round, where his fighter
/// enters with the others.
#[test]
fn a_spectator_waits_for_the_next_round_during_the_pause() {
  let mut world = world(Mode::DeathMatch, 2);
  world.change(Id(1), Change::Map(FIRST));
  world.frame();
  assert!(world.intend(WATCHER, asking(1)));
  assert_eq!(to_the_next_round(&mut world), (20 * FPS - 1, true));
  let fighter = &world.fighters()[&WATCHER];
  assert_eq!((fighter.role, fighter.life, fighter.team), (1, 100, None));
  assert!(SPAWNS.contains(&[fighter.x, fighter.y]));
}

/// A spectator changes nothing of a world: a bout of 600 steps in each mode, with the packs on the
/// spots, the falls and the deaths that end its rounds, gives the same fighters, shots, packs,
/// lines and team points with a spectator as with none, so he takes no hit and no pack, draws no
/// chance, and counts in no end of a round. He counts nothing.
#[test]
fn a_spectator_takes_no_hit_and_no_pack_and_counts_in_no_end_of_a_round() {
  for mode in [
    Mode::DeathMatch,
    Mode::TeamDeathMatch,
    Mode::TeamDeathMatchNoRespawn,
    Mode::CaptureTheFlag,
    Mode::LastManStanding,
  ] {
    let bout = |watched: bool| {
      let mut world = World::new(FIRST, Seeded::new(1));
      world.play(mode);
      world.place(Placing::Spots);
      world.end_rounds_at(Limits { kills: 1, score: 10 });
      for id in 1..=3 {
        fighting(&mut world, Id(id), id.try_into().expect("a role"));
      }
      assert!(!watched || world.add(WATCHER));
      let fighter = world.state.fighters.get_mut(&Id(3)).expect("the fighter stands");
      (fighter.x, fighter.y) = (900.0, 1749.0);
      fighter.intents = Intents { slot: 2, button: true, aim: [200.0, 1700.0], ..fighter.intents };
      let mut lines = Vec::new();
      for step in 1..=600 {
        if step % 200 == 1 {
          fall(&mut world, 2);
        }
        lines.extend(world.frame().into_iter().filter(|start| matches!(start, Start::Line(_))));
      }
      let state = world.state();
      (
        state.fighters.clone(),
        state.shots.clone(),
        world.packs().to_vec(),
        lines,
        state.team_points,
      )
    };
    let (with, without) = (bout(true), bout(false));
    assert!(!with.3.is_empty(), "{mode:?}");
    assert_eq!(with, without, "{mode:?}");
  }
}

#[test]
fn a_spectator_who_leaves_takes_his_place_out_of_the_world() {
  let mut world = world(Mode::DeathMatch, 1);
  assert!(world.remove(WATCHER) && !world.remove(WATCHER) && world.spectators().is_empty());
  assert!(!world.intend(WATCHER, asking(1)));
}

/// In each mode with no respawn, a fighter whose player asks no role, as the role 0, the card of
/// the spectator, becomes a spectator after its death with its kill, its death and its points,
/// and stays one at the next round, which the fall of the fighter 2 starts, alone of the red team
/// in [`Mode::TeamDeathMatchNoRespawn`]. That round sets his kills and his deaths to 0 in
/// [`Mode::LastManStanding`], as for a fighter, and keeps them in
/// [`Mode::TeamDeathMatchNoRespawn`], and keeps his points in both.
#[test]
fn a_spectator_who_asks_no_role_stays_one_and_the_new_round_counts_his_kills_again() {
  let modes = [(Mode::LastManStanding, (0, 0)), (Mode::TeamDeathMatchNoRespawn, (1, 1))];
  for (mode, counted) in modes {
    let mut world = world(mode, 3);
    assert!(world.remove(WATCHER));
    let killer = world.state.fighters.get_mut(&Id(1)).expect("the fighter stands");
    (killer.kills, killer.intents.role) = (1, 0);
    let (role, team) = (killer.role, killer.team);
    assert_eq!(team.is_some(), mode.teams(), "{mode:?}");
    fall(&mut world, 1);
    for _ in 0..100 {
      world.frame();
    }
    let benched = &world.spectators()[&Id(1)];
    let seen = (benched.role(), benched.kills, benched.deaths, benched.points);
    assert_eq!(seen, (0, 1, 1, -50), "{mode:?}");
    assert_eq!((benched.benched(), benched.team()), (Some(role), team), "{mode:?}");
    fall(&mut world, 2);
    to_the_next_round(&mut world);
    assert!(!world.fighters().contains_key(&Id(1)), "{mode:?}");
    let watcher = &world.spectators()[&Id(1)];
    assert_eq!((watcher.kills, watcher.deaths, watcher.points), (counted.0, counted.1, -50));
    assert_eq!(watcher.benched(), None, "{mode:?}");
  }
}

/// In [`Mode::TeamDeathMatch`], a spectator would rise in the red team, which has fewer fighters.
/// He asks the blue team and stays a spectator, then asks the role 2: his fighter enters in the
/// blue team. In [`Mode::DeathMatch`], the same asks give a fighter with no team. An id that the
/// world does not hold rises in no team.
#[test]
fn a_spectator_who_asks_a_team_and_a_role_enters_in_that_team() {
  for (mode, team, x) in
    [(Mode::TeamDeathMatch, Some(Team::Blue), 1140.0), (Mode::DeathMatch, None, 3250.0)]
  {
    let mut world = world(mode, 3);
    let joined = mode.teams().then_some(Team::Red);
    assert_eq!((world.rising(WATCHER), world.rising(Id(99))), (joined, None), "{mode:?}");
    assert!(world.intend(WATCHER, Intents { team: Some(Team::Blue), ..asking(0) }));
    assert_eq!(world.rising(WATCHER), team, "{mode:?}");
    world.frame();
    assert!(world.spectators().contains_key(&WATCHER), "{mode:?}");
    assert!(world.intend(WATCHER, asking(2)));
    world.frame();
    let fighter = &world.fighters()[&WATCHER];
    assert_eq!((fighter.role, fighter.team, fighter.x), (2, team, x), "{mode:?}");
  }
}

/// In [`Mode::TeamDeathMatchNoRespawn`], the player of the blue fighter 1 asks the red team, and
/// his fighter falls: it stays benched in the blue team until the next round, which the fall of
/// the fighter 3, the last of the blue team, starts. At that round, his fighter rises in the red
/// team.
#[test]
fn a_benched_player_rises_at_the_next_round_in_the_team_that_he_asked() {
  let mut world = world(Mode::TeamDeathMatchNoRespawn, 3);
  assert!(world.remove(WATCHER));
  let intents = world.fighters()[&Id(1)].intents();
  assert!(world.intend(Id(1), Intents { team: Some(Team::Red), ..intents }));
  fall(&mut world, 1);
  for _ in 0..100 {
    world.frame();
  }
  let benched = &world.spectators()[&Id(1)];
  assert_eq!((benched.benched(), benched.team()), (Some(1), Some(Team::Blue)));
  fall(&mut world, 3);
  to_the_next_round(&mut world);
  let fighter = &world.fighters()[&Id(1)];
  assert_eq!((fighter.team, fighter.x), (Some(Team::Red), 3400.0));
}

/// A change of the mode takes away the role and the team of a fighter that a mode with no respawn
/// benched: his row of the board shows him as a spectator from then on.
#[test]
fn a_change_of_the_mode_benches_nobody() {
  let mut world = world(Mode::TeamDeathMatchNoRespawn, 3);
  fall(&mut world, 1);
  for _ in 0..100 {
    world.frame();
  }
  assert!(world.spectators()[&Id(1)].benched().is_some());
  world.change(Id(1), Change::Mode(Mode::TeamDeathMatchNoRespawn));
  let watcher = &world.spectators()[&Id(1)];
  assert_eq!((watcher.benched(), watcher.team()), (None, None));
}

/// A spectator who asks a role while the fighters of [`Mode::LastManStanding`] fight for the round
/// waits through a change of the mode and through a change of the map, since neither starts a
/// round. After the change to [`Mode::TeamDeathMatchNoRespawn`], the fighter 1, alone of the red
/// team, falls and the blue team wins: his fighter enters at the start of the next round, in the
/// red team, which has fewer fighters. After the change of the map, his fighter enters at the end
/// of its pause of 20 seconds. After a change to [`Mode::DeathMatch`], whose rounds hold no
/// spectator, his fighter enters at the next step.
#[test]
fn a_spectator_waits_through_a_change_of_the_mode_and_of_the_map() {
  let asked = || {
    let mut world = world(Mode::LastManStanding, 3);
    assert!(world.intend(WATCHER, asking(3)));
    world.frame();
    assert!(world.spectators().contains_key(&WATCHER));
    world
  };
  let mut world = asked();
  world.change(Id(1), Change::Mode(Mode::TeamDeathMatchNoRespawn));
  for _ in 0..50 {
    world.frame();
  }
  assert!(world.spectators().contains_key(&WATCHER));
  fall(&mut world, 1);
  let lines: Vec<Start> = world.frame();
  assert_eq!(lines.last(), Some(&Start::Line(Line::TeamWon(Team::Blue))));
  assert_eq!(to_the_next_round(&mut world), (20 * FPS - 1, true));
  let fighter = &world.fighters()[&WATCHER];
  assert_eq!((fighter.role, fighter.life, fighter.team), (3, 100, Some(Team::Red)));
  let mut world = asked();
  world.change(Id(1), Change::Map(FIRST));
  assert_eq!(to_the_next_round(&mut world), (20 * FPS, true));
  let fighter = &world.fighters()[&WATCHER];
  assert_eq!((fighter.role, fighter.life, fighter.team), (3, 100, None));
  let mut world = asked();
  world.change(Id(1), Change::Mode(Mode::DeathMatch));
  world.frame();
  assert!(world.spectators().is_empty() && world.fighters()[&WATCHER].life == 100);
}

/// In [`Mode::DeathMatch`], a fighter whose player asks the role 0, the card of the spectator,
/// plays on in its role while it stands, then becomes a spectator with its death and its points in
/// place of its rise, once it was down for the steps of a rise, and stays one. A fighter whose
/// player asks it at the last step before its rise becomes one in place of that rise too.
#[test]
fn a_fighter_that_asks_the_spectator_becomes_one_in_place_of_its_next_rise() {
  let mut world = world(Mode::DeathMatch, 2);
  assert!(world.intend(Id(1), asking(0)));
  for _ in 0..50 {
    world.frame();
  }
  let fighter = &world.fighters()[&Id(1)];
  assert_eq!((fighter.role, fighter.life), (1, 100));
  fall(&mut world, 1);
  for _ in 0..99 {
    world.frame();
  }
  assert_eq!(world.fighters()[&Id(1)].down_time, 99);
  world.frame();
  assert!(!world.fighters().contains_key(&Id(1)));
  let benched = &world.spectators()[&Id(1)];
  assert_eq!((benched.role(), benched.kills, benched.deaths, benched.points), (0, 0, 1, -50));
  assert_eq!(benched.benched(), None);
  for _ in 0..200 {
    world.frame();
  }
  assert!(!world.fighters().contains_key(&Id(1)) && world.spectators().contains_key(&Id(1)));
  fall(&mut world, 2);
  for _ in 0..100 {
    world.frame();
  }
  assert_eq!(world.fighters()[&Id(2)].down_time, 100);
  assert!(world.intend(Id(2), asking(0)));
  world.frame();
  assert!(world.fighters().is_empty() && world.spectators()[&Id(2)].deaths == 1);
}

/// Through a round and the pause at its end, each fighter keeps its role, whatever role its player
/// asks. At the step that starts the next round, the fighter whose player asked the role 0 becomes
/// a spectator with its counts in place of its rise, and the one whose player asked another role
/// rises in that role, with its full life and its first weapon.
#[test]
fn a_new_round_raises_each_fighter_in_the_role_that_its_player_asked_last() {
  let mut world = world(Mode::DeathMatch, 2);
  assert!(world.intend(Id(1), asking(0)) && world.intend(Id(2), asking(3)));
  world.change(Id(1), Change::Map(FIRST));
  for _ in 0..10 {
    world.frame();
  }
  let roles: Vec<(Id, u8)> = world.fighters().iter().map(|(&id, one)| (id, one.role)).collect();
  assert_eq!(roles, [(Id(1), 1), (Id(2), 1)]);
  to_the_next_round(&mut world);
  let roles: Vec<(Id, u8, u32, u8)> =
    world.fighters().iter().map(|(&id, one)| (id, one.role, one.life, one.weapon)).collect();
  assert_eq!(roles, [(Id(2), 3, 100, 7)]);
  let ids: Vec<Id> = world.spectators().keys().copied().collect();
  assert_eq!(ids, [Id(1), WATCHER]);
  assert_eq!(world.spectators()[&Id(1)].role(), 0);
}
