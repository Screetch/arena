use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use arena_protocol::{
  Answer, Client, Hello, Misnamed, Refusal, STATE_EVERY, Server, Shared, Steps, VERSION, Welcome,
};
use arena_sim::clip::Effect;
use arena_sim::map::FIRST;
use arena_sim::moves::{
  Cue, Fighter, Id, Impact, Intents, Key, Pack, PackKind, START, Seeded, Start, Take, World,
};

use super::fake::{End, Faults, Net, Script};
use super::{Heard, Session};

/// The fighter of the client of a [`Net`].
const ME: Id = Id(1);

type Scripted = Session<Rc<RefCell<Script>>>;

/// Gives `heard` to the session.
fn hear(session: &mut Scripted, heard: Heard) {
  session.transport.borrow_mut().heard.push_back(vec![heard]);
  session.hear(2);
}

fn opens(session: &Scripted) -> u32 {
  session.transport.borrow().opens
}

fn welcome(version: u16, answer: Answer) -> Heard {
  Heard::Message(Server::Welcome(Welcome { version, answer }).encode())
}

fn joined() -> Heard {
  welcome(VERSION, Answer::Joined { fighter: Id(4), step: 30, name: "Hello".to_owned() })
}

/// A session that joined as `Hello`, and that the server welcomed.
fn welcomed() -> Scripted {
  let mut session = Session::new(Script::new());
  session.join("Hello");
  hear(&mut session, Heard::Opened);
  hear(&mut session, joined());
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
  session.hear(1);
  session.step(intents);
  net.borrow_mut().step();
}

fn server(net: &Rc<RefCell<Net>>, id: Id) -> Fighter {
  net.borrow_mut().world().fighters()[&id].clone()
}

/// A session on `net` that joined.
fn connected(net: &Rc<RefCell<Net>>) -> Session<End> {
  let mut session = Session::new(Net::end(net));
  session.join("Player");
  session
}

/// A session on `net` that got its first state, after `steps` steps of the client.
fn seen(net: &Rc<RefCell<Net>>, steps: u32) -> Session<End> {
  let mut session = connected(net);
  for _ in 0..steps {
    play(&mut session, net, idle());
  }
  assert!(session.me().is_some(), "the client got a state");
  session
}

