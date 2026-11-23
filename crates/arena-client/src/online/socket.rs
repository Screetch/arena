//! The transport of the native client: a WebSocket of the system, with a thread of its own for each
//! connection, so that a frame never waits for the network.

use std::io;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::{Heard, Transport};

/// A WebSocket to the server at a URL, as `ws://127.0.0.1:7800`.
pub struct Socket {
  url: String,
  /// The messages to the server of the open connection.
  letters: UnboundedSender<Vec<u8>>,
  /// What the open connection gives.
  heard: Receiver<Heard>,
}

/// Why a connection ends.
#[derive(Debug, thiserror::Error)]
enum Ended {
  #[error("the connection gets no runtime: {0}")]
  Runtime(#[from] io::Error),
  #[error(transparent)]
  Socket(#[from] tungstenite::Error),
  #[error("the server ended the connection")]
  Closed,
}

impl Socket {
  /// The socket to the server at `url`. It opens no connection before [`Transport::open`].
  pub fn new(url: &str) -> Self {
    let (letters, _) = unbounded_channel();
    let (_, heard) = mpsc::channel();
    Self { url: url.to_owned(), letters, heard }
  }
}

impl Transport for Socket {
  fn open(&mut self) {
    let (letters, outbox) = unbounded_channel();
    let (tell, heard) = mpsc::channel();
    (self.letters, self.heard) = (letters, heard);
    let url = self.url.clone();
    thread::spawn(move || {
      if let Err(ended) = run(&url, outbox, &tell) {
        say(&tell, Heard::Closed(ended.to_string()));
      }
    });
  }

  fn close(&mut self) {
    // The connection ends when its letters drop, and no one reads its events then.
    *self = Self::new(&self.url);
  }

  fn send(&mut self, bytes: Vec<u8>) {
    // The send fails only when the connection ended, which its event Closed tells.
    self.letters.send(bytes).unwrap_or_default();
  }

  fn heard(&mut self) -> Vec<Heard> {
    self.heard.try_iter().collect()
  }
}

fn say(tell: &Sender<Heard>, heard: Heard) {
  // The send fails only when the client opened another connection or ended, and no one reads this
  // connection then.
  tell.send(heard).unwrap_or_default();
}

#[expect(
  clippy::disallowed_methods,
  reason = "the thread of a connection holds the runtime of its socket alone, and blocks on it apart \
            from the frames of the window"
)]
fn run(url: &str, outbox: UnboundedReceiver<Vec<u8>>, tell: &Sender<Heard>) -> Result<(), Ended> {
  let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
  runtime.map_err(Ended::from).and_then(|runtime| runtime.block_on(connect(url, outbox, tell)))
}

/// Plays one connection: the letters of the client go to the server, and the binary messages of
/// the server to the client. It ends well when the client drops its letters, as when it opens
/// another connection.
async fn connect(
  url: &str,
  mut outbox: UnboundedReceiver<Vec<u8>>,
  tell: &Sender<Heard>,
) -> Result<(), Ended> {
  let (socket, _) = connect_async(url).await?;
  say(tell, Heard::Opened);
  let (mut sink, mut stream) = socket.split();
  loop {
    let more = tokio::select! {
      letter = outbox.recv() => post(&mut sink, letter).await,
      message = stream.next() => give(message, tell),
    };
    if !more? {
      return Ok(());
    }
  }
}

/// Sends a letter of the client, or closes the connection when the client dropped its letters.
/// Says whether the connection goes on.
async fn post(
  sink: &mut SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>,
  letter: Option<Vec<u8>>,
) -> Result<bool, Ended> {
  match letter {
    Some(bytes) => sink.send(Message::binary(bytes)).await.map(|()| true).map_err(Ended::from),
    None => sink.close().await.map(|()| false).map_err(Ended::from),
  }
}

/// Gives a binary message of the server to the client. Says whether the connection goes on.
fn give(
  message: Option<Result<Message, tungstenite::Error>>,
  tell: &Sender<Heard>,
) -> Result<bool, Ended> {
  match message {
    Some(Ok(Message::Binary(bytes))) => {
      say(tell, Heard::Message(bytes.to_vec()));
      Ok(true)
    }
    Some(Ok(Message::Close(_))) | None => Err(Ended::Closed),
    Some(Err(fault)) => Err(fault.into()),
    // A ping gets its pong from the socket, and the protocol sends no text.
    Some(Ok(_)) => Ok(true),
  }
}

