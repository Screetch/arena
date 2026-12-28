//! The play of the client on the server: the transport of its messages, its link to the server,
//! the prediction of its own fighter, and the world of the server that it shows.
//!
//! The server is the one authority. The client sends the intents of each step of its player, and
//! plays them at once on a copy of the last state of the server, so the player feels no delay on
//! his own moves, and sees at the same step what his fighter starts: its shots, its effects, the
//! packs that it takes, and "HIT!" over it when one of its shots strikes another fighter, a parried
//! shot too. The server decides each of these starts at the shown step, which ends each start that
//! the server did not make, and a hit of a shot of that fighter that the client did not predict
//! shows "HIT!" when its state comes. The client shows each other fighter between the last two
//! states, about 100 ms in the past, and plays the effects, the drops and the takes of the packs
//! that the server started and that the client did not predict, as the hits of the shots. Each
//! line of the log of the fights that a shown step started enters the log of the player, a hit
//! that wounds the fighter of the player shows the red veil, and the death of that fighter keeps
//! the name of its killer. The client keeps the players of its room as the server said them last,
//! until the player goes back to the lobby, or until the creator of the room kicks him there, which
//! the chat of the lobby tells him. The board of the scores of the room and the line of the score
//! count the fighters of the world that the client shows as the server decided it, never as the
//! client predicts them, and each end of a round and each event of a flag of a shown step shows
//! its note.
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
  Answer, Change, Client, Declined, Error, Hello, MapId, Member, Mode, REPEATS, Refusal, Server,
  Settings, State, Steps, Talk, VERSION, Welcome,
};
use arena_sim::clip::Clip;
use arena_sim::map::{FIRST, Map};
use arena_sim::moves::{
  Drops, Fighter, Flag, Id, Intents, Limits, Pack, Seeded, Shot, Spawn, Start, Taking, Team, World,
};

use forecast::Forecast;
#[cfg(target_arch = "wasm32")]
pub use page::Socket;
#[cfg(not(target_arch = "wasm32"))]
pub use socket::Socket;
use timeline::Timeline;

use crate::chat::Talked;
use crate::feed::Feed;
use crate::lobby::{Asked, Hall};
use crate::notes::{Notes, Tally};
use crate::scores::{Board, Shown};
use crate::streak::Image;
use crate::veil::Veil;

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
  #[error("the server refused the player: {}", refused(*.0, .1))]
  Refused(Refusal, String),
}

/// Why the server refused the player who asked `name`, in words.
fn refused(refusal: Refusal, name: &str) -> String {
  match refusal {
    Refusal::Version => "it speaks another version of the protocol".to_owned(),
    Refusal::Name(misnamed) => misnamed.to_string(),
    Refusal::Taken => format!("a player of the server holds the name {name}"),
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
  /// The player signed in on the server.
  Joined(Box<Joined>),
  /// The link ended for the reason of the fault. The client opens no connection again before the
  /// player signs in again.
  Ended(Fault),
}

/// A player who signed in on the server.
struct Joined {
  /// The player, whose fighter or spectator in a room takes this id.
  me: Id,
  /// What the server said of the lobby.
  hall: Hall,
  place: Place,
  arrival: Arrival,
  /// Why the server refused the last create, or the last kick or change of the room of the
  /// player, until the stage takes it.
  refusal: Option<Declined>,
  /// Says whether the player entered a room, until the stage takes it.
  entered: bool,
}

/// Where the player is on the server, as the client knows it. The server closes the link of a
/// client that asks what the place of its player does not allow, so the client asks nothing
/// while it waits for an answer.
enum Place {
  /// In the lobby.
  Lobby,
  /// In the lobby, and the client asked to enter a room.
  Asking,
  /// In the lobby, and the client asked to create a room.
  Creating,
  /// In a room.
  Room(Box<Playing>),
  /// In a room, and the client asked to go back to the lobby, so it sends no more intents.
  Leaving(Box<Playing>),
}

/// The first messages of the arrival of the player in the lobby: the lobby, then the last lines
/// of its chat, when it holds one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arrival {
  /// The lobby comes next.
  Lobby,
  /// The last lines of the chat come next, if any.
  Chat,
  /// The arrival is over.
  Done,
}

