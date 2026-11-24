//! The play of the client on the server: the transport of its messages, its link to the server,
//! the prediction of its own fighter, and the world of the server that it shows.
//!
//! The server is the one authority. The client sends the intents of each step of its player, and
//! plays them at once on a copy of the last state of the server, so the player feels no delay on
//! his own moves, and sees at the same step what his fighter starts: its shots, its effects and
//! the packs that it takes. The server decides each of these starts at the shown step, which ends
//! each start that the server did not make. The client shows each other fighter between the last
//! two states, about 100 ms in the past, and plays the effects, the drops and the takes of the
//! packs that the server started and that the client did not predict, as the hits of the shots. A
//! doom that a fighter takes says so to the player for 160 steps, a hit that wounds the fighter
//! of the player shows the red veil, each hit of a shot of that fighter on another fighter, a
//! parried one too, shows "HIT!" over it, and the death of that fighter keeps the name of its
//! killer.
//! No code here waits for a message, reads a clock or starts a thread: the frames give the time,
//! and the transport gives what came.

#[cfg(test)]
pub(crate) mod fake;
mod forecast;
#[cfg(target_arch = "wasm32")]
mod page;
#[cfg(not(target_arch = "wasm32"))]
mod socket;
#[cfg(test)]
mod tests;
mod timeline;

use std::collections::{BTreeMap, VecDeque};
use std::mem;

use arena_protocol::{
  Answer, Client, Error, Hello, REPEATS, Refusal, Server, State, Steps, VERSION, Welcome,
};
use arena_sim::clip::Clip;
use arena_sim::map::FIRST;
use arena_sim::moves::{
  Drops, Fighter, Id, Intents, Pack, PackKind, Seeded, Shot, Spawn, Start, Taking, World,
};

use forecast::Forecast;
#[cfg(target_arch = "wasm32")]
pub use page::Socket;
#[cfg(not(target_arch = "wasm32"))]
pub use socket::Socket;
use timeline::Timeline;

use crate::hit::Counter;
use crate::veil::Veil;

/// The steps of intents that wait for the server at most: a second. Past them, the client drops the
/// oldest, which the server no longer applies.
const PENDING: usize = 40;

/// The steps that a message of the game shows.
const SAID: u32 = 160;

/// The messages of the game that show at most. A new one takes the place of the oldest.
const KEPT: usize = 5;

/// A message of the game to the player, and the steps that it still shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
  pub(crate) text: String,
  pub(crate) left: u32,
}

/// What carries the messages between the client and the server, as a WebSocket of the system or of
/// the browser.
pub trait Transport {
  /// Starts a connection to the server, and ends the connection before it, whose events come no
  /// more.
  fn open(&mut self);

  /// Ends the open connection, whose events come no more.
  fn close(&mut self);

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
  #[error("the server refused the player: {}", refused(*.0))]
  Refused(Refusal),
}

/// Why the server refused a player, in words.
fn refused(refusal: Refusal) -> String {
  match refusal {
    Refusal::Version => "it speaks another version of the protocol".to_owned(),
    Refusal::Role => "the role lies out of 1 to 3".to_owned(),
    Refusal::Name(misnamed) => misnamed.to_string(),
  }
}

/// The link of the client to the server.
enum Link {
  /// The client opened no connection since the player signed in last.
  Idle,
  /// The client opened a connection, and waits for it.
  Connecting,
  /// The connection opened, and the client sent its hello.
  Greeting,
  /// The player plays a fighter on the server.
  Joined(Box<Joined>),
  /// The link ended for the reason of the fault. The client opens no connection again before the
  /// player signs in again.
  Ended(Fault),
}

/// A player in the game of the server.
struct Joined {
  /// The fighter of the player.
  me: Id,
  /// The name that the player plays under.
  name: String,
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
  /// What the fighter of the player started in the predicted world, until the server decides it.
  forecast: Forecast,
  timeline: Timeline,
  /// The name of each fighter of the last state.
  names: BTreeMap<Id, String>,
  /// The messages of the game that show, the oldest first.
  said: VecDeque<Said>,
  /// The veil of the hits that wounded the fighter of the player.
  veil: Veil,
  /// The counter of the hits of the shots of the fighter of the player.
  hit: Counter,
  /// The death of the fighter of the player, while the shown step holds it down.
  death: Option<Death>,
}

