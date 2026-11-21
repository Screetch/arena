use std::cell::RefCell;
use std::rc::Rc;

use arena_protocol::{Answer, Client, Hello, Refusal, Server, Shared, Steps, VERSION, Welcome};
use arena_sim::map::FIRST;
use arena_sim::moves::{Fighter, Id, Intents, Key, START, Seeded, World};

use super::fake::{End, Faults, Net, Script};
use super::{Heard, Session};

/// The fighter of the client of a [`Net`].
const ME: Id = Id(1);

type Scripted = Session<Rc<RefCell<Script>>>;

/// Gives `heard` to the session at `now` seconds.
fn hear(session: &mut Scripted, now: f64, heard: Heard) {
  session.transport.borrow_mut().heard.push_back(vec![heard]);
  session.hear(now, 2);
}

fn opens(session: &Scripted) -> u32 {
  session.transport.borrow().opens
}

fn welcome(version: u16, answer: Answer) -> Heard {
  Heard::Message(Server::Welcome(Welcome { version, answer }).encode())
}

fn joined() -> Heard {
  welcome(VERSION, Answer::Joined { fighter: Id(4), step: 30 })
}

/// A session that the server welcomed.
fn welcomed() -> Scripted {
  let mut session = Session::new(Script::new());
  hear(&mut session, 0.0, Heard::Opened);
  hear(&mut session, 0.0, joined());
  session
}

fn idle() -> Intents {
  Intents {
    keys: [false; 5],
    aim: [START[0] + 100.0, START[1] - 60.0],
    button: false,
    slot: 1,
    role: 1,
  }
}

fn holding(key: Key) -> Intents {
  let mut intents = idle();
  intents.keys[key as usize] = true;
  intents
}

/// The intents of the step `step` of a fighter that runs, jumps, warps, shoots and takes each
/// weapon.
fn brawl(step: u32) -> Intents {
  let mut keys = [false; 5];
  keys[Key::Right as usize] = step % 60 < 25;
  keys[Key::Left as usize] = step % 60 >= 40;
  keys[Key::Up as usize] = step % 40 == 10;
  keys[Key::Special as usize] = step % 50 == 12;
  let slot = u8::try_from(step / 70 % 3 + 1).expect("a slot is under 4");
  Intents { keys, aim: [600.0, 1500.0], button: step % 20 < 3, slot, role: 1 }
}

/// Plays one step of the client with `intents`, then one step of the server.
fn play(session: &mut Session<End>, net: &Rc<RefCell<Net>>, intents: Intents) {
  session.hear(0.0, 1);
  session.step(intents);
  net.borrow_mut().step();
}

fn server(net: &Rc<RefCell<Net>>, id: Id) -> Fighter {
  net.borrow_mut().world().fighters()[&id].clone()
}

/// A session on `net` that got its first state, after `steps` steps of the client.
fn seen(net: &Rc<RefCell<Net>>, steps: u32) -> Session<End> {
  let mut session = Session::new(Net::end(net));
  for _ in 0..steps {
    play(&mut session, net, idle());
  }
  assert!(session.me().is_some(), "the client got a state");
  session
}

#[test]
fn a_session_says_hello_with_its_role_and_sends_the_intents_of_each_step_once_welcomed() {
  let mut session = Session::new(Script::new());
  assert_eq!((opens(&session), session.title().as_str()), (1, "arena: connecting"));
  session.step(idle());
  hear(&mut session, 0.0, Heard::Opened);
  assert_eq!(session.transport.borrow().sent, [Client::Hello(Hello { version: VERSION, role: 2 })]);
  assert_eq!(session.title(), "arena: connecting");
  hear(&mut session, 0.0, joined());
  assert_eq!((session.connected(), session.title().as_str()), (true, "arena: connected"));
  assert!(session.me().is_none() && session.scene().is_none());
  let (one, two) = (idle(), holding(Key::Right));
  session.step(one);
  session.step(two);
  assert_eq!(
    session.transport.borrow().sent[1..],
    [
      Client::Intents(Steps { sequence: 1, intents: [one; 3] }),
      Client::Intents(Steps { sequence: 2, intents: [one, one, two] }),
    ]
  );
}

#[test]
fn a_session_that_loses_its_server_says_why_and_tries_again_each_second() {
  let mut session = welcomed();
  hear(&mut session, 5.0, Heard::Closed("reset".to_owned()));
  let lost = "arena: connecting, the last try failed: reset";
  assert_eq!((session.connected(), session.title().as_str()), (false, lost));
  assert!(session.me().is_none() && session.scene().is_none());
  session.hear(5.9, 2);
  assert_eq!(opens(&session), 1);
  session.hear(6.0, 2);
  assert_eq!((opens(&session), session.title().as_str()), (2, lost));
  hear(&mut session, 6.5, Heard::Closed("refused".to_owned()));
  session.hear(7.4, 2);
  assert_eq!(opens(&session), 2);
  session.hear(7.5, 2);
  assert_eq!(opens(&session), 3);
  hear(&mut session, 7.5, Heard::Opened);
  hear(&mut session, 7.5, joined());
  assert_eq!(session.title(), "arena: connected");
}

