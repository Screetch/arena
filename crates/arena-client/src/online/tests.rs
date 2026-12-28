use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::ops::Range;
use std::rc::Rc;

use arena_protocol::{
  Answer, Channel, Client, Declined, Hello, Lobby, MapId, Member, Misnamed, Mode, Refusal, Room,
  RoomId, STATE_EVERY, Said, Server, Settings, Shared, Steps, Talk, VERSION, Welcome,
};
use arena_sim::clip::{Clip, Effect};
use arena_sim::map::FIRST;
use arena_sim::moves::{
  Change, Cue, Fighter, Flagged, Id, Impact, Intents, Key, Level, Limits, Line, Pack, PackKind,
  Placing, SPAWNS, Seeded, Shot, Spawn, Start, Take, Taking, Team, World,
};

use super::fake::{End, Faults, Net, Script};
use super::{Heard, Session};
use crate::chat::Talked;
use crate::lobby::Asked;

/// The fighter of the client of a [`Net`].
const ME: Id = Id(1);

type Scripted = Session<Rc<RefCell<Script>>>;

/// Gives `heard` to the session.
fn hear(session: &mut Scripted, heard: Heard) {
  session.transport.borrow_mut().heard.push_back(vec![heard]);
  session.hear();
}

fn opens(session: &Scripted) -> u32 {
  session.transport.borrow().opens
}

fn welcome(version: u16, answer: Answer) -> Heard {
  Heard::Message(Server::Welcome(Welcome { version, answer }).encode())
}

fn joined() -> Heard {
  welcome(VERSION, Answer::Joined { player: Id(4) })
}

fn message(message: &Server) -> Heard {
  Heard::Message(message.encode())
}

/// The room that the server lists first.
fn room() -> Room {
  let (settings, creator) = (Settings::new("Quiet Harbor".to_owned()), "Hello".to_owned());
  Room { id: RoomId(1), settings, creator, players: 1 }
}

/// A session that joined as `Hello`, that the server welcomed in its lobby, and, when `quick`, put
/// in a room at once.
fn welcomed(quick: bool) -> Scripted {
  let mut session = Session::new(Script::new());
  session.join("Hello", quick);
  hear(&mut session, Heard::Opened);
  hear(&mut session, joined());
  if quick {
    hear(&mut session, message(&Server::Entered(room())));
  }
  session
}

fn said(name: &str, line: &str) -> Said {
  Said { name: name.to_owned(), line: line.to_owned() }
}

/// The lines of the chat of the lobby of `session`, while it shows.
fn chat(session: &Scripted) -> Option<Vec<String>> {
  Some(session.lobby()?.lines().map(|(line, _)| line).collect())
}

fn sent(session: &Scripted) -> Vec<Client> {
  mem::take(&mut session.transport.borrow_mut().sent)
}

fn idle() -> Intents {
  Intents {
    keys: [false; 5],
    aim: [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0],
    button: false,
    slot: 1,
    role: 1,
    team: None,
  }
}

/// Adds the player `id` to `world`, as a spectator who asks `role`, so that his fighter enters at
/// the next step. Says whether he came.
fn joins(world: &mut World<Seeded>, id: Id, role: u8) -> bool {
  world.add(id) && world.intend(id, Intents { role, ..idle() })
}

/// Adds the players 4 and 5 to `world`, as spectators who ask the roles 1 and 2, so that their
/// fighters enter at the next step. Says whether they came.
fn entered(world: &mut World<Seeded>) -> bool {
  joins(world, Id(4), 1) && joins(world, Id(5), 2)
}

fn holding(key: Key) -> Intents {
  let mut intents = idle();
  intents.keys[key as usize] = true;
  intents
}

/// The intents of the step `step` of a fighter of `role` that runs, jumps, plays its special,
/// shoots and takes each weapon.
fn brawl(step: u32, role: u8) -> Intents {
  let mut keys = [false; 5];
  keys[Key::Right as usize] = step % 60 < 25;
  keys[Key::Left as usize] = step % 60 >= 40;
  keys[Key::Up as usize] = step % 40 == 10;
  keys[Key::Special as usize] = step % 50 == 12;
  let slot = u8::try_from(step / 70 % 3 + 1).expect("a slot is under 4");
  Intents { keys, aim: [600.0, 1500.0], button: step % 20 < 3, slot, role, team: None }
}

/// Plays one step of the client with `intents`, then one step of the server.
fn play(session: &mut Session<End>, net: &Rc<RefCell<Net>>, intents: Intents) {
  session.hear();
  session.step(intents);
  net.borrow_mut().step();
}

fn server(net: &Rc<RefCell<Net>>, id: Id) -> Fighter {
  net.borrow_mut().world().fighters()[&id].clone()
}

/// The world of the last state at the shown step of `session`.
fn state_of<T: super::Transport>(session: &Session<T>) -> &World<Seeded> {
  session
    .room()
    .and_then(|(_, playing)| playing.seen.as_ref())
    .expect("the client got a state")
    .timeline
    .state()
}

/// A session on `net` that joined.
fn connected(net: &Rc<RefCell<Net>>) -> Session<End> {
  let mut session = Session::new(Net::end(net));
  session.join("Player", true);
  session
}

/// A session on `net` that got its first state, after `steps` steps of the client, whose fighter
/// rose at the first of the [`SPAWNS`] before it connected, unless it stood there.
fn seen(net: &Rc<RefCell<Net>>, steps: u32) -> Session<End> {
  net.borrow_mut().rise_at(ME, 1, SPAWNS[0]);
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
  session.ask(Asked::Quick);
  session.back();
  assert!(session.transport.borrow().sent.is_empty() && session.lobby().is_none());
  session.join("Hello", true);
  assert_eq!(
    (opens(&session), session.open(), session.title().as_str()),
    (1, true, "arena: connecting")
  );
  hear(&mut session, joined());
  assert_eq!(session.title(), "arena: connecting");
  session.step(idle());
  hear(&mut session, Heard::Opened);
  let hello = Hello { version: VERSION, name: "Hello".to_owned() };
  assert_eq!(session.transport.borrow().sent, [Client::Hello(hello)]);
  assert_eq!(session.title(), "arena: connecting");
  hear(&mut session, joined());
  assert_eq!(session.transport.borrow().sent[1..], [Client::QuickJoin]);
  assert_eq!((session.connected(), session.title().as_str()), (true, "arena: lobby"));
  session.step(idle());
  assert_eq!(session.transport.borrow().sent.len(), 2);
  hear(&mut session, message(&Server::Entered(room())));
  assert_eq!((session.playing(), session.title().as_str()), (true, "arena: connected"));
  assert!(session.me().is_none() && session.scene().is_none() && session.lobby().is_none());
  let (one, two) = (idle(), holding(Key::Right));
  session.step(one);
  session.step(two);
  assert_eq!(
    session.transport.borrow().sent[2..],
    [
      Client::Intents(Steps { sequence: 1, intents: [one; 3] }),
      Client::Intents(Steps { sequence: 2, intents: [one, one, two] }),
    ]
  );
}

#[test]
fn a_session_that_loses_its_server_gives_why_once_and_opens_no_connection_again() {
  let mut session = welcomed(true);
  hear(&mut session, Heard::Closed("reset".to_owned()));
  assert_eq!(
    (session.connected(), session.open(), session.title().as_str()),
    (false, false, "arena: sign in")
  );
  assert!(session.me().is_none() && session.scene().is_none());
  assert_eq!(session.ended().as_deref(), Some("reset"));
  assert_eq!(session.ended(), None);
  hear(&mut session, Heard::Closed("late".to_owned()));
  hear(&mut session, joined());
  assert_eq!((session.ended(), opens(&session), session.connected()), (None, 1, false));
}

