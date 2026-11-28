//! The rules of the server: the link of each client, the lobby with its chat, and the rooms. They
//! hold no socket and no clock: the server gives each message, each end of a connection and each
//! step that its timer owes.
#![expect(
  clippy::expect_used,
  reason = "the hall holds a player for each link that signed in, and a room for each player in one"
)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use arena_protocol::{
  Answer, Change, Client, Declined, Error, Hello, Lobby, Refusal, RoomId, Said, Server, Settings,
  VERSION, Welcome, named, settled, spoken,
};
use arena_sim::moves::{Chance, Id, Placing, ROLES, Seeded};

use crate::room::Room;

/// The seed of the chance of the names of the rooms and of the quick joins.
const SEED: u32 = 1;

/// The steps that a late timer plays at most at once. It drops the steps that it owes past them.
const CATCH_UP: u32 = 5;

/// The last lines of the chat, which a player gets when he enters the lobby.
const KEPT: usize = 20;

/// The first words of the names of the rooms.
const FIRST: [&str; 16] = [
  "Quiet", "Amber", "Bold", "Crimson", "Distant", "Frozen", "Golden", "Hidden", "Iron", "Lonely",
  "Misty", "Northern", "Rapid", "Silent", "Stormy", "Wild",
];

/// The second words of the names of the rooms.
const SECOND: [&str; 16] = [
  "Harbor", "Canyon", "Citadel", "Delta", "Forge", "Garden", "Grove", "Hollow", "Keep", "Marsh",
  "Mesa", "Peak", "Quarry", "Ridge", "Summit", "Valley",
];

/// What the server does after an event, in this order.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Do {
  /// Sends a message to the client of a link.
  Send(Id, Vec<u8>),
  /// Ends the connection of the client of a link.
  End(Id),
  /// Prints a line.
  Say(String),
}

/// A player who signed in.
struct Player {
  name: String,
  /// The role of each fighter of the player.
  role: u8,
  place: Place,
}

/// Where a player is.
#[derive(Clone, Copy)]
enum Place {
  /// In the lobby, which he entered at the arrival of this count.
  Lobby(u64),
  /// In the room of the id.
  Room(RoomId),
}

/// The lobby and the rooms of the server, and the link of each client.
pub(crate) struct Hall {
  /// Where the world of each room places its packs.
  placing: Placing,
  /// The links whose hello did not come yet.
  greeting: BTreeSet<Id>,
  /// The player of each link that signed in.
  players: BTreeMap<Id, Player>,
  /// The id that the next link takes, when no link holds it.
  next: u32,
  rooms: BTreeMap<RoomId, Room>,
  /// The id of the last room that the hall created.
  made: u64,
  /// The arrivals in the lobby, which order its players.
  arrivals: u64,
  /// The source of the names of the rooms and of the quick joins.
  chance: Seeded,
  /// The last lines of the chat, the oldest first.
  lines: VecDeque<Said>,
  /// The lobby that the players in the lobby got last.
  shown: Lobby,
}

impl Hall {
  /// The hall with no room, whose rooms place their packs as `placing` says.
  pub(crate) fn new(placing: Placing) -> Self {
    Self {
      placing,
      greeting: BTreeSet::new(),
      players: BTreeMap::new(),
      next: 1,
      rooms: BTreeMap::new(),
      made: 0,
      arrivals: 0,
      chance: Seeded::new(SEED),
      lines: VecDeque::new(),
      shown: Lobby::default(),
    }
  }

  /// Opens the link of a client that connects, and gives its id, which the player of the link
  /// takes. The ids count up from 1, and skip the ids that a link holds when they wrap.
  pub(crate) fn open(&mut self) -> Id {
    while self.greeting.contains(&Id(self.next)) || self.players.contains_key(&Id(self.next)) {
      self.next = self.next.wrapping_add(1);
    }
    let id = Id(self.next);
    self.next = self.next.wrapping_add(1);
    self.greeting.insert(id);
    id
  }

