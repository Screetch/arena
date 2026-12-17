//! A server of the tests, and the transport of each of its clients. Each message takes a delay, and
//! each state and each message of intents also takes a spread of delays, which changes their order,
//! and can be lost, as a seeded source says. A test steps the server and its clients in turn, and
//! no time of the machine passes.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::mem;
use std::rc::Rc;

use arena_protocol::{
  Answer, Change, Client, MapId, Member, Room, RoomId, STATE_EVERY, Server, Settings, Shared,
  Steps, VERSION, Welcome,
};
use arena_sim::map::FIRST;
use arena_sim::moves::{self, Chance, Id, Intents, Seeded, Start, State, World};

use super::{Heard, Transport};

/// The faults of each line of a [`Net`].
#[derive(Clone, Copy, Default)]
pub(crate) struct Faults {
  /// The steps that each message takes.
  pub(crate) delay: u64,
  /// The most steps that a state or a message of intents takes beyond the delay.
  pub(crate) spread: u64,
  /// The part of the states and of the messages of intents that the line loses.
  pub(crate) loss: f64,
}

/// The server of the tests: one room, which each player enters at his hello, as when his client
/// asks a quick join with the welcome, or with a quick join or a create when the server holds him
/// in the lobby. A create sets the mode of the world to the mode of its settings, and its states
/// give the map of its settings. A change of the mode or of the map from a player in the room
/// changes it, as the server does for the creator.
/// Its world applies one step of intents of each player at each of its steps, and the server sends
/// a state after each [`STATE_EVERY`] steps.
pub(crate) struct Net {
  world: World<Seeded>,
  /// The map that each state gives, the map of its world.
  map: MapId,
  links: BTreeMap<Id, Link>,
  next: u32,
  starts: Vec<Vec<Start>>,
  faults: Faults,
  chance: Seeded,
  /// Says whether the server drops each message of intents.
  pub(crate) deaf: bool,
  /// Says whether the server holds each player in the lobby until he asks a quick join.
  pub(crate) lobby: bool,
  /// The name of the fighter of each client, as its hello asked it.
  names: BTreeMap<Id, String>,
  /// What each step played, from the step 1.
  pub(crate) played: Vec<Played>,
}

/// What a step of a [`Net`] played.
pub(crate) struct Played {
  /// The sequence of the step of intents of each client that the step applied, for each client
  /// that had one.
  pub(crate) applied: BTreeMap<Id, u32>,
  /// The state of the world after the step.
  pub(crate) state: State<Seeded>,
  /// What the step started.
  pub(crate) started: Vec<Start>,
}

#[derive(Default)]
struct Link {
  up: Vec<(u64, Vec<u8>)>,
  down: Vec<(u64, Heard)>,
  joined: bool,
  applied: u32,
  waiting: VecDeque<(u32, Intents)>,
}

/// The transport of a client of a [`Net`].
pub(crate) struct End {
  net: Rc<RefCell<Net>>,
  link: Id,
}

impl Net {
  pub(crate) fn new(faults: Faults) -> Rc<RefCell<Self>> {
    Rc::new(RefCell::new(Self {
      world: World::new(FIRST, Seeded::new(1)),
      map: MapId(0),
      links: BTreeMap::new(),
      next: 1,
      starts: Vec::new(),
      faults,
      chance: Seeded::new(7),
      deaf: false,
      lobby: false,
      names: BTreeMap::new(),
      played: Vec::new(),
    }))
  }

  /// A transport to the server. Each connection that it opens plays the fighter of the next id,
  /// from 1.
  pub(crate) fn end(net: &Rc<RefCell<Self>>) -> End {
    End { net: Rc::clone(net), link: Id(0) }
  }

  /// The world of the server, in which a test can add and move a fighter of no client.
  pub(crate) fn world(&mut self) -> &mut World<Seeded> {
    &mut self.world
  }

  /// Gives the name `name` to the fighter `id` of no client, as a hello names the fighter of a
  /// client.
  pub(crate) fn name(&mut self, id: Id, name: &str) {
    self.names.insert(id, name.to_owned());
  }