#[test]
fn the_welcome_leads_to_the_lobby_whose_requests_wait_for_the_answer_of_the_server() {
  let mut session = welcomed(false);
  assert_eq!((sent(&session).len(), session.title().as_str()), (1, "arena: lobby"));
  let listed = Lobby { rooms: vec![room()], players: vec!["Hello".to_owned()] };
  hear(&mut session, message(&Server::Lobby(listed)));
  hear(&mut session, message(&Server::Chat(vec![said("Bob", "hi")])));
  session.ask(Asked::Say("hello".to_owned()));
  assert_eq!(sent(&session), [Client::Chat("hello".to_owned())]);
  assert_eq!(chat(&session), Some(vec!["Bob: hi".to_owned()]));
  hear(&mut session, message(&Server::Chat(vec![said("Hello", "hello")])));
  assert_eq!(chat(&session), Some(vec!["Bob: hi".to_owned(), "Hello: hello".to_owned()]));
  let create = Settings::new("Mine".to_owned());
  for (asked, request) in [
    (Asked::Quick, Client::QuickJoin),
    (Asked::Create(create.clone()), Client::Create(create.clone())),
    (Asked::Join(RoomId(1)), Client::Join(RoomId(1))),
  ] {
    session.ask(asked);
    session.ask(Asked::Quick);
    session.ask(Asked::Say("lost".to_owned()));
    assert_eq!(sent(&session), [request]);
    hear(&mut session, message(&Server::Declined(Declined::Full)));
  }
  let full = "The room is full.".to_owned();
  let lines = chat(&session).expect("the lobby shows");
  assert_eq!(lines[2..], [full.clone(), full]);
  assert_eq!((session.refusal(), session.refusal()), (Some(Declined::Full), None));
  session.ask(Asked::Create(create.clone()));
  hear(&mut session, message(&Server::Lobby(Lobby::default())));
  hear(&mut session, message(&Server::Chat(vec![said("Bob", "wait")])));
  assert_eq!(chat(&session).expect("the lobby shows while it waits").len(), 5);
  hear(&mut session, message(&Server::Entered(room())));
  session.ask(Asked::Create(create));
  assert_eq!((session.playing(), session.lobby(), sent(&session).len()), (true, None, 1));
  hear(&mut session, message(&Server::Lobby(Lobby::default())));
  let order = "the server sent a message out of the order of the protocol";
  assert_eq!(session.ended().as_deref(), Some(order));
}

#[test]
fn escape_in_a_room_sends_one_leave_and_the_lobby_shows_again_with_its_chat() {
  let mut session = welcomed(false);
  hear(&mut session, message(&Server::Lobby(Lobby::default())));
  hear(&mut session, message(&Server::Chat(vec![said("Bob", "hi"), said("Bob", "hi")])));
  session.ask(Asked::Quick);
  hear(&mut session, message(&Server::Entered(room())));
  sent(&session);
  session.step(idle());
  session.back();
  session.back();
  session.step(idle());
  let steps = Steps { sequence: 1, intents: [idle(); 3] };
  assert_eq!(sent(&session), [Client::Intents(steps), Client::Leave]);
  let world = World::new(FIRST, Seeded::new(1)).state().clone();
  let state = Shared { map: MapId(0), world, starts: Vec::new(), names: BTreeMap::default() }
    .encode()
    .state(1);
  hear(&mut session, Heard::Message(state));
  assert!(session.playing() && session.scene().is_some() && session.lobby().is_none());
  hear(&mut session, message(&Server::Lobby(Lobby::default())));
  let history = vec![said("Bob", "hi"), said("Bob", "hi"), said("Ann", "yo")];
  hear(&mut session, message(&Server::Chat(history)));
  hear(&mut session, message(&Server::Chat(vec![said("Ann", "yo")])));
  let lines = ["Bob: hi", "Bob: hi", "Ann: yo", "Ann: yo"].map(str::to_owned);
  assert_eq!((session.playing(), chat(&session)), (false, Some(lines.to_vec())));
  assert_eq!(session.title(), "arena: lobby");
}

/// A kick that comes in a room, or while a leave waits for the server, shows the lobby again, whose
/// chat tells the player from which room, before the lines that the lobby said since he left it.
#[test]
fn a_kick_shows_the_lobby_again_and_its_chat_says_from_which_room() {
  for leaving in [false, true] {
    let mut session = welcomed(false);
    hear(&mut session, message(&Server::Lobby(Lobby::default())));
    hear(&mut session, message(&Server::Chat(vec![said("Bob", "hi")])));
    session.ask(Asked::Quick);
    hear(&mut session, message(&Server::Entered(room())));
    if leaving {
      session.back();
    }
    sent(&session);
    hear(&mut session, message(&Server::Kicked(room())));
    assert_eq!((session.playing(), session.title().as_str()), (false, "arena: lobby"));
    hear(&mut session, message(&Server::Lobby(Lobby::default())));
    hear(&mut session, message(&Server::Chat(vec![said("Bob", "hi"), said("Ann", "yo")])));
    session.step(idle());
    session.ask(Asked::Quick);
    let lines = ["Bob: hi", "You were kicked from Quiet Harbor", "Ann: yo"].map(str::to_owned);
    assert_eq!(chat(&session), Some(lines.to_vec()));
    assert_eq!((sent(&session), session.ended()), (vec![Client::QuickJoin], None));
  }
}

/// A kick and a change go to the server from a room alone, never from the lobby or while a leave
/// waits, and a refusal of one waits for the stage, once, while the player stays in his room.
#[test]
fn a_kick_and_a_change_go_to_the_server_from_a_room_and_a_refusal_waits_for_the_stage_once() {
  let mut session = welcomed(false);
  sent(&session);
  let map = arena_protocol::Change::Map(MapId(0));
  session.kick(Id(2));
  session.change(map);
  assert_eq!((sent(&session), session.mode()), (vec![], None));
  session.ask(Asked::Quick);
  hear(&mut session, message(&Server::Entered(room())));
  assert_eq!(session.mode(), Some(Mode::DeathMatch));
  sent(&session);
  let mode = arena_protocol::Change::Mode(Mode::DeathMatch);
  session.kick(Id(2));
  session.change(map);
  session.change(mode);
  assert_eq!(sent(&session), [Client::Kick(Id(2)), Client::Change(map), Client::Change(mode)]);
  hear(&mut session, message(&Server::Declined(Declined::NotCreator)));
  assert_eq!((session.refusal(), session.refusal()), (Some(Declined::NotCreator), None));
  assert_eq!((session.playing(), session.ended()), (true, None));
  session.back();
  sent(&session);
  session.kick(Id(2));
  hear(&mut session, message(&Server::Declined(Declined::Absent)));
  assert_eq!((sent(&session), session.refusal()), (vec![], Some(Declined::Absent)));
}

/// A roster that comes while the leave waits for the server still counts, and the lobby drops it.
/// The lines of the chat of the room and the refusals of the lines of the player wait for the
/// play, in the room and while the leave waits, and the lobby drops them. A line of the player
/// goes to the server only from the room, and he has no team before the first state.
#[test]
fn a_session_keeps_the_last_players_of_its_room_and_drops_them_in_the_lobby() {
  let mut idle = Session::new(Script::new());
  assert_eq!((idle.talked(), idle.team()), (vec![], None));
  let mut session = welcomed(true);
  assert_eq!(session.roster().map(|(_, players)| players), Some(&[][..]));
  let member = |id: u32, name: &str| Member { id: Id(id), name: name.to_owned() };
  let both = vec![member(2, "Bob"), member(4, "Hello")];
  let talk = Talk { channel: Channel::Team, line: "Hi".to_owned() };
  let said = arena_protocol::Heard { name: "Bob".to_owned(), team: None, talk: talk.clone() };
  let line = Server::Heard(said.clone());
  hear(&mut session, message(&Server::Roster(vec![member(4, "Hello")])));
  hear(&mut session, message(&Server::Roster(both.clone())));
  hear(&mut session, message(&line));
  hear(&mut session, message(&Server::Declined(Declined::NoTeam)));
  assert_eq!(session.roster().map(|(_, players)| players), Some(both.as_slice()));
  assert_eq!((session.playing(), session.ended(), session.refusal()), (true, None, None));
  let talked = vec![Talked::Heard(said.clone()), Talked::Declined(Declined::NoTeam)];
  assert_eq!((session.talked(), session.talked(), session.team()), (talked, vec![], None));
  sent(&session);
  session.talk(talk.clone());
  assert_eq!(sent(&session), vec![Client::Talk(talk.clone())]);
  session.back();
  sent(&session);
  session.talk(talk);
  hear(&mut session, message(&line));
  assert_eq!((sent(&session), session.ended(), session.refusal()), (vec![], None, None));
  assert_eq!(session.talked(), vec![Talked::Heard(said)]);
  hear(&mut session, message(&line));
  let three = vec![member(2, "Bob"), member(4, "Hello"), member(5, "Ann")];
  hear(&mut session, message(&Server::Roster(three.clone())));
  assert_eq!(session.roster().map(|(_, players)| players), Some(three.as_slice()));
  hear(&mut session, message(&Server::Lobby(Lobby::default())));
  assert_eq!(session.roster().map(|(_, players)| players), None);
  assert_eq!((session.ended(), session.talked(), session.team()), (None, vec![], None));
  session.ask(Asked::Quick);
  hear(&mut session, message(&Server::Entered(room())));
  assert_eq!(session.roster().map(|(_, players)| players), Some(&[][..]));
}

