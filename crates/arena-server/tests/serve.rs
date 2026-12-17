//! The server on a free port of this machine, in the process of the test, with clients that speak
//! to it over a WebSocket.
#![expect(
  clippy::expect_used,
  reason = "a test fails at once when the server does not answer as its clients need"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "each test starts a runtime of its own on its thread and blocks on it until it ends"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::ErrorKind;
use std::net::SocketAddr;
use std::process::Command;
use std::time::Duration;

use arena_protocol::{
  Answer, Change, Client, Declined, Hello, KILLS, LIMITS, Lobby, MapId, Member, Mode, REPEATS,
  Refusal, Room, RoomId, SCORES, Said, Server, Settings, Shared, State, Steps, VERSION, Welcome,
};
use arena_server::{Error, run, serve};
use arena_sim::map::FIRST;
use arena_sim::moves::{
  Fighter, Id, Impact, Intents, Key, Limits, Line, Pack, PackKind, Placing, SPAWNS, Spray, Start,
  Take, Team, World,
};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, sleep, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

/// The longest wait of a test for the server, which a loaded machine does not cross.
const LIMIT: Duration = Duration::from_secs(60);

const BLUE: Option<Team> = Some(Team::Blue);
const RED: Option<Team> = Some(Team::Red);

/// The time after which the server takes out a client whose connection sends nothing, not even the
/// pong of a ping.
const SILENCE: Duration = Duration::from_secs(5);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn started() -> SocketAddr {
  served(Placing::Spots).await
}

/// The address of a server whose rooms place their packs as `placing` says.
async fn served(placing: Placing) -> SocketAddr {
  let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port binds");
  let address = listener.local_addr().expect("a bound port has an address");
  tokio::spawn(serve(listener, placing));
  address
}

async fn connected(address: SocketAddr) -> Socket {
  let url = format!("ws://{address}");
  let (socket, _) =
    timeout(LIMIT, connect_async(url)).await.expect("in time").expect("a WebSocket");
  socket
}

async fn send(socket: &mut Socket, message: &Client) {
  socket.send(Message::binary(message.encode())).await.expect("the server reads");
}

/// The next message of the server. The socket answers each ping of the server as it reads it.
async fn received(socket: &mut Socket) -> Server {
  let binary = async {
    loop {
      if let Message::Binary(bytes) = socket.next().await.expect("open").expect("read") {
        return bytes;
      }
    }
  };
  let bytes = timeout(LIMIT, binary).await.expect("in time");
  Server::decode(&bytes).expect("a message of the protocol")
}

/// The answer of the server to a hello of `version`, whose name is `name`.
async fn hello(socket: &mut Socket, version: u16, name: &str) -> Answer {
  send(socket, &Client::Hello(Hello { version, name: name.to_owned() })).await;
  match received(socket).await {
    Server::Welcome(Welcome { version: VERSION, answer }) => answer,
    other => panic!("{other:?}"),
  }
}

/// The id of a player that signs in as `name` and quick joins a room, where he is a spectator.
async fn joined(socket: &mut Socket, name: &str) -> Id {
  let player = match hello(socket, VERSION, name).await {
    Answer::Joined { player, .. } => player,
    Answer::Refused(refusal) => panic!("{refusal:?}"),
  };
  send(socket, &Client::QuickJoin).await;
  loop {
    match received(socket).await {
      Server::Entered(_) => return player,
      Server::Lobby(_) => {}
      other => panic!("{other:?}"),
    }
  }
}

/// The next state that `socket` receives. A roster of its room before it passes, since a test of
/// the world reads none.
async fn state(socket: &mut Socket) -> State {
  loop {
    match received(socket).await {
      Server::State(state) => return *state,
      Server::Roster(_) => {}
      other => panic!("{other:?}"),
    }
  }
}

/// The next message that `socket` receives that is neither a state nor a roster of its room.
async fn told(socket: &mut Socket) -> Server {
  loop {
    let message = heard(socket).await;
    if !matches!(message, Server::Roster(_)) {
      return message;
    }
  }
}

/// The players of the room of `socket`, from the next message that it receives that is no state.
async fn roster(socket: &mut Socket) -> Vec<Member> {
  match heard(socket).await {
    Server::Roster(roster) => roster,
    other => panic!("{other:?}"),
  }
}

/// The next message that `socket` receives that is no state.
async fn heard(socket: &mut Socket) -> Server {
  let waited = async {
    loop {
      let message = received(socket).await;
      if !matches!(message, Server::State(_)) {
        return message;
      }
    }
  };
  timeout(LIMIT, waited).await.expect("the message comes in time")
}

/// A name of letters alone: `prefix`, then each digit of `number` as a letter, `a` for 0.
fn lettered(prefix: &str, number: u64) -> String {
  let digits = number.to_string();
  let letters = digits.bytes().map(|digit| char::from(b'a' + digit - b'0'));
  format!("{prefix}{}", letters.collect::<String>())
}

/// A client whose player signs in as `name`, and his id.
async fn signed(address: SocketAddr, name: &str) -> (Socket, Id) {
  let mut socket = connected(address).await;
  let hello = Hello { version: VERSION, name: name.to_owned() };
  send(&mut socket, &Client::Hello(hello)).await;
  match received(&mut socket).await {
    Server::Welcome(Welcome { answer: Answer::Joined { player, .. }, .. }) => (socket, player),
    other => panic!("{other:?}"),
  }
}

/// The next message that `socket` receives, which is the lobby.
async fn lobby(socket: &mut Socket) -> Lobby {
  match received(socket).await {
    Server::Lobby(lobby) => lobby,
    other => panic!("{other:?}"),
  }
}

/// The room that the player of `socket` enters when he sends `request` from the lobby.
async fn entered(socket: &mut Socket, request: &Client) -> Room {
  send(socket, request).await;
  match received(socket).await {
    Server::Entered(room) => room,
    other => panic!("{other:?}"),
  }
}

/// The room `id` of the default settings under `name`, as the lobby lists it.
fn room(id: u64, name: &str, creator: &str, players: u8) -> Room {
  let (settings, creator) = (Settings::new(name.to_owned()), creator.to_owned());
  Room { id: RoomId(id), settings, creator, players }
}

/// A create of a room of the default settings under `name`.
fn create(name: &str) -> Client {
  Client::Create(Settings::new(name.to_owned()))
}

fn listed(rooms: Vec<Room>, players: &[&str]) -> Lobby {
  Lobby { rooms, players: players.iter().map(|&name| name.to_owned()).collect() }
}

fn said(name: &str, line: &str) -> Said {
  Said { name: name.to_owned(), line: line.to_owned() }
}

/// Reads `socket` until the test ends, so that it answers each ping of the server and its player
/// stays.
fn kept(mut socket: Socket) {
  tokio::spawn(async move { while let Some(Ok(_)) = socket.next().await {} });
}

/// The first state that `socket` receives for which `done` holds.
async fn until(socket: &mut Socket, mut done: impl FnMut(&State) -> bool) -> State {
  let waited = async {
    loop {
      let state = state(socket).await;
      if done(&state) {
        return state;
      }
    }
  };
  timeout(LIMIT, waited).await.expect("the state comes in time")
}

fn fighters(shared: &Shared) -> BTreeMap<Id, Fighter> {
  World::from_state(FIRST, shared.world.clone()).fighters().clone()
}

/// The players of the world of `state`: each fighter and each spectator.
fn ids(state: &State) -> BTreeSet<Id> {
  let world = World::from_state(FIRST, state.shared.world.clone());
  world.fighters().keys().chain(world.spectators().keys()).copied().collect()
}

fn spectators(state: &State) -> BTreeSet<Id> {
  World::from_state(FIRST, state.shared.world.clone()).spectators().keys().copied().collect()
}

/// The intents of a player who asks `role` and holds no key.
fn still(role: u8) -> Intents {
  Intents {
    keys: [false; 5],
    aim: [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0],
    button: false,
    slot: 1,
    role,
    team: None,
  }
}

/// Sends from `socket` the intents of the step `sequence`, which ask `role` for the spectator `id`,
/// and gives the first state in which his fighter stands.
async fn fight(socket: &mut Socket, id: Id, role: u8, sequence: u32) -> State {
  send(socket, &Client::Intents(Steps { sequence, intents: [still(role); REPEATS] })).await;
  until(socket, |state| fighters(&state.shared).contains_key(&id)).await
}

/// Asks `role` for the spectator `id` of the room `room`, and takes him out of the room and back in
/// to ask it again, until his fighter enters at the x `x`, which is the x of a spawn. Gives the
/// first state in which it stands there. A spawn comes from the chance of the world, so a test puts
/// a fighter where another stands this way.
async fn beside(socket: &mut Socket, id: Id, room: RoomId, role: u8, x: f64) -> State {
  let mut state = fight(socket, id, role, 1).await;
  while (fighters(&state.shared)[&id].x - x).abs() > 0.5 {
    send(socket, &Client::Leave).await;
    assert!(matches!(told(socket).await, Server::Lobby(_)));
    entered(socket, &Client::Join(room)).await;
    state = fight(socket, id, role, 1).await;
  }
  state
}

