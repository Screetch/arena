//! The rules of the one game of the server: the joins, the leaves, the queue of the intents of each
//! player, the steps of the world and the states to send. They hold no socket and no clock: the
//! server gives each message, each end of a connection and each step that its timer owes.

use std::collections::{BTreeMap, VecDeque};
use std::mem;

use arena_protocol::{
  Answer, Client, Error, Hello, Refusal, STATE_EVERY, Server, Shared, Steps, VERSION, Welcome,
  named,
};
use arena_sim::map::FIRST;
use arena_sim::moves::{Id, Intents, Placing, Seeded, Start, World};

/// The seed of the chance of the world.
const SEED: u32 = 1;

/// The steps of intents of a player that wait at most. Past them the server drops the oldest, so a
/// client never plays more than one step of intents at each step of the world.
const WAITING: usize = 4;

/// The steps that a late timer plays at most at once. It drops the steps that it owes past them.
const CATCH_UP: u32 = 5;

/// What the server does after an event of the game, in this order.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Do {
  /// Sends a message to the client of a link.
  Send(Id, Vec<u8>),
  /// Ends the connection of the client of a link.
  End(Id),
  /// Prints a line.
  Say(String),
}

/// The link of a client to the game.
enum Link {
  /// The client connected, and its hello did not come yet.
  Greeting,
  /// The player of the client plays the fighter of the id of the link.
  Playing(Queue),
}

/// The steps of intents of a player that wait, the oldest first, with their sequences.
#[derive(Default)]
struct Queue {
  /// The sequence of the last step of intents that the world applied.
  applied: u32,
  waiting: VecDeque<(u32, Intents)>,
}

/// The one game of the server: one world on the first map, with its packs, and the link of each
/// client.
pub(crate) struct Game {
  world: World<Seeded>,
  links: BTreeMap<Id, Link>,
  /// The id that the next link takes, when no link holds it.
  next: u32,
  /// What each step since the last state started.
  starts: Vec<Vec<Start>>,
  /// The name of the fighter of each player.
  names: BTreeMap<Id, String>,
}

impl Game {
  /// The game whose world places its packs as `placing` says.
  pub(crate) fn new(placing: Placing) -> Self {
    let mut world = World::new(FIRST, Seeded::new(SEED));
    world.place(placing);
    Self { world, links: BTreeMap::new(), next: 1, starts: Vec::new(), names: BTreeMap::new() }
  }

  /// Opens the link of a client that connects, and gives its id, which the fighter of its player
  /// takes. The ids count up from 1, and skip the ids that a link holds when they wrap.
  pub(crate) fn open(&mut self) -> Id {
    while self.links.contains_key(&Id(self.next)) {
      self.next = self.next.wrapping_add(1);
    }
    let id = Id(self.next);
    self.next = self.next.wrapping_add(1);
    self.links.insert(id, Link::Greeting);
    id
  }

  /// Hears a message of the client of the link `id`: first its hello, then the intents of its
  /// player. Any other message ends the link.
  pub(crate) fn hear(&mut self, id: Id, bytes: &[u8]) -> Vec<Do> {
    match (self.links.get_mut(&id), Client::decode(bytes)) {
      (None, _) => Vec::new(),
      (Some(Link::Playing(queue)), Ok(Client::Intents(steps))) => {
        queue.take(&steps);
        Vec::new()
      }
      (Some(Link::Greeting), Ok(Client::Hello(hello))) => self.join(id, &hello),
      (Some(Link::Greeting), Err(Error::Version(_))) => self.refuse(id, Refusal::Version),
      (Some(_), _) => self.close(id),
    }
  }

  /// Closes the link `id`, and takes the fighter of its player out of the world.
  pub(crate) fn close(&mut self, id: Id) -> Vec<Do> {
    match self.links.remove(&id) {
      Some(Link::Playing(_)) => {
        self.world.remove(id);
        let name = self.names.remove(&id).unwrap_or_default();
        vec![Do::End(id), Do::Say(format!("player {} {name} leaves", id.0))]
      }
      Some(Link::Greeting) => vec![Do::End(id)],
      None => Vec::new(),
    }
  }