#[test]
fn a_refusal_says_its_reason_and_the_session_tries_no_more() {
  let role = "arena: refused, the role lies out of 1 to 3";
  let version = "arena: refused, the server speaks another version of the protocol";
  let other = Answer::Joined { fighter: Id(1), step: 0 };
  for (answer, title) in [
    (welcome(VERSION, Answer::Refused(Refusal::Role)), role),
    (welcome(VERSION, Answer::Refused(Refusal::Version)), version),
    (welcome(VERSION + 1, other), version),
  ] {
    let mut session = Session::new(Script::new());
    hear(&mut session, 0.0, Heard::Opened);
    hear(&mut session, 0.0, answer);
    hear(&mut session, 0.0, joined());
    hear(&mut session, 0.0, Heard::Closed("ended".to_owned()));
    session.hear(100.0, 2);
    assert_eq!((opens(&session), session.title().as_str()), (1, title));
  }
}

#[test]
fn a_message_out_of_the_protocol_ends_the_link_and_the_session_tries_again() {
  let mut session = Session::new(Script::new());
  hear(&mut session, 0.0, Heard::Opened);
  hear(&mut session, 2.0, Heard::Message(vec![0xff, 0xff]));
  let broken =
    "arena: connecting, the last try failed: the server sent bytes that are no message: ";
  assert!(session.title().starts_with(broken), "{}", session.title());
  let title = session.title();
  hear(&mut session, 2.5, joined());
  hear(&mut session, 2.5, Heard::Closed("gone".to_owned()));
  assert_eq!((session.connected(), session.title()), (false, title));
  session.hear(3.0, 2);
  assert_eq!(opens(&session), 2);
  hear(&mut session, 3.0, Heard::Opened);
  let world = World::new(FIRST, Seeded::new(1)).state().clone();
  let state = Shared { world, starts: Vec::new() }.encode().state(0);
  hear(&mut session, 3.0, Heard::Message(state));
  let order = "arena: connecting, the last try failed: the server sent a message out of the order \
               of the protocol";
  assert_eq!(session.title(), order);
}

#[test]
fn with_no_delay_and_no_loss_the_predicted_fighter_equals_the_fighter_of_the_server_at_each_step() {
  let net = Net::new(Faults::default());
  let mut session = Session::new(Net::end(&net));
  let mut compared = 0;
  for step in 0..300 {
    play(&mut session, &net, brawl(step));
    if let Some(mine) = session.me() {
      assert_eq!(mine, &server(&net, ME), "step {step}");
      compared += 1;
    }
  }
  assert_eq!(compared, 298);
}

#[test]
fn with_a_delay_the_player_moves_at_the_step_of_his_key() {
  let net = Net::new(Faults { delay: 6, spread: 3, loss: 0.2 });
  let mut session = seen(&net, 40);
  let mine = |session: &Session<End>| session.me().expect("the fighter of the client").x;
  let (before, far) = (mine(&session), server(&net, ME).x);
  play(&mut session, &net, holding(Key::Right));
  assert!(mine(&session) > before, "the predicted fighter moves at once");
  assert_eq!(server(&net, ME).x.to_bits(), far.to_bits(), "the server has the key later");
  for _ in 0..30 {
    play(&mut session, &net, holding(Key::Right));
  }
  assert!(server(&net, ME).x > far + 100.0);
}

#[test]
fn after_the_server_disagrees_the_client_comes_back_to_the_state_of_the_server() {
  let net = Net::new(Faults::default());
  let mut session = seen(&net, 10);
  net.borrow_mut().deaf = true;
  for _ in 0..50 {
    play(&mut session, &net, holding(Key::Right));
  }
  let predicted = session.me().expect("the fighter of the client").x;
  assert!(predicted > server(&net, ME).x + 100.0, "the server dropped the steps of the client");
  net.borrow_mut().deaf = false;
  for _ in 0..60 {
    play(&mut session, &net, idle());
  }
  let (mine, theirs) = (session.me().expect("the fighter of the client"), server(&net, ME));
  assert_eq!([mine.x, mine.y].map(f64::to_bits), [theirs.x, theirs.y].map(f64::to_bits));
  assert!(mine.x < predicted - 100.0);
}

#[test]
#[expect(clippy::float_cmp, reason = "a fighter shows at a place of a state or at an exact half")]
fn the_other_fighters_move_between_two_states_about_100_ms_in_the_past() {
  const OTHER: Id = Id(9);
  let net = Net::new(Faults::default());
  assert!(net.borrow_mut().world().add(OTHER, 2));
  let mut session = Session::new(Net::end(&net));
  let (mut places, mut halves, mut whole) = (Vec::new(), 0, 0);
  for step in 0..200 {
    assert!(net.borrow_mut().world().intend(OTHER, brawl(step)));
    play(&mut session, &net, idle());
    places.push(server(&net, OTHER).x);
    let Some(scene) = session.scene() else { continue };
    let ids: Vec<Id> = scene.fighters.keys().copied().collect();
    assert_eq!(ids, [ME, OTHER]);
    let at = usize::try_from(scene.state.state().step()).expect("a small step");
    assert!(step < 20 || at + 4 <= places.len(), "the shown step stays 100 ms behind the server");
    let (shown, from) = (&scene.fighters[&OTHER], places[at - 1]);
    assert_eq!(shown.figure(), scene.state.fighters()[&OTHER].figure());
    if shown.x == from {
      whole += 1;
    } else {
      let to = places[at + 1];
      assert_eq!(shown.x, from + (to - from) * 0.5, "step {step}");
      halves += 1;
    }
  }
  assert!(halves > 50 && whole > 50, "{halves} {whole}");
  for _ in 0..30 {
    net.borrow_mut().step();
  }
  let last = net.borrow_mut().world().state().step();
  play(&mut session, &net, idle());
  let shown = session.scene().expect("the scene").state.state().step();
  assert_eq!(shown, last - 4, "a client far behind catches up at once");
}