/// The point at which the fighter `id` of `state` aims to strike a fighter that stands where it
/// stands: 100 units to its right and 109 over its feet.
fn aimed(state: &State, id: Id) -> [f64; 2] {
  let fighter = &fighters(&state.shared)[&id];
  [fighter.x + 100.0, fighter.y - 109.0]
}

/// The fighters `shooter` of `one`, of the role 3, and `target` of `two`, of the role 1, side by
/// side in the room `room`, with the state of `two` in which both stand there. Each socket has read
/// a state in which both stand by then, since a step of the server can come while `target` is
/// still out of the room, so the next state of either holds both fighters.
async fn paired(
  (one, shooter): (&mut Socket, Id),
  (two, target): (&mut Socket, Id),
  room: RoomId,
) -> State {
  let x = fighters(&fight(one, shooter, 3, 1).await.shared)[&shooter].x;
  let mut side = beside(two, target, room, 1, x).await;
  let step = side.shared.world.step();
  let both = |state: &State| {
    let all = fighters(&state.shared);
    state.shared.world.step() >= step && all.contains_key(&shooter) && all.contains_key(&target)
  };
  if !both(&side) {
    side = until(two, both).await;
  }
  until(one, both).await;
  side
}

/// The intents of a player of the role 1 that runs to the right.
fn running() -> Intents {
  let mut keys = [false; 5];
  keys[Key::Right as usize] = true;
  Intents {
    keys,
    aim: [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0],
    button: false,
    slot: 1,
    role: 1,
    team: None,
  }
}

fn steps(sequence: u32) -> Client {
  Client::Intents(Steps { sequence, intents: [running(); 3] })
}

/// Two players enter a room as spectators, and each sees the fighter that the other asks.
#[tokio::test]
async fn two_clients_join_and_each_sees_the_fighter_of_the_other() {
  let address = started().await;
  let (mut one, mut two) = (connected(address).await, connected(address).await);
  assert_eq!(joined(&mut one, "One").await, Id(1));
  assert_eq!(joined(&mut two, "Two").await, Id(2));
  for socket in [&mut one, &mut two] {
    let both = until(socket, |state| ids(state).len() == 2).await;
    assert_eq!(spectators(&both), BTreeSet::from([Id(1), Id(2)]));
  }
  fight(&mut one, Id(1), 1, 1).await;
  fight(&mut two, Id(2), 3, 1).await;
  for socket in [&mut one, &mut two] {
    let state = until(socket, |state| fighters(&state.shared).len() == 2).await;
    let roles: Vec<(Id, u8)> =
      fighters(&state.shared).iter().map(|(&id, fighter)| (id, fighter.role)).collect();
    assert_eq!(roles, [(Id(1), 1), (Id(2), 3)]);
    let names = BTreeMap::from([(Id(1), "One".to_owned()), (Id(2), "Two".to_owned())]);
    assert_eq!(state.shared.names, names);
  }
}

/// Two players create rooms, and another joins the first by its id. The lobby tells each change to
/// each player in it, and each room sends the state of its own world to its own players alone.
#[tokio::test]
async fn players_create_rooms_and_join_one_by_its_id_and_each_room_is_apart() {
  let address = started().await;
  let (mut one, _) = signed(address, "One").await;
  assert_eq!(lobby(&mut one).await, listed(Vec::new(), &["One"]));
  let (mut two, _) = signed(address, "Two").await;
  let both = listed(Vec::new(), &["One", "Two"]);
  assert_eq!((lobby(&mut one).await, lobby(&mut two).await), (both.clone(), both));
  let first = room(1, "First", "One", 1);
  assert_eq!(entered(&mut one, &create("First")).await, first);
  assert_eq!(lobby(&mut two).await, listed(vec![first], &["Two"]));
  let first = room(1, "First", "One", 2);
  assert_eq!(entered(&mut two, &Client::Join(RoomId(1))).await, first);
  let (mut three, _) = signed(address, "Three").await;
  assert_eq!(lobby(&mut three).await, listed(vec![first], &["Three"]));
  assert_eq!(entered(&mut three, &create("First")).await, room(2, "First", "Three", 1));
  let names = |state: &State| state.shared.names.values().cloned().collect::<Vec<_>>();
  for socket in [&mut one, &mut two] {
    let state = until(socket, |state| ids(state).len() == 2).await;
    assert_eq!(names(&state), ["One", "Two"]);
  }
  until(&mut three, |state| {
    assert_eq!((ids(state), names(state)), (BTreeSet::from([Id(3)]), vec!["Three".to_owned()]));
    state.shared.world.step() > 10
  })
  .await;
}

/// A quick join takes a room with a free place, else creates one of the default settings, whose
/// name comes from the seeded source of the server. A join of a full room or of an unknown room is
/// declined, and the player stays in the lobby.
#[tokio::test]
async fn a_quick_join_takes_a_free_place_else_creates_a_room_and_a_full_or_unknown_room_is_declined()
 {
  let address = started().await;
  for number in 1..=10 {
    let (mut socket, _) = signed(address, &lettered("Player", u64::from(number))).await;
    lobby(&mut socket).await;
    let joined = room(1, "Misty Harbor", "Playerb", number);
    assert_eq!(entered(&mut socket, &Client::QuickJoin).await, joined);
    kept(socket);
  }
  let (mut late, _) = signed(address, "Late").await;
  let full = room(1, "Misty Harbor", "Playerb", 10);
  assert_eq!(lobby(&mut late).await, listed(vec![full], &["Late"]));
  for (id, declined) in [(1, Declined::Full), (2, Declined::Unknown)] {
    send(&mut late, &Client::Join(RoomId(id))).await;
    assert_eq!(received(&mut late).await, Server::Declined(declined));
  }
  let made = entered(&mut late, &Client::QuickJoin).await;
  assert_eq!(made, room(2, "Hidden Forge", "Late", 1));
}

/// A player creates a room with each value of each setting, and the name of each loses the spaces
/// at its two ends. The other player, in the lobby, sees each room with its settings and its map.
#[tokio::test]
async fn a_player_creates_a_room_with_each_setting_and_the_lobby_lists_it_with_its_map() {
  let address = started().await;
  let (mut one, _) = signed(address, "One").await;
  lobby(&mut one).await;
  let (mut two, _) = signed(address, "Two").await;
  let both = listed(Vec::new(), &["One", "Two"]);
  assert_eq!((lobby(&mut one).await, lobby(&mut two).await), (both.clone(), both));
  let back = listed(Vec::new(), &["Two", "One"]);
  for ((count, &limit), id) in LIMITS.iter().enumerate().zip(1..) {
    let name = format!("{}{count}", "R".repeat(49));
    let (kills, score, packs) = (KILLS[count % KILLS.len()], SCORES[count % 6], count % 2 == 0);
    let settings = Settings { limit, kills, score, packs, ..Settings::new(name) };
    let typed = Settings { name: format!("  {}  ", settings.name), ..settings.clone() };
    let made = Room { id: RoomId(id), settings, creator: "One".to_owned(), players: 1 };
    assert_eq!(entered(&mut one, &Client::Create(typed)).await, made);
    assert_eq!(lobby(&mut two).await, listed(vec![made], &["Two"]));
    send(&mut one, &Client::Leave).await;
    assert_eq!(told(&mut one).await, Server::Lobby(back.clone()));
    assert_eq!(lobby(&mut two).await, back);
  }
}

/// A create with a name that is empty, that holds only spaces, that holds 51 characters or that
/// holds a control character, or with a limit of players, a limit of kills or a map out of its
/// list, is declined with its reason, and the player stays in the lobby.
#[tokio::test]
async fn a_create_with_a_setting_out_of_its_rules_is_declined_and_the_player_stays_in_the_lobby() {
  let address = started().await;
  let (mut one, _) = signed(address, "One").await;
  lobby(&mut one).await;
  let given = |name: &str| Settings::new(name.to_owned());
  for (settings, refused) in [
    (given(""), Declined::EmptyRoomName),
    (given("   "), Declined::EmptyRoomName),
    (given(&"R".repeat(51)), Declined::LongRoomName),
    (given("My\u{7}room"), Declined::RoomNameControl),
    (given("\tMine"), Declined::RoomNameControl),
    (given("Mine\n"), Declined::RoomNameControl),
    (Settings { limit: 5, ..given("Mine") }, Declined::Limit),
    (Settings { kills: 30, ..given("Mine") }, Declined::Kills),
    (Settings { score: 300, ..given("Mine") }, Declined::Score),
    (Settings { map: MapId(2), ..given("Mine") }, Declined::Map),
  ] {
    send(&mut one, &Client::Create(settings)).await;
    assert_eq!(received(&mut one).await, Server::Declined(refused));
  }
  send(&mut one, &Client::Chat("Still here".to_owned())).await;
  assert_eq!(received(&mut one).await, Server::Chat(vec![said("One", "Still here")]));
}

