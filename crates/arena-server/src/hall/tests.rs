use std::collections::{BTreeMap, BTreeSet};

use arena_protocol::{
  Answer, Change, Channel, Client, Declined, Heard, Hello, Lobby, MapId, Misnamed, Mode, Refusal,
  RoomId, STATE_EVERY, Said, Server, Settings, Steps, Talk, VERSION, Welcome,
};
use arena_sim::moves::{Id, Intents, Placing, Team};

use super::{Do, FIRST, Hall, SECOND};

fn hello(version: u16, name: &str) -> Vec<u8> {
  Client::Hello(Hello { version, name: name.to_owned() }).encode()
}

fn welcome(answer: Answer) -> Vec<u8> {
  Server::Welcome(Welcome { version: VERSION, answer }).encode()
}

/// A create of a room with the default settings.
fn create() -> Vec<u8> {
  Client::Create(Settings::new("Mine".to_owned())).encode()
}

fn still() -> Vec<u8> {
  let intents =
    Intents { keys: [false; 5], aim: [0.0, 0.0], button: false, slot: 1, role: 1, team: None };
  Client::Intents(Steps { sequence: 1, intents: [intents; 3] }).encode()
}

/// The id of a new player in the lobby of `hall`, whose name is `name`.
fn signed(hall: &mut Hall, name: &str) -> Id {
  let id = hall.open();
  let done = hall.hear(id, &hello(VERSION, name));
  assert_eq!(done.first(), Some(&Do::Send(id, welcome(Answer::Joined { player: id }))));
  id
}

/// A name of letters alone: `prefix`, then each digit of `number` as a letter, `a` for 0.
fn lettered(prefix: &str, number: usize) -> String {
  let digits = number.to_string();
  let letters = digits.bytes().map(|digit| char::from(b'a' + digit - b'0'));
  format!("{prefix}{}", letters.collect::<String>())
}

/// The links to which `done` sends a message for which `kind` holds, in their order.
fn sent(done: &[Do], kind: fn(&Server) -> bool) -> Vec<Id> {
  let to = |one: &Do| match one {
    Do::Send(id, bytes) => Server::decode(bytes).is_ok_and(|message| kind(&message)).then_some(*id),
    Do::End(_) | Do::Say(_) => None,
  };
  done.iter().filter_map(to).collect()
}

fn lobby(message: &Server) -> bool {
  matches!(message, Server::Lobby(_))
}

#[test]
fn a_hello_gives_a_welcome_and_the_lobby() {
  let mut hall = Hall::new(Placing::Spots);
  let id = hall.open();
  assert_eq!(id, Id(1));
  let lobby = Lobby { rooms: Vec::new(), players: vec!["Hello".to_owned()] };
  assert_eq!(
    hall.hear(id, &hello(VERSION, "Hello")),
    [
      Do::Send(id, welcome(Answer::Joined { player: id })),
      Do::Say("player 1 Hello joins".to_owned()),
      Do::Send(id, Server::Lobby(lobby).encode()),
    ]
  );
}

#[test]
fn a_hello_of_another_version_or_a_wrong_name_gets_a_refusal_and_its_link_ends() {
  for (bytes, refusal) in [
    (hello(VERSION + 1, "Hello"), Refusal::Version),
    (hello(VERSION, ""), Refusal::Name(Misnamed::Empty)),
    (hello(VERSION, "Hello_1"), Refusal::Name(Misnamed::Character)),
    (hello(VERSION, "Hello1"), Refusal::Name(Misnamed::Character)),
    (hello(VERSION, "ABCDEFGHIJKLM"), Refusal::Name(Misnamed::Long)),
  ] {
    let mut hall = Hall::new(Placing::Spots);
    let id = hall.open();
    assert_eq!(
      hall.hear(id, &bytes),
      [Do::Send(id, welcome(Answer::Refused(refusal))), Do::End(id)]
    );
    assert_eq!(hall.hear(id, &hello(VERSION, "Hello")), []);
    assert_eq!(hall.close(id), []);
    assert!(hall.players.is_empty() && hall.greeting.is_empty());
  }
}