/// A player in a room, and his play of its world.
struct Playing {
  /// The settings of the room, as the server gave them when the player entered it.
  settings: Settings,
  /// The sequence of the last step of intents.
  sequence: u32,
  /// The intents of the last steps, the oldest first.
  recent: Option<[Intents; REPEATS]>,
  /// The steps of intents that the server did not apply yet, the oldest first.
  pending: VecDeque<(u32, Intents)>,
  /// What the client shows, from the first state that it got.
  seen: Option<Seen>,
  /// The players of the room, its creator first, as the server said them last.
  roster: Vec<Member>,
  /// The lines of the chat of the room that the server sent, and its refusals of the lines of the
  /// player, in their order, until the play takes them.
  talked: Vec<Talked>,
}

struct Seen {
  /// The last state of the server, with each step of intents that it did not apply yet.
  predicted: World<Seeded>,
  /// What the fighter of the player started in the predicted world, until the server decides it,
  /// and the counter of the hits of its shots.
  forecast: Forecast,
  timeline: Timeline,
  /// The name of each fighter of each state that the client got, which stays when the fighter
  /// leaves, so that each line of the log and each death keep it.
  names: BTreeMap<Id, String>,
  /// The log of the fights, and the message of the last kill of the player or of the last streak.
  feed: Feed,
  /// The notes of the flags and of the end of a round.
  notes: Notes,
  /// The veil of the hits that wounded the fighter of the player.
  veil: Veil,
  /// The image of the level of the last kill of the fighter of the player.
  image: Image,
  /// The death of the fighter of the player, while the shown step holds it down.
  death: Option<Death>,
}

/// The death of the fighter of the player, from the first shown step that holds it down to its
/// rise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Death {
  /// The fighter that killed it, with the name that the killer had at the first shown step of the
  /// death, which stays when the killer leaves. It is none when the fighter killed itself or left
  /// the world, and when no state that the client got named its killer.
  pub(crate) killer: Option<(Id, String)>,
}

/// The link of the client to the server, and what it shows of the world of the server.
pub(crate) struct Session<T> {
  transport: T,
  link: Link,
  /// The name that the hello asks.
  name: String,
  /// Says whether the client asks a quick join with the welcome.
  quick: bool,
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
  /// The flags that stand at their spots at the shown step, but each flag that the client predicts
  /// that the fighter of the player took.
  pub(crate) flags: Vec<&'a Flag>,
  /// The drops of the shown steps.
  pub(crate) drops: &'a Drops,
  /// The name of each fighter of each state that the client got.
  pub(crate) names: &'a BTreeMap<Id, String>,
  /// The log of the fights, and the message of the last kill of the player or of the last streak.
  pub(crate) feed: &'a Feed,
  /// The notes of the flags and of the end of a round.
  pub(crate) notes: &'a Notes,
  /// The opacity of the veil of the hits that wounded the fighter of the player, from 0 to 1.
  pub(crate) veil: f64,
  /// The clip of the counter of the hits of the shots of the fighter of the player, while it
  /// shows.
  pub(crate) hit: Option<&'a Clip>,
  /// The clip of the image of the level of the last kill of the fighter of the player, while it
  /// shows.
  pub(crate) image: Option<&'a Clip>,
  /// The death of the fighter of the player, while the shown step holds it down.
  pub(crate) death: Option<&'a Death>,
}

impl<T: Transport> Session<T> {
  /// The session that opens no connection before the player signs in.
  pub(crate) fn new(transport: T) -> Self {
    Self { transport, link: Link::Idle, name: String::new(), quick: false }
  }

  /// Opens a connection to the server, whose hello asks `name`, and ends the one before it. The
  /// player enters the lobby, and a room at once when `quick`.
  pub(crate) fn join(&mut self, name: &str, quick: bool) {
    name.clone_into(&mut self.name);
    self.quick = quick;
    self.transport.open();
    self.link = Link::Connecting;
  }

  /// Hears what the transport gave.
  pub(crate) fn hear(&mut self) {
    for heard in self.transport.heard() {
      self.heed(heard);
    }
  }

  /// Takes one thing that the transport gave.
  fn heed(&mut self, heard: Heard) {
    match heard {
      Heard::Opened => {
        let hello = Hello { version: VERSION, name: self.name.clone() };
        self.transport.send(Client::Hello(hello).encode());
        self.link = Link::Greeting;
      }
      Heard::Message(bytes) => self.read(&bytes),
      Heard::Closed(why) => self.closed(why),
    }
  }

  /// Plays one step of the player with `intents`: it sends them, and plays them on the fighter
  /// that it predicts.
  pub(crate) fn step(&mut self, intents: Intents) {
    if let Link::Joined(joined) = &mut self.link
      && let Place::Room(playing) = &mut joined.place
    {
      playing.step(joined.me, intents, &mut self.transport);
    }
  }