/// Two rooms hold the same name, and the lobby lists both, each with its id.
#[tokio::test]
async fn two_rooms_with_the_same_name_are_listed_with_their_ids() {
  let address = started().await;
  let (mut one, _) = signed(address, "One").await;
  lobby(&mut one).await;
  let (mut two, _) = signed(address, "Two").await;
  lobby(&mut one).await;
  lobby(&mut two).await;
  let first = entered(&mut one, &create("Twin")).await;
  assert_eq!(first, room(1, "Twin", "One", 1));
  assert_eq!(lobby(&mut two).await, listed(vec![first.clone()], &["Two"]));
  let second = entered(&mut two, &create("Twin")).await;
  assert_eq!(second, room(2, "Twin", "Two", 1));
  let (mut three, _) = signed(address, "Three").await;
  assert_eq!(lobby(&mut three).await, listed(vec![first, second], &["Three"]));
  kept(one);
  kept(two);
}

/// A room of 4 players declines a join of a fifth, and a quick join skips it for a room of the
/// default settings.
#[tokio::test]
async fn a_room_of_4_declines_its_fifth_player_and_a_quick_join_skips_it() {
  let address = started().await;
  let (mut one, _) = signed(address, "One").await;
  lobby(&mut one).await;
  let four = Settings { limit: 4, ..Settings::new("Four".to_owned()) };
  entered(&mut one, &Client::Create(four)).await;
  kept(one);
  for number in 2..=4 {
    let (mut socket, _) = signed(address, &lettered("Player", u64::from(number))).await;
    lobby(&mut socket).await;
    assert_eq!(entered(&mut socket, &Client::Join(RoomId(1))).await.players, number);
    kept(socket);
  }
  let (mut late, _) = signed(address, "Late").await;
  lobby(&mut late).await;
  send(&mut late, &Client::Join(RoomId(1))).await;
  assert_eq!(received(&mut late).await, Server::Declined(Declined::Full));
  assert_eq!(entered(&mut late, &Client::QuickJoin).await, room(2, "Misty Harbor", "Late", 1));
}

/// Under each value of `--pickups`, the world of a room with packs places packs, and the world of a
/// room with no packs places none.
#[tokio::test]
async fn a_room_with_no_packs_places_none_under_each_placing() {
  for placing in [Placing::Spots, Placing::Air(PackKind::Heal), Placing::Air(PackKind::Doom)] {
    let address = served(placing).await;
    let (mut with, _) = signed(address, "With").await;
    lobby(&mut with).await;
    entered(&mut with, &create("With")).await;
    let (mut without, _) = signed(address, "Without").await;
    lobby(&mut without).await;
    let none = Settings { packs: false, ..Settings::new("Without".to_owned()) };
    entered(&mut without, &Client::Create(none)).await;
    let packs = |state: &State| World::from_state(FIRST, state.shared.world.clone()).packs().len();
    let placed = until(&mut with, |state| packs(state) > 0).await.shared.world.step();
    until(&mut without, |state| {
      assert_eq!(packs(state), 0, "{placing:?}");
      state.shared.world.step() > placed
    })
    .await;
  }
}

/// A player leaves his room for the lobby, the room passes to the player who entered it after its
/// creator, and a room ends with its last player, when his connection ends and when he leaves.
#[tokio::test]
async fn a_player_leaves_for_the_lobby_the_room_passes_on_and_ends_with_its_last_player() {
  let address = started().await;
  let (mut one, _) = signed(address, "One").await;
  lobby(&mut one).await;
  let name = entered(&mut one, &create("Mine")).await.settings.name;
  let (mut two, _) = signed(address, "Two").await;
  lobby(&mut two).await;
  entered(&mut two, &Client::Join(RoomId(1))).await;
  let (mut three, _) = signed(address, "Three").await;
  assert_eq!(lobby(&mut three).await, listed(vec![room(1, &name, "One", 2)], &["Three"]));
  send(&mut one, &Client::Leave).await;
  let passed = listed(vec![room(1, &name, "Two", 1)], &["Three", "One"]);
  assert_eq!(told(&mut one).await, Server::Lobby(passed.clone()));
  assert_eq!(lobby(&mut three).await, passed);
  two.close(None).await.expect("the client closes");
  let ended = listed(Vec::new(), &["Three", "One"]);
  assert_eq!((lobby(&mut one).await, lobby(&mut three).await), (ended.clone(), ended.clone()));
  let made = entered(&mut one, &create("Again")).await;
  assert_eq!(lobby(&mut three).await, listed(vec![room(2, "Again", "One", 1)], &["Three"]));
  assert_eq!(made, room(2, "Again", "One", 1));
  send(&mut one, &Client::Leave).await;
  assert_eq!(told(&mut one).await, Server::Lobby(ended.clone()));
  assert_eq!(lobby(&mut three).await, ended);
}

fn members(players: &[(Id, &str)]) -> Vec<Member> {
  players.iter().map(|&(id, name)| Member { id, name: name.to_owned() }).collect()
}

/// Each player of a room gets its players, the creator first, when he enters it and each time a
/// player enters it or leaves it, so the next creator comes first when the creator leaves. A player
/// in the lobby or in another room gets none of them.
#[tokio::test]
async fn each_player_of_a_room_gets_its_players_at_each_change_and_no_other_player_does() {
  let address = started().await;
  let (mut one, first) = signed(address, "One").await;
  lobby(&mut one).await;
  entered(&mut one, &create("Mine")).await;
  assert_eq!(roster(&mut one).await, members(&[(first, "One")]));
  let (mut two, second) = signed(address, "Two").await;
  lobby(&mut two).await;
  entered(&mut two, &Client::Join(RoomId(1))).await;
  let both = members(&[(first, "One"), (second, "Two")]);
  assert_eq!((roster(&mut one).await, roster(&mut two).await), (both.clone(), both));
  let (mut three, third) = signed(address, "Three").await;
  lobby(&mut three).await;
  entered(&mut three, &Client::Join(RoomId(1))).await;
  let all = members(&[(first, "One"), (second, "Two"), (third, "Three")]);
  for socket in [&mut one, &mut two, &mut three] {
    assert_eq!(roster(socket).await, all);
  }
  let (mut apart, alone) = signed(address, "Apart").await;
  lobby(&mut apart).await;
  entered(&mut apart, &create("Other")).await;
  assert_eq!(roster(&mut apart).await, members(&[(alone, "Apart")]));
  send(&mut one, &Client::Leave).await;
  let passed = members(&[(second, "Two"), (third, "Three")]);
  assert_eq!((roster(&mut two).await, roster(&mut three).await), (passed.clone(), passed));
  assert!(matches!(heard(&mut one).await, Server::Lobby(_)));
  three.close(None).await.expect("the client closes");
  assert_eq!(roster(&mut two).await, members(&[(second, "Two")]));
  assert!(matches!(heard(&mut one).await, Server::Lobby(_)));
  send(&mut apart, &Client::Leave).await;
  assert!(matches!(heard(&mut apart).await, Server::Lobby(_)));
}

/// A line of the chat goes to each player in the lobby and to no player in a room, who gets the
/// last lines when he enters the lobby. An empty line and a long line are declined.
#[tokio::test]
async fn a_line_of_the_chat_goes_to_each_player_of_the_lobby_and_to_no_player_in_a_room() {
  let address = started().await;
  let (mut one, _) = signed(address, "One").await;
  let (mut two, _) = signed(address, "Two").await;
  let (mut three, _) = signed(address, "Three").await;
  for (socket, changes) in [(&mut one, 3), (&mut two, 2), (&mut three, 1)] {
    for _ in 0..changes {
      lobby(socket).await;
    }
  }
  entered(&mut three, &create("Mine")).await;
  for socket in [&mut one, &mut two] {
    lobby(socket).await;
  }
  send(&mut one, &Client::Chat("Hello all".to_owned())).await;
  let hello = Server::Chat(vec![said("One", "Hello all")]);
  assert_eq!((received(&mut one).await, received(&mut two).await), (hello.clone(), hello));
  for line in [String::new(), "a".repeat(201)] {
    send(&mut two, &Client::Chat(line)).await;
  }
  assert_eq!(received(&mut two).await, Server::Declined(Declined::EmptyLine));
  assert_eq!(received(&mut two).await, Server::Declined(Declined::LongLine));
  send(&mut two, &Client::Chat("Bye".to_owned())).await;
  let bye = Server::Chat(vec![said("Two", "Bye")]);
  assert_eq!((received(&mut one).await, received(&mut two).await), (bye.clone(), bye));
  send(&mut three, &Client::Leave).await;
  let lobby = listed(Vec::new(), &["One", "Two", "Three"]);
  assert_eq!(told(&mut three).await, Server::Lobby(lobby));
  let lines = vec![said("One", "Hello all"), said("Two", "Bye")];
  assert_eq!(received(&mut three).await, Server::Chat(lines));
}

