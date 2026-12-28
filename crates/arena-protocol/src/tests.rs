use std::collections::{BTreeMap, BTreeSet};

use arena_sim::map::FIRST;
use arena_sim::moves::{
  Burst, Chance, Flag, Flagged, Id, Intents, Key, Level, Limits, Line, PackKind, Placing, Seeded,
  Spray, Start, Team, TeamPoints, World,
};

use super::{
  Answer, Change, Channel, Client, Declined, Error, Heard, Hello, KILLS, Lobby, MapId, Member,
  Misnamed, Mode, Refusal, Room, RoomId, SCORES, STATE_EVERY, Said, Server, Settings, Shared,
  State, Steps, Talk, VERSION, Welcome, named, settled, spoken, talked,
};

/// The fighters of a brawl.
const FIGHTERS: u32 = 10;

/// The most bytes of the message of a state of a brawl, which [`FIGHTERS`] fighters that each fire
/// and each hold a name of the most characters gave, among the most packs that the air holds.
const MOST: usize = 19_852;

/// The role of the fighter `id`.
fn role(id: u32) -> u8 {
  u8::try_from(id % 3 + 1).expect("a role is under 4")
}

/// The intents of the fighter `id` at `step` of a brawl: it runs from side to side, jumps, plays
/// its special, takes each weapon of its role in turn, and fires.
fn intents(id: u32, step: u32) -> Intents {
  let mut keys = [false; 5];
  let run = (step + id * 7) % 80;
  keys[Key::Right as usize] = run < 30;
  keys[Key::Left as usize] = run >= 50;
  keys[Key::Up as usize] = (step + id).is_multiple_of(45);
  keys[Key::Special as usize] = (step + id * 3) % 70 < 3;
  Intents {
    keys,
    aim: [400.0 + f64::from(id) * 380.0, 1400.0 + f64::from(id % 3) * 100.0],
    button: (step + id) % 16 < 8,
    slot: u8::try_from((step / 60 + id) % 3 + 1).expect("a key of a weapon is under 4"),
    role: role(id),
    team: None,
  }
}

/// Plays the step `step` of a brawl, in which the fighter 2 throws embers each 50 steps, and gives
/// what it started.
fn play(world: &mut World<Seeded>, step: u32) -> Vec<Start> {
  if step % 50 == 25 {
    let at = [900.0, 1600.0];
    world.burst(Burst { spray: Spray::Embers, count: 5, at, rotation: 0.0, by: Some(Id(2)) });
  }
  for id in 1..=FIGHTERS {
    assert!(world.intend(Id(id), intents(id, step)));
  }
  world.frame()
}

/// A world of [`FIGHTERS`] fighters in two teams after `steps` steps of a brawl, among heals in the
/// air, and what each step started. Each player enters as a spectator, and his fighter enters at
/// the first step, whose intents ask its role.
fn brawl(steps: u32) -> (World<Seeded>, Vec<Vec<Start>>) {
  let mut world = World::new(FIRST, Seeded::new(11));
  world.play(Mode::CaptureTheFlag);
  world.place(Placing::Air(PackKind::Heal));
  for id in 1..=FIGHTERS {
    assert!(world.add(Id(id)));
  }
  let starts = (0..steps).map(|step| play(&mut world, step)).collect();
  let teams = world.fighters().values().map(|fighter| fighter.team);
  assert!(
    teams.clone().any(|team| team == Some(Team::Blue)) && teams.clone().all(|team| team.is_some())
  );
  (world, starts)
}

/// The name of each fighter of a brawl, each of the most characters.
fn names() -> BTreeMap<Id, String> {
  (1..=FIGHTERS).map(|id| (Id(id), format!("Fighter{id:05}"))).collect()
}

/// The shared part of the state of `world`, with what its last [`STATE_EVERY`] steps started.
fn shared(world: &World<Seeded>, starts: &[Vec<Start>]) -> Shared {
  let last = starts.len() - STATE_EVERY as usize;
  Shared {
    map: MapId(0),
    world: world.state().clone(),
    starts: starts[last..].to_vec(),
    names: names(),
  }
}