#[test]
fn a_message_out_of_its_turn_ends_its_link() {
  let mut hall = Hall::new(Placing::Spots);
  for bytes in [still(), vec![7, 7, 7], create()] {
    let id = hall.open();
    assert_eq!(hall.hear(id, &bytes), [Do::End(id)]);
  }
  let lobby = [hello(VERSION, "Again")];
  let room = [create(), Client::QuickJoin.encode(), Client::Chat("Hi".to_owned()).encode()];
  for (count, (bytes, enters)) in lobby
    .into_iter()
    .map(|bytes| (bytes, false))
    .chain(room.into_iter().map(|bytes| (bytes, true)))
    .enumerate()
  {
    let name = lettered("Player", count);
    let id = signed(&mut hall, &name);
    if enters {
      hall.hear(id, &create());
    }
    let said = format!("player {} {name} leaves", id.0);
    assert_eq!(hall.hear(id, &bytes), [Do::End(id), Do::Say(said)]);
    assert!(hall.players.is_empty() && hall.rooms.is_empty());
  }
}

#[test]
fn a_link_with_no_hello_ends_once_when_it_closes() {
  let mut hall = Hall::new(Placing::Spots);
  let waiting = hall.open();
  assert_eq!(hall.close(waiting), [Do::End(waiting)]);
  assert_eq!(hall.close(waiting), []);
}

#[test]
fn the_ids_skip_the_ids_that_a_link_holds_when_they_wrap() {
  let mut hall = Hall::new(Placing::Spots);
  assert_eq!(hall.open(), Id(1));
  assert_eq!(signed(&mut hall, "Two"), Id(2));
  hall.next = u32::MAX;
  assert_eq!([hall.open(), hall.open(), hall.open()], [Id(u32::MAX), Id(0), Id(3)]);
}

#[test]
fn a_late_timer_plays_at_most_5_steps_in_each_room_and_says_how_many_it_drops() {
  let mut hall = Hall::new(Placing::Spots);
  let ids = [signed(&mut hall, "One"), signed(&mut hall, "Two")];
  for id in ids {
    hall.hear(id, &create());
  }
  let done = hall.tick(8);
  assert_eq!(done.first(), Some(&Do::Say("the timer drops 3 steps".to_owned())));
  for id in ids {
    assert_eq!(done.iter().filter(|one| matches!(one, Do::Send(to, _) if *to == id)).count(), 2);
  }
  assert_eq!(done.len(), 5);
}

#[test]
fn a_name_that_a_player_holds_with_any_case_gets_a_refusal_and_its_link_ends_until_he_leaves() {
  let mut hall = Hall::new(Placing::Spots);
  let first = signed(&mut hall, "Hello");
  let playing = signed(&mut hall, "Other");
  hall.hear(playing, &create());
  for asked in ["Hello", "hello", "HELLO", "other", "OTHER"] {
    let id = hall.open();
    assert_eq!(
      hall.hear(id, &hello(VERSION, asked)),
      [Do::Send(id, welcome(Answer::Refused(Refusal::Taken))), Do::End(id)],
      "{asked}"
    );
    assert!(!hall.players.contains_key(&id) && !hall.greeting.contains(&id), "{asked}");
  }
  assert_eq!(hall.players.len(), 2);
  assert_eq!(hall.close(first)[..2], [Do::End(first), Do::Say("player 1 Hello leaves".to_owned())]);
  let again = signed(&mut hall, "HELLO");
  assert_eq!(hall.players[&again].name, "HELLO");
  signed(&mut hall, "Free");
}

/// The names of the first `count` rooms that quick joins create in a new hall, as players quick
/// join one after the other, so that each room fills before the next one comes.
fn christened(count: usize) -> Vec<String> {
  let mut hall = Hall::new(Placing::Spots);
  let mut names = Vec::new();
  for number in 0.. {
    if names.len() == count {
      break;
    }
    let id = signed(&mut hall, &lettered("Player", number));
    for one in hall.hear(id, &Client::QuickJoin.encode()) {
      if let Do::Say(line) = one
        && let Some((_, told)) = line.split_once(" creates the room ")
        && let Some((name, _)) = told.split_once(" with the mode ")
      {
        names.push(name.to_owned());
      }
    }
  }
  names
}