#[test]
fn a_session_opens_no_connection_before_the_player_joins_then_says_hello_with_his_name() {
  let mut session = Session::new(Script::new());
  assert_eq!(
    (opens(&session), session.open(), session.title().as_str()),
    (0, false, "arena: sign in")
  );
  session.join("Hello");
  assert_eq!(
    (opens(&session), session.open(), session.title().as_str()),
    (1, true, "arena: connecting")
  );
  hear(&mut session, joined());
  assert_eq!(session.title(), "arena: connecting");
  session.step(idle());
  hear(&mut session, Heard::Opened);
  let hello = Hello { version: VERSION, role: 2, name: "Hello".to_owned() };
  assert_eq!(session.transport.borrow().sent, [Client::Hello(hello)]);
  assert_eq!(session.title(), "arena: connecting");
  hear(&mut session, joined());
  assert_eq!((session.connected(), session.title().as_str()), (true, "arena: connected"));
  assert_eq!(session.name(), Some("Hello"));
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
fn a_session_that_loses_its_server_gives_why_once_and_opens_no_connection_again() {
  let mut session = welcomed();
  hear(&mut session, Heard::Closed("reset".to_owned()));
  assert_eq!(
    (session.connected(), session.open(), session.title().as_str()),
    (false, false, "arena: sign in")
  );
  assert!(session.me().is_none() && session.scene().is_none() && session.name().is_none());
  assert_eq!(session.ended().as_deref(), Some("reset"));
  assert_eq!(session.ended(), None);
  hear(&mut session, Heard::Closed("late".to_owned()));
  hear(&mut session, joined());
  assert_eq!((session.ended(), opens(&session), session.connected()), (None, 1, false));
}

#[test]
fn a_session_that_leaves_ends_its_connection_and_hears_it_no_more() {
  let mut session = welcomed();
  session.leave();
  assert_eq!(session.transport.borrow().closes, 1);
  assert_eq!(
    (session.open(), session.title().as_str(), session.ended()),
    (false, "arena: sign in", None)
  );
  hear(&mut session, joined());
  assert!(!session.connected());
}

#[test]
fn a_refusal_gives_its_reason_and_the_session_opens_no_connection_again() {
  let refused = "the server refused the player: ";
  let role = format!("{refused}the role lies out of 1 to 3");
  let version = format!("{refused}it speaks another version of the protocol");
  let long = format!("{refused}the name holds more than 12 characters");
  let other = Answer::Joined { fighter: Id(1), step: 0, name: "Hello".to_owned() };
  for (answer, why) in [
    (welcome(VERSION, Answer::Refused(Refusal::Role)), role),
    (welcome(VERSION, Answer::Refused(Refusal::Version)), version.clone()),
    (welcome(VERSION + 1, other), version),
    (welcome(VERSION, Answer::Refused(Refusal::Name(Misnamed::Long))), long),
  ] {
    let mut session = Session::new(Script::new());
    session.join("Hello");
    hear(&mut session, Heard::Opened);
    hear(&mut session, answer);
    hear(&mut session, joined());
    hear(&mut session, Heard::Closed("ended".to_owned()));
    assert_eq!((session.ended(), opens(&session)), (Some(why), 1));
  }
}

#[test]
fn a_message_out_of_the_protocol_ends_the_link_with_its_reason() {
  let mut session = Session::new(Script::new());
  session.join("Hello");
  hear(&mut session, Heard::Opened);
  hear(&mut session, Heard::Message(vec![0xff, 0xff]));
  let broken = "the server sent bytes that are no message: ";
  let why = session.ended().expect("the link ended");
  assert!(why.starts_with(broken), "{why}");
  session.join("Hello");
  hear(&mut session, Heard::Opened);
  let world = World::new(FIRST, Seeded::new(1)).state().clone();
  let state = Shared { world, starts: Vec::new(), names: BTreeMap::default() }.encode().state(0);
  hear(&mut session, Heard::Message(state));
  let order = "the server sent a message out of the order of the protocol";
  assert_eq!(session.ended().as_deref(), Some(order));
}

#[test]
fn with_no_delay_and_no_loss_the_predicted_fighter_equals_the_fighter_of_the_server_at_each_step() {
  let net = Net::new(Faults::default());
  let mut session = connected(&net);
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
  let mut session = connected(&net);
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

#[test]
fn a_session_that_leaves_the_server_takes_its_fighter_out_of_the_world() {
  let net = Net::new(Faults::default());
  let mut session = seen(&net, 10);
  session.leave();
  assert!(net.borrow_mut().world().fighters().is_empty());
  play(&mut session, &net, idle());
  assert!(!session.open() && session.me().is_none());
}

fn doom(id: u32, by: Id) -> Start {
  Start::Take(Take { pack: Pack { id, kind: PackKind::Doom, x: 0, y: 0 }, by })
}

/// A session of the fighter 4, `Hello`, beside the fighter 5, `Other`, that heard a state of the
/// step 1, then a state of the step 9 whose steps from 2 to 9 started `starts`. Each step of the
/// session then shows the next step of the server.
fn started(starts: Vec<Vec<Start>>) -> Scripted {
  let mut session = welcomed();
  let mut world = World::new(FIRST, Seeded::new(1));
  assert!(world.add(Id(4), 1) && world.add(Id(5), 2));
  let names = BTreeMap::from([(Id(4), "Hello".to_owned()), (Id(5), "Other".to_owned())]);
  let state = |world: &World<Seeded>, starts| {
    let shared = Shared { world: world.state().clone(), starts, names: names.clone() };
    Heard::Message(shared.encode().state(0))
  };
  world.frame();
  hear(&mut session, state(&world, Vec::new()));
  for _ in 0..8 {
    world.frame();
  }
  hear(&mut session, state(&world, starts));
  session
}

/// The shown step 2 plays a doom of each named fighter, a heal and a doom of a fighter that left,
/// and the shown step 3 four dooms more: each doom of a named fighter says its name for 160
/// steps, and 5 messages show at most.
#[test]
fn each_doom_that_a_shown_step_plays_says_the_name_of_its_taker_for_160_steps() {
  let heal =
    Start::Take(Take { pack: Pack { id: 9, kind: PackKind::Heal, x: 0, y: 0 }, by: Id(4) });
  let mut starts = vec![Vec::new(); 8];
  starts[0] = vec![doom(1, Id(4)), heal, doom(2, Id(7)), doom(3, Id(5))];
  starts[1] = (4..8).map(|id| doom(id, Id(4))).collect();
  let mut session = started(starts);
  let said = |session: &Scripted| {
    let scene = session.scene().expect("the scene");
    scene.said.iter().map(|said| (said.text.clone(), said.left)).collect::<Vec<_>>()
  };
  let (hello, other) =
    (|left| ("Hello may R.I.P".to_owned(), left), |left| ("Other may R.I.P".to_owned(), left));
  session.step(idle());
  assert_eq!(said(&session), [hello(159), other(159)]);
  session.step(idle());
  assert_eq!(said(&session), [other(158), hello(159), hello(159), hello(159), hello(159)]);
  for _ in 0..157 {
    session.step(idle());
  }
  assert_eq!(said(&session), [other(1), hello(2), hello(2), hello(2), hello(2)]);
  session.step(idle());
  assert_eq!(said(&session), vec![hello(1); 4]);
  session.step(idle());
  assert_eq!(said(&session), []);
}

/// The hit of a shot of `by` that wounds `wounded`, or the parry of a shield when it wounds none.
fn hit(by: Id, wounded: Option<Id>) -> Start {
  let effect = if wounded.is_some() { Effect::Impact } else { Effect::Parry };
  let (at, impact) = ([900.0, 1700.0], wounded.map(|_| Impact::Spark));
  Start::Effect(Cue { effect, at, rotation: 0.0, scale_y: 1.0, by, wounded, early: false, impact })
}

/// The shown step 2 plays a parry of the fighter of the player and a hit that wounds the other
/// fighter, and the shown steps 3 and 6 each a hit that wounds the fighter of the player: the veil
/// shows its first frame at the step 3, and again at the step 6, then fades.
#[test]
fn only_a_hit_that_wounds_the_fighter_of_the_player_shows_his_veil() {
  let mut starts = vec![Vec::new(); 8];
  starts[0] = vec![hit(Id(5), None), hit(Id(4), Some(Id(5)))];
  starts[1] = vec![hit(Id(5), Some(Id(4)))];
  starts[4] = vec![hit(Id(5), Some(Id(4)))];
  let mut session = started(starts);
  let veil: Vec<f64> = (0..15)
    .map(|_| {
      session.step(idle());
      session.scene().expect("the scene").veil
    })
    .collect();
  let fade = [230.0, 205.0, 179.0, 154.0, 128.0, 102.0, 77.0, 51.0, 26.0].map(|step| step / 256.0);
  assert_eq!(veil, [&[0.0], &fade[..3], &fade[..], &[0.0, 0.0]].concat());
}

/// The body side, the label of the body and the turn of the arm of a fighter.
fn pose(fighter: &Fighter) -> (f64, String, f64) {
  let figure = fighter.figure();
  let body = figure.named("spr").expect("the figure holds its body");
  let arm = figure.named("weapon").expect("the figure holds its weapon");
  (body.scale_x, body.label().unwrap_or_default().to_owned(), arm.rotation)
}

/// The intents of the step `step` of a fighter of the role 1 that stands `far` right of the feet
/// `at` of [`ME`]: it runs right until it stands 200 units away, then, from the step 80, once
/// its bomb is loaded, throws it once at [`ME`], at the step that `thrown` keeps.
fn bomber(far: f64, at: [f64; 2], step: u32, thrown: &mut Option<u32>) -> Intents {
  let mut keys = [false; 5];
  keys[Key::Right as usize] = far < 200.0;
  if step >= 80 && far >= 180.0 {
    thrown.get_or_insert(step);
  }
  let button = thrown.is_some_and(|first| step < first + 3);
  Intents { keys, aim: [at[0], at[1] - 150.0], button, slot: 3, role: 1 }
}

/// A fighter that a bomb stuns while its player holds a key of a run, then the other, and moves
/// the aim from one side to the other, keeps its side and the label of its stun while its arm
/// follows the aim, and shows the same on the server, in the prediction of its client and on
/// another client.
#[test]
#[expect(clippy::float_cmp, reason = "a side is exactly -1 or 1")]
fn a_stunned_fighter_shows_the_same_side_label_and_arm_on_each_client() {
  const THROWER: Id = Id(9);
  let net = Net::new(Faults::default());
  assert!(net.borrow_mut().world().add(THROWER, 1));
  let (mut mine, mut other) = (connected(&net), Session::new(Net::end(&net)));
  other.join("Other");
  let (mut poses, mut stun, mut thrown) = (Vec::new(), Vec::new(), None);
  let (mut seen, mut states) = (BTreeSet::new(), BTreeSet::new());
  for step in 0..200 {
    let fighters = net.borrow_mut().world().fighters().clone();
    let [x, y] = fighters.get(&ME).map_or(START, |me| [me.x, me.y]);
    let throw = bomber(fighters[&THROWER].x - x, [x, y], step, &mut thrown);
    assert!(net.borrow_mut().world().intend(THROWER, throw));
    let intents = if mine.me().is_some_and(|it| it.stunned != 0) {
      let mut held = holding(if stun.len() < 20 { Key::Right } else { Key::Left });
      let side = if stun.len() % 20 < 10 { 300.0 } else { -300.0 };
      held.aim = [x + side, y - 60.0];
      held
    } else {
      idle()
    };
    mine.hear(1);
    mine.step(intents);
    other.hear(1);
    other.step(holding(Key::Left));
    net.borrow_mut().step();
    let Some(now) = net.borrow_mut().world().fighters().get(&ME).cloned() else {
      poses.push(None);
      continue;
    };
    poses.push(Some(pose(&now)));
    if let Some(predicted) = mine.me() {
      assert_eq!(predicted, &now, "step {step}: the prediction");
    }
    if now.stunned != 0 {
      stun.push(pose(&now));
      let tick = net.borrow_mut().world().state().step();
      if tick.is_multiple_of(u64::from(STATE_EVERY)) {
        states.insert(usize::try_from(tick).expect("a small step"));
      }
    }
    let Some(scene) = other.scene() else { continue };
    let Some(shown) = scene.fighters.get(&ME) else { continue };
    let at = usize::try_from(scene.state.state().step()).expect("a small step");
    assert_eq!(Some(pose(shown)), poses[at - 1], "step {step}: the other client at the step {at}");
    if scene.state.fighters()[&ME].stunned != 0 {
      seen.insert(at);
    }
  }
  assert_eq!(stun.len(), 49);
  assert_eq!(seen, states, "each state of the stun shows on the other client");
  let (side, label, arm) = stun[0].clone();
  assert_eq!(label, "knockout");
  assert!(stun.iter().all(|(flip, _, _)| *flip == side), "the side stays");
  assert!(stun.iter().all(|(_, label, _)| label == "knockout" || label == "idle"));
  assert!(stun.iter().any(|(_, _, turn)| (turn - arm).abs() > 90.0), "the arm follows the aim");
}

/// A window that did not show for 400 steps hears each state of that time at once: its first step
/// then shows the step 4 behind the last state, as a client that showed each step would: no
/// message of the doom of the step 100, that of the step 300 for its last 62 steps, the veil of
/// the hit of the step 390 at its eighth frame, and no effect of the hit of the step 100.
#[test]
#[expect(clippy::float_cmp, reason = "an opacity of the veil is a whole number of 256ths")]
fn a_step_after_a_long_gap_shows_the_last_state_with_no_old_message_veil_or_effect() {
  let mut session = welcomed();
  let mut world = World::new(FIRST, Seeded::new(1));
  assert!(world.add(Id(4), 1) && world.add(Id(5), 2));
  let names = BTreeMap::from([(Id(4), "Hello".to_owned()), (Id(5), "Other".to_owned())]);
  let old = match hit(Id(5), Some(Id(4))) {
    Start::Effect(cue) => Start::Effect(Cue { at: [300.0, 1700.0], ..cue }),
    start => start,
  };
  let mut starts: BTreeMap<u64, Vec<Start>> = BTreeMap::from([
    (100, vec![doom(1, Id(5)), old]),
    (300, vec![doom(2, Id(5))]),
    (390, vec![hit(Id(5), Some(Id(4)))]),
  ]);
  let mut gap = Vec::new();
  for step in 1..=401 {
    world.frame();
    if step % 2 == 1 {
      let from = if step == 1 { 1 } else { step - 1 };
      let started = (from..=step).map(|at| starts.remove(&at).unwrap_or_default()).collect();
      let shared = Shared { world: world.state().clone(), starts: started, names: names.clone() };
      gap.push(Heard::Message(shared.encode().state(0)));
    }
  }
  let first = gap.remove(0);
  hear(&mut session, first);
  session.transport.borrow_mut().heard.push_back(gap);
  session.hear(2);
  session.step(idle());
  let scene = session.scene().expect("the scene");
  let said: Vec<(String, u32)> =
    scene.said.iter().map(|said| (said.text.clone(), said.left)).collect();
  assert_eq!(scene.state.state().step(), 397);
  assert_eq!(said, [("Other may R.I.P".to_owned(), 62)]);
  assert_eq!(scene.veil, 51.0 / 256.0);
  assert!(
    scene.show.effects().iter().all(|spawn| spawn.clip.x > 600.0),
    "{:?}",
    scene.show.effects()
  );
}