/// The starts that a brawl seldom makes: the lines of a kill and of the end of a round, each move
/// of a flag, a new round, and each level of a kill.
fn seldom() -> Vec<Start> {
  let lines = [Line::Killed { by: Id(1), of: Id(2) }, Line::TeamWon(Team::Blue), Line::Ended];
  let flagged = [
    Flagged::Taken { team: Team::Red, by: Id(3) },
    Flagged::Returned(Team::Red),
    Flagged::Captured(Team::Blue),
  ];
  let mut starts: Vec<Start> = lines.into_iter().map(Start::Line).collect();
  starts.extend(flagged.map(Start::Flag));
  starts.push(Start::Round);
  starts.extend(LEVELS.map(|level| Start::Streak { by: Id(3), level }));
  starts
}

/// Each level of a kill, in its order.
const LEVELS: [Level; 7] = [
  Level::First,
  Level::Awesome,
  Level::Kicking,
  Level::Insane,
  Level::Owning,
  Level::Ripping,
  Level::Devil,
];

/// A message of each kind, and of each answer to a hello.
fn messages() -> (Vec<Client>, Vec<Server>) {
  let (world, mut starts) = brawl(200);
  starts[199].push(Start::Line(Line::TeamWon(Team::Red)));
  starts[199].extend(seldom());
  assert!(!world.shots().is_empty() && !world.stuck().is_empty());
  let started = starts.concat();
  assert!(started.iter().any(|start| matches!(start, Start::Effect(_))));
  assert!(started.iter().any(|start| matches!(start, Start::Burst { .. })));
  assert!(started.iter().any(|start| matches!(start, Start::Take(_))));
  let shared = Shared { map: MapId(0), world: world.state().clone(), starts, names: names() };
  let clients = vec![
    Client::Hello(Hello { version: VERSION, name: "Hello".to_owned() }),
    Client::Intents(Steps { sequence: 7, intents: [5, 6, 7].map(|step| intents(4, step)) }),
    Client::Create(Settings {
      limit: 4,
      kills: 100,
      packs: false,
      ..Settings::new("Mine".to_owned())
    }),
    Client::Join(RoomId(3)),
    Client::QuickJoin,
    Client::Leave,
    Client::Chat("Hello all".to_owned()),
    Client::Kick(Id(u32::MAX)),
    Client::Change(Change::Map(MapId(u8::MAX))),
    Client::Change(Change::Mode(Mode::DeathMatch)),
    Client::Change(Change::Mode(Mode::TeamDeathMatch)),
    Client::Change(Change::Mode(Mode::TeamDeathMatchNoRespawn)),
    Client::Change(Change::Mode(Mode::CaptureTheFlag)),
    Client::Change(Change::Mode(Mode::LastManStanding)),
  ];
  let welcome = |answer| Server::Welcome(Welcome { version: VERSION, answer });
  let room = |id, players| Room {
    id: RoomId(id),
    settings: Settings { limit: 16, ..Settings::new(format!("Quiet Harbor {id}")) },
    creator: "Hello".to_owned(),
    players,
  };
  let lobby = Lobby { rooms: vec![room(1, 16), room(4, 1)], players: vec!["Other".to_owned()] };
  let said = |name: &str, line: &str| Said { name: name.to_owned(), line: line.to_owned() };
  let servers = vec![
    welcome(Answer::Joined { player: Id(3) }),
    welcome(Answer::Refused(Refusal::Version)),
    welcome(Answer::Refused(Refusal::Name(Misnamed::Long))),
    welcome(Answer::Refused(Refusal::Taken)),
    Server::State(Box::new(State { applied: 9, shared })),
    Server::Lobby(lobby),
    Server::Chat(vec![said("Hello", "Hi"), said("Other", &"é".repeat(200))]),
    Server::Entered(room(2, 3)),
    Server::Declined(Declined::Full),
    Server::Declined(Declined::LongLine),
    Server::Declined(Declined::Map),
    Server::Declined(Declined::Score),
    Server::Declined(Declined::Absent),
    Server::Kicked(room(5, 2)),
    Server::Roster(vec![
      Member { id: Id(3), name: "Hello".to_owned() },
      Member { id: Id(u32::MAX), name: "Other".to_owned() },
    ]),
  ];
  talking(clients, servers)
}

