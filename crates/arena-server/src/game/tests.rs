use arena_protocol::{
  Answer, Client, Hello, Misnamed, Refusal, Server, Shared, State, Steps, VERSION, Welcome,
};
use arena_sim::map::FIRST;
use arena_sim::moves::{Id, Intents, Placing, START, Seeded, World};

use std::collections::BTreeMap;

use super::{Do, Game, Link, SEED};

fn hello(version: u16, role: u8, name: &str) -> Vec<u8> {
  Client::Hello(Hello { version, role, name: name.to_owned() }).encode()
}

fn welcome(answer: Answer) -> Vec<u8> {
  Server::Welcome(Welcome { version: VERSION, answer }).encode()
}

fn steps(sequence: u32, intents: [Intents; 3]) -> Vec<u8> {
  Client::Intents(Steps { sequence, intents }).encode()
}

/// The intents that aim at the x `x`, so that each one differs.
fn aiming(x: f64) -> Intents {
  Intents { keys: [false; 5], aim: [x, 1000.0], button: false, slot: 1, role: 1 }
}

/// The id of a new player of `role` in `game`, whose name is `Player` and its id.
fn joined(game: &mut Game, role: u8) -> Id {
  let id = game.open();
  assert_eq!(game.hear(id, &hello(VERSION, role, &format!("Player{}", id.0))).len(), 2);
  id
}

/// The name that the game gives to a new player who asks `asked`, with his id.
fn named(game: &mut Game, asked: &str) -> (Id, String) {
  let id = game.open();
  let done = game.hear(id, &hello(VERSION, 1, asked));
  let Some(Do::Send(_, bytes)) = done.first() else { panic!("{done:?}") };
  match Server::decode(bytes) {
    Ok(Server::Welcome(Welcome { answer: Answer::Joined { name, .. }, .. })) => (id, name),
    other => panic!("{other:?}"),
  }
}

/// The sequence that the world applied for the player `id`, and the sequences that wait.
fn queue(game: &Game, id: Id) -> (u32, Vec<u32>) {
  match &game.links[&id] {
    Link::Playing(queue) => {
      (queue.applied, queue.waiting.iter().map(|&(sequence, _)| sequence).collect())
    }
    Link::Greeting => panic!("{id:?} plays no fighter"),
  }
}

fn intents(game: &Game, id: Id) -> Intents {
  game.world.fighters()[&id].intents()
}

#[test]
fn a_hello_gives_a_welcome_and_a_fighter_of_its_role_at_the_start() {
  let mut game = Game::new(Placing::Spots);
  let id = game.open();
  assert_eq!(id, Id(1));
  let joined = Answer::Joined { fighter: id, step: 0, name: "Hello".to_owned() };
  let said = "player 1 Hello joins as the role 2".to_owned();
  let done = game.hear(id, &hello(VERSION, 2, "Hello"));
  assert_eq!(done, [Do::Send(id, welcome(joined)), Do::Say(said)]);
  let fighter = &game.world.fighters()[&id];
  assert_eq!(([fighter.x, fighter.y], fighter.role), (START, 2));
}

#[test]
fn each_player_gets_the_state_after_each_state_every_steps_and_a_link_with_no_hello_none() {
  let mut game = Game::new(Placing::Spots);
  let (one, two) = (joined(&mut game, 1), joined(&mut game, 3));
  game.open();
  let mut world = World::new(FIRST, Seeded::new(SEED));
  world.place(Placing::Spots);
  assert!(world.add(one, 1) && world.add(two, 3));
  assert_eq!(game.tick(1), []);
  let first = world.frame();
  let mut done = game.tick(1);
  let starts = vec![first, world.frame()];
  let names = BTreeMap::from([(one, "Player1".to_owned()), (two, "Player2".to_owned())]);
  let shared = Shared { world: world.state().clone(), starts, names };
  let state = Server::State(State { applied: 0, shared }).encode();
  assert_eq!(done, [Do::Send(one, state.clone()), Do::Send(two, state)]);
  for _ in 0..3 {
    world.frame();
  }
  done = game.tick(3);
  assert_eq!(game.world.state(), world.state());
  assert_eq!(done.len(), 2);
}