/// Once each pair is taken, a pair at random takes the first number from 2 that no room holds, so
/// a pair that comes again takes 3.
#[test]
fn the_rooms_take_free_pairs_of_words_at_random_from_a_seeded_source_then_the_first_free_number() {
  let names = christened(300);
  assert_eq!(names.len(), 300);
  assert_eq!(names[..2], ["Misty Harbor", "Hidden Forge"]);
  let pairs: BTreeSet<String> = FIRST
    .iter()
    .flat_map(|first| SECOND.iter().map(move |second| format!("{first} {second}")))
    .collect();
  assert_eq!(names[..256].iter().cloned().collect::<BTreeSet<_>>(), pairs);
  let mut numbers: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
  for name in &names[256..] {
    let (pair, number) = name.rsplit_once(' ').expect("a pair and a number");
    assert!(pairs.contains(pair), "{name}");
    numbers.entry(pair).or_default().push(number.parse().expect("a number"));
  }
  for (pair, taken) in &numbers {
    assert_eq!(*taken, (2..).take(taken.len()).collect::<Vec<u32>>(), "{pair}");
  }
  assert!(numbers.values().any(|taken| taken.len() > 1), "{numbers:?}");
  assert_eq!(christened(2), names[..2]);
}

/// The server sends the lobby only when it changes, and then once to each player in the lobby: an
/// event in a room, a step, a refused join and a line of the chat send no lobby.
#[test]
fn a_change_of_the_lobby_goes_once_to_each_player_in_the_lobby_and_to_no_other() {
  let mut hall = Hall::new(Placing::Spots);
  let waiting: Vec<Id> =
    (0..5).map(|number| signed(&mut hall, &lettered("Lobby", number))).collect();
  let mut playing = Vec::new();
  for number in 0..3 {
    let id = signed(&mut hall, &lettered("Room", number));
    assert_eq!(sent(&hall.hear(id, &Client::QuickJoin.encode()), lobby), waiting);
    playing.push(id);
  }
  assert_eq!(sent(&hall.hear(waiting[0], &create()), lobby), waiting[1..]);
  assert_eq!(hall.hear(playing[0], &still()), []);
  let ticked = hall.tick(STATE_EVERY);
  assert_eq!((sent(&ticked, lobby), ticked.len()), (Vec::new(), 4));
  let unknown = Server::Declined(Declined::Unknown).encode();
  assert_eq!(
    hall.hear(waiting[1], &Client::Join(RoomId(9)).encode()),
    [Do::Send(waiting[1], unknown)]
  );
  let empty = Server::Declined(Declined::EmptyLine).encode();
  assert_eq!(
    hall.hear(waiting[1], &Client::Chat(String::new()).encode()),
    [Do::Send(waiting[1], empty)]
  );
  let line = Said { name: "Lobbyb".to_owned(), line: "Hi".to_owned() };
  let chat = |message: &Server| matches!(message, Server::Chat(lines) if lines.len() == 1);
  let done = hall.hear(waiting[1], &Client::Chat("Hi".to_owned()).encode());
  assert_eq!((sent(&done, chat), done.len()), (waiting[1..].to_vec(), 4));
  let done = hall.hear(playing[1], &Client::Leave.encode());
  let mut arrived = waiting[1..].to_vec();
  arrived.push(playing[1]);
  let roster = |message: &Server| matches!(message, Server::Roster(_));
  assert_eq!((sent(&done, lobby), sent(&done, roster)), (arrived, vec![playing[0], playing[2]]));
  assert_eq!(done.len(), 8);
  assert_eq!(done[7], Do::Send(playing[1], Server::Chat(vec![line]).encode()));
}

#[test]
fn a_player_who_enters_the_lobby_gets_its_last_20_lines_of_the_chat() {
  let mut hall = Hall::new(Placing::Spots);
  let talker = signed(&mut hall, "Talker");
  let lines: Vec<String> = (1..=21).map(|number| format!("Line {number}")).collect();
  for line in &lines {
    hall.hear(talker, &Client::Chat(line.clone()).encode());
  }
  let late = hall.open();
  let done = hall.hear(late, &hello(VERSION, "Late"));
  let said = lines[1..].iter().map(|line| Said { name: "Talker".to_owned(), line: line.clone() });
  assert_eq!(done.last(), Some(&Do::Send(late, Server::Chat(said.collect()).encode())));
}
#[test]
fn a_create_says_the_name_and_the_settings_of_the_room() {
  let mut hall = Hall::new(Placing::Spots);
  let id = signed(&mut hall, "One");
  let settings = Settings {
    mode: Mode::TeamDeathMatchNoRespawn,
    limit: 4,
    kills: 100,
    score: 1000,
    packs: false,
    ..Settings::new(" Mine ".to_owned())
  };
  let said: Vec<Do> = hall
    .hear(id, &Client::Create(settings).encode())
    .into_iter()
    .filter(|one| matches!(one, Do::Say(_)))
    .collect();
  let created = "player 1 One creates the room Mine with the mode Team DeathMatch w/ no respawn, \
                 the map Grey map, 4 players, 100 kills, 1000 points and the packs off";
  let entered = "player 1 One enters the room Mine";
  assert_eq!(said, [Do::Say(created.to_owned()), Do::Say(entered.to_owned())]);
}