  /// Hears a message of the client of the link `id`: first its hello, then the requests of its
  /// player in the lobby, or the intents, the leave, the kicks and the changes of its player in a
  /// room. A
  /// request of a room from a player in the lobby does nothing, since the client of a player whom
  /// the creator kicked plays on until it learns of the kick. Any other message ends the link.
  pub(crate) fn hear(&mut self, id: Id, bytes: &[u8]) -> Vec<Do> {
    let message = Client::decode(bytes);
    let mut done = Vec::new();
    if self.greeting.contains(&id) {
      match message {
        Ok(Client::Hello(hello)) => self.sign(id, &hello, &mut done),
        Err(Error::Version(_)) => self.refuse(id, Refusal::Version, &mut done),
        _ => return self.close(id),
      }
    } else if let Some(player) = self.players.get(&id) {
      match (player.place, message) {
        (Place::Room(room), Ok(Client::Intents(steps))) => {
          self.rooms.get_mut(&room).expect("a room of a player").take(id, &steps);
          return done;
        }
        (Place::Room(room), Ok(Client::Leave)) => {
          self.exit(id, room, &mut done);
          self.arrive(id, &mut done);
        }
        (Place::Room(room), Ok(Client::Kick(kicked))) => self.kick(id, room, kicked, &mut done),
        (Place::Room(room), Ok(Client::Change(change))) => {
          self.change(id, room, change, &mut done);
        }
        (
          Place::Lobby(_),
          Ok(Client::Intents(_) | Client::Leave | Client::Kick(_) | Client::Change(_)),
        ) => return done,
        (Place::Lobby(_), Ok(Client::Create(settings))) => self.create(id, settings, &mut done),
        (Place::Lobby(_), Ok(Client::Join(room))) => self.join(id, room, &mut done),
        (Place::Lobby(_), Ok(Client::QuickJoin)) => self.quick(id, &mut done),
        (Place::Lobby(_), Ok(Client::Chat(line))) => self.chat(id, line, &mut done),
        _ => return self.close(id),
      }
    }
    self.refresh(&mut done);
    done
  }

  /// Closes the link `id`, and takes its player out of his room and of the server.
  pub(crate) fn close(&mut self, id: Id) -> Vec<Do> {
    if self.greeting.remove(&id) {
      return vec![Do::End(id)];
    }
    let Some(player) = self.players.remove(&id) else { return Vec::new() };
    let mut done = vec![Do::End(id), Do::Say(format!("player {} {} leaves", id.0, player.name))];
    if let Place::Room(room) = player.place {
      self.exit(id, room, &mut done);
    }
    self.refresh(&mut done);
    done
  }

  /// Plays the steps that the timer owes in each room, at most [`CATCH_UP`].
  pub(crate) fn tick(&mut self, owed: u32) -> Vec<Do> {
    let mut done = Vec::new();
    if owed > CATCH_UP {
      done.push(Do::Say(format!("the timer drops {} steps", owed - CATCH_UP)));
    }
    for room in self.rooms.values_mut() {
      room.tick(owed.min(CATCH_UP), &mut done);
    }
    done
  }

  /// Lets the player of a hello enter the lobby under its name, or under the first free name after
  /// it.
  fn sign(&mut self, id: Id, hello: &Hello, done: &mut Vec<Do>) {
    if let Err(misnamed) = named(&hello.name) {
      self.refuse(id, Refusal::Name(misnamed), done);
      return;
    }
    if !ROLES.contains(&hello.role) {
      self.refuse(id, Refusal::Role, done);
      return;
    }
    let name = self.free(&hello.name);
    self.greeting.remove(&id);
    done.push(Do::Send(id, welcome(Answer::Joined { player: id, name: name.clone() })));
    done.push(Do::Say(format!("player {} {name} joins as the role {}", id.0, hello.role)));
    self.players.insert(id, Player { name, role: hello.role, place: Place::Lobby(0) });
    self.arrive(id, done);
  }

  /// `name`, else, when a player holds it with no regard to the case of the letters, the first of
  /// the name of that player with `_1`, `_2` and so on at its end that no player holds.
  fn free(&self, name: &str) -> String {
    let held = |candidate: &str| {
      self
        .players
        .values()
        .map(|player| &player.name)
        .find(|one| one.eq_ignore_ascii_case(candidate))
    };
    let Some(base) = held(name) else { return name.to_owned() };
    // The players hold fewer names than the numbers to try, so one of them is free.
    (1..=self.players.len())
      .map(|count| format!("{base}_{count}"))
      .find(|one| held(one).is_none())
      .expect("a free name")
  }