#[test]
fn the_world_applies_one_step_of_intents_of_a_player_at_each_step_in_the_order_of_sequences() {
  let mut game = Game::new(Placing::Spots);
  let id = joined(&mut game, 1);
  let step = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0].map(aiming);
  let of = |sequence: u32| step[sequence as usize - 1];
  assert_eq!(game.hear(id, &steps(1, [of(1), of(1), of(1)])), []);
  assert_eq!(queue(&game, id), (0, vec![1]));
  assert_eq!(game.hear(id, &steps(3, [of(1), of(2), of(3)])), []);
  assert_eq!(queue(&game, id), (0, vec![1, 2, 3]));
  game.tick(1);
  assert_eq!((queue(&game, id), intents(&game, id)), ((1, vec![2, 3]), of(1)));
  game.hear(id, &steps(4, [of(2), of(3), of(4)]));
  assert_eq!(queue(&game, id), (1, vec![2, 3, 4]));
  game.hear(id, &steps(9, [of(7), of(8), of(9)]));
  assert_eq!(queue(&game, id), (1, vec![4, 7, 8, 9]));
  let done = game.tick(1);
  assert_eq!((queue(&game, id), intents(&game, id)), ((4, vec![7, 8, 9]), of(4)));
  let Some(Do::Send(_, state)) = done.first() else { panic!("{done:?}") };
  assert!(matches!(Server::decode(state), Ok(Server::State(State { applied: 4, .. }))));
  game.tick(4);
  game.hear(id, &steps(9, [of(7), of(8), of(9)]));
  assert_eq!((queue(&game, id), intents(&game, id)), ((9, vec![]), of(9)));
}

#[test]
fn a_hello_of_another_version_or_role_gets_a_refusal_and_its_link_ends() {
  for (bytes, refusal) in [
    (hello(VERSION + 1, 1, "Hello"), Refusal::Version),
    (hello(VERSION, 4, "Hello"), Refusal::Role),
    (hello(VERSION, 1, ""), Refusal::Name(Misnamed::Empty)),
    (hello(VERSION, 1, "Hello_1"), Refusal::Name(Misnamed::Character)),
    (hello(VERSION, 1, "ABCDEFGHIJKLM"), Refusal::Name(Misnamed::Long)),
  ] {
    let mut game = Game::new(Placing::Spots);
    let id = game.open();
    assert_eq!(
      game.hear(id, &bytes),
      [Do::Send(id, welcome(Answer::Refused(refusal))), Do::End(id)]
    );
    assert_eq!(game.hear(id, &hello(VERSION, 1, "Hello")), []);
    assert!(game.world.fighters().is_empty());
  }
}

#[test]
fn a_message_out_of_its_turn_ends_its_link() {
  let mut game = Game::new(Placing::Spots);
  for bytes in [steps(1, [aiming(0.0); 3]), vec![7, 7, 7]] {
    let id = game.open();
    assert_eq!(game.hear(id, &bytes), [Do::End(id)]);
  }
  let id = joined(&mut game, 1);
  let said = format!("player {0} Player{0} leaves", id.0);
  assert_eq!(game.hear(id, &hello(VERSION, 1, "Again")), [Do::End(id), Do::Say(said)]);
  assert!(game.world.fighters().is_empty());
}

#[test]
fn a_link_that_closes_takes_its_fighter_out_of_the_world_once() {
  let mut game = Game::new(Placing::Spots);
  let (one, two) = (joined(&mut game, 1), joined(&mut game, 2));
  let waiting = game.open();
  assert_eq!(game.close(one), [Do::End(one), Do::Say("player 1 Player1 leaves".to_owned())]);
  assert_eq!(game.close(one), []);
  assert_eq!(game.close(waiting), [Do::End(waiting)]);
  assert_eq!(game.world.fighters().keys().copied().collect::<Vec<_>>(), [two]);
}

#[test]
fn the_ids_skip_the_ids_that_a_link_holds_when_they_wrap() {
  let mut game = Game::new(Placing::Spots);
  assert_eq!([game.open(), game.open()], [Id(1), Id(2)]);
  game.next = u32::MAX;
  assert_eq!([game.open(), game.open(), game.open()], [Id(u32::MAX), Id(0), Id(3)]);
}

#[test]
fn a_late_timer_plays_at_most_5_steps_and_says_how_many_it_drops() {
  let mut game = Game::new(Placing::Spots);
  let id = joined(&mut game, 1);
  let done = game.tick(8);
  assert_eq!(done.first(), Some(&Do::Say("the timer drops 3 steps".to_owned())));
  assert_eq!(done.iter().filter(|one| matches!(one, Do::Send(to, _) if *to == id)).count(), 2);
  assert_eq!((done.len(), game.world.state().step()), (3, 5));
}

#[test]
fn a_name_that_a_fighter_holds_with_any_case_takes_the_first_free_number_until_it_leaves() {
  let mut game = Game::new(Placing::Spots);
  let (first, name) = named(&mut game, "Hello");
  assert_eq!(name, "Hello");
  assert_eq!(named(&mut game, "hello").1, "Hello_1");
  assert_eq!(named(&mut game, "Hello").1, "Hello_2");
  assert_eq!(game.close(first), [Do::End(first), Do::Say("player 1 Hello leaves".to_owned())]);
  assert_eq!(named(&mut game, "HELLO").1, "HELLO");
  assert_eq!(named(&mut game, "Other").1, "Other");
}