#[tokio::test]
async fn one_moves_and_the_other_sees_the_same_states() {
  let address = started().await;
  let (mut one, mut two) = (connected(address).await, connected(address).await);
  let mover = joined(&mut one, "One").await;
  joined(&mut two, "Two").await;
  for sequence in 1..=8 {
    send(&mut one, &steps(sequence)).await;
  }
  let (mut seen, mut from) = (BTreeMap::new(), None);
  let last = until(&mut one, |state| {
    seen.insert(state.shared.world.step(), state.shared.clone());
    let x = fighters(&state.shared).get(&mover).map(|fighter| fighter.x);
    from = from.or(x);
    state.applied == 8 && x.zip(from).is_some_and(|(x, from)| x > from)
  })
  .await;
  let mut same = 0;
  let after = until(&mut two, |state| {
    assert_eq!(state.applied, 0);
    if let Some(shared) = seen.get(&state.shared.world.step()) {
      assert_eq!(shared, &state.shared);
      same += 1;
    }
    state.shared.world.step() >= last.shared.world.step()
  })
  .await;
  assert!(same > 0);
  assert!(fighters(&after.shared)[&mover].x > from.expect("the mover stood"));
}

/// One fires lightnings at the other, which stands where it stands: both see the same life of the
/// target and the same start of each hit of the first state in which it is hurt, its spark and its
/// drop of fire, and each hit takes 10 of its life.
#[tokio::test]
async fn one_fires_at_the_other_and_both_see_the_same_hit() {
  let address = started().await;
  let (mut one, mut two) = (connected(address).await, connected(address).await);
  let shooter = joined(&mut one, "One").await;
  let target = joined(&mut two, "Two").await;
  let side = paired((&mut one, shooter), (&mut two, target), RoomId(1)).await;
  let aim = aimed(&side, shooter);
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  send(&mut one, &Client::Intents(Steps { sequence: 2, intents: [firing; REPEATS] })).await;
  let hurt = |state: &State| fighters(&state.shared).get(&target).is_some_and(|it| it.life < 100);
  let (first, second) = tokio::join!(until(&mut one, hurt), until(&mut two, hurt));
  assert_eq!(first.shared, second.shared);
  let started = || first.shared.starts.iter().flatten();
  let spark = |start: &&Start| matches!(start, Start::Effect(cue) if cue.impact == Some(Impact::Spark) && cue.by == shooter);
  let embers = |start: &&Start| matches!(start, Start::Burst { burst, .. } if (burst.spray, burst.count) == (Spray::Embers, 1));
  let hits = started().filter(spark).count();
  assert!(hits > 0);
  assert_eq!(started().filter(embers).count(), hits);
  let life = 100 - 10 * u32::try_from(hits).expect("a few hits");
  assert_eq!(fighters(&first.shared)[&target].life, life);
}

/// The states that `socket` receives, by their steps, while its player sends `intents` once for
/// each state, until the fighter `target` rises after its death. Each state that it receives also
/// keeps the player in the game.
async fn mourned(socket: &mut Socket, intents: Intents, target: Id) -> BTreeMap<u64, Shared> {
  let (mut seen, mut fell) = (BTreeMap::new(), false);
  let waited = async {
    for sequence in 1.. {
      send(socket, &Client::Intents(Steps { sequence, intents: [intents; REPEATS] })).await;
      let shared = state(socket).await.shared;
      let down = fighters(&shared)[&target].downed();
      fell |= down;
      seen.insert(shared.world.step(), shared);
      if fell && !down {
        return;
      }
    }
  };
  timeout(LIMIT, waited).await.expect("the target dies and rises in time");
  seen
}

/// One kills the other with lightnings: both see the same states, in which the dead one lies at
/// half opacity with its killer and the name of its killer, and rises at one of the points of
/// [`SPAWNS`] at the 100th step after its death, with its full life, its first weapon and its
/// protection.
#[tokio::test]
#[expect(clippy::float_cmp, reason = "a point of the spawns and a step of fall are whole units")]
async fn one_kills_the_other_which_rises_100_steps_later_and_both_see_the_same_states() {
  let address = started().await;
  let (mut one, mut two) = (connected(address).await, connected(address).await);
  let shooter = joined(&mut one, "One").await;
  let target = joined(&mut two, "Two").await;
  let side = paired((&mut one, shooter), (&mut two, target), RoomId(1)).await;
  let aim = aimed(&side, shooter);
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  let still = Intents { button: false, slot: 1, role: 1, ..firing };
  let (shot, dead) =
    tokio::join!(mourned(&mut one, firing, target), mourned(&mut two, still, target));
  let common: Vec<u64> = shot.keys().filter(|step| dead.contains_key(step)).copied().collect();
  assert!(common.len() > 40);
  assert!(common.iter().all(|step| shot[step] == dead[step]));
  let lying: Vec<(u64, Fighter)> = dead
    .iter()
    .map(|(&step, shared)| (step, fighters(shared)[&target].clone()))
    .filter(|(_, fighter)| fighter.downed())
    .collect();
  let (first, last) = (&lying[0], &lying[lying.len() - 1]);
  assert_eq!((first.1.life, first.1.opacity(), first.1.last_hit), (0, 0.5, Some(shooter)));
  assert_eq!(dead[&first.0].names[&shooter], "One");
  let (&step, risen) = dead.last_key_value().expect("the state of the rise");
  let risen = fighters(risen)[&target].clone();
  assert_eq!(u64::from(last.1.down_time) + step - last.0, 101);
  let spawned = SPAWNS.iter().any(|&[x, y]| risen.x == x && (risen.y == y || risen.y == y + 1.0));
  assert!(spawned, "{risen:?}");
  let state = (risen.life, risen.weapon, risen.last_hit, risen.opacity());
  assert_eq!(state, (100, 1, None, 1.0));
  assert!((9..=10).contains(&risen.safe), "{risen:?}");
}

/// One kills the other, whose player asks the role 2 before the kill. The dead one keeps the role 1
/// while it stands and while it is down, and rises in the role 2, with the full life of that role
/// and its first weapon. Both see the same states.
#[tokio::test]
async fn a_fighter_keeps_its_role_until_it_rises_in_the_role_that_its_player_asked() {
  let address = started().await;
  let (mut one, mut two) = (connected(address).await, connected(address).await);
  let shooter = joined(&mut one, "One").await;
  let target = joined(&mut two, "Two").await;
  let side = paired((&mut one, shooter), (&mut two, target), RoomId(1)).await;
  let aim = aimed(&side, shooter);
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  let asking = Intents { button: false, slot: 1, role: 2, ..firing };
  let (shot, dead) =
    tokio::join!(mourned(&mut one, firing, target), mourned(&mut two, asking, target));
  assert!(shot.iter().all(|(step, shared)| dead.get(step).is_none_or(|seen| seen == shared)));
  let mut roles: Vec<(u8, bool)> = dead
    .values()
    .map(|shared| fighters(shared)[&target].clone())
    .map(|fighter| (fighter.role, fighter.downed()))
    .collect();
  roles.dedup();
  assert_eq!(roles, [(1, false), (1, true), (2, false)]);
  let risen = fighters(dead.last_key_value().expect("the state of the rise").1)[&target].clone();
  assert_eq!((risen.life, risen.weapon), (150, 4));
}

/// The states that `socket` receives, while its player sends `intents` once for each state, until
/// the player `target` is a spectator.
async fn benched(socket: &mut Socket, intents: Intents, target: Id) -> Vec<Shared> {
  let mut seen = Vec::new();
  let waited = async {
    for sequence in 1.. {
      send(socket, &Client::Intents(Steps { sequence, intents: [intents; REPEATS] })).await;
      let state = state(socket).await;
      let watching = spectators(&state).contains(&target);
      seen.push(state.shared);
      if watching {
        return;
      }
    }
  };
  timeout(LIMIT, waited).await.expect("the target dies and watches in time");
  seen
}