  fn refuse(&mut self, id: Id, refusal: Refusal, done: &mut Vec<Do>) {
    self.greeting.remove(&id);
    done.extend([Do::Send(id, welcome(Answer::Refused(refusal))), Do::End(id)]);
  }

  /// Puts the player `id` in the lobby, after each player there, and gives him its last lines of
  /// the chat. His name enters the list of the players of the lobby, so the lobby changes, and he
  /// gets it first, with each player there.
  fn arrive(&mut self, id: Id, done: &mut Vec<Do>) {
    self.arrivals += 1;
    self.players.get_mut(&id).expect("a player arrives").place = Place::Lobby(self.arrivals);
    self.refresh(done);
    if !self.lines.is_empty() {
      done.push(Do::Send(id, Server::Chat(self.lines.iter().cloned().collect()).encode()));
    }
  }

  /// Creates a room with `settings`, which the player `id` enters, unless [`settled`] refuses
  /// them.
  fn create(&mut self, id: Id, settings: Settings, done: &mut Vec<Do>) {
    let settings = match settled(settings) {
      Ok(settings) => settings,
      Err(refused) => {
        done.push(declined(id, refused));
        return;
      }
    };
    self.made += 1;
    let room = RoomId(self.made);
    let made = Room::new(settings, self.placing);
    let creator = &self.players[&id].name;
    done.push(Do::Say(format!("player {} {creator} creates the room {}", id.0, made.told())));
    self.rooms.insert(room, made);
    self.enter(id, room, done);
  }

  /// A name of two words for a room that a quick join creates, one of [`FIRST`] and one of
  /// [`SECOND`], at random among the pairs that no room holds. When each pair is taken, a pair at
  /// random with the first number from 2 that no room holds.
  fn christen(&mut self) -> String {
    let held = |name: &str| self.rooms.values().any(|room| room.name() == name);
    let pairs: Vec<String> = FIRST
      .iter()
      .flat_map(|first| SECOND.iter().map(move |second| format!("{first} {second}")))
      .collect();
    let free: Vec<&String> = pairs.iter().filter(|name| !held(name)).collect();
    if !free.is_empty() {
      return free[pick(&mut self.chance, free.len())].clone();
    }
    let pair = &pairs[pick(&mut self.chance, pairs.len())];
    let mut count = 2;
    while held(&format!("{pair} {count}")) {
      count += 1;
    }
    format!("{pair} {count}")
  }

  /// Lets the player `id` enter the room `room`, unless it is full or does not stand.
  fn join(&mut self, id: Id, room: RoomId, done: &mut Vec<Do>) {
    match self.rooms.get(&room) {
      None => done.push(declined(id, Declined::Unknown)),
      Some(held) if held.full() => done.push(declined(id, Declined::Full)),
      Some(_) => self.enter(id, room, done),
    }
  }

  /// Lets the player `id` enter a room with a free place at random, else a room that he creates
  /// with the default settings and a free name.
  fn quick(&mut self, id: Id, done: &mut Vec<Do>) {
    let free: Vec<RoomId> =
      self.rooms.iter().filter(|(_, room)| !room.full()).map(|(&room, _)| room).collect();
    if free.is_empty() {
      let settings = Settings::new(self.christen());
      self.create(id, settings, done);
    } else {
      let room = free[pick(&mut self.chance, free.len())];
      self.enter(id, room, done);
    }
  }

  /// Puts the player `id` in the room `room`, which has a free place.
  fn enter(&mut self, id: Id, room: RoomId, done: &mut Vec<Do>) {
    let player = self.players.get_mut(&id).expect("a player enters");
    let held = self.rooms.get_mut(&room).expect("a room to enter");
    held.enter(id, &player.name, player.role);
    player.place = Place::Room(room);
    done.push(Do::Send(id, Server::Entered(held.listed(room)).encode()));
    held.roster(done);
    done.push(Do::Say(format!("player {} {} enters the room {}", id.0, player.name, held.name())));
  }

