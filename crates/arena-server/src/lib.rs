//! The server of arena, the one authority of its game.
//!
//! It runs one game: one world of the shared simulation on the first map, which steps at [`FPS`]
//! steps a second, for each player that connects, and places packs on the spots of the map or in
//! its air. A client speaks to it with the messages of
//! `arena_protocol`, each in a binary message of a WebSocket. A client that sends a hello of the
//! version of the server gets a welcome and a fighter; a client that sends no message for 5 seconds
//! leaves. The server applies one step of intents of each player at each step of the world, and
//! sends each player the state of the world after each `STATE_EVERY` steps.
//!
//! [`FPS`]: arena_sim::clip::FPS

mod game;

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
use tokio::time::{Instant, sleep_until, timeout};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::{Bytes, Message};

use game::{Do, Game};

/// The time after which a client that sends no message leaves.
const SILENCE: Duration = Duration::from_secs(5);

/// The messages of the connections that wait for the game.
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

/// An event of a connection, which the game hears.
enum Event {
  /// The client sent a message.
  Heard(Id, Bytes),
  /// The connection ended.
  Left(Id),
}

/// The game and the outbox of each client.
struct Hub {
  game: Game,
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

/// Serves the game to each client that connects to `listener`, with packs that its world places as
/// `placing` says. It never ends, as [`Infallible`] says: it serves as long as its runtime runs.
pub async fn serve(listener: TcpListener, placing: Placing) -> Infallible {
  let (events, mut heard) = mpsc::channel(EVENTS);
  let mut hub = Hub { game: Game::new(placing), outboxes: BTreeMap::new() };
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
    let id = self.game.open();
    let (outbox, letters) = mpsc::channel(OUTBOX);
    self.outboxes.insert(id, outbox);
    tokio::spawn(connect(stream, id, events.clone(), letters));
  }

  fn hear(&mut self, event: Event) {
    let done = match event {
      Event::Heard(id, bytes) => self.game.hear(id, &bytes),
      Event::Left(id) => self.game.close(id),
    };
    self.apply(done);
  }

  fn tick(&mut self, owed: u32) {
    let done = self.game.tick(owed);
    self.apply(done);
  }

  #[expect(
    clippy::expect_used,
    reason = "the game sends only to a link that it did not end, whose outbox stays until it ends"
  )]
  fn apply(&mut self, done: Vec<Do>) {
    for one in done {
      match one {
        Do::Send(id, bytes) => {
          let outbox = self.outboxes.get(&id).expect("the game sends only to a link that it holds");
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

/// Plays the connection of the link `id`: the messages of the client go to the game until the
/// client closes, fails or stays silent for [`SILENCE`], and the letters of the game go to the
/// client until the game ends the link.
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
      tell(&events, Event::Heard(id, message.into_data())).await;
    }
  }
  tell(&events, Event::Left(id)).await;
}

/// Gives `event` to the game.
async fn tell(events: &mpsc::Sender<Event>, event: Event) {
  // The send fails only when the server stopped, and then no game is left to tell.
  events.send(event).await.unwrap_or_default();
}

/// Writes the letters of the game to a client until the game ends its link or the client fails.
async fn write(
  mut sink: SplitSink<WebSocketStream<TcpStream>, Message>,
  mut letters: mpsc::Receiver<Vec<u8>>,
) {
  while let Some(bytes) = letters.recv().await
    && sink.send(Message::binary(bytes)).await.is_ok()
  {}
  // The close fails only when the client is gone already.
  sink.close().await.unwrap_or_default();
}

#[cfg(test)]
mod tests;