/// One kills the other, whose player asks the role 0, the card of the spectator, before the kill.
/// The dead one fights on in the role 1 until its death, then becomes a spectator with its death
/// in place of its rise, once it was down for 100 steps.
#[tokio::test]
async fn a_fighter_whose_player_asks_the_spectator_becomes_one_in_place_of_its_rise() {
  let address = started().await;
  let (mut one, mut two) = (connected(address).await, connected(address).await);
  let shooter = joined(&mut one, "One").await;
  let target = joined(&mut two, "Two").await;
  let side = paired((&mut one, shooter), (&mut two, target), RoomId(1)).await;
  let aim = aimed(&side, shooter);
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  let watching = Intents { button: false, slot: 1, role: 0, ..firing };
  let (_, seen) =
    tokio::join!(benched(&mut one, firing, target), benched(&mut two, watching, target));
  let fought: Vec<Fighter> =
    seen.iter().filter_map(|shared| fighters(shared).get(&target).cloned()).collect();
  let last = &fought[fought.len() - 1];
  assert!(fought.iter().all(|fighter| fighter.role == 1));
  assert_eq!((last.life, last.down_time), (0, 99));
  let world = World::from_state(FIRST, seen[seen.len() - 1].world.clone());
  let spectator = &world.spectators()[&target];
  assert_eq!((spectator.role(), spectator.deaths), (0, 1));
  assert!(!world.fighters().contains_key(&target));
}

/// The intents of the step `sequence` of a fighter of the role 1 that walks from the first spawn,
/// at x 200, onto the platform over the spot at x 700: it runs to the right from its step 2 to its
/// step 48, and holds the jump from its step 29 to its step 38.
fn walking(sequence: u32) -> Intents {
  let mut keys = [false; 5];
  keys[Key::Right as usize] = (2..=48).contains(&sequence);
  keys[Key::Up as usize] = (29..=38).contains(&sequence);
  Intents {
    keys,
    aim: [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0],
    button: false,
    slot: 1,
    role: 1,
    team: None,
  }
}

/// One walks onto the heal of the spot at x 700, which it takes: both see the same take, and the
/// same life of the walker. The walk sends each step of intents before the server needs it, so
/// that the server plays each step of the walk in its turn.
#[tokio::test]
async fn one_walks_over_a_heal_and_both_see_the_same_take() {
  let address = started().await;
  let (mut one, mut two) = (connected(address).await, connected(address).await);
  let walker = joined(&mut one, "One").await;
  joined(&mut two, "Two").await;
  beside(&mut one, walker, RoomId(1), 1, SPAWNS[0][0]).await;
  let pack = Pack { id: 0, kind: PackKind::Heal, x: 700, y: 1615 };
  let took = move |state: &State| {
    state
      .shared
      .starts
      .iter()
      .flatten()
      .any(|start| *start == Start::Take(Take { pack, by: walker }))
  };
  let walk = async {
    let (mut sent, mut applied): (u32, u32) = (1, 1);
    loop {
      while sent < applied + 4 {
        sent += 1;
        let intents = [2, 1, 0].map(|back: u32| walking((sent - 1).saturating_sub(back).max(1)));
        send(&mut one, &Client::Intents(Steps { sequence: sent, intents })).await;
      }
      let state = state(&mut one).await;
      if took(&state) {
        return state;
      }
      applied = state.applied;
    }
  };
  let (first, second) = tokio::join!(
    async { timeout(LIMIT, walk).await.expect("the take comes in time") },
    until(&mut two, took)
  );
  assert_eq!(first.shared, second.shared);
  assert_eq!(fighters(&first.shared)[&walker].life, 100);
  let world = World::from_state(FIRST, first.shared.world);
  assert!(world.packs().iter().all(|standing| standing.id != 0));
}

/// The next state of `socket` that holds the end of a round, while `seen` keeps the most kills that
/// each fighter held in a state before it.
async fn ended(socket: &mut Socket, seen: &mut BTreeMap<Id, u32>) -> State {
  until(socket, |state| {
    let won =
      state.shared.starts.iter().flatten().any(|start| matches!(start, Start::Line(Line::Won(_))));
    if !won {
      for (id, fighter) in fighters(&state.shared) {
        let most = seen.entry(id).or_default();
        *most = (*most).max(fighter.kills);
      }
    }
    won
  })
  .await
}

/// In a room with the limit of 10 kills and no packs, one kills the other with lightnings. The
/// other leaves for the lobby at each death and enters the room again, until his new fighter
/// enters where the first stands. The tenth kill ends the round: both see
/// the same state, whose last line is the win of the first, who holds 10 kills while the other is
/// down, in the pause of 20 seconds that the end starts, and the first held 9 kills before it.
#[tokio::test]
async fn a_fighter_that_reaches_the_limit_of_kills_of_the_room_wins_the_round() {
  let address = started().await;
  let (mut one, shooter) = signed(address, "One").await;
  lobby(&mut one).await;
  let settings = Settings { kills: 10, packs: false, ..Settings::new("Ten".to_owned()) };
  entered(&mut one, &Client::Create(settings)).await;
  let (mut two, target) = signed(address, "Two").await;
  lobby(&mut two).await;
  entered(&mut two, &Client::Join(RoomId(1))).await;
  let side = paired((&mut one, shooter), (&mut two, target), RoomId(1)).await;
  let (aim, x) = (aimed(&side, shooter), fighters(&side.shared)[&shooter].x);
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  send(&mut one, &Client::Intents(Steps { sequence: 2, intents: [firing; REPEATS] })).await;
  let mut seen = BTreeMap::new();
  let dying = async {
    for _ in 0..9 {
      until(&mut two, |state| fighters(&state.shared).get(&target).is_some_and(Fighter::downed))
        .await;
      send(&mut two, &Client::Leave).await;
      assert!(matches!(told(&mut two).await, Server::Lobby(_)));
      entered(&mut two, &Client::Join(RoomId(1))).await;
      beside(&mut two, target, RoomId(1), 1, x).await;
    }
    ended(&mut two, &mut BTreeMap::new()).await
  };
  let (first, second) = tokio::join!(ended(&mut one, &mut seen), dying);
  assert_eq!(first.shared, second.shared);
  let lines: Vec<Line> = first
    .shared
    .starts
    .iter()
    .flatten()
    .filter_map(|start| if let Start::Line(line) = start { Some(*line) } else { None })
    .collect();
  assert_eq!(
    lines[lines.len() - 2..],
    [Line::Killed { by: shooter, of: target }, Line::Won(shooter)]
  );
  assert_eq!((seen[&shooter], seen[&target]), (9, 0));
  assert_eq!(first.shared.world.seconds_left(), 20);
  let fighters = fighters(&first.shared);
  let (won, lost) = (&fighters[&shooter], &fighters[&target]);
  assert_eq!((won.life, won.kills, lost.life, lost.kills), (won.most(), 10, 0, 0));
}

#[tokio::test]
async fn one_leaves_and_its_fighter_leaves_the_state_of_the_other() {
  let address = started().await;
  let (mut one, mut two) = (connected(address).await, connected(address).await);
  joined(&mut one, "One").await;
  let stays = joined(&mut two, "Two").await;
  until(&mut two, |state| ids(state).len() == 2).await;
  one.close(None).await.expect("the client closes");
  until(&mut two, |state| ids(state) == BTreeSet::from([stays])).await;
}

/// The first client reads nothing after its welcome, so it answers no ping of the server.
#[tokio::test]
async fn a_client_whose_connection_answers_nothing_for_5_seconds_leaves() {
  let address = started().await;
  let (mut one, mut two) = (connected(address).await, connected(address).await);
  let start = Instant::now();
  joined(&mut one, "One").await;
  let stays = joined(&mut two, "Two").await;
  let mut sequence = 0;
  let waited = async {
    loop {
      sequence += 1;
      send(&mut two, &steps(sequence)).await;
      if ids(&state(&mut two).await) == BTreeSet::from([stays]) {
        return start.elapsed();
      }
    }
  };
  let gone = timeout(LIMIT, waited).await.expect("the silent client leaves in time");
  assert!(gone >= SILENCE, "{gone:?}");
}

/// A client sends no intents for twice [`SILENCE`], but reads each state, and so answers each ping
/// of the server: it stays in the game, and its player stands in each state, as a spectator.
#[tokio::test]
async fn a_client_that_sends_no_intents_but_answers_the_pings_stays_in_the_game() {
  let address = started().await;
  let mut socket = connected(address).await;
  let start = Instant::now();
  let fighter = joined(&mut socket, "Player").await;
  until(&mut socket, |state| {
    assert_eq!(ids(state), BTreeSet::from([fighter]), "{:?}", start.elapsed());
    start.elapsed() >= SILENCE * 2
  })
  .await;
}

#[tokio::test]
async fn a_client_of_another_version_gets_a_refusal_and_its_connection_ends() {
  let mut socket = connected(started().await).await;
  assert_eq!(hello(&mut socket, VERSION + 1, "Player").await, Answer::Refused(Refusal::Version));
  let rest: Vec<_> = timeout(LIMIT, socket.collect()).await.expect("the connection ends in time");
  assert!(matches!(rest.as_slice(), [Ok(Message::Close(None))]), "{rest:?}");
}