#[cfg(test)]
mod tests {
  use std::collections::{BTreeMap, BTreeSet};
  use std::thread;
  use std::time::{Duration, Instant};

  use arena_protocol::{Answer, Client, Hello, Refusal, Server, VERSION, Welcome};
  use arena_server::serve;
  use arena_sim::map::FIRST;
  use arena_sim::moves::Placing;
  use arena_sim::moves::{Id, World};
  use futures_util::{SinkExt, StreamExt};
  use tokio::net::TcpListener;
  use tokio::runtime::{Builder, Runtime};
  use tokio_tungstenite::accept_async;
  use tokio_tungstenite::tungstenite::{Bytes, Message};

  use super::Socket;
  use crate::online::{Heard, Session, Transport};

  /// The longest wait of a test for the network, which a loaded machine does not cross.
  const LIMIT: Duration = Duration::from_secs(60);

  /// A runtime whose thread serves a test until the test ends, and a listener on a free port of
  /// this machine with its URL.
  fn listening() -> (Runtime, TcpListener, String) {
    let runtime =
      Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("a runtime");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a free port binds");
    listener.set_nonblocking(true).expect("a listener of tokio does not block");
    let url = format!("ws://{}", listener.local_addr().expect("a bound port has an address"));
    let listener = {
      let _inside = runtime.enter();
      TcpListener::from_std(listener).expect("a listener of tokio")
    };
    (runtime, listener, url)
  }

  /// A server of arena, which serves until the test drops its runtime, and its URL.
  fn server() -> (Runtime, String) {
    let (runtime, listener, url) = listening();
    runtime.spawn(serve(listener, Placing::Spots));
    (runtime, url)
  }