#[test]
fn a_refusal_gives_its_reason_and_the_session_opens_no_connection_again() {
  let refused = "the server refused the player: ";
  let version = format!("{refused}it speaks another version of the protocol");
  let long = format!("{refused}the name holds more than 12 characters");
  let taken = format!("{refused}a player of the server holds the name Hello");
  let other = Answer::Joined { player: Id(1) };
  for (answer, why) in [
    (welcome(VERSION, Answer::Refused(Refusal::Version)), version.clone()),
    (welcome(VERSION + 1, other), version),
    (welcome(VERSION, Answer::Refused(Refusal::Name(Misnamed::Long))), long),
    (welcome(VERSION, Answer::Refused(Refusal::Taken)), taken),
  ] {
    let mut session = Session::new(Script::new());
    session.join("Hello", true);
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
  session.join("Hello", true);
  hear(&mut session, Heard::Opened);
  hear(&mut session, Heard::Message(vec![0xff, 0xff]));
  let broken = "the server sent bytes that are no message: ";
  let why = session.ended().expect("the link ended");
  assert!(why.starts_with(broken), "{why}");
  session.join("Hello", true);
  hear(&mut session, Heard::Opened);
  let world = World::new(FIRST, Seeded::new(1)).state().clone();
  let state = Shared { map: MapId(0), world, starts: Vec::new(), names: BTreeMap::default() }
    .encode()
    .state(0);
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
    play(&mut session, &net, brawl(step, 1));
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

/// Each other fighter shows between the two states about the shown step, with its figure from
/// the state before it, but a warp, which shows at once at the step at which its trail starts,
/// never as a slide.
#[test]
#[expect(clippy::float_cmp, reason = "a fighter shows at a place of a state or at an exact half")]
fn the_other_fighters_move_between_two_states_about_100_ms_in_the_past_and_jump_when_they_warp() {
  const OTHER: Id = Id(9);
  let net = Net::new(Faults::default());
  net.borrow_mut().rise_at(OTHER, 1, SPAWNS[0]);
  let risen = net.borrow_mut().world().state().step();
  let mut session = connected(&net);
  let (mut fighters, mut halves, mut whole, mut jumps) = (Vec::new(), 0, 0, 0);
  let mut last: Option<(f64, usize)> = None;
  for step in 0..200 {
    assert!(net.borrow_mut().world().intend(OTHER, brawl(step, 1)));
    play(&mut session, &net, idle());
    fighters.push(server(&net, OTHER));
    let Some(scene) = session.scene() else { continue };
    let ids: Vec<Id> = scene.fighters.keys().copied().collect();
    assert_eq!(ids, [ME, OTHER]);
    let at = usize::try_from(state_of(&session).state().step() - risen).expect("a small step");
    assert!(step < 20 || at + 4 <= fighters.len(), "the shown step stays 100 ms behind the server");
    let (shown, from, to) = (&scene.fighters[&OTHER], &fighters[at - 1], fighters.get(at + 1));
    let trails = scene.effects.iter().filter(|spawn| spawn.by == OTHER);
    let trails = trails.filter(|spawn| spawn.effect == Effect::WarpTrail).count();
    if let Some((x, before)) = last {
      let jumped = (shown.x - x).abs() > 100.0;
      assert!(!jumped || trails > before, "step {step}: a warp jumps at the step of its trail");
      jumps += usize::from(jumped);
    }
    last = Some((shown.x, trails));
    if Some(shown) == to && shown != from {
      continue;
    }
    assert_eq!(shown.figure(), from.figure(), "step {step}");
    if shown.x == from.x {
      whole += 1;
    } else {
      let to = to.expect("a fighter between two states");
      assert_eq!(shown.x, from.x + (to.x - from.x) * 0.5, "step {step}");
      halves += 1;
    }
  }
  assert!(halves > 50 && whole > 50 && jumps > 0, "{halves} {whole} {jumps}");
  for _ in 0..30 {
    net.borrow_mut().step();
  }
  let last = net.borrow_mut().world().state().step();
  play(&mut session, &net, idle());
  let shown = state_of(&session).state().step();
  assert_eq!(shown, last - 4, "a client far behind catches up at once");
}

/// The player kills the other fighter with lightnings in a world that ends its rounds at 1 kill:
/// the shown step of the end logs his kill and his win in yellow, and the shown step of the new
/// round, at the end of the pause, shows the other fighter at once at the point where it rose,
/// never as a slide.
#[test]
fn the_end_of_a_round_logs_the_win_and_shows_each_fighter_at_once_where_it_rose() {
  const OTHER: Id = Id(9);
  let net = Net::new(Faults::default());
  {
    let mut server = net.borrow_mut();
    server.world().end_rounds_at(Limits { kills: 1, score: 10 });
    server.rise_at(OTHER, 1, SPAWNS[0]);
    server.name(OTHER, "Other");
  }
  let mut session = seen(&net, 10);
  let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0];
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  let mut won = false;
  for _ in 0..1400 {
    play(&mut session, &net, firing);
    let Some(scene) = session.scene() else { continue };
    let lines = scene.feed.lines();
    if !won {
      if lines.back().is_none_or(|line| line.verb != "won the round") {
        continue;
      }
      let ended: Vec<_> = lines
        .iter()
        .map(|line| (line.subject.clone().unwrap_or_default(), line.verb, line.colour))
        .collect();
      let player = || "Player".to_owned();
      assert_eq!(ended, [(player(), "killed", MINE), (player(), "won the round", MINE)]);
      won = true;
    }
    let shown = &scene.fighters[&OTHER];
    if shown.life != shown.most() {
      continue;
    }
    assert!(SPAWNS.iter().any(|&[x, _]| shown.x.to_bits() == x.to_bits()), "{}", shown.x);
    return;
  }
  panic!("the round ends");
}

/// The player kills the other fighter in [`Mode::DeathMatch`] under the limit of 1 kill, and in
/// [`Mode::TeamDeathMatch`] under the limits of 40 kills and of 10 points, where the limit of score
/// alone ends the round: at the step where the server raises the player at the end of the pause,
/// the predicted fighter of the player shows at that point, with its full life, no kill in
/// [`Mode::DeathMatch`] and the protection of a fighter that rose, since the prediction ends the
/// round at the same kill as the server.
#[test]
fn the_predicted_fighter_of_the_player_shows_at_the_point_where_the_server_raised_it() {
  const OTHER: Id = Id(9);
  let cases = [
    (Mode::DeathMatch, Limits { kills: 1, score: 1000 }, 0),
    (Mode::TeamDeathMatch, Limits { kills: 40, score: 10 }, 1),
  ];
  for (mode, limits, kills) in cases {
    let net = Net::new(Faults::default());
    {
      let mut server = net.borrow_mut();
      server.world().end_rounds_at(limits);
      server.rise_at(OTHER, 1, SPAWNS[0]);
      server.name(OTHER, "Other");
    }
    let mut session = seen(&net, 10);
    net.borrow_mut().world().change(ME, Change::Mode(mode));
    let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0];
    let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
    let (mut wounded, mut raised_at) = (false, None);
    for step in 0..1400 {
      play(&mut session, &net, firing);
      let (raised, other) = (server(&net, ME), server(&net, OTHER));
      if wounded && other.life == other.most() {
        let shown = session.me().expect("the fighter of the client");
        assert!(mode != Mode::DeathMatch || SPAWNS.contains(&[raised.x, raised.y]), "{raised:?}");
        assert_eq!(shown, &raised, "{mode:?} step {step}");
        assert_eq!((shown.life, shown.kills), (shown.most(), kills), "{mode:?}");
        raised_at = Some(step);
        break;
      }
      wounded = other.life < other.most();
    }
    assert!(raised_at.is_some(), "the round ends in {mode:?}");
  }
}