/// `clients` and `servers`, with a line of the chat of a room on each channel, the lines that its
/// players hear, with a team and with none, and each refusal of a line of a room.
fn talking(mut clients: Vec<Client>, mut servers: Vec<Server>) -> (Vec<Client>, Vec<Server>) {
  let talk = |channel, line: &str| Talk { channel, line: line.to_owned() };
  let long = "é".repeat(150);
  clients.extend([Channel::All, Channel::Team].map(|channel| Client::Talk(talk(channel, &long))));
  let heard = |name: &str, team, channel| {
    Server::Heard(Heard { name: name.to_owned(), team, talk: talk(channel, "Hi") })
  };
  servers.extend([
    heard("Hello", None, Channel::All),
    heard("Other", Some(Team::Red), Channel::Team),
    heard("Hello", Some(Team::Blue), Channel::All),
  ]);
  let refused = [Declined::LongTalk, Declined::TalkControl, Declined::NoTeam];
  servers.extend(refused.map(Server::Declined));
  (clients, servers)
}

#[test]
fn each_message_encodes_and_decodes_to_an_equal_value() {
  let (clients, servers) = messages();
  for message in clients {
    assert_eq!(Client::decode(&message.encode()), Ok(message));
  }
  for message in servers {
    assert_eq!(Server::decode(&message.encode()), Ok(message));
  }
}

/// The steps left of the pause at the end of a round travel with the state of a world: the bytes of
/// a state end with them, and a client decodes 799 steps left as 20 seconds left, 40 as 1 and none
/// as 0, as the server set them.
#[test]
fn the_seconds_left_of_the_pause_travel_with_the_state_of_a_world() {
  let (world, starts) = brawl(60);
  let mut bytes = postcard::to_allocvec(world.state()).expect("a state encodes");
  assert_eq!(world.state().seconds_left(), 0);
  assert_eq!(bytes.split_off(bytes.len() - 2), [0, 0]);
  let seconds = |pause: &[u8]| {
    let bytes = [&bytes[..], pause, &[0]].concat();
    let state: arena_sim::moves::State<Seeded> = postcard::from_bytes(&bytes).expect("a state");
    state
  };
  let lefts: Vec<_> =
    [&[0x9f, 0x06][..], &[40], &[0]].map(|pause| seconds(pause).seconds_left()).to_vec();
  assert_eq!(lefts, [20, 1, 0]);
  let shared = Shared {
    map: MapId(0),
    world: seconds(&[0x9f, 0x06]),
    starts: starts[50..].to_vec(),
    names: names(),
  };
  let message = Server::State(Box::new(State { applied: 4, shared }));
  assert_eq!(Server::decode(&message.encode()), Ok(message));
}

/// The flags and the points of the teams travel with the state of a world: the bytes of a state end
/// with its flags, then the points of the blue and of the red team, before the pause, which a
/// client decodes as the server set them, a flag on the back of its carrier too.
#[test]
fn the_flags_and_the_points_of_the_teams_travel_with_the_state_of_a_world() {
  let (world, starts) = brawl(60);
  let mut bytes = postcard::to_allocvec(world.state()).expect("a state encodes");
  let flags = postcard::to_allocvec(world.flags()).expect("the flags encode");
  assert_eq!(world.state().team_points(), TeamPoints::default());
  assert_eq!(bytes.split_off(bytes.len() - flags.len() - 4), [flags, vec![0, 0, 0, 0]].concat());
  let carried = vec![Flag { carrier: Some(Id(1)), ..world.flags()[0] }, world.flags()[1]];
  bytes.extend(postcard::to_allocvec(&carried).expect("the flags encode"));
  bytes.extend([30, 2, 0, 0]);
  let state: arena_sim::moves::State<Seeded> = postcard::from_bytes(&bytes).expect("a state");
  assert_eq!(state.team_points(), TeamPoints { blue: 30, red: 2 });
  assert_eq!(World::from_state(FIRST, state.clone()).flags(), carried);
  let shared =
    Shared { map: MapId(0), world: state, starts: starts[50..].to_vec(), names: names() };
  let message = Server::State(Box::new(State { applied: 4, shared }));
  assert_eq!(Server::decode(&message.encode()), Ok(message));
}