  /// Takes the player `id` out of the room `room`, which tells its players who stays, or ends when
  /// he was its last player.
  fn exit(&mut self, id: Id, room: RoomId, done: &mut Vec<Do>) {
    let held = self.rooms.get_mut(&room).expect("a room of a player");
    held.leave(id);
    if held.is_empty() {
      self.rooms.remove(&room);
    } else {
      held.roster(done);
    }
  }

  /// Lets the player `id`, in the room `room`, take the player `kicked` out of it and put him back
  /// in the lobby, who learns that the creator kicked him and from which room, unless
  /// [`Room::kick`] declines it.
  fn kick(&mut self, id: Id, room: RoomId, kicked: Id, done: &mut Vec<Do>) {
    let held = self.rooms.get_mut(&room).expect("a room of a player");
    if let Err(refused) = held.kick(id, kicked) {
      done.push(declined(id, refused));
      return;
    }
    held.roster(done);
    done.push(Do::Send(kicked, Server::Kicked(held.listed(room)).encode()));
    let (creator, player) = (&self.players[&id].name, &self.players[&kicked].name);
    let (by, out, name) = (id.0, kicked.0, held.name());
    done.push(Do::Say(format!(
      "player {by} {creator} kicks the player {out} {player} out of the room {name}"
    )));
    self.arrive(kicked, done);
  }

  /// Lets the player `id`, in the room `room`, change its map or its mode, which the lobby lists
  /// next, unless [`Room::change`] declines it.
  fn change(&mut self, id: Id, room: RoomId, change: Change, done: &mut Vec<Do>) {
    let held = self.rooms.get_mut(&room).expect("a room of a player");
    match held.change(id, change) {
      Ok(setting) => {
        let (creator, name) = (&self.players[&id].name, held.name());
        let said = format!("player {} {creator} changes the room {name} to {setting}", id.0);
        done.push(Do::Say(said));
      }
      Err(refused) => done.push(declined(id, refused)),
    }
  }

  /// Sends the line of the player `id` to each player in the lobby, unless [`spoken`] refuses it.
  fn chat(&mut self, id: Id, line: String, done: &mut Vec<Do>) {
    if let Err(refused) = spoken(&line) {
      done.push(declined(id, refused));
      return;
    }
    let said = Said { name: self.players[&id].name.clone(), line };
    let bytes = Server::Chat(vec![said.clone()]).encode();
    done.extend(self.waiting().into_iter().map(|(to, _)| Do::Send(to, bytes.clone())));
    self.lines.push_back(said);
    if self.lines.len() > KEPT {
      self.lines.pop_front();
    }
  }

  /// Sends the lobby to each player there when it changed since they got it last.
  fn refresh(&mut self, done: &mut Vec<Do>) {
    let lobby = Lobby {
      rooms: self.rooms.iter().map(|(&id, room)| room.listed(id)).collect(),
      players: self.waiting().into_iter().map(|(_, name)| name.to_owned()).collect(),
    };
    if lobby == self.shown {
      return;
    }
    let bytes = Server::Lobby(lobby.clone()).encode();
    done.extend(self.waiting().into_iter().map(|(to, _)| Do::Send(to, bytes.clone())));
    self.shown = lobby;
  }

  /// The id and the name of each player in the lobby, in the order of their arrival.
  fn waiting(&self) -> Vec<(Id, &str)> {
    let mut waiting: Vec<(u64, Id, &str)> = self
      .players
      .iter()
      .filter_map(|(&id, player)| match player.place {
        Place::Lobby(arrival) => Some((arrival, id, player.name.as_str())),
        Place::Room(_) => None,
      })
      .collect();
    waiting.sort_unstable();
    waiting.into_iter().map(|(_, id, name)| (id, name)).collect()
  }
}

/// A whole number from 0 to `count`, which it never gives, from `chance`.
#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_precision_loss,
  clippy::cast_sign_loss,
  reason = "a chance from 0 to 1, which it never gives, times a small count is a whole index"
)]
fn pick(chance: &mut Seeded, count: usize) -> usize {
  (chance.chance() * count as f64) as usize
}

fn welcome(answer: Answer) -> Vec<u8> {
  Server::Welcome(Welcome { version: VERSION, answer }).encode()
}

fn declined(id: Id, declined: Declined) -> Do {
  Do::Send(id, Server::Declined(declined).encode())
}

#[cfg(test)]
mod tests;