/// In [`Mode::TeamDeathMatch`], the player of the blue fighter asks the red team during the pause
/// that a change of the map starts, on a link with a delay. The client shows his fighter red at
/// the end of the pause from its own prediction, before the server, which raises it red later at
/// the same point, as the client predicted. The team of the player stays the team of the state that
/// the client shows as the server decided it, never of its prediction.
#[test]
fn the_client_predicts_the_rise_of_its_fighter_in_the_team_that_its_player_asked() {
  let net = Net::new(Faults { delay: 6, spread: 0, loss: 0.0 });
  net.borrow_mut().world().play(Mode::TeamDeathMatch);
  let mut session = seen(&net, 20);
  assert_eq!((server(&net, ME).team, session.team()), (Some(Team::Blue), Some(Team::Blue)));
  net.borrow_mut().world().change(ME, Change::Map(FIRST));
  play(&mut session, &net, Intents { team: Some(Team::Red), ..idle() });
  let mut predicted = None;
  for step in 1..1000 {
    play(&mut session, &net, idle());
    let mine = session.me().expect("the fighter of the client");
    if mine.team == Some(Team::Red) && predicted.is_none() {
      assert_eq!(session.team(), Some(Team::Blue));
      predicted = Some((step, [mine.x, mine.y], server(&net, ME).team));
    }
    let theirs = server(&net, ME);
    if theirs.team == Some(Team::Red) {
      let decided = (step, Some((794, [theirs.x, theirs.y], Some(Team::Blue))));
      assert_eq!((step, predicted), decided);
      assert_eq!(step, 799);
      return;
    }
  }
  panic!("the server raises the fighter in the red team");
}

/// The server changes the mode of the room for the player, with no kill: the log shows the line of
/// the change in his colour, the other fighter shows where it stood, since a change of the mode
/// moves no fighter, and the predicted fighter of the player shows where the server holds it.
#[test]
fn a_change_of_the_mode_logs_its_line_and_moves_no_fighter() {
  const FOE: Id = Id(9);
  let net = Net::new(Faults::default());
  {
    let mut server = net.borrow_mut();
    server.rise_at(FOE, 1, SPAWNS[0]);
    server.name(FOE, "Other");
  }
  let mut session = connected(&net);
  for _ in 0..30 {
    play(&mut session, &net, idle());
  }
  let stood = server(&net, FOE).x.to_bits();
  net.borrow_mut().world().change(ME, Change::Mode(Mode::DeathMatch));
  for step in 0..60 {
    play(&mut session, &net, idle());
    let Some(scene) = session.scene() else { continue };
    let Some(last) = scene.feed.lines().back() else { continue };
    assert_eq!(
      (last.subject.as_deref().unwrap_or_default(), last.verb, last.colour),
      ("Player", "changed the mode", MINE)
    );
    assert_eq!(scene.fighters[&FOE].x.to_bits(), stood);
    assert_eq!(session.me(), Some(&server(&net, ME)), "step {step}");
    return;
  }
  panic!("the log shows the change");
}

/// An effect that the fighter of the player starts.
fn air_jump(by: Id) -> Start {
  let at = [SPAWNS[0][0], SPAWNS[0][1]];
  let (rotation, scale_y, wounded, early, impact) = (0.0, 1.0, None, false, None);
  Start::Effect(Cue { effect: Effect::AirJump, at, rotation, scale_y, by, wounded, early, impact })
}

/// A predicted effect of the player that the server confirms plays on, also through the win of a
/// round or a change of the map, whose pause plays on, and a change of the mode, unless the server
/// starts a new round at its step, at the end of a pause, which ends it.
#[test]
fn a_new_round_ends_each_effect_that_the_client_predicted_before_it() {
  let ends = [
    (Vec::new(), true),
    (vec![Start::Line(Line::Won(Id(9)))], true),
    (vec![Start::Line(Line::ChangedMap(Id(9)))], true),
    (vec![Start::Line(Line::ChangedMode(Id(9)))], true),
    (vec![Start::Round], false),
  ];
  for (end, plays) in ends {
    let mut forecast = super::forecast::Forecast::new(ME);
    forecast.step(1, &[air_jump(ME)], 0, FIRST);
    let mut starts = vec![air_jump(ME)];
    starts.extend(end);
    assert_eq!(forecast.decide(1, Some(&starts)).len(), starts.len() - 1);
    assert_eq!(forecast.effects().next().is_some(), plays);
  }
}

/// A take of a flag that the client predicted for its fighter shows once, when the server makes
/// it at the same step. One that the server did not make ends: the server gives its own take of
/// the flag to the shown world, by another fighter at that step or by the fighter of the player at
/// a later step.
#[test]
fn a_take_of_a_flag_that_the_client_predicted_shows_once_and_ends_unless_the_server_makes_it() {
  let taken = |by| Start::Flag(Flagged::Taken { team: Team::Blue, by });
  let mut forecast = super::forecast::Forecast::new(ME);
  forecast.step(1, &[taken(ME)], 0, FIRST);
  assert_eq!(forecast.decide(1, Some(&[taken(ME)])), Vec::new());
  forecast.step(2, &[taken(ME)], 1, FIRST);
  assert_eq!(forecast.decide(2, Some(&[taken(Id(9))])), [taken(Id(9))]);
  assert_eq!(forecast.decide(3, Some(&[taken(ME)])), [taken(ME)]);
}

fn doom(id: u32, by: Id) -> Start {
  Start::Take(Take { pack: Pack { id, kind: PackKind::Doom, x: 0, y: 0 }, by })
}

/// A session of the fighter 4, `Hello`, beside the fighter 5, `Other`, that heard a state of the
/// step 1, then a state of the step 9 whose steps from 2 to 9 started `starts`, which names the
/// fighters of `kept` alone. Each step of the session then shows the next step of the server.
fn started(starts: Vec<Vec<Start>>, kept: &[u32]) -> Scripted {
  let mut world = World::new(FIRST, Seeded::new(1));
  assert!(entered(&mut world));
  heard(world, starts, kept)
}

/// A session of the player 4, `Hello`, in `world`, beside the player 5, `Other`, that heard the
/// state of the next step of the world, then a state of 8 steps later whose steps started
/// `starts`, which names the players of `kept` alone, as [`started`] says.
fn heard(mut world: World<Seeded>, starts: Vec<Vec<Start>>, kept: &[u32]) -> Scripted {
  let mut session = welcomed(true);
  let names = BTreeMap::from([(Id(4), "Hello".to_owned()), (Id(5), "Other".to_owned())]);
  let state = |world: &World<Seeded>, starts, names: BTreeMap<Id, String>| {
    let shared = Shared { map: MapId(0), world: world.state().clone(), starts, names };
    Heard::Message(shared.encode().state(0))
  };
  world.frame();
  hear(&mut session, state(&world, Vec::new(), names.clone()));
  for _ in 0..8 {
    world.frame();
  }
  let kept = names.into_iter().filter(|(id, _)| kept.contains(&id.0)).collect();
  hear(&mut session, state(&world, starts, kept));
  session
}