/// The streak of each fighter and whether the round had its first kill travel with the state of a
/// world: the bytes of a state end with its pause, then 1 when the round had its first kill, else
/// 0, and a fighter carries its streak, which a client decodes as the server set them.
#[test]
fn the_streaks_and_the_first_kill_of_a_round_travel_with_the_state_of_a_world() {
  let (world, starts) = brawl(60);
  let bytes = postcard::to_allocvec(world.state()).expect("a state encodes");
  let fighters = postcard::to_allocvec(world.fighters()).expect("the fighters encode");
  assert_eq!((bytes.starts_with(&fighters), bytes.last()), (true, Some(&0)));
  let mut streaked = world.fighters().clone();
  streaked.get_mut(&Id(1)).expect("the fighter 1 stands").streak = 7;
  let mut bytes = [
    postcard::to_allocvec(&streaked).expect("the fighters encode"),
    bytes[fighters.len()..bytes.len() - 1].to_vec(),
    vec![1],
  ]
  .concat();
  let state: arena_sim::moves::State<Seeded> = postcard::from_bytes(&bytes).expect("a state");
  assert_eq!(World::from_state(FIRST, state.clone()).fighters()[&Id(1)].streak, 7);
  assert_eq!(postcard::to_allocvec(&state).expect("a state encodes"), bytes);
  bytes.pop();
  bytes.push(2);
  assert!(postcard::from_bytes::<arena_sim::moves::State<Seeded>>(&bytes).is_err());
  let shared =
    Shared { map: MapId(0), world: state, starts: starts[50..].to_vec(), names: names() };
  let message = Server::State(Box::new(State { applied: 4, shared }));
  assert_eq!(Server::decode(&message.encode()), Ok(message));
}

/// The level of a kill travels as the start of its step, after each other kind of start, with its
/// killer and the place of its level, as postcard writes them.
#[test]
fn the_level_of_a_kill_carries_its_exact_bytes() {
  for (at, level) in (0u8..).zip(LEVELS) {
    let start = Start::Streak { by: Id(3), level };
    let bytes = postcard::to_allocvec(&start).expect("a start encodes");
    assert_eq!(bytes, [6, 3, at], "{level:?}");
    assert_eq!(postcard::from_bytes::<Start>(&bytes), Ok(start));
  }
  assert!(postcard::from_bytes::<Start>(&[6, 3, 7]).is_err());
}

/// The settings of a room carry the limit of score after the limit of kills, and the creator
/// changes each limit with a change of its own, as postcard writes them: one byte for a limit of
/// kills, and a varint for a limit of score.
#[test]
fn the_settings_and_each_change_of_a_limit_carry_their_exact_bytes() {
  let create = Client::Create(Settings::new("Mine".to_owned()));
  let cases = [
    (create, vec![2, 4, b'M', b'i', b'n', b'e', 0, 10, 20, 0xc8, 0x01, 1, 0]),
    (Client::Change(Change::Kills(KILLS[5])), vec![8, 2, 100]),
    (Client::Change(Change::Score(100)), vec![8, 3, 100]),
    (Client::Change(Change::Score(SCORES[5])), vec![8, 3, 0xe8, 0x07]),
  ];
  for (message, bytes) in cases {
    assert_eq!(message.encode(), bytes, "{message:?}");
    assert_eq!(Client::decode(&bytes), Ok(message));
  }
}

/// The limits of a world travel with its state, as the limits of its settings gave them, so the
/// prediction of a client ends a round at the same kill as the server.
#[test]
fn the_limits_of_a_world_travel_with_its_state() {
  let (mut world, _) = brawl(60);
  let settings = Settings { kills: 40, score: 1000, ..Settings::new("Mine".to_owned()) };
  assert_eq!(world.state().limits(), None);
  world.end_rounds_at(settings.limits());
  let bytes = postcard::to_allocvec(world.state()).expect("a state encodes");
  let state: arena_sim::moves::State<Seeded> = postcard::from_bytes(&bytes).expect("a state");
  assert_eq!(state.limits(), Some(Limits { kills: 40, score: 1000 }));
}

#[test]
fn the_shared_part_that_the_server_encodes_once_gives_the_state_of_each_client() {
  let (world, starts) = brawl(60);
  let shared = shared(&world, &starts);
  let encoded = shared.encode();
  for applied in [0, 1, 58, u32::MAX] {
    let message = Server::State(Box::new(State { applied, shared: shared.clone() }));
    assert_eq!(encoded.state(applied), message.encode(), "{applied}");
  }
}

