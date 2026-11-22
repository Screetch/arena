//! The play of the client on the server: the transport of its messages, its link to the server,
//! the prediction of its own fighter, and the world of the server that it shows.
//!
//! The server is the one authority. The client sends the intents of each step of its player, and
//! plays them at once on a copy of the last state of the server, so the player feels no delay on
//! his own moves. It shows each other fighter between the last two states, about 100 ms in the
//! past, and plays the effects and the drops that the server started. No code here waits for a
//! message, reads a clock or starts a thread: the frames give the time, and the transport gives
//! what came.

#[cfg(test)]
pub(crate) mod fake;
#[cfg(target_arch = "wasm32")]
mod page;
#[cfg(not(target_arch = "wasm32"))]
mod socket;
#[cfg(test)]
mod tests;
mod timeline;

use std::collections::{BTreeMap, VecDeque};

use arena_protocol::{
  Answer, Client, Error, Hello, REPEATS, Refusal, Server, State, Steps, VERSION, Welcome,
};
use arena_sim::map::FIRST;
use arena_sim::moves::{Fighter, Id, Intents, Seeded, World};

#[cfg(target_arch = "wasm32")]
pub use page::Socket;
#[cfg(not(target_arch = "wasm32"))]
pub use socket::Socket;
use timeline::Timeline;

/// The seconds after which the client tries again to connect.
const RETRY: f64 = 1.0;

/// The steps of intents that wait for the server at most: a second. Past them, the client drops the
/// oldest, which the server no longer applies.
const PENDING: usize = 40;

/// What carries the messages between the client and the server, as a WebSocket of the system or of
/// the browser.
pub trait Transport {
  /// Starts a connection to the server, and ends the connection before it, whose events come no
  /// more.
  fn open(&mut self);

  /// Sends the bytes of a message to the server. The bytes go nowhere when no connection is open.
  fn send(&mut self, bytes: Vec<u8>);

  /// What the connection gave since the last call, the oldest first. It never waits.
  fn heard(&mut self) -> Vec<Heard>;
}

/// What a connection gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
  /// The connection opened.
  Opened,
  /// The bytes of a message of the server.
  Message(Vec<u8>),
  /// The connection failed or ended, for the reason that it gives. Nothing comes after it.
  Closed(String),
}

/// Why the client lost its server.
#[derive(Debug, thiserror::Error)]
enum Fault {
  #[error("{0}")]
  Transport(String),
  #[error("the server sent bytes that are no message: {0}")]
  Message(#[from] Error),
  #[error("the server sent a message out of the order of the protocol")]
  Order,
}

/// The link of the client to the server.
enum Link {
  /// The client has no server. It tries again at the time `retry`, or waits for the connection
  /// that it opened when `retry` is `None`. `fault` says why the last connection failed.
  Connecting { fault: Option<Fault>, retry: Option<f64> },
  /// The connection opened, and the client sent its hello.
  Greeting,
  /// The player plays a fighter on the server.
  Joined(Box<Joined>),
  /// The server refused the player. The client does not try again, since the server would give
  /// the same answer.
  Refused(Refusal),
}

/// A player in the game of the server.
struct Joined {
  /// The fighter of the player.
  me: Id,
  /// The sequence of the last step of intents.
  sequence: u32,
  /// The intents of the last steps, the oldest first.
  recent: Option<[Intents; REPEATS]>,
  /// The steps of intents that the server did not apply yet, the oldest first.
  pending: VecDeque<(u32, Intents)>,
  /// What the client shows, from the first state that it got.
  seen: Option<Seen>,
}

struct Seen {
  /// The last state of the server, with each step of intents that it did not apply yet.
  predicted: World<Seeded>,
  timeline: Timeline,
}

/// The link of the client to the server, and what it shows of the world of the server.
pub(crate) struct Session<T> {
  transport: T,
  link: Link,
}

/// What a frame draws of the world of the server.
pub(crate) struct Scene<'a> {
  /// Each fighter, in the order of the ids: the fighter of the player as the client predicts it,
  /// with its life at the shown step of the server, from the first shown step that holds it, and
  /// each other between two states.
  pub(crate) fighters: BTreeMap<Id, Fighter>,
  /// The world of the last state at the shown step, with its shots and its stuck shots.
  pub(crate) state: &'a World<Seeded>,
  /// The world that plays the effects and the drops of each shown step.
  pub(crate) show: &'a World<Seeded>,
}

impl<T: Transport> Session<T> {
  /// The session that opens its first connection.
  pub(crate) fn new(mut transport: T) -> Self {
    transport.open();
    Self { transport, link: Link::Connecting { fault: None, retry: None } }
  }

  /// Hears what the transport gave at `now` seconds, and opens a connection again a second after
  /// the last one failed. The hello asks the role `role`.
  pub(crate) fn hear(&mut self, now: f64, role: u8) {
    for heard in self.transport.heard() {
      match heard {
        Heard::Opened => {
          self.transport.send(Client::Hello(Hello { version: VERSION, role }).encode());
          self.link = Link::Greeting;
        }
        Heard::Message(bytes) => self.read(&bytes, now),
        Heard::Closed(why) => self.closed(why, now),
      }
    }
    if let Link::Connecting { retry, .. } = &mut self.link
      && retry.is_some_and(|at| now >= at)
    {
      *retry = None;
      self.transport.open();
    }
  }

