//! The server of arena, the one authority of the game of each of its rooms.
//!
//! A client speaks to it with the messages of `arena_protocol`, each in a binary message of a
//! WebSocket. A client that sends a hello of the version of the server gets a welcome, and its
//! player enters the lobby, which tells him the rooms, the players of the lobby and its chat. From
//! there he creates a room with its settings, joins one, or quick joins one, and leaves it again
//! for the lobby. Each room runs one world of the shared simulation on the map of its settings,
//! which steps at [`FPS`] steps a second, ends a round as its mode says, with the limit of kills of
//! its settings, and, when its settings ask for packs, places them on the spots of the map or in
//! its air, with a fighter for each of its players up to its limit, and ends with its last
//! player. The server applies one step of intents of each player
//! at each step of the world of his room, and sends him the state of that world after each
//! `STATE_EVERY` steps.
//!
//! The life of a connection stands apart from the intents of its player. The server sends each
//! client a ping of WebSocket each second, and counts each frame of the client as a sign of life,
//! a pong too, since a browser answers a ping even for a tab that draws no frame. So a player that
//! sends no intents, as one whose window does not show, stays on the server for as long as his
//! connection answers, and the link of a connection that sends nothing for 5 seconds ends.
//!
//! [`FPS`]: arena_sim::clip::FPS

mod hall;
mod room;

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::ffi::OsString;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use arena_protocol::PORT;
use arena_sim::clip::FPS;
use arena_sim::moves::{Id, PackKind, Placing};
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::{Instant, Interval, MissedTickBehavior, interval_at, sleep_until, timeout};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::{Bytes, Message};

use hall::{Do, Hall};

/// The time after which the link of a client whose connection sends nothing, not even a pong,
/// ends.
const SILENCE: Duration = Duration::from_secs(5);

/// The time between two pings of the server to a client, far under [`SILENCE`], so that a
/// connection that lives answers several before its link ends.
const PULSE: Duration = Duration::from_secs(1);

/// The messages of the connections that wait for the hall.
const EVENTS: usize = 1024;

/// The messages that wait for a client. A client that reads more slowly misses a state, and the
/// next one, which holds the whole world, replaces it.
const OUTBOX: usize = 8;

/// Why the server cannot start.
#[derive(Debug, thiserror::Error)]
pub enum Error {
  /// The command line is not `arena-server [--listen <address>] [--pickups spots|air|doom]`.
  #[error(
    "the command line is not arena-server [--listen <address>] [--pickups spots|air|doom], as \
     arena-server --listen 127.0.0.1:{PORT} --pickups spots"
  )]
  Usage,
  /// The server cannot listen on its address, as when another process listens there.
  #[error("arena-server cannot listen on {address}: {source}")]
  Listen {
    /// The address.
    address: SocketAddr,
    /// The error of the system.
    source: io::Error,
  },
}

/// An event of a connection, which the hall hears.
enum Event {
  /// The client sent a message.
  Heard(Id, Bytes),
  /// The connection ended.
  Left(Id),
}

/// The hall and the outbox of each client.
struct Hub {
  hall: Hall,
  outboxes: BTreeMap<Id, mpsc::Sender<Vec<u8>>>,
}

/// What the command line of the server asks.
#[derive(Debug, PartialEq, Eq)]
struct Options {
  /// The address on which it listens.
  address: SocketAddr,
  /// Where its world places the packs.
  placing: Placing,
}

/// Runs the server with the arguments of its command line: it listens on 127.0.0.1 at [`PORT`],
/// or at the address that `--listen <address>` gives, and places a heal on each spot of the map,
/// or, as `--pickups air` and `--pickups doom` ask, heals or dooms in its air. It ends only when it
/// cannot start.
pub async fn run(arguments: &[OsString]) -> Result<Infallible, Error> {
  let Options { address, placing } = options(arguments)?;
  let listener =
    TcpListener::bind(address).await.map_err(|source| Error::Listen { address, source })?;
  println!("arena-server listens on ws://{address}");
  Ok(serve(listener, placing).await)
}

/// Serves the lobby and the rooms to each client that connects to `listener`, with packs that the
/// world of each room places as `placing` says. It never ends, as [`Infallible`] says: it serves
/// as long as its runtime runs.
pub async fn serve(listener: TcpListener, placing: Placing) -> Infallible {
  let (events, mut heard) = mpsc::channel(EVENTS);
  let mut hub = Hub { hall: Hall::new(placing), outboxes: BTreeMap::new() };
  let step = Duration::from_secs(1) / FPS;
  let mut due = Instant::now() + step;
  let mut accepting = true;
  loop {
    tokio::select! {
      accepted = listener.accept(), if accepting => {
        // A connection that fails before the server accepts it holds no player. The server accepts
        // again after its next step, so a fault that repeats, as a full table of files, does not
        // spin.
        accepting = accepted.map(|(stream, _)| hub.open(stream, &events)).is_ok();
      }
      Some(event) = heard.recv() => hub.hear(event),
      () = sleep_until(due) => {
        let owed = owed(due, step);
        due += step * owed;
        accepting = true;
        hub.tick(owed);
      }
    }
  }
}