/// The intents of each step carry the team that the player asks at that step, after his role:
/// 0 for none, else 1 and the team, 0 for blue and 1 for red.
#[test]
fn the_intents_carry_the_team_that_a_step_asks() {
  for (team, asked) in [(None, &[0][..]), (Some(Team::Blue), &[1, 0]), (Some(Team::Red), &[1, 1])] {
    let step = Intents { keys: [false; 5], aim: [0.0; 2], button: false, slot: 1, role: 2, team };
    let message = Client::Intents(Steps { sequence: 1, intents: [step; 3] });
    let one = [&[0; 22][..], &[1, 2], asked].concat();
    let bytes = message.encode();
    assert_eq!(bytes, [&[1, 1][..], &one, &one, &one].concat(), "{team:?}");
    assert_eq!(Client::decode(&bytes), Ok(message), "{team:?}");
  }
}

#[test]
fn a_hello_or_a_welcome_of_another_version_gives_that_version_and_no_more() {
  let other = VERSION + 1;
  let mut hello = Client::Hello(Hello { version: other, name: String::new() }).encode();
  let answer = Answer::Refused(Refusal::Version);
  let mut welcome = Server::Welcome(Welcome { version: other, answer }).encode();
  for bytes in [&mut hello, &mut welcome] {
    bytes.extend([0xff; 4]);
  }
  assert_eq!(Client::decode(&hello), Err(Error::Version(other)));
  assert_eq!(Server::decode(&welcome), Err(Error::Version(other)));
}

/// The FNV-1a digest of `bytes`, which no release of Rust changes, as a new release can change the
/// digest of `DefaultHasher`.
fn digest(bytes: &[u8]) -> u64 {
  let mix = |hash: u64, &byte: &u8| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
  bytes.iter().fold(0xcbf2_9ce4_8422_2325, mix)
}

/// The pin of the format of [`VERSION`]: the digest of the bytes of a state of a world in each
/// mode, with a spectator and the teams of the mode, and of a message of each kind. postcard writes
/// the fields by their place alone, so a field that a message adds, drops or moves changes the
/// digest, and a side of the old version would read the bytes of the new as other values. When the
/// pin changes, raise [`VERSION`] in the same change and pin the two again.
#[test]
fn the_format_of_this_version_keeps_its_bytes() {
  let mut bytes = Vec::new();
  for mode in [
    Mode::DeathMatch,
    Mode::TeamDeathMatch,
    Mode::TeamDeathMatchNoRespawn,
    Mode::CaptureTheFlag,
    Mode::LastManStanding,
  ] {
    let mut world = World::new(FIRST, Seeded::new(11));
    world.play(mode);
    for id in 1..=FIGHTERS {
      assert!(world.add(Id(id)) && world.intend(Id(id), intents(id, 0)));
    }
    assert!(world.add(Id(FIGHTERS + 1)));
    world.frame();
    let lines = [Line::Killed { by: Id(1), of: Id(2) }, Line::TeamWon(Team::Blue), Line::Ended];
    let mut starts = vec![vec![Start::Round], lines.into_iter().map(Start::Line).collect()];
    starts[1].insert(1, Start::Streak { by: Id(1), level: Level::Awesome });
    assert!(world.spectators().contains_key(&Id(FIGHTERS + 1)), "{mode:?}");
    let teams = world.fighters().values().map(|fighter| fighter.team.is_some());
    assert_eq!(teams.collect::<BTreeSet<_>>(), BTreeSet::from([mode.teams()]), "{mode:?}");
    bytes.extend(shared(&world, &starts).encode().state(60));
  }
  let (clients, servers) = messages();
  bytes.extend(clients.iter().flat_map(Client::encode));
  bytes.extend(servers.iter().filter(|m| !matches!(m, Server::State(_))).flat_map(Server::encode));
  assert_eq!((VERSION, digest(&bytes)), (30, 0x78ec_552f_a820_fcf8));
}