  /// Plays one step of the player with `intents`: it sends them, and plays them on the fighter
  /// that it predicts.
  pub(crate) fn step(&mut self, intents: Intents) {
    if let Link::Joined(joined) = &mut self.link {
      joined.step(intents, &mut self.transport);
    }
  }

  /// The title of the window, which says the state of the link.
  pub(crate) fn title(&self) -> String {
    match &self.link {
      Link::Connecting { fault: None, .. } | Link::Greeting => "arena: connecting".to_owned(),
      Link::Connecting { fault: Some(fault), .. } => {
        format!("arena: connecting, the last try failed: {fault}")
      }
      Link::Joined(_) => "arena: connected".to_owned(),
      Link::Refused(Refusal::Version) => {
        "arena: refused, the server speaks another version of the protocol".to_owned()
      }
      Link::Refused(Refusal::Role) => "arena: refused, the role lies out of 1 to 3".to_owned(),
    }
  }

  /// Says whether the player plays on the server.
  pub(crate) fn connected(&self) -> bool {
    matches!(self.link, Link::Joined(_))
  }

  /// The fighter of the player, as the client predicts it.
  pub(crate) fn me(&self) -> Option<&Fighter> {
    let Link::Joined(joined) = &self.link else { return None };
    joined.seen.as_ref()?.predicted.fighters().get(&joined.me)
  }

  /// What a frame draws, from the first state that the client got.
  pub(crate) fn scene(&self) -> Option<Scene<'_>> {
    let Link::Joined(joined) = &self.link else { return None };
    let seen = joined.seen.as_ref()?;
    let mut fighters = seen.timeline.fighters(joined.me);
    let shown = seen.timeline.state().fighters().get(&joined.me);
    let mine = seen.predicted.fighters().get(&joined.me).zip(shown).map(|(mine, shown)| {
      let mut mine = mine.clone();
      mine.life = shown.life;
      (joined.me, mine)
    });
    fighters.extend(mine);
    Some(Scene { fighters, state: seen.timeline.state(), show: seen.timeline.show() })
  }

  fn read(&mut self, bytes: &[u8], now: f64) {
    match (&mut self.link, Server::decode(bytes)) {
      (Link::Greeting, Ok(Server::Welcome(Welcome { answer, .. }))) => {
        self.link = match answer {
          Answer::Joined { fighter, .. } => Link::Joined(Box::new(Joined::new(fighter))),
          Answer::Refused(refusal) => Link::Refused(refusal),
        };
      }
      (Link::Greeting, Err(Error::Version(_))) => self.link = Link::Refused(Refusal::Version),
      (Link::Joined(joined), Ok(Server::State(state))) => joined.take(state),
      (Link::Greeting | Link::Joined(_), Err(fault)) => self.lose(fault.into(), now),
      (Link::Greeting | Link::Joined(_), Ok(_)) => self.lose(Fault::Order, now),
      // A message after a fault or a refusal belongs to a connection that the client left.
      (Link::Connecting { .. } | Link::Refused(_), _) => {}
    }
  }

  fn closed(&mut self, why: String, now: f64) {
    match self.link {
      // The connection of a refusal or of a fault ends after the client left it.
      Link::Refused(_) | Link::Connecting { retry: Some(_), .. } => {}
      _ => self.lose(Fault::Transport(why), now),
    }
  }

  fn lose(&mut self, fault: Fault, now: f64) {
    self.link = Link::Connecting { fault: Some(fault), retry: Some(now + RETRY) };
  }
}

impl Joined {
  fn new(me: Id) -> Self {
    Self { me, sequence: 0, recent: None, pending: VecDeque::new(), seen: None }
  }

  fn step(&mut self, intents: Intents, transport: &mut impl Transport) {
    self.sequence += 1;
    let mut recent = self.recent.unwrap_or([intents; REPEATS]);
    recent.rotate_left(1);
    recent[REPEATS - 1] = intents;
    self.recent = Some(recent);
    let steps = Steps { sequence: self.sequence, intents: recent };
    transport.send(Client::Intents(steps).encode());
    self.pending.push_back((self.sequence, intents));
    if self.pending.len() > PENDING {
      self.pending.pop_front();
    }
    if let Some(seen) = &mut self.seen {
      seen.predicted.intend(self.me, intents);
      seen.predicted.frame();
      seen.timeline.advance();
    }
  }

  /// Takes a state of the server: the client predicts its fighter again from it, with each step of
  /// intents that the server did not apply yet. A state older than the last one changes nothing.
  fn take(&mut self, state: State) {
    let State { applied, shared } = state;
    if self.seen.as_ref().is_some_and(|seen| shared.world.step() <= seen.timeline.latest()) {
      return;
    }
    self.pending.retain(|&(sequence, _)| sequence > applied);
    let mut predicted = World::from_state(FIRST, shared.world.clone());
    for &(_, intents) in &self.pending {
      predicted.intend(self.me, intents);
      predicted.frame();
    }
    match &mut self.seen {
      Some(seen) => {
        seen.predicted = predicted;
        seen.timeline.take(shared);
      }
      None => self.seen = Some(Seen { predicted, timeline: Timeline::new(shared) }),
    }
  }
}