#[tokio::test]
async fn the_server_listens_on_the_address_of_its_command_line() {
  // Another connection of the machine can take a free port before the server binds it, so the test
  // then tries another port.
  for _ in 0..10 {
    let address = std::net::TcpListener::bind("127.0.0.1:0")
      .and_then(|listener| listener.local_addr())
      .expect("a free port binds");
    let words = ["--listen".to_owned(), address.to_string()];
    let mut server = tokio::spawn(async move { run(&words.map(OsString::from)).await });
    let url = format!("ws://{address}");
    let opened = async {
      loop {
        if let Ok((socket, _)) = connect_async(&url).await {
          return socket;
        }
        sleep(Duration::from_millis(20)).await;
      }
    };
    let listened = async {
      tokio::select! {
        socket = opened => Some(socket),
        ended = &mut server => match ended {
          Ok(Err(Error::Listen { source, .. })) if source.kind() == ErrorKind::AddrInUse => None,
          other => panic!("the server ends: {other:?}"),
        },
      }
    };
    if let Some(mut socket) = timeout(LIMIT, listened).await.expect("the server listens in time") {
      assert_eq!(joined(&mut socket, "Player").await, Id(1));
      return;
    }
  }
  panic!("each free port went to another connection before the server bound it");
}

#[tokio::test]
async fn a_connection_that_is_no_websocket_ends_and_plays_no_fighter() {
  let address = started().await;
  let mut raw = TcpStream::connect(address).await.expect("the server accepts");
  raw.write_all(b"GET / HTTP/1.1\r\n\r\n").await.expect("the server reads");
  let mut answer = Vec::new();
  timeout(LIMIT, raw.read_to_end(&mut answer)).await.expect("in time").expect("the server ends it");
  let mut socket = connected(address).await;
  let fighter = joined(&mut socket, "Player").await;
  assert_eq!(fighter, Id(2));
  until(&mut socket, |state| ids(state) == BTreeSet::from([fighter])).await;
}

#[tokio::test]
async fn an_address_that_another_listener_holds_stops_the_server() {
  let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port binds");
  let address = listener.local_addr().expect("a bound port has an address");
  let words = ["--listen".to_owned(), address.to_string()];
  let Err(fault) = run(&words.map(OsString::from)).await;
  match fault {
    Error::Listen { address: at, source } => {
      assert_eq!((at, source.kind()), (address, ErrorKind::AddrInUse));
    }
    Error::Usage => panic!("{fault:?}"),
  }
}

#[test]
fn the_binary_refuses_another_command_line_and_says_its_shape() {
  let output = Command::new(env!("CARGO_BIN_EXE_arena-server"))
    .args(["--port", "7800"])
    .output()
    .expect("the binary runs");
  assert_eq!(output.status.code(), Some(1));
  assert_eq!(
    String::from_utf8_lossy(&output.stderr),
    "the command line is not arena-server [--listen <address>] [--pickups spots|air|doom], as \
     arena-server --listen 127.0.0.1:7800 --pickups spots\n"
  );
  assert!(output.stdout.is_empty());
}

/// The gate `the window` ends the server by its pid, and the server stops with the exit code 0.
#[cfg(unix)]
#[test]
fn the_signal_sigterm_stops_the_binary_with_the_exit_code_0() {
  use std::io::{BufRead, BufReader, Read};
  use std::process::Stdio;
  let mut server = Command::new(env!("CARGO_BIN_EXE_arena-server"))
    .args(["--listen", "127.0.0.1:0"])
    .stdout(Stdio::piped())
    .spawn()
    .expect("the binary runs");
  let mut stdout = BufReader::new(server.stdout.take().expect("the output of the server"));
  let mut line = String::new();
  stdout.read_line(&mut line).expect("the server says where it listens");
  assert_eq!(line, "arena-server listens on ws://127.0.0.1:0\n");
  let pid = server.id().to_string();
  let killed = Command::new("kill").args(["-TERM", &pid]).status().expect("kill runs");
  assert!(killed.success());
  let status = server.wait().expect("the server ends");
  stdout.read_to_string(&mut line).expect("the rest of the output");
  assert_eq!(
    (status.code(), line.as_str()),
    (Some(0), "arena-server listens on ws://127.0.0.1:0\narena-server stops\n")
  );
}

/// The creator kicks a player: the others get their new list, and the kicked player stands in the
/// lobby, learns from which room, sees it there and joins it again. The intents that his client
/// sent before it learnt of the kick change nothing.
#[tokio::test]
async fn the_creator_kicks_a_player_to_the_lobby_from_which_he_joins_the_room_again() {
  let address = started().await;
  let (mut one, first) = signed(address, "One").await;
  lobby(&mut one).await;
  entered(&mut one, &create("Mine")).await;
  let (mut two, second) = signed(address, "Two").await;
  lobby(&mut two).await;
  entered(&mut two, &Client::Join(RoomId(1))).await;
  let (mut three, third) = signed(address, "Three").await;
  lobby(&mut three).await;
  entered(&mut three, &Client::Join(RoomId(1))).await;
  let all = members(&[(first, "One"), (second, "Two"), (third, "Three")]);
  for (socket, count) in [(&mut one, 3), (&mut two, 2), (&mut three, 1)] {
    for _ in 1..count {
      roster(socket).await;
    }
    assert_eq!(roster(socket).await, all);
  }
  send(&mut one, &Client::Kick(second)).await;
  let stay = members(&[(first, "One"), (third, "Three")]);
  assert_eq!((roster(&mut one).await, roster(&mut three).await), (stay.clone(), stay));
  let left = room(1, "Mine", "One", 2);
  assert_eq!(heard(&mut two).await, Server::Kicked(left.clone()));
  assert_eq!(lobby(&mut two).await, listed(vec![left], &["Two"]));
  send(&mut two, &steps(1)).await;
  assert_eq!(entered(&mut two, &Client::Join(RoomId(1))).await, room(1, "Mine", "One", 3));
  let again = members(&[(first, "One"), (third, "Three"), (second, "Two")]);
  for socket in [&mut one, &mut two, &mut three] {
    assert_eq!(roster(socket).await, again);
  }
}

/// The server declines a kick from a player who is not the creator, of the creator himself and of
/// a player who is not in the room, and the room keeps each of its players.
#[tokio::test]
async fn a_kick_from_another_player_of_the_creator_or_of_a_stranger_is_declined() {
  let address = started().await;
  let (mut one, first) = signed(address, "One").await;
  lobby(&mut one).await;
  entered(&mut one, &create("Mine")).await;
  let (mut two, second) = signed(address, "Two").await;
  lobby(&mut two).await;
  entered(&mut two, &Client::Join(RoomId(1))).await;
  let (mut apart, stranger) = signed(address, "Apart").await;
  lobby(&mut apart).await;
  send(&mut two, &Client::Kick(first)).await;
  assert_eq!(told(&mut two).await, Server::Declined(Declined::NotCreator));
  for (kicked, refused) in [(first, Declined::Creator), (stranger, Declined::Absent)] {
    send(&mut one, &Client::Kick(kicked)).await;
    assert_eq!(told(&mut one).await, Server::Declined(refused));
  }
  entered(&mut apart, &Client::Join(RoomId(1))).await;
  let all = members(&[(first, "One"), (second, "Two"), (stranger, "Apart")]);
  for socket in [&mut one, &mut two, &mut apart] {
    assert_eq!(roster(socket).await, all);
  }
}
/// The lines of the log of the fights that the steps of `state` started.
fn lines(state: &State) -> Vec<Line> {
  let line = |start: &Start| if let Start::Line(line) = start { Some(*line) } else { None };
  state.shared.starts.iter().flatten().filter_map(line).collect()
}

