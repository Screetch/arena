use std::collections::BTreeMap;

use arena_protocol::{MapId, STATE_EVERY, Server, Settings, Shared, State, Steps};
use arena_sim::map::FIRST;
use arena_sim::moves::{Id, Intents, Placing, Seeded, Team, World};

use super::{Room, SEED};
use crate::hall::Do;

fn room() -> Room {
  Room::new(Settings::new("Quiet Harbor".to_owned()), Placing::Spots)
}

fn steps(sequence: u32, intents: [Intents; 3]) -> Steps {
  Steps { sequence, intents }
}

/// The intents that aim at the x `x`, so that each one differs.
fn aiming(x: f64) -> Intents {
  Intents { keys: [false; 5], aim: [x, 1000.0], button: false, slot: 1, role: 1, team: None }
}

/// The sequence that the world applied for the player `id`, and the sequences that wait.
fn queue(room: &Room, id: Id) -> (u32, Vec<u32>) {
  let player = room.players.iter().find(|player| player.id == id).expect("a player of the room");
  let queue = &player.queue;
  (queue.applied, queue.waiting.iter().map(|&(sequence, _)| sequence).collect())
}

fn intents(room: &Room, id: Id) -> Intents {
  room.world.fighters()[&id].intents()
}

/// The states that the room sends after `steps` steps.
fn ticked(room: &mut Room, steps: u32) -> Vec<Do> {
  let mut done = Vec::new();
  room.tick(steps, &mut done);
  done
}

/// Each player enters the room as a spectator, and the world of the room plays as a world with the
/// same spectators.
#[test]
fn each_player_of_the_room_gets_its_state_after_each_state_every_steps_in_the_order_of_entry() {
  let mut room = room();
  room.enter(Id(4), "Four");
  room.enter(Id(2), "Two");
  assert!(room.world.fighters().is_empty());
  assert_eq!(room.world.spectators().keys().collect::<Vec<_>>(), [&Id(2), &Id(4)]);
  let mut world = World::new(FIRST, Seeded::new(SEED));
  world.place(Placing::Spots);
  world.end_rounds_at(room.settings.limits());
  assert!(world.add(Id(4)) && world.add(Id(2)));
  assert_eq!(ticked(&mut room, STATE_EVERY - 1), []);
  let first = world.frame();
  let done = ticked(&mut room, 1);
  let starts = vec![first, world.frame()];
  let names = BTreeMap::from([(Id(2), "Two".to_owned()), (Id(4), "Four".to_owned())]);
  let shared = Shared { map: MapId(0), world: world.state().clone(), starts, names };
  let state = Server::State(Box::new(State { applied: 0, shared })).encode();
  assert_eq!(done, [Do::Send(Id(4), state.clone()), Do::Send(Id(2), state)]);
  for _ in 0..3 {
    world.frame();
  }
  assert_eq!(ticked(&mut room, 3).len(), 2);
  assert_eq!(room.world.state(), world.state());
}

#[test]
fn the_world_applies_one_step_of_intents_of_a_player_at_each_step_in_the_order_of_sequences() {
  let mut room = room();
  let id = Id(1);
  room.enter(id, "One");
  let step = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0].map(aiming);
  let of = |sequence: u32| step[sequence as usize - 1];
  room.take(id, &steps(1, [of(1), of(1), of(1)]));
  assert_eq!(queue(&room, id), (0, vec![1]));
  room.take(id, &steps(3, [of(1), of(2), of(3)]));
  assert_eq!(queue(&room, id), (0, vec![1, 2, 3]));
  ticked(&mut room, 1);
  assert_eq!((queue(&room, id), intents(&room, id)), ((1, vec![2, 3]), of(1)));
  room.take(id, &steps(4, [of(2), of(3), of(4)]));
  assert_eq!(queue(&room, id), (1, vec![2, 3, 4]));
  room.take(id, &steps(9, [of(7), of(8), of(9)]));
  assert_eq!(queue(&room, id), (1, vec![4, 7, 8, 9]));
  let done = ticked(&mut room, 1);
  assert_eq!((queue(&room, id), intents(&room, id)), ((4, vec![7, 8, 9]), of(4)));
  let Some(Do::Send(_, state)) = done.first() else { panic!("{done:?}") };
  assert!(matches!(Server::decode(state), Ok(Server::State(state)) if state.applied == 4));
  ticked(&mut room, 4);
  room.take(id, &steps(9, [of(7), of(8), of(9)]));
  assert_eq!((queue(&room, id), intents(&room, id)), ((9, vec![]), of(9)));
}

/// The steps that the queue drops past its bound give the last team that they ask to the oldest
/// step that waits, unless it asks one itself, so the world applies each ask of a team that it can.
#[test]
fn the_oldest_step_that_waits_takes_the_ask_of_a_team_of_the_steps_that_the_queue_drops() {
  let asks = |team| Intents { team: Some(team), ..aiming(1.0) };
  let cases = [
    (
      [asks(Team::Blue), asks(Team::Red), aiming(3.0)],
      Intents { team: Some(Team::Red), ..aiming(3.0) },
    ),
    ([asks(Team::Red), aiming(2.0), asks(Team::Blue)], asks(Team::Blue)),
  ];
  for (first, applied) in cases {
    let mut room = room();
    let id = Id(1);
    room.enter(id, "One");
    room.take(id, &steps(3, first));
    room.take(id, &steps(6, [4.0, 5.0, 6.0].map(aiming)));
    assert_eq!(queue(&room, id), (0, vec![3, 4, 5, 6]));
    ticked(&mut room, 1);
    assert_eq!(intents(&room, id), applied);
  }
}