  /// Plays the steps that the timer owes, at most [`CATCH_UP`], and sends a state after each
  /// [`STATE_EVERY`] steps of the world.
  pub(crate) fn tick(&mut self, owed: u32) -> Vec<Do> {
    let mut done = Vec::new();
    if owed > CATCH_UP {
      done.push(Do::Say(format!("the timer drops {} steps", owed - CATCH_UP)));
    }
    for _ in 0..owed.min(CATCH_UP) {
      self.play();
      if self.world.state().step().is_multiple_of(u64::from(STATE_EVERY)) {
        self.send(&mut done);
      }
    }
    done
  }

  /// Lets the player of a hello join under its name, or under the first free name after it.
  fn join(&mut self, id: Id, hello: &Hello) -> Vec<Do> {
    if let Err(misnamed) = named(&hello.name) {
      return self.refuse(id, Refusal::Name(misnamed));
    }
    if !self.world.add(id, hello.role) {
      return self.refuse(id, Refusal::Role);
    }
    let name = self.free(&hello.name);
    self.names.insert(id, name.clone());
    self.links.insert(id, Link::Playing(Queue::default()));
    let said = format!("player {} {name} joins as the role {}", id.0, hello.role);
    let joined = Answer::Joined { fighter: id, step: self.world.state().step(), name };
    vec![Do::Send(id, welcome(joined)), Do::Say(said)]
  }

  /// `name`, else, when a fighter of the game holds it with no regard to the case of the letters,
  /// the first of the name of that fighter with `_1`, `_2` and so on at its end that no fighter
  /// holds.
  fn free(&self, name: &str) -> String {
    let held =
      |candidate: &str| self.names.values().find(|one| one.eq_ignore_ascii_case(candidate));
    let Some(base) = held(name) else { return name.to_owned() };
    let mut count = 0;
    loop {
      count += 1;
      let candidate = format!("{base}_{count}");
      if held(&candidate).is_none() {
        return candidate;
      }
    }
  }

  fn refuse(&mut self, id: Id, refusal: Refusal) -> Vec<Do> {
    self.links.remove(&id);
    vec![Do::Send(id, welcome(Answer::Refused(refusal))), Do::End(id)]
  }

  /// Plays one step of the world, with the next step of intents of each player that has one.
  fn play(&mut self) {
    for (&id, link) in &mut self.links {
      if let Link::Playing(queue) = link
        && let Some((sequence, intents)) = queue.waiting.pop_front()
      {
        queue.applied = sequence;
        self.world.intend(id, intents);
      }
    }
    self.starts.push(self.world.frame());
  }

  /// Encodes the shared part of the state once, and gives the state of each player.
  fn send(&mut self, done: &mut Vec<Do>) {
    let starts = mem::take(&mut self.starts);
    let shared = Shared { world: self.world.state().clone(), starts, names: self.names.clone() };
    let encoded = shared.encode();
    for (&id, link) in &self.links {
      if let Link::Playing(queue) = link {
        done.push(Do::Send(id, encoded.state(queue.applied)));
      }
    }
  }
}

impl Queue {
  /// Takes each step of `steps` after the last that waits or that the world applied, and drops the
  /// oldest steps past [`WAITING`].
  fn take(&mut self, steps: &Steps) {
    let last = self.waiting.back().map_or(self.applied, |&(sequence, _)| sequence);
    let fresh: Vec<(u32, Intents)> = (0..=steps.sequence)
      .rev()
      .zip(steps.intents.iter().rev().copied())
      .take_while(|&(sequence, _)| sequence > last)
      .collect();
    self.waiting.extend(fresh.into_iter().rev());
    let over = self.waiting.len().saturating_sub(WAITING);
    self.waiting.drain(..over);
  }
}

fn welcome(answer: Answer) -> Vec<u8> {
  Server::Welcome(Welcome { version: VERSION, answer }).encode()
}

#[cfg(test)]
mod tests;
