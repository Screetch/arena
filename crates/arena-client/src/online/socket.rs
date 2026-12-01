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

  use arena_protocol::{
    Answer, Change, Client, Hello, MapId, Refusal, RoomId, Server, Settings, VERSION, Welcome,
  };
  use arena_server::serve;
  use arena_sim::clip::Clip;
  use arena_sim::map::FIRST;
  use arena_sim::moves::{Id, Intents, Key, PackKind, Placing, START, World};
  use futures_util::{SinkExt, StreamExt};
  use tokio::net::TcpListener;
  use tokio::runtime::{Builder, Runtime};
  use tokio_tungstenite::accept_async;
  use tokio_tungstenite::tungstenite::{Bytes, Message};

  use super::Socket;
  use crate::creation::Creation;
  use crate::font::Font;
  use crate::lobby::{Asked, Lobby};
  use crate::menu::{Menu, Options, Picked, Roster};
  use crate::online::{Heard, Seen, Session, Transport};
  use crate::picture::Mark;
  use crate::stage::Choice;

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

  /// A server of arena whose world places packs as `placing` says, which serves until the test
  /// drops its runtime, and its URL.
  fn server(placing: Placing) -> (Runtime, String) {
    let (runtime, listener, url) = listening();
    runtime.spawn(serve(listener, placing));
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

  /// Opens a connection, which says hello as soon as it opens, then asks a quick join.
  fn open(socket: &mut Socket) {
    socket.open();
    let name = "Player".to_owned();
    socket.send(Client::Hello(Hello { version: VERSION, name }).encode());
    socket.send(Client::QuickJoin.encode());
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

  /// The players of the last state that `heard` holds: its fighters and its spectators.
  fn players(heard: &[Heard]) -> Option<BTreeSet<Id>> {
    let world = |message: Server| {
      if let Server::State(state) = message {
        Some(World::from_state(FIRST, state.shared.world))
      } else {
        None
      }
    };
    let mut worlds: Vec<World<_>> = messages(heard).into_iter().filter_map(world).collect();
    let last = worlds.pop()?;
    Some(last.fighters().keys().chain(last.spectators().keys()).copied().collect())
  }

  /// Opens a connection as the player `me`, and gives the players of the first state that `done`
  /// accepts.
  fn join(socket: &mut Socket, me: Id, done: impl Fn(&BTreeSet<Id>) -> bool) -> BTreeSet<Id> {
    open(socket);
    let heard = until(socket, |heard| players(heard).is_some_and(|ids| done(&ids)));
    assert_eq!(heard[0], Heard::Opened);
    let welcome = &messages(&heard)[0];
    let joined = Answer::Joined { player: me, name: "Player".to_owned() };
    assert!(
      matches!(welcome, Server::Welcome(Welcome { answer: Answer::Joined { player, .. }, .. }) if *player == me),
      "{welcome:?} is not {joined:?}"
    );
    players(&heard).expect("a state")
  }

  /// The feet of the fighter of the player of `session` at the shown step, while he has one.
  fn feet(session: &Session<Socket>) -> Option<[f64; 2]> {
    let fighter = seen(session).and_then(|(me, seen)| seen.timeline.state().fighters().get(&me));
    fighter.map(|fighter| [fighter.x, fighter.y])
  }

  /// Steps the player of `sessions[at]` with `asking`, which asks a role, until his fighter stands
  /// at the shown step, and takes him back to the lobby and into the room 1 again, to ask again,
  /// until it enters at the x `x`, when it is given, which is the x of a spawn. The other session
  /// hears the server meanwhile. Gives the feet of the fighter. A spawn comes from the chance of
  /// the world, so a test puts a fighter where another stands this way.
  fn seated(
    sessions: &mut [Session<Socket>; 2],
    at: usize,
    asking: Intents,
    x: Option<f64>,
  ) -> [f64; 2] {
    let end = Instant::now() + LIMIT;
    loop {
      assert!(Instant::now() < end, "the fighter enters at its place in time");
      if let Some([x_at, y]) = feet(&sessions[at]) {
        if x.is_none_or(|x| (x_at - x).abs() < 0.5) {
          return [x_at, y];
        }
        sessions[at].back();
        heeded(sessions, |sessions| sessions[at].lobby().is_some());
        sessions[at].ask(Asked::Join(RoomId(1)));
        heeded(sessions, |sessions| sessions[at].playing());
      }
      for session in sessions.iter_mut() {
        session.hear();
      }
      wait(&mut sessions[at], end);
      paced(&mut sessions[at], |session| session.step(asking));
    }
  }

  /// The point at which a fighter whose feet stand at `[x, y]` aims to strike a fighter that stands
  /// where it stands: 100 units to its right and 109 over its feet.
  fn aimed([x, y]: [f64; 2]) -> [f64; 2] {
    [x + 100.0, y - 109.0]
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
        session.hear();
      }
      thread::sleep(Duration::from_millis(5));
    }
  }

  /// Lets `session` hear the next thing that its connection gives, when it comes, or at `end`. A
  /// loop that steps a session waits so for the server, one message at a time, and not for a pause
  /// of a fixed time: a loaded machine makes a pause much longer than a step of the server, and the
  /// session then steps more slowly than the server and shows several of its steps at once.
  fn wait(session: &mut Session<Socket>, end: Instant) {
    let left = end.saturating_duration_since(Instant::now());
    let heard = session.transport.heard.recv_timeout(left);
    // A timeout, or a connection that ended, gives nothing, and the loop then fails at its bound.
    heard.map(|heard| session.heed(heard)).unwrap_or_default();
  }

  fn names(session: &Session<Socket>) -> BTreeMap<Id, String> {
    session.scene().map(|scene| scene.names.clone()).unwrap_or_default()
  }

  #[test]
  fn two_players_of_one_name_play_under_it_and_under_it_with_1_and_each_sees_the_other() {
    let (_server, url) = server(Placing::Spots);
    let mut sessions = [Session::new(Socket::new(&url)), Session::new(Socket::new(&url))];
    sessions[0].join("Hello", true);
    heeded(&mut sessions, |sessions| sessions[0].name().is_some());
    sessions[1].join("hello", true);
    heeded(&mut sessions, |sessions| sessions.iter().all(|session| names(session).len() == 2));
    let both = BTreeMap::from([(Id(1), "Hello".to_owned()), (Id(2), "Hello_1".to_owned())]);
    assert_eq!((names(&sessions[0]), names(&sessions[1])), (both.clone(), both));
    assert_eq!(sessions.each_ref().map(|session| session.name()), [Some("Hello"), Some("Hello_1")]);
  }

  /// Says whether the lobby that `session` shows holds the text `wanted`.
  fn shows(session: &Session<Socket>, wanted: &str) -> bool {
    fn holds(marks: &[Mark], wanted: &str) -> bool {
      marks.iter().any(|mark| match mark {
        Mark::Text(line) => line.text == wanted,
        Mark::Clipped { marks, .. } | Mark::Faded { marks, .. } => holds(marks, wanted),
        _ => false,
      })
    }
    let width = |text: &str, _: Font, _: f64| f64::from(u16::try_from(text.len()).unwrap_or(0));
    session.lobby().is_some_and(|hall| {
      Lobby::default().parts(hall, width).iter().any(|part| holds(&part.marks, wanted))
    })
  }

  /// Presses and lets go the button of the pointer at the point `at` of the lobby of `session`, and
  /// gives what the click chooses.
  fn click(session: &Session<Socket>, at: [f64; 2]) -> Option<Choice> {
    let mut lobby = Lobby::default();
    let hall = session.lobby().expect("the lobby shows");
    lobby.press(hall, at);
    lobby.release(hall, at)
  }

  /// The create of the screen that creates a room, on which the player chooses a limit of 16
  /// players and clicks START.
  fn created() -> Option<Choice> {
    let mut creation = Creation::default();
    let mut chosen = None;
    for at in [[200.0, 115.0], [200.0, 256.0], [428.95, 28.0]] {
      creation.press(at);
      chosen = creation.release(at);
    }
    chosen
  }

  #[test]
  fn two_players_talk_and_one_creates_a_room_of_16_on_its_screen_that_the_other_sees_enters_and_leaves()
   {
    let (_server, url) = server(Placing::Spots);
    let mut sessions = [Session::new(Socket::new(&url)), Session::new(Socket::new(&url))];
    sessions[0].join("Ann", false);
    heeded(&mut sessions, |sessions| shows(&sessions[0], "Ann"));
    sessions[1].join("Bob", false);
    heeded(&mut sessions, |sessions| shows(&sessions[0], "Bob") && shows(&sessions[1], "Ann"));
    sessions[1].ask(Asked::Say("hi all".to_owned()));
    heeded(&mut sessions, |sessions| sessions.iter().all(|session| shows(session, "Bob: hi all")));
    assert_eq!(click(&sessions[0], [601.95, 28.5]), Some(Choice::Create));
    let settings = Settings { limit: 16, ..Settings::new("Come and join my room !".to_owned()) };
    assert_eq!(created(), Some(Choice::Ask(Asked::Create(settings.clone()))));
    sessions[0].ask(Asked::Create(settings));
    heeded(&mut sessions, |sessions| {
      sessions[0].playing() && shows(&sessions[1], "1/16") && shows(&sessions[1], "Grey map")
    });
    assert_eq!(click(&sessions[1], [300.0, 96.0]), Some(Choice::Ask(Asked::Join(RoomId(1)))));
    sessions[1].ask(Asked::Join(RoomId(1)));
    heeded(&mut sessions, |sessions| sessions[1].playing());
    sessions[1].back();
    heeded(&mut sessions, |sessions| shows(&sessions[1], "1/16"));
    assert!(sessions[0].playing() && shows(&sessions[1], "Bob: hi all"));
  }

  /// What a click at the point `at` of the menu of `session` picks.
  fn picked(menu: &mut Menu, session: &Session<Socket>, at: [f64; 2]) -> Option<Picked> {
    let (me, players) = session.roster().expect("the player is in a room");
    let mode = session.mode().expect("the player is in a room");
    let roster = Roster { me, players, role: 1, mode };
    menu.press(at, roster);
    menu.release(at, roster, &mut Options::default())
  }

  /// The creator of a room chooses the row of the second player on the menu and kicks him, who
  /// stands in the lobby again with the line of the kick, then asks a role, and once her fighter
  /// stands, changes the map on the menu, and
  /// the room ends its round, whose line of the change his log shows, with each fighter at its
  /// full life and with no kill, since nobody fought.
  #[test]
  fn the_creator_kicks_a_player_and_changes_the_map_through_the_menu() {
    let (_server, url) = server(Placing::Spots);
    let mut sessions = [Session::new(Socket::new(&url)), Session::new(Socket::new(&url))];
    sessions[0].join("Ann", true);
    heeded(&mut sessions, |sessions| sessions[0].playing());
    sessions[1].join("Bob", true);
    let two = |session: &Session<Socket>| session.roster().is_some_and(|(_, all)| all.len() == 2);
    heeded(&mut sessions, |sessions| two(&sessions[0]));
    let mut menu = Menu::default();
    assert_eq!(picked(&mut menu, &sessions[0], [300.0, 120.0]), None);
    let bob = sessions[0].roster().map(|(_, all)| all[1].id).expect("Bob plays in the room");
    assert_eq!(picked(&mut menu, &sessions[0], [600.0, 95.0]), Some(Picked::Kick(bob)));
    sessions[0].kick(bob);
    let told = |session: &Session<Socket>| {
      session
        .lobby()
        .is_some_and(|hall| hall.lines().any(|(line, _)| line.starts_with("You were kicked from ")))
    };
    heeded(&mut sessions, |sessions| told(&sessions[1]));
    heeded(&mut sessions, |sessions| sessions[0].roster().is_some_and(|(_, all)| all.len() == 1));
    seated(&mut sessions, 0, intents(1, 1, &[], false, [0.0; 2]), None);
    let change = Change::Map(MapId(0));
    assert_eq!(picked(&mut menu, &sessions[0], [600.0, 205.0]), Some(Picked::Change(change)));
    sessions[0].change(change);
    let changed = |session: &Session<Socket>| {
      session
        .scene()
        .is_some_and(|scene| scene.feed.lines().iter().any(|line| line.verb == "changed the map"))
    };
    let end = Instant::now() + LIMIT;
    let ann = &mut sessions[0];
    while !changed(ann) {
      assert!(Instant::now() < end, "the log shows the change of the map in time");
      wait(ann, end);
      ann.step(intents(1, 1, &[], false, [0.0; 2]));
    }
    assert!(ann.playing() && ann.refusal().is_none());
    let scene = ann.scene().expect("the room shows its world");
    let fighters: Vec<_> =
      scene.fighters.values().map(|fighter| (fighter.life, fighter.kills)).collect();
    let fresh: Vec<_> = scene.fighters.values().map(|fighter| (fighter.most(), 0)).collect();
    assert_eq!((fighters.is_empty(), fighters), (false, fresh));
  }

  /// Gives `session` to `step` while fewer than 3 steps of its intents wait for the server, as of
  /// its last state, as the frames of a window do. The load of the machine decides how many steps
  /// a poll plays, so that choice stands in the condition of the loop and in no branch of a test:
  /// the coverage of each run measures the same regions, whatever its timing.
  fn paced(session: &mut Session<Socket>, mut step: impl FnMut(&mut Session<Socket>)) {
    while session.room().is_some_and(|(_, playing)| playing.pending.len() < 3) {
      step(session);
    }
  }

  /// A line of the log as a player sees it: its names, its verb and its colour.
  type Logged = (String, &'static str, Option<String>, [u8; 3]);

  const MINE: [u8; 3] = [0xfb, 0xf0, 0x9d];
  const HURT: [u8; 3] = [0xff, 0x81, 0x81];
  const OTHER: [u8; 3] = [0xcc; 3];

  /// The lines of the log that `session` shows, and the name of the message of a kill, if any.
  fn log(session: &Session<Socket>) -> (Vec<Logged>, Option<String>) {
    let scene = session.scene().expect("each session shows the game");
    let line = |line: &crate::feed::Logged| {
      (line.subject.clone().unwrap_or_default(), line.verb, line.object.clone(), line.colour)
    };
    let said = scene.feed.said().map(|said| said.name.clone());
    (scene.feed.lines().iter().map(line).collect(), said)
  }

  fn logged(subject: &str, verb: &'static str, object: Option<&str>, colour: [u8; 3]) -> Logged {
    (subject.to_owned(), verb, object.map(str::to_owned), colour)
  }

  /// The intents of a player of `role`, with the weapon `slot`, who holds `keys` and the button as
  /// `button` says, and aims at `aim`.
  fn intents(role: u8, slot: u8, keys: &[Key], button: bool, aim: [f64; 2]) -> Intents {
    let mut held = [false; 5];
    for &key in keys {
      held[key as usize] = true;
    }
    Intents { keys: held, aim, button, slot, role }
  }

  /// Two players join under the names of `players`, as spectators, and `seat` puts their fighters
  /// in the room, and gives the point that a fighter aims at. Each session then hears the next
  /// message of the server, and sends the steps of intents that `intents` gives for it, with that
  /// point, while fewer than 3 steps wait for the server, as the frames of a window do, until each
  /// player sees a line in his log.
  fn play_until_logged(
    placing: Placing,
    players: [&str; 2],
    seat: impl FnOnce(&mut [Session<Socket>; 2]) -> [f64; 2],
    mut intents: impl FnMut(usize, &Session<Socket>, [f64; 2]) -> Intents,
  ) -> [(Vec<Logged>, Option<String>); 2] {
    let (_server, url) = server(placing);
    let mut sessions = [Session::new(Socket::new(&url)), Session::new(Socket::new(&url))];
    sessions[0].join(players[0], true);
    sessions[1].join(players[1], true);
    heeded(&mut sessions, |sessions| sessions.iter().all(|session| names(session).len() == 2));
    let aim = seat(&mut sessions);
    let end = Instant::now() + LIMIT;
    while sessions.iter().any(|session| log(session).0.is_empty()) {
      assert!(Instant::now() < end, "each player sees a line of the log in time");
      for (at, session) in sessions.iter_mut().enumerate() {
        wait(session, end);
        paced(session, |session| {
          let wanted = intents(at, session, aim);
          session.step(wanted);
        });
      }
    }
    sessions.each_ref().map(log)
  }

  /// One player runs from the first spawn, at x 200, under the doom of the air at x 1894, stops,
  /// and jumps until he takes it: each player sees its line with his name, in the colour that it
  /// has for him.
  #[test]
  fn a_doom_that_one_player_takes_logs_its_line_on_each_client() {
    let aim = [900.0, 1500.0];
    let (mut steps, mut stopped) = (0_u32, None);
    // The first check of the packs, at the step 40, draws the points of the dooms from the chance
    // of the world, so the runner asks his role after it, and the dooms stand where they stand
    // with no fighter.
    let first = |sessions: &mut [Session<Socket>; 2]| {
      heeded(sessions, |sessions| latest(&sessions[0]).is_some_and(|step| step > 44));
      seated(sessions, 0, intents(1, 1, &[], false, aim), Some(arena_sim::moves::SPAWNS[0][0]))
    };
    let logs = play_until_logged(
      Placing::Air(PackKind::Doom),
      ["Runner", "Watcher"],
      first,
      |at, session, _| {
        if at == 1 {
          return intents(1, 1, &[], false, aim);
        }
        let x = session.me().map_or(0.0, |me| me.x);
        if stopped.is_none() && x >= 1830.0 {
          stopped = Some(steps);
        }
        let jump = stopped.is_some_and(|at| steps >= at + 15 && (steps - at - 15) % 60 < 3);
        steps += 1;
        let keys: &[Key] = if stopped.is_none() {
          &[Key::Right]
        } else if jump {
          &[Key::Up]
        } else {
          &[]
        };
        intents(1, 1, keys, false, aim)
      },
    );
    let line = |colour| (vec![logged("Runner", "may R.I.P", None, colour)], None);
    assert_eq!(logs, [line(HURT), line(OTHER)]);
  }

  /// One player of the role 3 strikes the other with his lightning, from the point where both
  /// stand: both see the line of the kill, each in its colour, and the killer sees the name of the
  /// fighter that he killed.
  #[test]
  fn a_kill_logs_its_line_on_each_client_and_tells_the_killer_whom_he_killed() {
    let logs =
      play_until_logged(Placing::Spots, ["Killer", "Target"], side_by_side, |at, _, aim| {
        if at == 0 { intents(3, 2, &[], true, aim) } else { intents(1, 1, &[], false, aim) }
      });
    let line = |colour| logged("Killer", "killed", Some("Target"), colour);
    assert_eq!(logs[0].1.as_deref(), Some("Target"));
    assert_eq!(
      (logs[0].0[0].clone(), logs[1].0[0].clone(), logs[1].1.clone()),
      (line(MINE), line(HURT), None)
    );
  }

  /// One player of the role 3 holds his special and flies up out of the top of the world: each
  /// player sees its line with his name, in the colour that it has for him.
  #[test]
  fn a_leave_of_the_world_logs_its_line_on_each_client() {
    let up = [START[0], -2000.0];
    let logs = play_until_logged(
      Placing::Spots,
      ["Flyer", "Watcher"],
      |_| up,
      |at, _, up| {
        if at == 0 {
          intents(3, 1, &[Key::Special], false, up)
        } else {
          intents(1, 1, &[], false, up)
        }
      },
    );
    let line = |colour| (vec![logged("Flyer", "flew too near the sun", None, colour)], None);
    assert_eq!(logs, [line(HURT), line(OTHER)]);
  }

  #[test]
  fn a_socket_that_closes_ends_its_connection_and_its_fighter_leaves() {
    let (_server, url) = server(Placing::Spots);
    let mut socket = Socket::new(&url);
    assert_eq!(join(&mut socket, Id(1), |ids| !ids.is_empty()), BTreeSet::from([Id(1)]));
    socket.close();
    assert_eq!(socket.heard(), []);
    let mut other = Socket::new(&url);
    assert_eq!(join(&mut other, Id(2), |ids| !ids.contains(&Id(1))), BTreeSet::from([Id(2)]));
  }

  #[test]
  fn a_socket_plays_on_the_server_and_a_new_connection_ends_the_one_before() {
    let (_server, url) = server(Placing::Spots);
    let mut socket = Socket::new(&url);
    assert_eq!(join(&mut socket, Id(1), |ids| !ids.is_empty()), BTreeSet::from([Id(1)]));
    assert_eq!(join(&mut socket, Id(2), |ids| !ids.contains(&Id(1))), BTreeSet::from([Id(2)]));
  }

  #[test]
  fn the_server_that_refuses_a_player_ends_the_connection_and_the_socket_says_so() {
    let (_server, url) = server(Placing::Spots);
    let mut socket = Socket::new(&url);
    socket.open();
    let name = "Player_1".to_owned();
    socket.send(Client::Hello(Hello { version: VERSION, name }).encode());
    let misnamed = Refusal::Name(arena_protocol::Misnamed::Character);
    let refused = Server::Welcome(Welcome { version: VERSION, answer: Answer::Refused(misnamed) });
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

  /// The fighter of the role 3 of `sessions[0]`, and the fighter of the role 1 of `sessions[1]`
  /// where it stands, and the point at which the first aims to strike the second.
  fn side_by_side(sessions: &mut [Session<Socket>; 2]) -> [f64; 2] {
    let shooter = seated(sessions, 0, intents(3, 1, &[], false, [0.0; 2]), None);
    seated(sessions, 1, intents(1, 1, &[], false, [0.0; 2]), Some(shooter[0]));
    aimed(shooter)
  }

  /// The opacity of the veil that `session` shows.
  fn veil(session: &Session<Socket>) -> f64 {
    session.scene().map_or(0.0, |scene| scene.veil)
  }

  /// The fighter of `session` and what it shows, from its first state.
  fn seen(session: &Session<Socket>) -> Option<(Id, &Seen)> {
    session.room().and_then(|(me, playing)| playing.seen.as_ref().map(|seen| (me, seen)))
  }

  /// The life of each fighter but the fighter of `session` in the world that it predicts, from its
  /// first state.
  fn lives(session: &Session<Socket>) -> Vec<u32> {
    seen(session).map_or_else(Vec::new, |(me, seen)| {
      let others = seen.predicted.fighters().iter().filter(|&(&id, _)| id != me);
      others.map(|(_, fighter)| fighter.life).collect()
    })
  }

  /// The frame of the counter of the hits of the shots of the fighter of `session`, while it shows.
  fn counter(session: &Session<Socket>) -> Option<u16> {
    session.scene().and_then(|scene| scene.hit).map(Clip::frame)
  }

  /// The step of the last state that `session` took, from its first state.
  fn latest(session: &Session<Socket>) -> Option<u64> {
    seen(session).map(|(_, seen)| seen.timeline.latest())
  }

  /// Says whether `session` shows the counter of the hits of the shots of its fighter.
  fn struck(session: &Session<Socket>) -> bool {
    session.scene().is_some_and(|scene| scene.hit.is_some())
  }

  /// One player fires lightnings at the other, who stands still, until the veil of the target
  /// shows, then stops for 40 steps: the veil of the target starts at its first frame, and the
  /// shooter sees no veil. "HIT!" starts from its first frame for the shooter only at a step at
  /// which the world that his client predicts strikes the target, or with a state of the server,
  /// which brings each hit that a late step of intents kept out of the steps that the client
  /// predicted, and the target never sees it. Each session hears the next message of the server,
  /// then sends steps of intents while fewer than 3 wait for the server, as the frames of a window
  /// do, so the load of the machine decides which steps the server plays before their intents
  /// come, and the steps of the hits.
  #[test]
  #[expect(clippy::float_cmp, reason = "an opacity of the veil is a whole number of 256ths")]
  fn a_hit_shows_the_veil_to_the_player_that_it_wounds_and_hit_to_its_shooter_alone() {
    let (_server, url) = server(Placing::Spots);
    let mut sessions = [Session::new(Socket::new(&url)), Session::new(Socket::new(&url))];
    sessions[0].join("Shooter", true);
    sessions[1].join("Target", true);
    heeded(&mut sessions, |sessions| sessions.iter().all(|session| names(session).len() == 2));
    let aim = side_by_side(&mut sessions);
    let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3 };
    let still = Intents { button: false, slot: 1, role: 1, ..firing };
    let end = Instant::now() + LIMIT;
    let (mut first, mut after, mut plays) = (None, 0, 0);
    while after < 40 {
      assert!(Instant::now() < end, "the hit comes in time");
      let (shown, taken) = (counter(&sessions[0]), latest(&sessions[0]));
      for session in &mut sessions {
        wait(session, end);
      }
      let heard = counter(&sessions[0]) == Some(1);
      let came = latest(&sessions[0]) > taken;
      // An array of the three facts, in place of `||`, so that the coverage of each run, whose
      // timing decides each fact, measures the same regions.
      assert!(
        [!heard, shown == Some(1), came].contains(&true),
        "HIT! starts between two steps only with a state of the server"
      );
      paced(&mut sessions[0], |shooter| {
        let before = lives(shooter);
        shooter.step(if first.is_none() { firing } else { Intents { button: false, ..firing } });
        let fell = lives(shooter).iter().zip(&before).any(|(after, before)| after < before);
        let played = counter(shooter) == Some(2);
        assert!(
          [!played, fell, heard].contains(&true),
          "the shooter sees HIT! at a step only when his prediction strikes or a state brings a hit"
        );
        plays += u32::from(played);
        after += u32::from(first.is_some());
      });
      paced(&mut sessions[1], |target| {
        target.step(still);
        first = first.or(Some(veil(target)).filter(|&opacity| opacity > 0.0));
      });
      assert_eq!(veil(&sessions[0]), 0.0, "the shooter sees no veil");
      assert!(!struck(&sessions[1]), "the target sees no hit");
    }
    assert!(plays > 0, "the shooter sees HIT!");
    assert_eq!(first, Some(230.0 / 256.0));
  }
}