#[test]
fn a_world_rebuilt_from_a_decoded_state_steps_as_the_world_of_the_server() {
  let (mut server, starts) = brawl(150);
  let message = shared(&server, &starts).encode().state(150);
  let shared = match Server::decode(&message) {
    Ok(Server::State(state)) if state.applied == 150 => state.shared,
    other => panic!("{other:?}"),
  };
  assert_eq!(shared.world.step(), 150);
  let mut client = World::from_state(FIRST, shared.world);
  assert_eq!(client.state(), server.state());
  for step in 150..300 {
    assert_eq!(play(&mut client, step), play(&mut server, step), "step {step}");
    assert_eq!(client.state(), server.state(), "step {step}");
  }
  assert_eq!(client.fighters().len(), 10);
}

/// The message of the largest state of a brawl, in which each fighter fires until the shots stuck
/// in the map reach their most, stays under [`MOST`] bytes.
#[test]
fn the_state_of_10_fighters_that_each_fire_stays_under_its_bound() {
  let (mut world, mut starts) = brawl(1);
  let (mut most, mut fired) = (0, BTreeSet::new());
  for step in 0..1600 {
    starts.push(play(&mut world, step));
    fired.extend(world.shots().iter().map(|shot| shot.by));
    if starts.len() >= STATE_EVERY as usize {
      most = most.max(shared(&world, &starts).encode().state(step).len());
    }
  }
  assert_eq!(fired, (1..=FIGHTERS).map(Id).collect());
  assert_eq!((world.stuck().len(), world.packs().len()), (150, 10));
  assert!(most <= MOST, "the largest state holds {most} bytes, over {MOST}");
}

/// A whole number from 0 to `end`, which it never gives.
#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_precision_loss,
  clippy::cast_sign_loss,
  reason = "a chance from 0 to 1, which it never gives, times a small length is a whole index"
)]
fn below(chance: &mut Seeded, end: usize) -> usize {
  (chance.chance() * end as f64) as usize
}

fn byte(chance: &mut Seeded) -> u8 {
  u8::try_from(below(chance, 256)).expect("a byte is under 256")
}

/// A decoder of one side, which gives no message.
type Decode = fn(&[u8]) -> Result<(), Error>;

fn client(bytes: &[u8]) -> Result<(), Error> {
  Client::decode(bytes).map(drop)
}

fn server(bytes: &[u8]) -> Result<(), Error> {
  Server::decode(bytes).map(drop)
}

/// Decodes `bytes` as each side does. A test that calls it with bytes that it does not know fails
/// only when a decoder panics.
fn either(bytes: &[u8]) -> [bool; 2] {
  [client(bytes).is_ok(), server(bytes).is_ok()]
}

#[test]
fn a_decoder_gives_an_error_and_never_panics_on_bytes_that_are_not_a_message() {
  let (clients, servers) = messages();
  let mut chance = Seeded::new(29);
  let samples = clients
    .iter()
    .map(|message| (message.encode(), client as Decode))
    .chain(servers.iter().map(|message| (message.encode(), server as Decode)));
  for (bytes, decode) in samples {
    assert_eq!(decode(&bytes), Ok(()));
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(decode(&longer), Err(Error::Trailing(1)));
    for _ in 0..200 {
      let cut = below(&mut chance, bytes.len());
      let end = Err(Error::Bytes(postcard::Error::DeserializeUnexpectedEnd));
      assert_eq!(decode(&bytes[..cut]), end, "cut at {cut} of {}", bytes.len());
      let mut changed = bytes.clone();
      changed[below(&mut chance, bytes.len())] ^= byte(&mut chance) | 1;
      either(&changed);
    }
  }
  for _ in 0..2000 {
    let length = below(&mut chance, 300);
    let bytes: Vec<u8> = (0..length).map(|_| byte(&mut chance)).collect();
    either(&bytes);
  }
}

#[test]
fn a_name_holds_1_to_12_letters_from_a_to_z_and_no_other_character() {
  assert_eq!(
    ["A", "z", "Hello", "hELLO", "ABCDEFGHIJKL"].map(named),
    [Ok(()), Ok(()), Ok(()), Ok(()), Ok(())]
  );
  assert_eq!(named(""), Err(Misnamed::Empty));
  assert_eq!(
    ["Hello1", "1", "Hello_1", "Hello World", "Hé", "Hello!", "Hello\n", "ABCDEFGHIJ123"]
      .map(named),
    [Err(Misnamed::Character); 8]
  );
  assert_eq!(named("ABCDEFGHIJKLM"), Err(Misnamed::Long));
  let said = [Misnamed::Empty, Misnamed::Character, Misnamed::Long].map(|fault| fault.to_string());
  assert_eq!(
    said,
    [
      "the name is empty",
      "the name holds a character that is not a letter from A to Z",
      "the name holds more than 12 characters",
    ]
  );
}