/// The creator kills the other player, then changes the mode of the room to each mode, then its map
/// to Dusk Valley. Both players see the same state of each change, which gives the map of the
/// room, and whose step logs its line first, and the kill of the creator stays. A change of the
/// mode ends no round, so no pause plays, and a change of the map ends the round with no winner and
/// starts a pause of 20 seconds. In a mode of teams, the creator, who entered first, is red, and
/// the other player blue, and in another mode no fighter has a team.
#[tokio::test]
async fn a_change_of_the_mode_or_of_the_map_by_the_creator_keeps_the_kills_and_splits_the_teams() {
  let address = started().await;
  let (mut one, creator) = signed(address, "One").await;
  lobby(&mut one).await;
  entered(&mut one, &create("Mine")).await;
  let (mut two, other) = signed(address, "Two").await;
  lobby(&mut two).await;
  entered(&mut two, &Client::Join(RoomId(1))).await;
  let side = paired((&mut one, creator), (&mut two, other), RoomId(1)).await;
  let aim = aimed(&side, creator);
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  send(&mut one, &Client::Intents(Steps { sequence: 2, intents: [firing; REPEATS] })).await;
  until(&mut one, |state| fighters(&state.shared)[&creator].kills == 1).await;
  let changes = [
    (Change::Mode(Mode::TeamDeathMatch), Line::ChangedMode(creator), [RED, BLUE], 0, MapId(0)),
    (Change::Mode(Mode::LastManStanding), Line::ChangedMode(creator), [None, None], 0, MapId(0)),
    (
      Change::Mode(Mode::TeamDeathMatchNoRespawn),
      Line::ChangedMode(creator),
      [RED, BLUE],
      0,
      MapId(0),
    ),
    (Change::Mode(Mode::CaptureTheFlag), Line::ChangedMode(creator), [RED, BLUE], 0, MapId(0)),
    (Change::Mode(Mode::DeathMatch), Line::ChangedMode(creator), [None, None], 0, MapId(0)),
    (Change::Map(MapId(1)), Line::ChangedMap(creator), [None, None], 20, MapId(1)),
  ];
  for (change, line, teams, seconds, map) in changes {
    send(&mut one, &Client::Change(change)).await;
    let logged = move |state: &State| lines(state).contains(&line);
    let (first, second) = tokio::join!(until(&mut one, logged), until(&mut two, logged));
    assert_eq!(first.shared, second.shared);
    let step = first.shared.starts.iter().find(|started| started.contains(&Start::Line(line)));
    assert_eq!(step.and_then(|started| started.first()), Some(&Start::Line(line)));
    let all = fighters(&first.shared);
    assert_eq!(all[&creator].kills, 1, "{change:?}");
    assert_eq!(all.values().map(|fighter| fighter.team).collect::<Vec<_>>(), teams, "{change:?}");
    assert_eq!(first.shared.world.seconds_left(), seconds, "{change:?}");
    assert_eq!(first.shared.map, map, "{change:?}");
  }
}

/// A room plays the mode of its settings: in a mode of teams, the fighter that its creator asks
/// first is blue, and the fighter that the player who enters next asks then is red, and in
/// another mode no fighter has a team.
#[tokio::test]
async fn a_room_plays_the_mode_of_its_settings_with_its_teams() {
  let address = started().await;
  let modes = [
    (Mode::DeathMatch, [None, None]),
    (Mode::TeamDeathMatch, [BLUE, RED]),
    (Mode::TeamDeathMatchNoRespawn, [BLUE, RED]),
    (Mode::CaptureTheFlag, [BLUE, RED]),
    (Mode::LastManStanding, [None, None]),
  ];
  for ((mode, teams), id) in modes.into_iter().zip(1..) {
    let (mut one, creator) = signed(address, &lettered("One", id)).await;
    lobby(&mut one).await;
    let settings = Settings { mode, ..Settings::new("Mine".to_owned()) };
    assert_eq!(entered(&mut one, &Client::Create(settings)).await.settings.mode, mode);
    let (mut two, other) = signed(address, &lettered("Two", id)).await;
    lobby(&mut two).await;
    entered(&mut two, &Client::Join(RoomId(id))).await;
    fight(&mut one, creator, 1, 1).await;
    fight(&mut two, other, 1, 1).await;
    let both = until(&mut one, |state| fighters(&state.shared).len() == 2).await;
    let all = fighters(&both.shared);
    assert_eq!([creator, other].map(|id| all[&id].team), teams, "{mode:?}");
  }
}

/// The creator of a room changes its limit of kills and its limit of score: the lobby lists each
/// new setting at once, and the world of the room takes each limit with no line. The server
/// declines a change of a limit from another player, and a limit out of [`KILLS`] or out of
/// [`SCORES`], and changes nothing.
#[tokio::test]
async fn the_creator_changes_each_limit_of_his_room_which_the_lobby_lists() {
  let address = started().await;
  let (mut one, _) = signed(address, "One").await;
  lobby(&mut one).await;
  entered(&mut one, &create("Mine")).await;
  let (mut two, _) = signed(address, "Two").await;
  lobby(&mut two).await;
  entered(&mut two, &Client::Join(RoomId(1))).await;
  let (mut three, _) = signed(address, "Three").await;
  lobby(&mut three).await;
  let mine = |kills, score, players| Room {
    settings: Settings { kills, score, ..Settings::new("Mine".to_owned()) },
    ..room(1, "Mine", "One", players)
  };
  for (change, kills, score) in [(Change::Kills(40), 40, 200), (Change::Score(1000), 40, 1000)] {
    send(&mut one, &Client::Change(change)).await;
    let listed_now = listed(vec![mine(kills, score, 2)], &["Three"]);
    assert_eq!(lobby(&mut three).await, listed_now, "{change:?}");
    let limits = Some(Limits { kills: kills.into(), score: score.into() });
    let taken = until(&mut one, |state| state.shared.world.limits() == limits).await;
    assert_eq!(lines(&taken), [], "{change:?}");
  }
  send(&mut two, &Client::Change(Change::Score(SCORES[0]))).await;
  assert_eq!(told(&mut two).await, Server::Declined(Declined::NotCreator));
  send(&mut one, &Client::Change(Change::Kills(30))).await;
  assert_eq!(told(&mut one).await, Server::Declined(Declined::Kills));
  send(&mut one, &Client::Change(Change::Score(300))).await;
  assert_eq!(told(&mut one).await, Server::Declined(Declined::Score));
  let kept = state(&mut one).await;
  assert_eq!(kept.shared.world.limits(), Some(Limits { kills: 40, score: 1000 }));
  send(&mut two, &Client::Leave).await;
  assert_eq!(lobby(&mut three).await, listed(vec![mine(40, 1000, 1)], &["Three", "Two"]));
}

/// The server declines a change from a player who is not the creator, and a change to a map out of
/// [`MAPS`], and the world of the room starts no new round.
///
/// [`MAPS`]: arena_sim::map::MAPS
#[tokio::test]
async fn a_change_from_another_player_or_to_a_map_out_of_the_game_is_declined() {
  let address = started().await;
  let (mut one, _) = signed(address, "One").await;
  lobby(&mut one).await;
  entered(&mut one, &create("Mine")).await;
  let (mut two, _) = signed(address, "Two").await;
  lobby(&mut two).await;
  entered(&mut two, &Client::Join(RoomId(1))).await;
  send(&mut two, &Client::Change(Change::Mode(Mode::DeathMatch))).await;
  assert_eq!(told(&mut two).await, Server::Declined(Declined::NotCreator));
  send(&mut one, &Client::Change(Change::Map(MapId(2)))).await;
  assert_eq!(told(&mut one).await, Server::Declined(Declined::Map));
  for _ in 0..5 {
    assert_eq!(lines(&state(&mut one).await), []);
  }
}

/// The steps of a world in a second.
const FPS: u64 = 40;

/// A room with its creator, of the role 3, standing beside the other player, of the role 1.
struct Duel {
  one: Socket,
  two: Socket,
  creator: Id,
  other: Id,
  aim: [f64; 2],
}

/// Two players who sign in and enter a room in `mode` through the lobby, the creator first, and
/// the point at which the creator aims to strike the other.
async fn duel(address: SocketAddr, mode: Mode) -> Duel {
  let (mut one, creator) = signed(address, "One").await;
  lobby(&mut one).await;
  entered(&mut one, &create("Mine")).await;
  let (mut two, other) = signed(address, "Two").await;
  lobby(&mut two).await;
  entered(&mut two, &Client::Join(RoomId(1))).await;
  let side = paired((&mut one, creator), (&mut two, other), RoomId(1)).await;
  let aim = aimed(&side, creator);
  if mode != Mode::DeathMatch {
    send(&mut one, &Client::Change(Change::Mode(mode))).await;
    until(&mut one, |state| lines(state).contains(&Line::ChangedMode(creator))).await;
  }
  Duel { one, two, creator, other, aim }
}

/// A player who signs in as `name`, enters the room 1, and sends once the intents that ask `role`.
/// He is a spectator until his fighter enters.
async fn watcher(address: SocketAddr, name: &str, role: u8) -> (Socket, Id) {
  let (mut socket, id) = signed(address, name).await;
  lobby(&mut socket).await;
  entered(&mut socket, &Client::Join(RoomId(1))).await;
  let intents = [still(role); REPEATS];
  send(&mut socket, &Client::Intents(Steps { sequence: 1, intents })).await;
  (socket, id)
}

/// Sends from `socket` the intents `firing` once for each state, until the fighter `target` is
/// down, and gives that state with the last sequence that it sent. Each state that comes holds
/// each player of `watching` as a spectator who counts nothing and whom no start of the step
/// names.
async fn felled(socket: &mut Socket, firing: Intents, target: Id, watching: &[Id]) -> (State, u32) {
  let waited = async {
    let mut sequence = 1;
    loop {
      sequence += 1;
      send(socket, &Client::Intents(Steps { sequence, intents: [firing; REPEATS] })).await;
      let state = state(socket).await;
      let world = World::from_state(FIRST, state.shared.world.clone());
      let starts = format!("{:?}", state.shared.starts);
      for id in watching {
        let one = &world.spectators()[id];
        assert_eq!((one.kills, one.deaths, one.points), (0, 0, 0));
        assert!(!starts.contains(&format!("{id:?}")), "{starts}");
      }
      if world.fighters().get(&target).is_some_and(Fighter::downed) {
        return (state, sequence);
      }
    }
  };
  timeout(LIMIT, waited).await.expect("the target falls in time")
}