/// The log of the session, each line with its names, its verb and its colour, and the message of
/// a kill with its age.
type Logs = (Vec<(String, &'static str, Option<String>, [u8; 3])>, Option<(String, u32)>);

fn logs(session: &Scripted) -> Logs {
  let feed = session.scene().expect("the scene").feed;
  let line = |line: &crate::feed::Logged| {
    (line.subject.clone().unwrap_or_default(), line.verb, line.object.clone(), line.colour)
  };
  let said = feed.said().map(|said| (said.name.clone(), said.age));
  (feed.lines().iter().map(line).collect(), said)
}

const MINE: [u8; 3] = [0xfb, 0xf0, 0x9d];
const HURT: [u8; 3] = [0xff, 0x81, 0x81];
const OTHER: [u8; 3] = [0xcc; 3];

fn logged(
  subject: &str,
  verb: &'static str,
  object: Option<&str>,
  colour: [u8; 3],
) -> (String, &'static str, Option<String>, [u8; 3]) {
  (subject.to_owned(), verb, object.map(str::to_owned), colour)
}

/// The shown step 2 plays a doom of the player, his kill of the other fighter and the doom of a
/// fighter that no state named, and the shown step 3 a kill of the player and a fall of the other
/// fighter: each line enters the log in the colour that it has for the player, the log keeps the
/// last 4, and the kill of the player says the name of the fighter that he killed.
#[test]
fn each_line_that_a_shown_step_plays_enters_the_log_in_its_colour_for_the_player() {
  let mut starts = vec![Vec::new(); 8];
  let killed = |by, of| Start::Line(Line::Killed { by: Id(by), of: Id(of) });
  starts[0] = vec![doom(1, Id(4)), Start::Line(Line::Doomed(Id(4))), killed(4, 5)];
  starts[0].push(Start::Line(Line::Doomed(Id(7))));
  starts[1] = vec![killed(5, 4), Start::Line(Line::FellOffMap(Id(5)))];
  let mut session = started(starts, &[4, 5]);
  session.step(idle());
  let lines = vec![
    logged("Hello", "may R.I.P", None, HURT),
    logged("Hello", "killed", Some("Other"), MINE),
    logged("", "may R.I.P", None, OTHER),
  ];
  assert_eq!(logs(&session), (lines.clone(), Some(("Other".to_owned(), 1))));
  session.step(idle());
  let mut lines = lines[1..].to_vec();
  lines.extend([
    logged("Other", "killed", Some("Hello"), HURT),
    logged("Other", "fell off map", None, OTHER),
  ]);
  assert_eq!(logs(&session), (lines, Some(("Other".to_owned(), 2))));
}

/// A level of a kill that the server sends shows the name of its killer and its phrase in place of
/// the message of the kill of the same step, for a fighter that is not the player too, and a level
/// with no phrase changes nothing.
#[test]
fn a_level_that_the_server_sends_shows_its_phrase_in_place_of_the_message_of_a_kill() {
  let mut starts = vec![Vec::new(); 8];
  let killed = |by, of| Start::Line(Line::Killed { by: Id(by), of: Id(of) });
  let streak = |by, level| Start::Streak { by: Id(by), level };
  starts[0] = vec![killed(4, 5), streak(4, Level::First)];
  starts[1] = vec![killed(5, 4), streak(5, Level::Kicking)];
  let mut session = started(starts, &[4, 5]);
  let said = |session: &Scripted| {
    let feed = session.scene().expect("the scene").feed;
    feed.said().map(|said| (said.name.clone(), said.phrase, said.age))
  };
  session.step(idle());
  assert_eq!(said(&session), Some(("Other".to_owned(), None, 1)));
  session.step(idle());
  assert_eq!(said(&session), Some(("Other".to_owned(), Some(" is kicking your asses"), 1)));
}

/// A level of a kill of the fighter of the player that the server sends plays its image from the
/// second frame of the clip at the same step, a level of another fighter changes nothing of it, and
/// a later level of the player shows its own image from the frame that the clip shows.
#[test]
fn a_level_of_a_kill_of_the_player_plays_its_image_for_him_alone() {
  let mut starts = vec![Vec::new(); 8];
  let killed = |by, of| Start::Line(Line::Killed { by: Id(by), of: Id(of) });
  let streak = |by, level| Start::Streak { by: Id(by), level };
  starts[0] = vec![killed(4, 5), streak(4, Level::First)];
  starts[1] = vec![killed(5, 4), streak(5, Level::Devil)];
  starts[2] = vec![killed(4, 5), streak(4, Level::Awesome)];
  let mut session = started(starts, &[4, 5]);
  let image = |session: &Scripted| {
    let clip = session.scene().expect("the scene").image?;
    Some((clip.frame(), clip.named("msg").map(Clip::frame)))
  };
  assert_eq!(image(&session), None);
  let mut shown = Vec::new();
  for _ in 0..3 {
    session.step(idle());
    shown.push(image(&session));
  }
  assert_eq!(shown, [Some((2, Some(1))), Some((3, Some(1))), Some((4, Some(2)))]);
}

/// A state that no longer names the other fighter, who left, still shows his name in each line
/// that names him, since an earlier state named him.
#[test]
fn a_line_keeps_the_name_of_a_fighter_that_left_the_game() {
  let mut starts = vec![Vec::new(); 8];
  starts[0] = vec![Start::Line(Line::Killed { by: Id(5), of: Id(4) })];
  let mut session = started(starts, &[4]);
  session.step(idle());
  let line = logged("Other", "killed", Some("Hello"), HURT);
  assert_eq!(logs(&session), (vec![line], None));
}

/// The first state that the session gets in a room holds a change of the map at its first step and
/// a kill of the player at its last, as when the creator changes the map before the first state of
/// a new room: the shown step starts at that state, and each of its lines enters the log at once.
#[test]
fn the_lines_of_the_first_state_of_a_room_enter_the_log_at_once() {
  let mut session = welcomed(true);
  let mut world = World::new(FIRST, Seeded::new(1));
  assert!(entered(&mut world));
  world.frame();
  world.frame();
  let killed = Start::Line(Line::Killed { by: Id(4), of: Id(5) });
  let starts = vec![vec![Start::Line(Line::ChangedMap(Id(5)))], vec![killed]];
  let names = BTreeMap::from([(Id(4), "Hello".to_owned()), (Id(5), "Other".to_owned())]);
  let shared = Shared { map: MapId(0), world: world.state().clone(), starts, names };
  hear(&mut session, Heard::Message(shared.encode().state(0)));
  let lines = vec![
    logged("Other", "changed the map", None, OTHER),
    logged("Hello", "killed", Some("Other"), MINE),
  ];
  assert_eq!(logs(&session), (lines, Some(("Other".to_owned(), 1))));
}

/// The texts of the notes that the session shows after each of `steps` steps.
fn notes(session: &mut Scripted, steps: usize) -> Vec<Vec<String>> {
  let mut shown = Vec::new();
  for _ in 0..steps {
    session.step(idle());
    let notes = session.scene().expect("the scene").notes.shown();
    shown.push(notes.iter().map(|note| note.text.clone()).collect());
  }
  shown
}

/// A world of `mode` where the player 4 asks `role` and the player 5 the role 2, so that their
/// fighters enter at the next step: the fighter 4 in the blue team and the fighter 5 in the red
/// team in a mode of teams, since the blue team takes the first fighter of a tie.
fn playing_in(mode: Mode, role: u8) -> World<Seeded> {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(mode);
  assert!(joins(&mut world, Id(4), role) && joins(&mut world, Id(5), 2));
  world
}

/// In [`Mode::CaptureTheFlag`], the shown steps take the flag of the player, of the blue team,
/// return it, give the flag of the red team to the player, and capture it: each event shows the
/// note that it has for the player, which takes the place of the note before it. In
/// [`Mode::DeathMatch`], the same events show no note.
#[test]
fn each_event_of_a_flag_of_capture_the_flag_shows_its_note_for_the_team_of_the_player() {
  let mut starts = vec![Vec::new(); 8];
  starts[0] = vec![Start::Flag(Flagged::Taken { team: Team::Blue, by: Id(5) })];
  starts[1] = vec![Start::Flag(Flagged::Returned(Team::Blue))];
  starts[2] = vec![Start::Flag(Flagged::Taken { team: Team::Red, by: Id(4) })];
  starts[3] = vec![Start::Flag(Flagged::Captured(Team::Red))];
  let mut session = heard(playing_in(Mode::CaptureTheFlag, 1), starts.clone(), &[4, 5]);
  let texts = [
    "The enemy has your flag !",
    "Flag returned to its place",
    "You have the enemy flag !",
    "+1 for your team !",
  ];
  assert_eq!(notes(&mut session, 4), texts.map(|text| vec![text.to_owned()]));
  let mut session = heard(playing_in(Mode::DeathMatch, 1), starts, &[4, 5]);
  assert_eq!(notes(&mut session, 4), vec![Vec::<String>::new(); 4]);
}

/// In [`Mode::TeamDeathMatch`], the win of the blue team shows its note to the fighter of the
/// player, but not to a player who watches as a spectator, while the end of a round with no winner
/// shows its note to both, in the place of the note before it.
#[test]
fn the_win_of_a_team_shows_its_note_to_a_fighter_and_not_to_a_spectator() {
  let mut starts = vec![Vec::new(); 8];
  starts[0] = vec![Start::Line(Line::TeamWon(Team::Blue))];
  starts[1] = vec![Start::Line(Line::Ended)];
  let (won, ended) = (vec!["BLUE TEAM WINS".to_owned()], vec!["ROUND ENDED".to_owned()]);
  let mut fighting = heard(playing_in(Mode::TeamDeathMatch, 1), starts.clone(), &[4, 5]);
  assert_eq!(notes(&mut fighting, 2), [won, ended.clone()]);
  let mut watching = heard(playing_in(Mode::TeamDeathMatch, 0), starts, &[4, 5]);
  assert_eq!(notes(&mut watching, 2), [Vec::new(), ended]);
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
  let mut session = started(starts, &[4, 5]);
  let veil: Vec<f64> = (0..15)
    .map(|_| {
      session.step(idle());
      session.scene().expect("the scene").veil
    })
    .collect();
  let fade = [230.0, 205.0, 179.0, 154.0, 128.0, 102.0, 77.0, 51.0, 26.0].map(|step| step / 256.0);
  assert_eq!(veil, [&[0.0], &fade[..3], &fade[..], &[0.0, 0.0]].concat());
}

/// A state comes with what the steps 2 to 9 of the server started, which the client did not
/// predict. A hit of a shot of the other fighter that wounds the fighter of the player plays no
/// counter. A parry of a shot of the fighter of the player at the step 6 plays it from its first
/// frame at the step of the client at which the state comes, while the shown step is 2, and once:
/// the shown step 6 does not play it again, and it hides at its 30th step.
#[test]
fn a_hit_of_the_server_that_the_client_did_not_predict_shows_the_counter_when_its_state_comes() {
  let played = |range: Range<u16>| range.map(Some).collect::<Vec<_>>();
  let once = [played(2..26), vec![Some(25); 5], vec![None; 9]].concat();
  for (start, wanted) in [(hit(Id(5), Some(Id(4))), vec![None; 38]), (hit(Id(4), None), once)] {
    let mut starts = vec![Vec::new(); 8];
    starts[4] = vec![start];
    let mut session = started(starts, &[4, 5]);
    let frames: Vec<Option<u16>> = (0..38)
      .map(|_| {
        session.step(idle());
        session.scene().expect("the scene").hit.map(Clip::frame)
      })
      .collect();
    assert_eq!(frames, wanted, "{start:?}");
  }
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
  Intents { keys, aim: [at[0], at[1] - 150.0], button, slot: 3, role: 1, team: None }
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
  net.borrow_mut().rise_at(THROWER, 1, SPAWNS[0]);
  net.borrow_mut().rise_at(ME, 1, SPAWNS[0]);
  let risen = usize::try_from(net.borrow_mut().world().state().step()).expect("a small step");
  let (mut mine, mut other) = (connected(&net), Session::new(Net::end(&net)));
  other.join("Other", true);
  let (mut poses, mut stun, mut thrown) = (Vec::new(), Vec::new(), None);
  let (mut seen, mut states) = (BTreeSet::new(), BTreeSet::new());
  for step in 0..200 {
    let fighters = net.borrow_mut().world().fighters().clone();
    let [x, y] = fighters.get(&ME).map_or(SPAWNS[0], |me| [me.x, me.y]);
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
    mine.hear();
    mine.step(intents);
    other.hear();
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
    let at = usize::try_from(state_of(&other).state().step()).expect("a small step");
    let recorded = &poses[at - 1 - risen];
    assert_eq!(Some(pose(shown)), *recorded, "step {step}: the other client at the step {at}");
    if state_of(&other).fighters()[&ME].stunned != 0 {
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
/// then shows the step 4 behind the last state, as a client that showed each step would: the
/// line of the doom of the step 100 and of the kill of the step 300 in the log, the message of
/// that kill at the age of 98 steps, the veil of the hit of the step 390 at its eighth frame, no
/// counter of the hit of the player at that step, and no effect of the hit of the step 100.
#[test]
fn a_step_after_a_long_gap_shows_the_last_state_with_no_old_veil_or_effect() {
  let mut session = welcomed(true);
  let mut world = World::new(FIRST, Seeded::new(1));
  assert!(entered(&mut world));
  let names = BTreeMap::from([(Id(4), "Hello".to_owned()), (Id(5), "Other".to_owned())]);
  let old = match hit(Id(5), Some(Id(4))) {
    Start::Effect(cue) => Start::Effect(Cue { at: [300.0, 1700.0], ..cue }),
    start => start,
  };
  let mut starts: BTreeMap<u64, Vec<Start>> = BTreeMap::from([
    (100, vec![doom(1, Id(5)), Start::Line(Line::Doomed(Id(5))), old]),
    (300, vec![Start::Line(Line::Killed { by: Id(4), of: Id(5) })]),
    (390, vec![hit(Id(5), Some(Id(4))), hit(Id(4), Some(Id(5)))]),
  ]);
  let mut gap = Vec::new();
  for step in 1..=401 {
    world.frame();
    if step % 2 == 1 {
      let from = if step == 1 { 1 } else { step - 1 };
      let started = (from..=step).map(|at| starts.remove(&at).unwrap_or_default()).collect();
      let shared = Shared {
        map: MapId(0),
        world: world.state().clone(),
        starts: started,
        names: names.clone(),
      };
      gap.push(Heard::Message(shared.encode().state(0)));
    }
  }
  let first = gap.remove(0);
  hear(&mut session, first);
  session.transport.borrow_mut().heard.push_back(gap);
  session.hear();
  session.step(idle());
  let lines =
    vec![logged("Other", "may R.I.P", None, OTHER), logged("Hello", "killed", Some("Other"), MINE)];
  assert_eq!(logs(&session), (lines, Some(("Other".to_owned(), 98))));
  let scene = session.scene().expect("the scene");
  assert_eq!(state_of(&session).state().step(), 397);
  assert_eq!((scene.veil, scene.hit), (51.0 / 256.0, None));
  assert!(scene.effects.iter().all(|spawn| spawn.clip.x > 600.0), "{:?}", scene.effects);
}

/// What the client shows of its fighter and of what it starts: the fighter as the client predicts
/// it, its shots in flight, its stuck shots, the effects that play and the takes of packs.
#[derive(Debug, PartialEq)]
struct Mine {
  fighter: Fighter,
  shots: Vec<Shot>,
  stuck: Vec<Shot>,
  effects: Vec<Spawn>,
  takes: Vec<Taking>,
}

/// What `session` shows of its fighter [`ME`], once it got a state.
fn mine(session: &Session<End>) -> Option<Mine> {
  let (fighter, scene) = (session.me()?.clone(), session.scene()?);
  let thrown =
    |shots: &[&Shot]| shots.iter().filter(|shot| shot.by == ME).map(|&shot| shot.clone()).collect();
  Some(Mine {
    fighter,
    shots: thrown(&scene.shots),
    stuck: thrown(&scene.stuck),
    effects: scene.effects.iter().map(|&spawn| spawn.clone()).collect(),
    takes: scene.takes.iter().map(|&taking| taking.clone()).collect(),
  })
}

/// The world with no fighter that plays `start` alone, from its first step.
fn playing(start: &Start) -> World<Seeded> {
  let mut world = World::new(FIRST, Seeded::new(0));
  world.start(start);
  world
}

/// Says whether two effects of `shown` stand at the same point with the same turn: one effect that
/// shows twice.
fn twice(shown: &Mine) -> bool {
  let key = |spawn: &Spawn| {
    (spawn.effect, [spawn.clip.x, spawn.clip.y, spawn.clip.rotation].map(f64::to_bits))
  };
  let keys: Vec<_> = shown.effects.iter().map(key).collect();
  keys.iter().enumerate().any(|(at, one)| keys[..at].contains(one))
}

/// The steps after the first step of the server that applied intents of the player, or after a
/// later step that applied none, in which the client can still predict from a state before it, and
/// the server applies each later step of intents a step after the client predicts it.
const LATE: u64 = 20;

/// Plays 800 steps of a player of `role` on a server with a delay of 100 ms, a spread and losses,
/// as [`what_the_fighter_of_the_player_starts_shows_at_the_step_of_its_key_and_once`] says. Gives
/// the server, and what the client showed at each of its steps from the sequence 1, after none at
/// the sequence 0.
fn raid(role: u8) -> (Rc<RefCell<Net>>, Vec<Option<Mine>>) {
  let net = Net::new(Faults { delay: 4, spread: 2, loss: 0.1 });
  net.borrow_mut().world().place(Placing::Air(PackKind::Heal));
  net.borrow_mut().rise_at(ME, role, SPAWNS[0]);
  let mut session = connected(&net);
  let (mut shown, mut stopped) = (vec![None], None);
  for step in 0..800 {
    if session.me().is_some_and(|me| me.x >= 1830.0) {
      stopped.get_or_insert(step);
    }
    let mut intents = brawl(step, role);
    intents.keys[Key::Right as usize] = stopped.is_none();
    intents.keys[Key::Left as usize] = false;
    let free = stopped.is_none_or(|at| step > at + 120);
    intents.keys[Key::Special as usize] = free && step % 30 == 5;
    intents.button &= free;
    if let Some(me) = session.me() {
      intents.aim = [me.x + 400.0, me.y - 100.0];
    }
    let jump = stopped.map_or(step % 40 == 10, |at| step > at + 15 && step % 60 < 3);
    intents.keys[Key::Up as usize] = jump;
    play(&mut session, &net, intents);
    if session.connected() {
      shown.push(mine(&session));
    }
  }
  (net, shown)
}

/// Says whether the client predicts `start` of its fighter [`ME`]: each effect but a hit, each take
/// of a pack and each take of a flag.
fn foreseen(start: &Start) -> bool {
  match start {
    Start::Effect(cue) => cue.by == ME && !cue.hit(),
    Start::Take(Take { by, .. }) | Start::Flag(Flagged::Taken { by, .. }) => *by == ME,
    Start::Burst { .. } | Start::Line(_) | Start::Flag(_) | Start::Streak { .. } | Start::Round => {
      false
    }
  }
}

/// For each role, on a server with a delay of 100 ms, a spread and losses, the player runs to the
/// right under the heal of the air at x 1894, aims ahead, jumps, plays the special of the role and
/// shoots with each weapon, then stops and jumps into the heal, and plays his special and shoots
/// again. Each step of the server that applied the step of intents `n` of the player made what the
/// client showed at its step `n`, when it played the key: the same fighter, the same shots and the
/// same stuck shots, and each effect and each take of a pack that the fighter started there, at its
/// first frame. A step of the server that applies no intents of the player, as a loss makes, puts
/// the server a step behind the client for [`LATE`] steps. No effect shows twice.
#[test]
fn what_the_fighter_of_the_player_starts_shows_at_the_step_of_its_key_and_once() {
  for role in 1..=3 {
    let (net, shown) = raid(role);
    let (mut steps, mut shots, mut effects, mut takes, mut skipped) = (0, 0, 0, 0, None);
    for played in &net.borrow().played {
      let step = played.state.step();
      let Some(&sequence) = played.applied.get(&ME) else {
        skipped = skipped.map(|_| step);
        continue;
      };
      skipped = skipped.or(Some(step));
      let at = usize::try_from(sequence).expect("a small sequence");
      let Some(shown) = &shown[at] else { continue };
      if skipped.is_some_and(|skipped| step < skipped + LATE) {
        continue;
      }
      let world = World::from_state(FIRST, played.state.clone());
      let thrown =
        |shots: &[Shot]| shots.iter().filter(|shot| shot.by == ME).cloned().collect::<Vec<_>>();
      assert_eq!(&shown.fighter, &world.fighters()[&ME], "role {role}, step {step}");
      assert_eq!(
        (&shown.shots, &shown.stuck),
        (&thrown(world.shots()), &thrown(world.stuck())),
        "role {role}, step {step}"
      );
      for start in played.started.iter().filter(|start| foreseen(start)) {
        let world = playing(start);
        let found = world.effects().iter().all(|spawn| shown.effects.contains(spawn))
          && world.takes().iter().all(|taking| shown.takes.contains(taking));
        assert!(found, "role {role}, step {step}: {start:?}");
        effects += world.effects().len();
        takes += world.takes().len();
      }
      shots += usize::from(!shown.shots.is_empty());
      steps += 1;
    }
    assert!(shown.iter().flatten().all(|shown| !twice(shown)), "role {role}");
    let counts = (steps, shots > 0, effects > 0, takes > 0);
    assert!(counts.0 > 700 && counts.1 && counts.2 && counts.3, "role {role}: {counts:?}");
  }
}

/// The intents of the step `step` of a fighter that runs to the right and jumps onto the platform
/// of the heal of the spot at x 700, with no key to the right in the steps of `pause`, from 0. It
/// takes the heal at its 48th step with no pause, at its 51st with a pause from 36 to 42, and never
/// with a pause from 36 on.
fn route(step: u32, pause: Range<u32>) -> Intents {
  let mut intents = idle();
  intents.keys[Key::Right as usize] = step < 56 && !pause.contains(&step);
  intents.keys[Key::Up as usize] = (27..37).contains(&step);
  intents
}

/// The sequence of the last step of intents of `session`.
fn sequence(session: &Session<End>) -> u32 {
  session.room().map_or(0, |(_, playing)| playing.sequence)
}

/// The player runs to the heal of the spot at x 700 and takes it at his 48th step, with a delay of
/// 200 ms. Another fighter runs five steps ahead of him on the server, stops, and runs again at
/// its step 42, which the client does not know yet when it predicts the take of the player: the
/// other takes the heal first. The client shows the take of the player from the step of his key,
/// then, at the shown step of the take of the other, the take of the other from its first frame,
/// one take at a time, and the heal never stands again.
#[test]
fn a_pack_that_another_fighter_takes_first_plays_the_take_of_that_fighter() {
  const OTHER: Id = Id(9);
  let net = Net::new(Faults { delay: 8, spread: 0, loss: 0.0 });
  net.borrow_mut().world().place(Placing::Spots);
  net.borrow_mut().rise_at(OTHER, 1, SPAWNS[0]);
  let mut session = seen(&net, 20);
  let first = sequence(&session) + 1;
  let mut frames = Vec::new();
  for step in 0..120 {
    let played = net.borrow().played.last().and_then(|played| played.applied.get(&ME)).copied();
    let ahead = (played.unwrap_or(0) + 1 + 5).checked_sub(first);
    let theirs = ahead.map_or_else(idle, |ahead| route(ahead, 36..42));
    assert!(net.borrow_mut().world().intend(OTHER, theirs));
    play(&mut session, &net, route(step, 0..0));
    let scene = session.scene().expect("the scene");
    let stands = scene.packs.iter().any(|pack| pack.id == 0);
    let takes = scene.takes.iter().filter(|taking| taking.pack.id == 0);
    frames.push((stands, takes.map(|taking| taking.clip.frame()).collect::<Vec<u16>>()));
  }
  let net = net.borrow();
  let started = net.played.iter().flat_map(|played| &played.started);
  let takers: Vec<Id> = started
    .filter_map(|start| match start {
      Start::Take(take) if take.pack.id == 0 => Some(take.by),
      _ => None,
    })
    .collect();
  assert_eq!(takers, [OTHER]);
  let shown = frames.iter().position(|(_, takes)| !takes.is_empty()).expect("a take shows");
  assert_eq!(shown, 47, "the take of the player shows at the 48th step of his route");
  assert!(frames[shown - 5..shown].iter().all(|(stands, _)| *stands));
  assert!(frames[shown..].iter().all(|(stands, takes)| !stands && takes.len() <= 1));
  let playing: Vec<u16> =
    frames[shown..].iter().filter_map(|(_, takes)| takes.first().copied()).collect();
  let starts = playing.iter().filter(|&&frame| frame == 2).count();
  assert_eq!((playing[0], starts), (2, 2), "{playing:?}");
}

/// The steps from the step at which the player presses his special until the effects of his
/// fighter end on the client, and until the world of the shown steps first plays one of them, as
/// the client drew them before it predicted them.
fn warp(session: &mut Session<End>, net: &Rc<RefCell<Net>>) -> (u32, Option<u32>) {
  play(session, net, holding(Key::Special));
  let (mut lasted, mut shown) = (0, None);
  for step in 0..60 {
    let show = session
      .room()
      .and_then(|(_, playing)| playing.seen.as_ref())
      .map(|seen| seen.timeline.show());
    let theirs = show.expect("the client got a state").effects().iter().any(|spawn| spawn.by == ME);
    if theirs {
      shown.get_or_insert(step);
    }
    if mine(session).is_some_and(|mine| !mine.effects.is_empty()) {
      lasted = step + 1;
    }
    play(session, net, idle());
  }
  (lasted, shown)
}

/// With a delay of 100 ms, the trail and the thrusts of a warp of the player show at the step of
/// his key and play whole, from the predicted world, and the world of the shown steps, from which
/// the client drew them before it predicted them, never plays them: it started them 12 steps,
/// 300 ms, after the step of the key. A server that applies no intents of the player makes no warp
/// of his: the client ends the trail at once when the shown step passes the step of the warp,
/// before the end of its clip.
#[test]
fn a_warp_of_the_player_shows_at_the_step_of_its_key_and_ends_when_the_server_did_not_make_it() {
  let net = Net::new(Faults { delay: 4, spread: 0, loss: 0.0 });
  let mut session = seen(&net, 40);
  assert_eq!(warp(&mut session, &net), (11, None));
  let net = Net::new(Faults::default());
  let mut session = seen(&net, 40);
  net.borrow_mut().deaf = true;
  assert_eq!(warp(&mut session, &net), (5, None));
}

/// The world that `session` predicts.
fn predicted(session: &Session<End>) -> &World<Seeded> {
  &session
    .room()
    .and_then(|(_, playing)| playing.seen.as_ref())
    .expect("the client got a state")
    .predicted
}

/// The fighter that the lightning of [`ME`] strikes.
const TARGET: Id = Id(9);

/// What goes wrong while the player fires his lightning.
#[derive(Clone, Copy, PartialEq)]
enum Mishap {
  None,
  /// The target leaves the server at the step of the client at which he fires.
  Leaves,
}

/// Plays 60 steps of the client on `net`, whose player of the role 3 stands beside [`TARGET`] and
/// fires his lightning at it in the steps of `firing`, as `mishap` says. Gives, for each step, the
/// frame of the counter and, when the predicted world struck another fighter at that step, its
/// step.
fn strike(
  session: &mut Session<End>,
  net: &Rc<RefCell<Net>>,
  mishap: Mishap,
  firing: Range<u32>,
) -> Vec<(Option<u16>, Option<u64>)> {
  let lives = |session: &Session<End>| -> Vec<u32> {
    let fighters = predicted(session).fighters().iter();
    fighters.filter(|&(&id, _)| id != ME).map(|(_, fighter)| fighter.life).collect()
  };
  let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0];
  let mut shown = Vec::new();
  for step in 0..60 {
    let button = firing.contains(&step);
    if mishap == Mishap::Leaves && step == 10 {
      net.borrow_mut().leave(TARGET);
    }
    session.hear();
    let before = lives(session);
    session.step(Intents { keys: [false; 5], aim, button, slot: 2, role: 3, team: None });
    let fell = lives(session).iter().zip(&before).any(|(after, before)| after < before);
    let at = fell.then(|| predicted(session).state().step());
    net.borrow_mut().step();
    shown.push((session.scene().expect("the scene").hit.map(Clip::frame), at));
  }
  shown
}

/// The steps at which the server started a hit of a shot of [`ME`].
fn hits(net: &Rc<RefCell<Net>>) -> Vec<u64> {
  let net = net.borrow();
  let mine = |played: &&super::fake::Played| {
    played
      .started
      .iter()
      .any(|start| matches!(start, Start::Effect(cue) if cue.hit() && cue.by == ME))
  };
  net.played.iter().filter(mine).map(|played| played.state.step()).collect()
}

/// With a delay of 100 ms, the player fires his lightning at another fighter. "HIT!" plays from its
/// first frame at the step of the client at which the predicted world strikes, with no delay, and
/// once: the new states that the client hears before the shown step reaches the hit make it
/// predict again and play no hit twice, the server makes the hit at the same step, and the shown
/// step that reaches it plays it no more. The counter hides at its 30th step.
#[test]
fn a_predicted_hit_shows_the_counter_at_its_step_and_once() {
  let net = Net::new(Faults { delay: 4, spread: 0, loss: 0.0 });
  net.borrow_mut().rise_at(ME, 3, SPAWNS[0]);
  net.borrow_mut().rise_at(TARGET, 1, SPAWNS[0]);
  let mut session = seen(&net, 40);
  let shown = strike(&mut session, &net, Mishap::None, 10..11);
  let struck: Vec<(usize, u64)> =
    shown.iter().enumerate().filter_map(|(at, (_, step))| Some((at, (*step)?))).collect();
  let [(at, step)] = struck[..] else { panic!("one strike: {struck:?}") };
  assert_eq!(hits(&net), [step], "the server strikes at the predicted step");
  let frames: Vec<Option<u16>> = shown.iter().map(|(frame, _)| *frame).collect();
  let played = (2..26).map(Some).collect::<Vec<_>>();
  let wanted = [vec![None; at], played, vec![Some(25); 5], vec![None; 31 - at]].concat();
  assert_eq!(frames, wanted);
}

/// With a delay of 100 ms, the other fighter leaves the server at the step at which the player
/// fires his lightning at it, which the client does not know yet: "HIT!" plays from the step at
/// which the predicted world strikes, and ends at once when the shown step passes that step, since
/// the server made no hit.
#[test]
fn a_predicted_hit_that_the_server_did_not_make_ends_the_counter() {
  let net = Net::new(Faults { delay: 4, spread: 0, loss: 0.0 });
  net.borrow_mut().rise_at(ME, 3, SPAWNS[0]);
  net.borrow_mut().rise_at(TARGET, 1, SPAWNS[0]);
  let mut session = seen(&net, 40);
  let shown = strike(&mut session, &net, Mishap::Leaves, 10..11);
  let strikes: Vec<(usize, u64)> =
    shown.iter().enumerate().filter_map(|(at, (_, step))| Some((at, (*step)?))).collect();
  let [(at, _)] = strikes[..] else { panic!("one strike: {strikes:?}") };
  let frames: Vec<Option<u16>> = shown.iter().map(|(frame, _)| *frame).collect();
  let played = (2..14).map(Some).collect::<Vec<_>>();
  assert_eq!(frames, [vec![None; at], played, vec![None; 48 - at]].concat(), "{strikes:?}");
  assert_eq!(hits(&net), []);
}
/// With a delay of 2 steps, a spread of 6 and a loss of 30 percent, the player fires his lightning
/// at another fighter from the step 10, and the server strikes it each 4 steps. A step of intents
/// that comes late or never lets the server play a step with no new intents of the player, so a
/// new state moves the predicted world ahead: it jumps over the hit of the server at the step 145,
/// and it strikes the step 133 at three steps of the client. "HIT!" plays from its first frame at
/// each step of the client at which the predicted world strikes a step that it did not strike
/// before, and at the step 52 of the client, whose state brings the hit 145, which the client did
/// not predict at a step of its own.
#[test]
fn a_late_step_of_intents_plays_hit_with_the_state_of_a_hit_that_the_client_jumped_over() {
  let net = Net::new(Faults { delay: 2, spread: 6, loss: 0.3 });
  net.borrow_mut().rise_at(ME, 3, SPAWNS[0]);
  net.borrow_mut().rise_at(TARGET, 1, SPAWNS[0]);
  let mut session = seen(&net, 70);
  let shown = strike(&mut session, &net, Mishap::None, 10..60);
  let strikes: Vec<(usize, u64)> =
    shown.iter().enumerate().filter_map(|(at, (_, step))| Some((at, (*step)?))).collect();
  let played = shown.iter().enumerate().filter(|(_, (frame, _))| *frame == Some(2));
  let starts: Vec<usize> = played.map(|(at, _)| at).collect();
  assert_eq!(hits(&net), [109, 113, 117, 121, 125, 129, 133, 137, 141, 145]);
  let predicted = [
    (14, 109),
    (18, 113),
    (22, 117),
    (26, 121),
    (30, 125),
    (34, 129),
    (38, 133),
    (40, 133),
    (41, 133),
    (45, 137),
    (49, 141),
  ];
  assert_eq!(strikes, predicted);
  assert_eq!(starts, [14, 18, 22, 26, 30, 34, 38, 45, 49, 52]);
}

/// The client draws the map of its room: the grey map of the room that it entered, then Dusk
/// Valley, then the grey map again, each from the first state that it shows at or after the step
/// where the server changed the map, in the world that it shows and in its prediction.
#[test]
fn the_client_follows_the_map_of_its_room_after_each_change_of_the_map() {
  let net = Net::new(Faults { delay: 6, spread: 0, loss: 0.0 });
  let mut session = seen(&net, 20);
  assert_eq!(session.map(), Some(FIRST));
  for map in [MapId(1), MapId(0)] {
    let (_, wanted) = map.map().expect("a map of the game");
    session.change(arena_protocol::Change::Map(map));
    let mut changed = None;
    for _ in 0..100 {
      if session.map() == Some(wanted) {
        break;
      }
      play(&mut session, &net, idle());
      let server = net.borrow_mut().world().map() == wanted;
      changed = changed.or_else(|| server.then(|| net.borrow_mut().world().state().step()));
    }
    let changed = changed.expect("the server changes the map");
    let shown = state_of(&session);
    assert_eq!((shown.map(), shown.state().step() >= changed), (wanted, true), "{map:?}");
    let seen = session.room().and_then(|(_, playing)| playing.seen.as_ref());
    assert_eq!(seen.expect("the client got a state").predicted.map(), wanted, "{map:?}");
  }
}