#[test]
fn a_line_of_the_chat_holds_1_to_200_characters() {
  let most = "é".repeat(200);
  assert_eq!((spoken("Hi"), spoken(&most)), (Ok(()), Ok(())));
  assert_eq!(
    (spoken(""), spoken(&format!("{most}a"))),
    (Err(Declined::EmptyLine), Err(Declined::LongLine))
  );
  let said = [Declined::Full, Declined::Unknown, Declined::EmptyLine, Declined::LongLine]
    .map(|fault| fault.to_string());
  assert_eq!(
    said,
    [
      "the room is full",
      "the room does not exist",
      "the line is empty",
      "the line holds more than 200 characters",
    ]
  );
}
#[test]
fn a_line_of_the_chat_of_a_room_holds_1_to_150_characters_and_no_control_character() {
  let most = "é".repeat(150);
  assert_eq!((talked("Hi all !"), talked(&most)), (Ok(()), Ok(())));
  assert_eq!(
    [talked(""), talked(&format!("{most}a")), talked("Hi\tall"), talked("Hi\n"), talked("\u{7f}")],
    [
      Err(Declined::EmptyLine),
      Err(Declined::LongTalk),
      Err(Declined::TalkControl),
      Err(Declined::TalkControl),
      Err(Declined::TalkControl),
    ]
  );
  let said = [Declined::LongTalk, Declined::TalkControl, Declined::NoTeam].map(|f| f.to_string());
  assert_eq!(
    said,
    [
      "the line holds more than 150 characters",
      "the line holds a control character",
      "only a fighter of a team says a line to his team",
    ]
  );
}

#[test]
fn the_settings_of_a_room_hold_a_name_of_1_to_50_characters_and_values_of_their_lists() {
  let given = |name: &str| Settings::new(name.to_owned());
  let most = "é".repeat(50);
  assert_eq!(
    (settled(given(&format!("  \u{a0}{most}\u{2003} "))), settled(given("A b"))),
    (Ok(given(&most)), Ok(given("A b")))
  );
  assert_eq!(
    given("Mine"),
    Settings {
      name: "Mine".to_owned(),
      mode: Mode::DeathMatch,
      limit: 10,
      kills: 20,
      score: 200,
      packs: true,
      map: MapId(0),
    }
  );
  let cases = [
    (given(""), Declined::EmptyRoomName),
    (given("   "), Declined::EmptyRoomName),
    (given(&format!("{most}a")), Declined::LongRoomName),
    (given("A\u{7}b"), Declined::RoomNameControl),
    (given("\tMine"), Declined::RoomNameControl),
    (given("Mine\n"), Declined::RoomNameControl),
    (given("  \t  "), Declined::RoomNameControl),
    (Settings { limit: 5, ..given("Mine") }, Declined::Limit),
    (Settings { kills: 30, ..given("Mine") }, Declined::Kills),
    (Settings { score: 0, ..given("Mine") }, Declined::Score),
    (Settings { score: 300, ..given("Mine") }, Declined::Score),
    (Settings { score: 1001, ..given("Mine") }, Declined::Score),
    (Settings { map: MapId(2), ..given("Mine") }, Declined::Map),
  ];
  for (settings, refused) in cases {
    assert_eq!(settled(settings.clone()), Err(refused), "{settings:?}");
  }
  let said = [
    Declined::EmptyRoomName,
    Declined::LongRoomName,
    Declined::RoomNameControl,
    Declined::Limit,
    Declined::Kills,
    Declined::Score,
    Declined::Map,
  ]
  .map(|fault| fault.to_string());
  assert_eq!(
    said,
    [
      "the name of the room is empty",
      "the name of the room holds more than 50 characters",
      "the name of the room holds a control character",
      "the limit of players is not one of [4, 6, 8, 10, 12, 14, 16]",
      "the limit of kills is not one of [10, 20, 40, 60, 80, 100]",
      "the limit of score is not one of [100, 200, 400, 600, 800, 1000]",
      "the game holds no such map",
    ]
  );
}