  /// Takes the player `id` out of the world and lets him enter it again as a spectator who asks
  /// `role`, one step after another, until his fighter rises at the x of `spawn`, since the chance
  /// of the world chooses the spawn of each rise. He aims to the right of the spawn, at the height
  /// of a head. A test that needs two fighters at one place puts them there this way.
  pub(crate) fn rise_at(&mut self, id: Id, role: u8, spawn: [f64; 2]) {
    let aim = [spawn[0] + 100.0, spawn[1] - 109.0];
    let asking = Intents { keys: [false; 5], aim, button: false, slot: 1, role, team: None };
    for tries in 0.. {
      assert!(tries < 200, "the fighter {id:?} rises at {spawn:?}");
      if self.world.fighters().get(&id).is_some_and(|one| (one.x - spawn[0]).abs() < 0.5) {
        return;
      }
      self.world.remove(id);
      assert!(self.world.add(id) && self.world.intend(id, asking));
      self.step();
    }
  }

  /// Takes the fighter `id` of no client and its name out of the game, as the server takes out a
  /// client that leaves.
  pub(crate) fn leave(&mut self, id: Id) {
    self.world.remove(id);
    self.names.remove(&id);
  }

  /// Tells each client in the room that its players are `members`, as the server tells them when a
  /// player enters the room or leaves it.
  pub(crate) fn roster(&mut self, members: &[Member]) {
    let tick = self.world.state().step();
    let roster = Server::Roster(members.to_vec()).encode();
    for link in self.links.values_mut().filter(|link| link.joined) {
      link.down.push((tick, Heard::Message(roster.clone())));
    }
  }

  /// Plays one step: the server hears each message that is due, applies the next step of intents
  /// of each player, and sends the state after each [`STATE_EVERY`] steps.
  pub(crate) fn step(&mut self) {
    let tick = self.world.state().step() + 1;
    let mut applied = BTreeMap::new();
    for (&id, link) in &mut self.links {
      for bytes in due(&mut link.up, tick) {
        match Client::decode(&bytes) {
          Ok(Client::Hello(hello)) => {
            self.names.insert(id, hello.name);
            let answer = Answer::Joined { player: id };
            let welcome = Server::Welcome(Welcome { version: VERSION, answer }).encode();
            link.down.push((tick, Heard::Message(welcome)));
            if !self.lobby {
              enter(&mut self.world, (id, link), tick, quiet());
            }
          }
          Ok(Client::QuickJoin) if !link.joined => {
            enter(&mut self.world, (id, link), tick, quiet());
          }
          Ok(Client::Create(settings)) if !link.joined => {
            self.world.play(settings.mode);
            self.map = settings.map;
            enter(&mut self.world, (id, link), tick, settings);
          }
          Ok(Client::Change(Change::Mode(mode))) if link.joined => {
            self.world.change(id, moves::Change::Mode(mode));
          }
          Ok(Client::Change(Change::Map(map))) if link.joined => {
            let played = map.map().map_or(FIRST, |(_, played)| played);
            self.world.change(id, moves::Change::Map(played));
            self.map = map;
          }
          Ok(Client::Intents(steps)) if !self.deaf => link.take(&steps),
          _ => {}
        }
      }
      if let Some((sequence, intents)) = link.waiting.pop_front() {
        link.applied = sequence;
        applied.insert(id, sequence);
        self.world.intend(id, intents);
      }
    }
    let started = self.world.frame();
    let state = self.world.state().clone();
    self.played.push(Played { applied, state, started: started.clone() });
    self.starts.push(started);
    if tick.is_multiple_of(u64::from(STATE_EVERY)) {
      let starts = mem::take(&mut self.starts);
      let (world, names) = (self.world.state().clone(), self.names.clone());
      let shared = Shared { map: self.map, world, starts, names }.encode();
      for link in self.links.values_mut().filter(|link| link.joined) {
        let state = Heard::Message(shared.state(link.applied));
        post(&mut link.down, state, tick, self.faults, &mut self.chance);
      }
    }
  }
}