/// The options of a command line of flags, each with its value. A flag that comes twice takes its
/// last value.
fn options(arguments: &[OsString]) -> Result<Options, Error> {
  let address = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
  let mut options = Options { address, placing: Placing::Spots };
  for pair in arguments.chunks(2) {
    let [flag, value] = pair else { return Err(Error::Usage) };
    match (flag.to_str(), value.to_str()) {
      (Some("--listen"), Some(value)) => {
        options.address = value.parse().ok().ok_or(Error::Usage)?;
      }
      (Some("--pickups"), Some("spots")) => options.placing = Placing::Spots,
      (Some("--pickups"), Some("air")) => options.placing = Placing::Air(PackKind::Heal),
      (Some("--pickups"), Some("doom")) => options.placing = Placing::Air(PackKind::Doom),
      _ => return Err(Error::Usage),
    }
  }
  Ok(options)
}

/// The steps that the timer owes when it wakes for the step `due`: that step, and each step that
/// passed since.
fn owed(due: Instant, step: Duration) -> u32 {
  let late = Instant::now().saturating_duration_since(due).as_nanos() / step.as_nanos();
  u32::try_from(late).unwrap_or(u32::MAX).saturating_add(1)
}

impl Hub {
  fn open(&mut self, stream: TcpStream, events: &mpsc::Sender<Event>) {
    let id = self.hall.open();
    let (outbox, letters) = mpsc::channel(OUTBOX);
    self.outboxes.insert(id, outbox);
    tokio::spawn(connect(stream, id, events.clone(), letters));
  }

  fn hear(&mut self, event: Event) {
    let done = match event {
      Event::Heard(id, bytes) => self.hall.hear(id, &bytes),
      Event::Left(id) => self.hall.close(id),
    };
    self.apply(done);
  }

  fn tick(&mut self, owed: u32) {
    let done = self.hall.tick(owed);
    self.apply(done);
  }

  #[expect(
    clippy::expect_used,
    reason = "the hall sends only to a link that it did not end, whose outbox stays until it ends"
  )]
  fn apply(&mut self, done: Vec<Do>) {
    for one in done {
      match one {
        Do::Send(id, bytes) => {
          let outbox = self.outboxes.get(&id).expect("the hall sends only to a link that it holds");
          // A full outbox misses this state, and a closed one belongs to a client that leaves.
          outbox.try_send(bytes).unwrap_or_default();
        }
        Do::End(id) => {
          self.outboxes.remove(&id);
        }
        Do::Say(line) => println!("{line}"),
      }
    }
  }
}

/// Plays the connection of the link `id`: the messages of the client go to the hall until the
/// client closes, fails or sends nothing for [`SILENCE`], and the letters of the hall and a ping
/// at each [`PULSE`] go to the client until the hall ends the link.
async fn connect(
  stream: TcpStream,
  id: Id,
  events: mpsc::Sender<Event>,
  letters: mpsc::Receiver<Vec<u8>>,
) {
  // A connection that is no WebSocket holds no player, and its link ends below.
  if let Ok(socket) = tokio_tungstenite::accept_async(stream).await {
    let (sink, mut messages) = socket.split();
    tokio::spawn(write(sink, letters));
    while let Ok(Some(Ok(message))) = timeout(SILENCE, messages.next()).await {
      // A pong, or a ping, only says that the connection lives, and the hall never hears it.
      if !matches!(message, Message::Ping(_) | Message::Pong(_)) {
        tell(&events, Event::Heard(id, message.into_data())).await;
      }
    }
  }
  tell(&events, Event::Left(id)).await;
}

/// Gives `event` to the hall.
async fn tell(events: &mpsc::Sender<Event>, event: Event) {
  // The send fails only when the server stopped, and then no hall is left to tell.
  events.send(event).await.unwrap_or_default();
}

/// Writes the letters of the hall to a client, and a ping at each [`PULSE`], until the hall ends
/// its link or the client fails.
async fn write(
  mut sink: SplitSink<WebSocketStream<TcpStream>, Message>,
  mut letters: mpsc::Receiver<Vec<u8>>,
) {
  let mut pulse = interval_at(Instant::now() + PULSE, PULSE);
  pulse.set_missed_tick_behavior(MissedTickBehavior::Delay);
  while let Some(message) = next(&mut letters, &mut pulse).await
    && sink.send(message).await.is_ok()
  {}
  // The close fails only when the client is gone already.
  sink.close().await.unwrap_or_default();
}

/// The next letter of the hall, or a ping at the next tick of `pulse`. It gives none once the hall
/// ends the link.
async fn next(letters: &mut mpsc::Receiver<Vec<u8>>, pulse: &mut Interval) -> Option<Message> {
  tokio::select! {
    letter = letters.recv() => letter.map(Message::binary),
    _ = pulse.tick() => Some(Message::Ping(Bytes::new())),
  }
}

#[cfg(test)]
mod tests;