/// The death of the fighter of the player, from the first shown step that holds it down to its
/// rise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Death {
  /// The fighter that killed it, with the name that the killer had at the first shown step of the
  /// death, which stays when the killer leaves. It is none when the fighter killed itself or left
  /// the world, and when its killer left the game before the state that showed the death.
  pub(crate) killer: Option<(Id, String)>,
}

/// The link of the client to the server, and what it shows of the world of the server.
pub(crate) struct Session<T> {
  transport: T,
  link: Link,
  /// The name that the hello asks.
  name: String,
}

/// What a frame draws of the world of the server: what the fighter of the player starts from the
/// step at which the client predicts it, and the rest from the shown step.
pub(crate) struct Scene<'a> {
  /// The fighter of the player.
  pub(crate) me: Id,
  /// Each fighter, in the order of the ids: the fighter of the player as the client predicts it,
  /// with its life at the shown step of the server, from the first shown step that holds it, and
  /// each other between two states.
  pub(crate) fighters: BTreeMap<Id, Fighter>,
  /// The shots in flight: each of the other fighters at the shown step, then each of the fighter of
  /// the player as the client predicts it.
  pub(crate) shots: Vec<&'a Shot>,
  /// The shots stuck in a solid, in the same order.
  pub(crate) stuck: Vec<&'a Shot>,
  /// The packs that stand at the shown step, but each pack that a take holds.
  pub(crate) packs: Vec<&'a Pack>,
  /// The takes of packs that play: each that the shown steps started, then each that the client
  /// predicts.
  pub(crate) takes: Vec<&'a Taking>,
  /// The effects that play, in the same order.
  pub(crate) effects: Vec<&'a Spawn>,
  /// The drops of the shown steps.
  pub(crate) drops: &'a Drops,
  /// The name of each fighter of the last state.
  pub(crate) names: &'a BTreeMap<Id, String>,
  /// The messages of the game that show, the oldest first.
  pub(crate) said: &'a VecDeque<Said>,
  /// The opacity of the veil of the hits that wounded the fighter of the player, from 0 to 1.
  pub(crate) veil: f64,
  /// The clip of the counter of the hits of the shots of the fighter of the player, while it
  /// shows.
  pub(crate) hit: Option<&'a Clip>,
  /// The death of the fighter of the player, while the shown step holds it down.
  pub(crate) death: Option<&'a Death>,
}

impl<T: Transport> Session<T> {
  /// The session that opens no connection before the player signs in.
  pub(crate) fn new(transport: T) -> Self {
    Self { transport, link: Link::Idle, name: String::new() }
  }

  /// Opens a connection to the server, whose hello asks `name`, and ends the one before it.
  pub(crate) fn join(&mut self, name: &str) {
    name.clone_into(&mut self.name);
    self.transport.open();
    self.link = Link::Connecting;
  }

  /// Ends the connection, and waits for the player to sign in again.
  pub(crate) fn leave(&mut self) {
    self.transport.close();
    self.link = Link::Idle;
  }

  /// The name that the player plays under.
  pub(crate) fn name(&self) -> Option<&str> {
    let Link::Joined(joined) = &self.link else { return None };
    Some(&joined.name)
  }

  /// Hears what the transport gave. The hello asks the role `role`.
  pub(crate) fn hear(&mut self, role: u8) {
    for heard in self.transport.heard() {
      match heard {
        Heard::Opened => {
          let hello = Hello { version: VERSION, role, name: self.name.clone() };
          self.transport.send(Client::Hello(hello).encode());
          self.link = Link::Greeting;
        }
        Heard::Message(bytes) => self.read(&bytes),
        Heard::Closed(why) => self.closed(why),
      }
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
      Link::Idle | Link::Ended(_) => "arena: sign in",
      Link::Connecting | Link::Greeting => "arena: connecting",
      Link::Joined(_) => "arena: connected",
    }
    .to_owned()
  }