impl Link {
  /// Takes each step of `steps` after the last that waits or that the world applied.
  fn take(&mut self, steps: &Steps) {
    let last = self.waiting.back().map_or(self.applied, |&(sequence, _)| sequence);
    let fresh: Vec<(u32, Intents)> = (0..=steps.sequence)
      .rev()
      .zip(steps.intents.iter().rev().copied())
      .take_while(|&(sequence, _)| sequence > last)
      .collect();
    self.waiting.extend(fresh.into_iter().rev());
  }
}

impl Transport for End {
  fn open(&mut self) {
    let mut net = self.net.borrow_mut();
    self.link = Id(net.next);
    net.next += 1;
    let tick = net.world.state().step();
    net.links.insert(self.link, Link { down: vec![(tick, Heard::Opened)], ..Link::default() });
  }

  fn send(&mut self, bytes: Vec<u8>) {
    let net = &mut *self.net.borrow_mut();
    let tick = net.world.state().step();
    let link = net.links.get_mut(&self.link).expect("a client sends after it opened");
    if matches!(Client::decode(&bytes), Ok(Client::Intents(_))) {
      post(&mut link.up, bytes, tick, net.faults, &mut net.chance);
    } else {
      link.up.push((tick, bytes));
    }
  }

  fn heard(&mut self) -> Vec<Heard> {
    let net = &mut *self.net.borrow_mut();
    let tick = net.world.state().step();
    // A client hears nothing of a connection that it closed.
    net.links.get_mut(&self.link).map_or_else(Vec::new, |link| due(&mut link.down, tick))
  }
}

/// The settings of the room that a quick join enters.
fn quiet() -> Settings {
  Settings::new("Quiet Harbor".to_owned())
}

/// Puts the player of the link `id` in the room of `settings` of the world, as a spectator, as the
/// server does, and tells him.
fn enter(world: &mut World<Seeded>, (id, link): (Id, &mut Link), tick: u64, settings: Settings) {
  world.add(id);
  link.joined = true;
  let room = Room { id: RoomId(1), settings, creator: String::new(), players: 1 };
  link.down.push((tick, Heard::Message(Server::Entered(room).encode())));
}

/// Takes each item of `line` that is due at `tick`, in the order of their times.
fn due<T>(line: &mut Vec<(u64, T)>, tick: u64) -> Vec<T> {
  line.sort_by_key(|&(at, _)| at);
  let at = line.partition_point(|&(at, _)| at <= tick);
  line.drain(..at).map(|(_, item)| item).collect()
}

/// Puts `item` on `line` at `tick`, with the delay and the spread of `faults`, unless it is lost.
#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_precision_loss,
  clippy::cast_sign_loss,
  reason = "a chance from 0 to 1, which it never gives, times a small spread is a whole step"
)]
fn post<T>(line: &mut Vec<(u64, T)>, item: T, tick: u64, faults: Faults, chance: &mut Seeded) {
  if chance.chance() < faults.loss {
    return;
  }
  let spread = (chance.chance() * (faults.spread + 1) as f64) as u64;
  line.push((tick + faults.delay + spread, item));
}

/// A transport whose events a test gives, one batch at each call of [`Transport::heard`], and
/// which keeps each message that the client sends.
#[derive(Default)]
pub(crate) struct Script {
  pub(crate) heard: VecDeque<Vec<Heard>>,
  pub(crate) sent: Vec<Client>,
  pub(crate) opens: u32,
}

impl Script {
  pub(crate) fn new() -> Rc<RefCell<Self>> {
    Rc::new(RefCell::new(Self::default()))
  }
}

impl Transport for Rc<RefCell<Script>> {
  fn open(&mut self) {
    self.borrow_mut().opens += 1;
  }

  fn send(&mut self, bytes: Vec<u8>) {
    let message = Client::decode(&bytes).expect("the client sends messages of the protocol");
    self.borrow_mut().sent.push(message);
  }

  fn heard(&mut self) -> Vec<Heard> {
    self.borrow_mut().heard.pop_front().unwrap_or_default()
  }
}