/// The intents, the leave, the kick, the change and the line of a room of a player in the lobby,
/// which the client of a kicked player sends until it learns of the kick, change nothing and end no
/// link.
#[test]
fn a_request_of_a_room_from_a_player_in_the_lobby_does_nothing() {
  let mut hall = Hall::new(Placing::Spots);
  let id = signed(&mut hall, "One");
  let change = |change| Client::Change(change).encode();
  let (mode, kills) = (change(Change::Mode(Mode::DeathMatch)), change(Change::Kills(40)));
  let (score, said) = (change(Change::Score(600)), talk(Channel::All, "Hi"));
  let left = [Client::Leave.encode(), Client::Kick(id).encode()];
  for bytes in [still(), mode, kills, score, said].into_iter().chain(left) {
    assert_eq!(hall.hear(id, &bytes), []);
  }
  assert!(hall.players.contains_key(&id));
}

#[test]
fn a_kick_says_the_names_of_the_creator_of_the_player_and_of_the_room() {
  let mut hall = Hall::new(Placing::Spots);
  let (one, two) = (signed(&mut hall, "One"), signed(&mut hall, "Two"));
  hall.hear(one, &create());
  hall.hear(two, &Client::Join(RoomId(1)).encode());
  let said: Vec<Do> = hall
    .hear(one, &Client::Kick(two).encode())
    .into_iter()
    .filter(|one| matches!(one, Do::Say(_)))
    .collect();
  let kicked = "player 1 One kicks the player 2 Two out of the room Mine";
  assert_eq!(said, [Do::Say(kicked.to_owned())]);
}

#[test]
fn a_change_says_the_names_of_the_creator_and_of_the_room_and_the_new_setting() {
  let mut hall = Hall::new(Placing::Spots);
  let one = signed(&mut hall, "One");
  hall.hear(one, &create());
  let mut said = |change| -> Vec<Do> {
    let done = hall.hear(one, &Client::Change(change).encode());
    done.into_iter().filter(|one| matches!(one, Do::Say(_))).collect()
  };
  let map = "player 1 One changes the room Mine to the map Grey map";
  assert_eq!(said(Change::Map(MapId(0))), [Do::Say(map.to_owned())]);
  let mode = "player 1 One changes the room Mine to the mode Capture The Flag";
  assert_eq!(said(Change::Mode(Mode::CaptureTheFlag)), [Do::Say(mode.to_owned())]);
  let kills = "player 1 One changes the room Mine to the limit of 40 kills";
  assert_eq!(said(Change::Kills(40)), [Do::Say(kills.to_owned())]);
  let score = "player 1 One changes the room Mine to the limit of 600 points";
  assert_eq!(said(Change::Score(600)), [Do::Say(score.to_owned())]);
}

/// A line of `line` on `channel`.
fn talk(channel: Channel, line: &str) -> Vec<u8> {
  Client::Talk(Talk { channel, line: line.to_owned() }).encode()
}

/// What each player of the channel gets of the line of `talk` of `name`, whose fighter holds
/// `team`.
fn heard(name: &str, team: Option<Team>, channel: Channel, line: &str) -> Vec<u8> {
  let talk = Talk { channel, line: line.to_owned() };
  Server::Heard(Heard { name: name.to_owned(), team, talk }).encode()
}

/// The intents of a spectator who asks the first role in `team`.
fn fighting(team: Team) -> Vec<u8> {
  let intents = Intents {
    keys: [false; 5],
    aim: [0.0, 0.0],
    button: false,
    slot: 1,
    role: 1,
    team: Some(team),
  };
  Client::Intents(Steps { sequence: 1, intents: [intents; 3] }).encode()
}