  /// Says whether the player plays on the server.
  pub(crate) fn connected(&self) -> bool {
    matches!(self.link, Link::Joined(_))
  }

  /// Says whether the client opened a connection that did not end.
  pub(crate) fn open(&self) -> bool {
    !matches!(self.link, Link::Idle | Link::Ended(_))
  }

  /// Why the link ended, once: the session then waits for the player to sign in again.
  pub(crate) fn ended(&mut self) -> Option<String> {
    let Link::Ended(fault) = &self.link else { return None };
    let why = fault.to_string();
    self.link = Link::Idle;
    Some(why)
  }

  /// The fighter of the player, as the client predicts it.
  pub(crate) fn me(&self) -> Option<&Fighter> {
    let Link::Joined(joined) = &self.link else { return None };
    joined.seen.as_ref()?.predicted.fighters().get(&joined.me)
  }

  /// What a frame draws, from the first state that the client got.
  pub(crate) fn scene(&self) -> Option<Scene<'_>> {
    let Link::Joined(joined) = &self.link else { return None };
    Some(joined.seen.as_ref()?.scene(joined.me))
  }

  fn read(&mut self, bytes: &[u8]) {
    match (&mut self.link, Server::decode(bytes)) {
      (Link::Greeting, Ok(Server::Welcome(Welcome { answer, .. }))) => {
        self.link = match answer {
          Answer::Joined { fighter, name, .. } => {
            Link::Joined(Box::new(Joined::new(fighter, name)))
          }
          Answer::Refused(refusal) => Link::Ended(Fault::Refused(refusal)),
        };
      }
      (Link::Greeting, Err(Error::Version(_))) => {
        self.link = Link::Ended(Fault::Refused(Refusal::Version));
      }
      (Link::Joined(joined), Ok(Server::State(state))) => joined.take(state),
      (Link::Greeting | Link::Joined(_), Err(fault)) => self.link = Link::Ended(fault.into()),
      (Link::Greeting | Link::Joined(_), Ok(_)) => self.link = Link::Ended(Fault::Order),
      // A message after an end, or before the connection opens, belongs to a connection that the
      // client left.
      (Link::Idle | Link::Connecting | Link::Ended(_), _) => {}
    }
  }

  fn closed(&mut self, why: String) {
    // The connection of an end closes after the client left it.
    if self.open() {
      self.link = Link::Ended(Fault::Transport(why));
    }
  }
}

impl Joined {
  fn new(me: Id, name: String) -> Self {
    Self { me, name, sequence: 0, recent: None, pending: VecDeque::new(), seen: None }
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
      let foreseen = seen.predicted.frame();
      let me = Some(self.me);
      let wounded = |start: &Start| matches!(start, Start::Effect(cue) if cue.wounded == me);
      let struck =
        |start: &Start| matches!(start, Start::Effect(cue) if cue.hit() && Some(cue.by) == me);
      let mut shown = seen.timeline.advance(&mut seen.forecast);
      let (step, at) = (seen.predicted.state().step(), seen.timeline.state().state().step());
      seen.forecast.step(self.me, step, &foreseen, at);
      // A step of the client that shows no step of the server still ages the messages, the veil
      // and the counter by a step, and one that catches up after a gap ages them by each step that
      // it shows, so the time that the window did not show plays no old message, no old veil and
      // no old hit.
      if shown.is_empty() {
        shown.push(Vec::new());
      }
      for started in &shown {
        seen.say(started);
        seen.veil.step(started.iter().any(wounded));
        if started.iter().any(struck) {
          seen.hit.play();
        }
        seen.hit.step();
      }
      seen.mourn(self.me);
    }
  }

  /// Takes a state of the server: the client predicts its fighter again from it, with each step of
  /// intents that the server did not apply yet. A state older than the last one changes nothing.
  fn take(&mut self, state: State) {
    let State { applied, mut shared } = state;
    let names = mem::take(&mut shared.names);
    if self.seen.as_ref().is_some_and(|seen| shared.world.step() <= seen.timeline.latest()) {
      return;
    }
    self.pending.retain(|&(sequence, _)| sequence > applied);
    let mut predicted = World::from_state(FIRST, shared.world.clone());
    for &(_, intents) in &self.pending {
      predicted.intend(self.me, intents);
      predicted.frame();
    }
    if let Some(seen) = &mut self.seen {
      (seen.predicted, seen.names) = (predicted, names);
      seen.timeline.take(shared);
    } else {
      let (timeline, said, veil) = (Timeline::new(shared), VecDeque::new(), Veil::default());
      let (forecast, hit) = (Forecast::default(), Counter::default());
      let seen = Seen { predicted, forecast, timeline, names, said, veil, hit, death: None };
      self.seen = Some(seen);
    }
  }
}