  /// Sends what the player asks in the lobby, while the client waits for no answer there.
  pub(crate) fn ask(&mut self, asked: Asked) {
    let Link::Joined(joined) = &mut self.link else { return };
    if !matches!(joined.place, Place::Lobby) {
      return;
    }
    let (message, place) = match asked {
      Asked::Say(line) => (Client::Chat(line), Place::Lobby),
      Asked::Quick => (Client::QuickJoin, Place::Asking),
      Asked::Create(settings) => (Client::Create(settings), Place::Creating),
      Asked::Join(room) => (Client::Join(room), Place::Asking),
    };
    joined.place = place;
    self.transport.send(message.encode());
  }

  /// Asks to take the player in a room back to the lobby, once.
  pub(crate) fn back(&mut self) {
    let Link::Joined(joined) = &mut self.link else { return };
    if let Place::Room(_) = joined.place
      && let Place::Room(playing) = mem::replace(&mut joined.place, Place::Asking)
    {
      joined.place = Place::Leaving(playing);
      joined.arrival = Arrival::Lobby;
      self.transport.send(Client::Leave.encode());
    }
  }

  /// What the server said of the lobby, while the player is there.
  pub(crate) fn lobby(&self) -> Option<&Hall> {
    let Link::Joined(joined) = &self.link else { return None };
    matches!(joined.place, Place::Lobby | Place::Asking | Place::Creating).then_some(&joined.hall)
  }

  /// Asks the server to kick the player `kicked` out of the room of the player, while he is in it.
  pub(crate) fn kick(&mut self, kicked: Id) {
    self.rule(&Client::Kick(kicked));
  }

  /// Asks the server to change the map or the mode of the room of the player, while he is in it.
  pub(crate) fn change(&mut self, change: Change) {
    self.rule(&Client::Change(change));
  }

  /// Sends `talk`, a line of the chat of the room of the player, while he is in it.
  pub(crate) fn talk(&mut self, talk: Talk) {
    self.rule(&Client::Talk(talk));
  }

  /// Takes the lines of the chat of the room of the player that the server sent since the last
  /// call, and its refusals of his lines, in their order, while he is in a room.
  pub(crate) fn talked(&mut self) -> Vec<Talked> {
    let Link::Joined(joined) = &mut self.link else { return Vec::new() };
    let (Place::Room(playing) | Place::Leaving(playing)) = &mut joined.place else {
      return Vec::new();
    };
    mem::take(&mut playing.talked)
  }

  /// The team of the fighter of the player in the last state that the client shows as the server
  /// decided it, while he is in a room, never as the client predicts it: none for a spectator and
  /// in a mode with no team.
  pub(crate) fn team(&self) -> Option<Team> {
    let (me, playing) = self.room()?;
    playing.seen.as_ref()?.timeline.state().fighters().get(&me)?.team
  }

  /// Sends `ruling`, a kick, a change or a line of the chat, while the player is in a room and
  /// asked no leave.
  fn rule(&mut self, ruling: &Client) {
    if let Link::Joined(joined) = &self.link
      && let Place::Room(_) = joined.place
    {
      self.transport.send(ruling.encode());
    }
  }

  /// Takes why the server refused the last create of the player, or the last kick or change of his
  /// room, once it did.
  pub(crate) fn refusal(&mut self) -> Option<Declined> {
    let Link::Joined(joined) = &mut self.link else { return None };
    joined.refusal.take()
  }

  /// The id of the player and the players of his room, its creator first, as the server said them
  /// last, while he is in a room.
  pub(crate) fn roster(&self) -> Option<(Id, &[Member])> {
    let (me, playing) = self.room()?;
    Some((me, &playing.roster))
  }

  /// The mode of the room of the player, while he is in it: the mode of the last state that the
  /// client shows as the server decided it, or of the settings of the room before its first state.
  pub(crate) fn mode(&self) -> Option<Mode> {
    let (_, playing) = self.room()?;
    let shown = playing.seen.as_ref().map(|seen| seen.timeline.state().state().mode());
    Some(shown.unwrap_or(playing.settings.mode))
  }

  /// The limits of the room of the player, while he is in it, as [`Playing::limits`] gives them.
  pub(crate) fn limits(&self) -> Option<Limits> {
    let (_, playing) = self.room()?;
    Some(playing.limits())
  }

  /// Says whether the player is in a room.
  pub(crate) fn playing(&self) -> bool {
    self.room().is_some()
  }