/// In a room in `mode`, whose pause lasts `pause` seconds, a spectator that asks the role 2 while
/// the creator and the other player fight stays a spectator through the round and through the
/// pause that the death of the other player starts, and his fighter enters in the role 2, with the
/// full life of that role, at the step that starts the next round, with the two others and, in a
/// mode of teams, in a team.
async fn a_spectator_waits(mode: Mode, pause: u64, teams: bool) {
  let address = started().await;
  let Duel { mut one, mut two, other, aim, .. } = duel(address, mode).await;
  send(&mut two, &Client::Intents(Steps { sequence: 2, intents: [still(1); REPEATS] })).await;
  kept(two);
  let (three, bench) = watcher(address, "Three", 2).await;
  kept(three);
  until(&mut one, |state| spectators(state).contains(&bench)).await;
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  let (dead, _) = felled(&mut one, firing, other, &[bench]).await;
  assert!((1..=pause).contains(&u64::from(dead.shared.world.seconds_left())));
  let risen = until(&mut one, |state| {
    let held = spectators(state).contains(&bench);
    assert!(!held || state.shared.world.seconds_left() > 0);
    !held
  })
  .await;
  assert!(risen.shared.world.step() - dead.shared.world.step() >= pause * FPS * 9 / 10);
  assert_eq!(risen.shared.world.seconds_left(), 0);
  let all = fighters(&risen.shared);
  assert_eq!(all.len(), 3);
  assert_eq!((all[&bench].role, all[&bench].life), (2, 150));
  assert_eq!(all[&bench].team.is_some(), teams);
  assert!(spectators(&risen).is_empty());
}

/// In [`Mode::LastManStanding`], a spectator waits for the next round, which starts after a pause
/// of 10 seconds.
#[tokio::test]
async fn a_spectator_waits_for_the_next_round_in_last_man_standing() {
  a_spectator_waits(Mode::LastManStanding, 10, false).await;
}

/// In [`Mode::TeamDeathMatchNoRespawn`], a spectator waits for the next round, which starts after a
/// pause of 20 seconds.
#[tokio::test]
async fn a_spectator_waits_for_the_next_round_in_team_deathmatch_with_no_respawn() {
  a_spectator_waits(Mode::TeamDeathMatchNoRespawn, 20, true).await;
}

/// In a room in [`Mode::DeathMatch`], a spectator who asks the role 2 only during the pause that a
/// change of the map of its creator starts stays a spectator through the pause, and his fighter
/// enters at the step that starts the next round.
#[tokio::test]
async fn a_spectator_that_asks_a_role_during_a_pause_enters_at_the_next_round() {
  let address = started().await;
  let (mut one, creator) = signed(address, "One").await;
  lobby(&mut one).await;
  entered(&mut one, &create("Mine")).await;
  fight(&mut one, creator, 1, 1).await;
  let (mut two, other) = watcher(address, "Two", 0).await;
  until(&mut two, |state| spectators(state).contains(&other)).await;
  send(&mut one, &Client::Change(Change::Map(MapId(0)))).await;
  kept(one);
  let paused = until(&mut two, |state| state.shared.world.seconds_left() > 0).await;
  send(&mut two, &Client::Intents(Steps { sequence: 2, intents: [still(2); REPEATS] })).await;
  let risen = until(&mut two, |state| {
    let held = spectators(state).contains(&other);
    assert!(!held || state.shared.world.seconds_left() > 0);
    !held
  })
  .await;
  assert!(risen.shared.world.step() - paused.shared.world.step() >= 20 * FPS * 9 / 10);
  assert_eq!(risen.shared.world.seconds_left(), 0);
  assert_eq!(fighters(&risen.shared)[&other].role, 2);
}

/// In Last Man Standing, the creator kills the other player, whose player asked the role 2 before,
/// while a third fighter stands apart. The round goes on, as two fighters live, so the dead one
/// lies down in the role 1, then watches. A change of the map starts a pause in which the creator,
/// who asks the role 2, keeps the role 3. At the step that starts the next round, the three
/// fighters rise: the two who asked the role 2 in it, with its full life and its first weapon, and
/// the third in his own.
#[tokio::test]
async fn a_fighter_of_last_man_standing_watches_after_its_death_and_rises_in_its_last_role() {
  let address = started().await;
  let Duel { mut one, mut two, creator, other, aim } = duel(address, Mode::DeathMatch).await;
  send(&mut two, &Client::Intents(Steps { sequence: 2, intents: [still(2); REPEATS] })).await;
  kept(two);
  let (mut three, third) = signed(address, "Three").await;
  lobby(&mut three).await;
  entered(&mut three, &Client::Join(RoomId(1))).await;
  let mut standing = fight(&mut three, third, 1, 1).await;
  let x = fighters(&standing.shared)[&creator].x;
  while (fighters(&standing.shared)[&third].x - x).abs() < 400.0 {
    send(&mut three, &Client::Leave).await;
    assert!(matches!(told(&mut three).await, Server::Lobby(_)));
    entered(&mut three, &Client::Join(RoomId(1))).await;
    standing = fight(&mut three, third, 1, 1).await;
  }
  kept(three);
  send(&mut one, &Client::Change(Change::Mode(Mode::LastManStanding))).await;
  until(&mut one, |state| lines(state).contains(&Line::ChangedMode(creator))).await;
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  let (_, sent) = felled(&mut one, firing, other, &[]).await;
  send(&mut one, &Client::Intents(Steps { sequence: sent + 1, intents: [still(2); REPEATS] }))
    .await;
  let mut seen = Vec::new();
  let mut watch = |state: &State| {
    let all = fighters(&state.shared);
    let two = match all.get(&other) {
      Some(fighter) if fighter.downed() => "down",
      Some(_) => "up",
      None => "watching",
    };
    seen.push((all[&creator].role, two));
    two
  };
  let watching = until(&mut one, |state| watch(state) == "watching").await;
  assert_eq!(watching.shared.world.seconds_left(), 0);
  assert_eq!(fighters(&watching.shared).len(), 2);
  send(&mut one, &Client::Change(Change::Map(MapId(0)))).await;
  let risen = until(&mut one, |state| watch(state) == "up").await;
  seen.dedup();
  assert_eq!(seen, [(3, "down"), (3, "watching"), (2, "up")]);
  assert_eq!(risen.shared.world.seconds_left(), 0);
  let all = fighters(&risen.shared);
  for id in [creator, other] {
    let fighter = &all[&id];
    assert_eq!((fighter.role, fighter.life, fighter.weapon), (2, 150, 4));
  }
  assert_eq!((all[&third].role, all[&third].life), (1, 100));
}

/// In Last Man Standing, a spectator whose player holds the card of the spectator stays one through
/// the round, the pause and the next round. The creator, who kills the other player and asks the
/// card in the pause, becomes a spectator at the step that starts the next round, with the points
/// of his fighter, while the other player rises in the role 2 that he asked.
#[tokio::test]
async fn the_card_of_the_spectator_keeps_a_spectator_and_benches_a_fighter_at_the_next_round() {
  let address = started().await;
  let Duel { mut one, mut two, creator, other, aim } = duel(address, Mode::LastManStanding).await;
  send(&mut two, &Client::Intents(Steps { sequence: 2, intents: [still(2); REPEATS] })).await;
  kept(two);
  let (three, idle) = watcher(address, "Three", 0).await;
  kept(three);
  until(&mut one, |state| spectators(state).contains(&idle)).await;
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  let (_, sent) = felled(&mut one, firing, other, &[idle]).await;
  send(&mut one, &Client::Intents(Steps { sequence: sent + 1, intents: [still(0); REPEATS] }))
    .await;
  let mut points = 0;
  let risen = until(&mut one, |state| {
    let all = fighters(&state.shared);
    points = all.get(&creator).map_or(points, |fighter| fighter.points);
    all.get(&other).is_some_and(|fighter| !fighter.downed())
  })
  .await;
  let world = World::from_state(FIRST, risen.shared.world.clone());
  assert_eq!(world.fighters().keys().copied().collect::<Vec<_>>(), [other]);
  assert_eq!(world.fighters()[&other].role, 2);
  let benched = &world.spectators()[&creator];
  assert_eq!((benched.role(), benched.kills, benched.deaths, benched.points), (0, 0, 0, points));
  assert!(points > 0);
  for _ in 0..10 {
    assert_eq!(spectators(&state(&mut one).await), BTreeSet::from([creator, idle]));
  }
}