  /// What `socket` gives until `done` holds of it, which a test polls as the frames of a window do.
  #[expect(
    clippy::disallowed_methods,
    reason = "the test polls the socket as the frames of a window do, with a pause between two"
  )]
  fn until(socket: &mut Socket, done: impl Fn(&[Heard]) -> bool) -> Vec<Heard> {
    let end = Instant::now() + LIMIT;
    let mut heard = Vec::new();
    while !done(&heard) {
      assert!(Instant::now() < end, "the socket gives no more in time: {heard:?}");
      heard.extend(socket.heard());
      thread::sleep(Duration::from_millis(5));
    }
    heard
  }

  fn closed(heard: &[Heard]) -> bool {
    matches!(heard.last(), Some(Heard::Closed(_)))
  }

  /// Opens a connection, which says hello as soon as it opens.
  fn open(socket: &mut Socket, role: u8) {
    socket.open();
    let name = "Player".to_owned();
    socket.send(Client::Hello(Hello { version: VERSION, role, name }).encode());
  }

  fn messages(heard: &[Heard]) -> Vec<Server> {
    let decoded = |heard: &Heard| {
      if let Heard::Message(bytes) = heard {
        Some(Server::decode(bytes).expect("a message of the server"))
      } else {
        None
      }
    };
    heard.iter().filter_map(decoded).collect()
  }

  /// The fighters of the last state that `heard` holds.
  fn fighters(heard: &[Heard]) -> Option<BTreeSet<Id>> {
    let world = |message: Server| {
      if let Server::State(state) = message {
        Some(World::from_state(FIRST, state.shared.world))
      } else {
        None
      }
    };
    let mut worlds: Vec<World<_>> = messages(heard).into_iter().filter_map(world).collect();
    let last = worlds.pop()?;
    Some(last.fighters().keys().copied().collect())
  }

  /// Opens a connection as the fighter `me`, and gives the fighters of the first state that `done`
  /// accepts.
  fn join(socket: &mut Socket, me: Id, done: impl Fn(&BTreeSet<Id>) -> bool) -> BTreeSet<Id> {
    open(socket, 1);
    let heard = until(socket, |heard| fighters(heard).is_some_and(|ids| done(&ids)));
    assert_eq!(heard[0], Heard::Opened);
    let welcome = &messages(&heard)[0];
    let joined = Answer::Joined { fighter: me, step: 0, name: "Player".to_owned() };
    assert!(
      matches!(welcome, Server::Welcome(Welcome { answer: Answer::Joined { fighter, .. }, .. }) if *fighter == me),
      "{welcome:?} is not {joined:?}"
    );
    fighters(&heard).expect("a state")
  }

  /// Lets `sessions` hear the server until `done` holds of them, as the frames of a window do.
  #[expect(
    clippy::disallowed_methods,
    reason = "the test polls the sessions as the frames of a window do, with a pause between two"
  )]
  fn heeded(sessions: &mut [Session<Socket>], done: impl Fn(&[Session<Socket>]) -> bool) {
    let end = Instant::now() + LIMIT;
    while !done(sessions) {
      assert!(Instant::now() < end, "the server gives no more in time");
      for session in sessions.iter_mut() {
        session.hear(1);
      }
      thread::sleep(Duration::from_millis(5));
    }
  }

  fn names(session: &Session<Socket>) -> BTreeMap<Id, String> {
    session.scene().map(|scene| scene.names.clone()).unwrap_or_default()
  }

  #[test]
  fn two_players_of_one_name_play_under_it_and_under_it_with_1_and_each_sees_the_other() {
    let (_server, url) = server();
    let mut sessions = [Session::new(Socket::new(&url)), Session::new(Socket::new(&url))];
    sessions[0].join("Hello");
    heeded(&mut sessions, |sessions| sessions[0].name().is_some());
    sessions[1].join("hello");
    heeded(&mut sessions, |sessions| sessions.iter().all(|session| names(session).len() == 2));
    let both = BTreeMap::from([(Id(1), "Hello".to_owned()), (Id(2), "Hello_1".to_owned())]);
    assert_eq!((names(&sessions[0]), names(&sessions[1])), (both.clone(), both));
    assert_eq!(sessions.each_ref().map(|session| session.name()), [Some("Hello"), Some("Hello_1")]);
  }

  #[test]
  fn a_socket_that_closes_ends_its_connection_and_its_fighter_leaves() {
    let (_server, url) = server();
    let mut socket = Socket::new(&url);
    assert_eq!(join(&mut socket, Id(1), |ids| !ids.is_empty()), BTreeSet::from([Id(1)]));
    socket.close();
    assert_eq!(socket.heard(), []);
    let mut other = Socket::new(&url);
    assert_eq!(join(&mut other, Id(2), |ids| !ids.contains(&Id(1))), BTreeSet::from([Id(2)]));
  }

  #[test]
  fn a_socket_plays_on_the_server_and_a_new_connection_ends_the_one_before() {
    let (_server, url) = server();
    let mut socket = Socket::new(&url);
    assert_eq!(join(&mut socket, Id(1), |ids| !ids.is_empty()), BTreeSet::from([Id(1)]));
    assert_eq!(join(&mut socket, Id(2), |ids| !ids.contains(&Id(1))), BTreeSet::from([Id(2)]));
  }

  #[test]
  fn the_server_that_refuses_a_player_ends_the_connection_and_the_socket_says_so() {
    let (_server, url) = server();
    let mut socket = Socket::new(&url);
    open(&mut socket, 9);
    let refused =
      Server::Welcome(Welcome { version: VERSION, answer: Answer::Refused(Refusal::Role) });
    let ended = Heard::Closed("the server ended the connection".to_owned());
    assert_eq!(
      until(&mut socket, closed),
      [Heard::Opened, Heard::Message(refused.encode()), ended]
    );
  }

  #[test]
  fn a_socket_with_no_server_says_why_it_cannot_connect() {
    let (runtime, listener, url) = listening();
    drop((listener, runtime));
    let mut socket = Socket::new(&url);
    socket.open();
    let heard = until(&mut socket, closed);
    assert!(matches!(&heard[..], [Heard::Closed(why)] if !why.is_empty()), "{heard:?}");
  }

  /// A server that sends a ping, a text and a binary message, then drops the connection with no
  /// close.
  #[test]
  fn a_socket_gives_the_binary_messages_alone_and_says_why_the_connection_broke() {
    let (runtime, listener, url) = listening();
    runtime.spawn(async move {
      let (stream, _) = listener.accept().await.expect("the client connects");
      let mut socket = accept_async(stream).await.expect("a WebSocket");
      let sent =
        [Message::Ping(Bytes::new()), Message::text("words"), Message::binary(vec![1, 2, 3])];
      for message in sent {
        socket.send(message).await.expect("the client reads");
      }
      // The server reads the pong, so that no byte of the client waits when it drops the
      // connection, which would reset it.
      let pong = socket.next().await.and_then(Result::ok);
      assert_eq!(pong, Some(Message::Pong(Bytes::new())));
    });
    let mut socket = Socket::new(&url);
    socket.open();
    let broke = Heard::Closed(
      "WebSocket protocol error: Connection reset without closing handshake".to_owned(),
    );
    assert_eq!(until(&mut socket, closed), [Heard::Opened, Heard::Message(vec![1, 2, 3]), broke]);
  }
}