  /// The title of the window, which says the state of the link.
  pub(crate) fn title(&self) -> String {
    match &self.link {
      Link::Idle | Link::Ended(_) => "arena: sign in",
      Link::Connecting | Link::Greeting => "arena: connecting",
      Link::Joined(_) if self.playing() => "arena: connected",
      Link::Joined(_) => "arena: lobby",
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
    let (me, playing) = self.room()?;
    playing.seen.as_ref()?.predicted.fighters().get(&me)
  }

  /// The team in which the fighter of the player rises next in the world that the client predicts,
  /// as [`World::rising`] says, from the first state that the client got in his room.
  pub(crate) fn rising(&self) -> Option<Team> {
    let (me, playing) = self.room()?;
    playing.seen.as_ref()?.predicted.rising(me)
  }

  /// Says whether the player is in a room, from the first state that the client got there, with no
  /// fighter that the client predicts: a spectator.
  pub(crate) fn watching(&self) -> bool {
    let seen = self.room().is_some_and(|(_, playing)| playing.seen.is_some());
    seen && self.me().is_none()
  }

  /// The map of the room of the player, while he is in a room, as [`Playing::map`] says.
  pub(crate) fn map(&self) -> Option<Map> {
    self.room().map(|(_, playing)| playing.map())
  }

  /// Says once whether the player entered a room since the last call.
  pub(crate) fn entered(&mut self) -> bool {
    let Link::Joined(joined) = &mut self.link else { return false };
    mem::take(&mut joined.entered)
  }

  /// What a frame draws, from the first state that the client got.
  pub(crate) fn scene(&self) -> Option<Scene<'_>> {
    let (me, playing) = self.room()?;
    Some(playing.seen.as_ref()?.scene(me))
  }

  /// The board of the scores of the room of the player, from the first state that the client got
  /// in it, with the fighters, the spectators, the flags and the names of the world that the client
  /// shows as the server decided it.
  pub(crate) fn board(&self) -> Option<Board> {
    let (me, playing) = self.room()?;
    let seen = playing.seen.as_ref()?;
    let world = seen.timeline.state();
    let shown = Shown {
      fighters: world.fighters(),
      spectators: world.spectators(),
      flags: world.flags(),
      names: &seen.names,
    };
    Some(Board::new(&playing.settings, world.state(), (me, &playing.roster), &shown))
  }

  /// What the line of the score shows of the room of the player, from the first state that the
  /// client got in it: the mode, the points of the teams and the fighters alive of the world that
  /// the client shows as the server decided it, and the limits of the room.
  pub(crate) fn tally(&self) -> Option<Tally> {
    let (_, playing) = self.room()?;
    let world = playing.seen.as_ref()?.timeline.state();
    let alive = world.fighters().values().filter(|fighter| fighter.life > 0).count();
    let (mode, points) = (world.state().mode(), world.state().team_points());
    Some(Tally { mode, limits: playing.limits(), points, alive })
  }

  /// The fighter of the player and his play, while he is in a room.
  fn room(&self) -> Option<(Id, &Playing)> {
    let Link::Joined(joined) = &self.link else { return None };
    let (Place::Room(playing) | Place::Leaving(playing)) = &joined.place else { return None };
    Some((joined.me, playing))
  }