/// A line on All goes at once to each player of the room of its speaker, a fighter or a spectator,
/// and to no player of the lobby or of another room. A player who enters the room later gets no
/// line said before, and a player who left it gets none said after.
#[test]
fn a_line_on_all_goes_to_each_player_of_the_room_and_to_no_other() {
  let mut hall = Hall::new(Placing::Spots);
  let [one, two, waiting, other] = ["One", "Two", "Waiting", "Other"].map(|n| signed(&mut hall, n));
  hall.hear(one, &create());
  hall.hear(two, &Client::Join(RoomId(1)).encode());
  hall.hear(other, &create());
  hall.hear(one, &still());
  hall.tick(1);
  assert!(hall.players.contains_key(&waiting));
  let line = heard("Two", None, Channel::All, "Hi");
  assert_eq!(
    hall.hear(two, &talk(Channel::All, "Hi")),
    [Do::Send(one, line.clone()), Do::Send(two, line)]
  );
  let late = signed(&mut hall, "Late");
  let said = |message: &Server| matches!(message, Server::Heard(_));
  assert_eq!(sent(&hall.hear(late, &Client::Join(RoomId(1)).encode()), said), []);
  hall.hear(two, &Client::Leave.encode());
  let line = heard("One", None, Channel::All, "Bye");
  assert_eq!(
    hall.hear(one, &talk(Channel::All, "Bye")),
    [Do::Send(one, line.clone()), Do::Send(late, line)]
  );
}

/// A line on Team goes to each player whose fighter holds the team of the fighter of its speaker
/// at the step where the server takes it, and the line carries that team. A line on All carries
/// it too.
#[test]
fn a_line_on_team_goes_to_the_fighters_of_the_team_of_its_speaker_at_that_step_alone() {
  let mut hall = Hall::new(Placing::Spots);
  let names = ["One", "Two", "Three", "Four", "Five"];
  let [one, two, three, four, five] = names.map(|name| signed(&mut hall, name));
  let settings = Settings { mode: Mode::TeamDeathMatch, ..Settings::new("Mine".to_owned()) };
  hall.hear(one, &Client::Create(settings).encode());
  for id in [two, three, four, five] {
    hall.hear(id, &Client::Join(RoomId(1)).encode());
  }
  for (id, team) in [(one, Team::Blue), (two, Team::Blue), (three, Team::Red), (four, Team::Red)] {
    hall.hear(id, &fighting(team));
  }
  hall.tick(1);
  let red = heard("Three", Some(Team::Red), Channel::Team, "Go");
  assert_eq!(
    hall.hear(three, &talk(Channel::Team, "Go")),
    [Do::Send(three, red.clone()), Do::Send(four, red)]
  );
  let blue = heard("One", Some(Team::Blue), Channel::Team, "Go");
  assert_eq!(
    hall.hear(one, &talk(Channel::Team, "Go")),
    [Do::Send(one, blue.clone()), Do::Send(two, blue)]
  );
  let all = heard("Four", Some(Team::Red), Channel::All, "Hi");
  let done = hall.hear(four, &talk(Channel::All, "Hi"));
  assert_eq!(done, [one, two, three, four, five].map(|id| Do::Send(id, all.clone())));
  hall.hear(one, &Client::Change(Change::Mode(Mode::TeamDeathMatch)).encode());
  let split = heard("One", Some(Team::Red), Channel::Team, "Again");
  assert_eq!(
    hall.hear(one, &talk(Channel::Team, "Again")),
    [Do::Send(one, split.clone()), Do::Send(two, split)]
  );
  let alone = Server::Declined(Declined::NoTeam).encode();
  assert_eq!(hall.hear(five, &talk(Channel::Team, "Me")), [Do::Send(five, alone.clone())]);
  hall.hear(one, &Client::Change(Change::Mode(Mode::DeathMatch)).encode());
  assert_eq!(hall.hear(one, &talk(Channel::Team, "Go")), [Do::Send(one, alone)]);
}

/// The server declines an empty line, a line of more than 150 characters and a line with a
/// control character, each with its reason, and sends it to nobody.
#[test]
fn a_line_of_a_room_out_of_its_rules_goes_back_to_its_speaker_as_its_reason() {
  let mut hall = Hall::new(Placing::Spots);
  let [one, two] = ["One", "Two"].map(|name| signed(&mut hall, name));
  hall.hear(one, &create());
  hall.hear(two, &Client::Join(RoomId(1)).encode());
  let long = "é".repeat(151);
  for (line, why) in [
    ("", Declined::EmptyLine),
    (long.as_str(), Declined::LongTalk),
    ("Hi\u{7}", Declined::TalkControl),
  ] {
    let declined = Server::Declined(why).encode();
    assert_eq!(hall.hear(two, &talk(Channel::All, line)), [Do::Send(two, declined)]);
  }
}