impl Seen {
  /// What a frame draws, for the fighter of the player `me`.
  fn scene(&self, me: Id) -> Scene<'_> {
    let Self { predicted, timeline, forecast, .. } = self;
    let (state, show) = (timeline.state(), timeline.show());
    let mut fighters = timeline.fighters(me);
    let shown = state.fighters().get(&me);
    let mine = predicted.fighters().get(&me).zip(shown).map(|(mine, shown)| {
      let mut mine = mine.clone();
      (mine.life, mine.down_time) = (shown.life, shown.down_time);
      (me, mine)
    });
    fighters.extend(mine);
    let taking = |id: u32| show.takes().iter().any(|taking| taking.pack.id == id);
    let standing = state.packs().iter().filter(|pack| !taking(pack.id) && !forecast.took(pack.id));
    Scene {
      me,
      fighters,
      shots: owned(me, predicted.shots(), state.shots()),
      stuck: owned(me, predicted.stuck(), state.stuck()),
      packs: standing.collect(),
      takes: show.takes().iter().chain(forecast.takes()).collect(),
      effects: show.effects().iter().chain(forecast.effects()).collect(),
      drops: show.drops(),
      names: &self.names,
      said: &self.said,
      veil: self.veil.opacity(),
      hit: self.hit.shown(),
      death: self.death.as_ref(),
    }
  }

  /// Holds the death of the fighter `me` while the shown step holds it down, with its killer and
  /// the name of the killer at the first shown step of the death.
  fn mourn(&mut self, me: Id) {
    let Self { timeline, names, death, .. } = self;
    let kept = death.take();
    let down = timeline.state().fighters().get(&me).filter(|fighter| fighter.downed());
    *death = down.map(|fighter| {
      let named = |id: Id| Some((id, names.get(&id)?.clone()));
      kept.unwrap_or_else(|| Death { killer: fighter.last_hit.and_then(named) })
    });
  }

  /// Says "<name> may R.I.P" for each doom that `started` takes, with the name of the fighter that
  /// took it, then ages each message by a step. A fighter that left the last state has no name, and
  /// its doom says nothing.
  fn say(&mut self, started: &[Start]) {
    let dooms = started.iter().filter_map(|start| match start {
      Start::Take(take) if take.pack.kind == PackKind::Doom => Some(take),
      _ => None,
    });
    for take in dooms {
      let Some(name) = self.names.get(&take.by) else { continue };
      self.said.push_back(Said { text: format!("{name} may R.I.P"), left: SAID });
      if self.said.len() > KEPT {
        self.said.pop_front();
      }
    }
    for said in &mut self.said {
      said.left -= 1;
    }
    self.said.retain(|said| said.left > 0);
  }
}

/// The shots of `shown` that the fighter `me` did not throw, then the shots of `predicted` that it
/// threw.
fn owned<'a>(me: Id, predicted: &'a [Shot], shown: &'a [Shot]) -> Vec<&'a Shot> {
  let theirs = shown.iter().filter(|shot| shot.by != me);
  theirs.chain(predicted.iter().filter(|shot| shot.by == me)).collect()
}