  fn read(&mut self, bytes: &[u8]) {
    match (&mut self.link, Server::decode(bytes)) {
      (Link::Greeting, Ok(Server::Welcome(Welcome { answer, .. }))) => {
        self.link = match answer {
          Answer::Joined { player } => {
            if self.quick {
              self.transport.send(Client::QuickJoin.encode());
            }
            let place = if self.quick { Place::Asking } else { Place::Lobby };
            let (hall, arrival) = (Hall::default(), Arrival::Lobby);
            let (refusal, entered) = (None, false);
            let joined = Joined { me: player, hall, place, arrival, refusal, entered };
            Link::Joined(Box::new(joined))
          }
          Answer::Refused(refusal) => Link::Ended(Fault::Refused(refusal, self.name.clone())),
        };
      }
      (Link::Greeting, Err(Error::Version(_))) => {
        self.link = Link::Ended(Fault::Refused(Refusal::Version, self.name.clone()));
      }
      (Link::Joined(joined), Ok(message)) => {
        if let Err(fault) = joined.read(message) {
          self.link = Link::Ended(fault);
        }
      }
      // A message after an end, or before the connection opens, belongs to a connection that the
      // client left.
      (Link::Idle | Link::Connecting | Link::Ended(_), _) => {}
      (Link::Greeting | Link::Joined(_), Err(fault)) => self.link = Link::Ended(fault.into()),
      (Link::Greeting, Ok(_)) => self.link = Link::Ended(Fault::Order),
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
  /// Takes a message of the server, or gives the fault of one that the place of the player does
  /// not allow.
  fn read(&mut self, message: Server) -> Result<(), Fault> {
    let arrival = self.arrival;
    if arrival == Arrival::Chat {
      self.arrival = Arrival::Done;
    }
    match (&mut self.place, message) {
      (Place::Room(playing) | Place::Leaving(playing), Server::State(state)) => {
        playing.take(self.me, *state);
      }
      (
        Place::Lobby | Place::Asking | Place::Creating | Place::Leaving(_),
        Server::Lobby(listed),
      ) => {
        if let Place::Leaving(_) = self.place {
          self.place = Place::Lobby;
        }
        self.hall.list(listed);
        if arrival == Arrival::Lobby {
          self.arrival = Arrival::Chat;
        }
      }
      (Place::Lobby | Place::Asking | Place::Creating, Server::Chat(said)) => {
        self.hall.hear(said, arrival == Arrival::Chat);
      }
      (Place::Room(playing) | Place::Leaving(playing), Server::Heard(heard)) => {
        playing.talked.push(Talked::Heard(heard));
      }
      (Place::Room(playing) | Place::Leaving(playing), Server::Declined(declined))
        if Talked::refused(declined) =>
      {
        playing.talked.push(Talked::Declined(declined));
      }
      (Place::Room(playing) | Place::Leaving(playing), Server::Roster(roster)) => {
        playing.roster = roster;
      }
      (Place::Room(_) | Place::Leaving(_), Server::Declined(declined)) => {
        self.refusal = Some(declined);
      }
      (Place::Room(_) | Place::Leaving(_), Server::Kicked(room)) => {
        self.place = Place::Lobby;
        self.arrival = Arrival::Lobby;
        self.hall.kicked(room.settings.name);
      }
      (Place::Asking | Place::Creating, Server::Entered(room)) => {
        self.place = Place::Room(Box::new(Playing::new(room.settings)));
        self.entered = true;
      }
      (Place::Creating, Server::Declined(declined)) => {
        self.refusal = Some(declined);
        self.place = Place::Lobby;
      }
      (Place::Lobby | Place::Asking, Server::Declined(declined)) => {
        self.hall.declined(declined);
        self.place = Place::Lobby;
      }
      _ => return Err(Fault::Order),
    }
    Ok(())
  }
}

impl Playing {
  /// The limits of the room: the limits of the last state that the client shows as the server
  /// decided it, which follow each change of a limit, or of the settings of the room before its
  /// first state, or while its world holds none.
  fn limits(&self) -> Limits {
    let shown = self.seen.as_ref().and_then(|seen| seen.timeline.state().state().limits());
    shown.unwrap_or_else(|| self.settings.limits())
  }

  /// The play of a player who entered the room of `settings`, which waits for its first state.
  fn new(settings: Settings) -> Self {
    let (sequence, recent, pending) = (0, None, VecDeque::new());
    let (seen, roster, talked) = (None, Vec::new(), Vec::new());
    Self { settings, sequence, recent, pending, seen, roster, talked }
  }

  /// The map of the room: the map of the last state that the client shows as the server decided
  /// it, which follows each change of the map, or of the settings of the room before its first
  /// state.
  fn map(&self) -> Map {
    let shown = self.seen.as_ref().map(|seen| seen.timeline.state().map());
    shown.unwrap_or_else(|| map_of(self.settings.map))
  }

  fn step(&mut self, me: Id, intents: Intents, transport: &mut impl Transport) {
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
      seen.predicted.intend(me, intents);
      let foreseen = seen.predicted.frame();
      let wounded = |start: &Start| matches!(start, Start::Effect(cue) if cue.wounded == Some(me));
      let mut shown = seen.timeline.advance(&mut seen.forecast);
      let (step, at) = (seen.predicted.state().step(), seen.timeline.state().state().step());
      // A step of the client that shows no step of the server still ages the message of a kill,
      // the veil and the counter by a step, and one that catches up after a gap ages them by each
      // step that it shows, so the time that the window did not show plays no old message, no old
      // veil and no old hit. A hit that the client predicts at this step plays after the gap.
      if shown.is_empty() {
        shown.push(Vec::new());
      }
      for started in &shown {
        seen.log(me, started);
        seen.veil.step(started.iter().any(wounded));
      }
      seen.forecast.age(shown.len() - 1);
      seen.forecast.step(step, &foreseen, at, seen.predicted.map());
      seen.mourn(me);
    }
  }

  /// Takes a state of the server: the client predicts its fighter again from it, with each step of
  /// intents that the server did not apply yet. A state older than the last one changes nothing.
  /// The first state shows its own step at once, past each step that it holds, so each line of
  /// the log that it holds enters the log at once.
  fn take(&mut self, me: Id, state: State) {
    let State { applied, mut shared } = state;
    let names = mem::take(&mut shared.names);
    if self.seen.as_ref().is_some_and(|seen| shared.world.step() <= seen.timeline.latest()) {
      return;
    }
    self.pending.retain(|&(sequence, _)| sequence > applied);
    let mut predicted = World::from_state(map_of(shared.map), shared.world.clone());
    let mut replayed = Vec::new();
    for &(_, intents) in &self.pending {
      predicted.intend(me, intents);
      let started = predicted.frame();
      replayed.push((predicted.state().step(), started));
    }
    if let Some(seen) = &mut self.seen {
      seen.predicted = predicted;
      seen.names.extend(names);
      seen.forecast.hear(shared.world.step(), &shared.starts, &replayed, seen.predicted.map());
      seen.timeline.take(shared);
    } else {
      let first = shared.starts.clone();
      let (timeline, feed, veil) = (Timeline::new(shared), Feed::default(), Veil::default());
      let forecast = Forecast::new(me);
      let notes = Notes::default();
      let image = Image::default();
      let mut seen =
        Seen { predicted, forecast, timeline, names, feed, notes, veil, image, death: None };
      for started in &first {
        seen.log(me, started);
      }
      self.seen = Some(seen);
    }
  }
}

/// The map of `id`, or the first map for an id that the game does not hold, which no server of
/// this version sends.
fn map_of(id: MapId) -> Map {
  id.map().map_or(FIRST, |(_, map)| map)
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
    let planted = |flag: &&Flag| flag.carrier.is_none() && !forecast.bore(flag.team);
    Scene {
      me,
      fighters,
      shots: owned(me, predicted.shots(), state.shots()),
      stuck: owned(me, predicted.stuck(), state.stuck()),
      packs: standing.collect(),
      takes: show.takes().iter().chain(forecast.takes()).collect(),
      effects: show.effects().iter().chain(forecast.effects()).collect(),
      flags: state.flags().iter().filter(planted).collect(),
      drops: show.drops(),
      names: &self.names,
      feed: &self.feed,
      notes: &self.notes,
      veil: self.veil.opacity(),
      hit: forecast.hit(),
      image: self.image.shown(),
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

  /// Adds to the log each line that `started` holds, shows the phrase of each level of a kill that
  /// it holds and the image of each level of a kill of the fighter `me`, and shows the note of each
  /// end of a round and, in [`Mode::CaptureTheFlag`], of each event of a flag that it holds, as the
  /// player of the fighter `me` sees it, with the team of that fighter in the shown world, or as a
  /// spectator when that world holds no fighter of his. It then ages the message of a kill, the
  /// image and the notes by a step.
  fn log(&mut self, me: Id, started: &[Start]) {
    let shown = self.timeline.state();
    let fighter = shown.fighters().get(&me);
    let (team, watching) = (fighter.and_then(|fighter| fighter.team), fighter.is_none());
    let flags = shown.state().mode() == Mode::CaptureTheFlag;
    for start in started {
      match start {
        Start::Line(line) => {
          self.feed.add(*line, me, team, &self.names);
          self.notes.line(*line, (me, watching), &self.names);
        }
        Start::Flag(flagged) if flags => self.notes.flag(*flagged, me, team),
        Start::Streak { by, level } => {
          self.feed.streak(*by, *level, &self.names);
          if *by == me {
            self.image.play(*level);
          }
        }
        _ => {}
      }
    }
    self.feed.step();
    self.image.step();
    self.notes.step();
  }
}

/// The shots of `shown` that the fighter `me` did not throw, then the shots of `predicted` that it
/// threw.
fn owned<'a>(me: Id, predicted: &'a [Shot], shown: &'a [Shot]) -> Vec<&'a Shot> {
  let theirs = shown.iter().filter(|shot| shot.by != me);
  theirs.chain(predicted.iter().filter(|shot| shot.by == me)).collect()
}
