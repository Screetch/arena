use std::rc::Rc;

use std::cell::RefCell;

use arena_protocol::{
  Answer, Client, Hello, Lobby, Mode, Refusal, Room, RoomId, Server, VERSION, Welcome,
};
use arena_sim::moves::{Id, Intents, Key as Move};
use winit::keyboard::{Key, NamedKey};

use super::{Showing, Stage};
use crate::lobby::Cursor;
use crate::login::Fault;
use crate::online::fake::{Faults, Net, Script};
use crate::online::{Heard, Transport};

fn letter(text: &str) -> Key {
  Key::Character(text.into())
}

fn enter() -> Key {
  Key::Named(NamedKey::Enter)
}

fn welcome(answer: Answer) -> Heard {
  Heard::Message(Server::Welcome(Welcome { version: VERSION, answer }).encode())
}

type Shared<T> = Rc<RefCell<T>>;

fn entered() -> Heard {
  let (name, mode) = ("Quiet Harbor".to_owned(), Mode::DeathMatch);
  let room = Room { id: RoomId(1), name, creator: String::new(), mode, players: 1, limit: 16 };
  Heard::Message(Server::Entered(room).encode())
}

fn joined(name: &str) -> Heard {
  welcome(Answer::Joined { player: Id(1), name: name.to_owned() })
}

/// Says whether the window shows the sign-in screen.
fn signing<T: Transport>(stage: &Stage<T>) -> bool {
  matches!(stage.showing(), Showing::Login(_))
}

fn fault<T>(stage: &Stage<T>) -> Option<Fault> {
  stage.signing.then(|| stage.login.fault().cloned()).flatten()
}

/// The names of the hellos that the client sent.
fn hellos(script: &Script) -> Vec<String> {
  let named = |sent: &Client| match sent {
    Client::Hello(Hello { name, .. }) => Some(name.clone()),
    _ => None,
  };
  script.sent.iter().filter_map(named).collect()
}

#[test]
fn a_name_sent_with_enter_joins_and_the_play_shows_with_its_pointer_once_the_server_gives_it() {
  let net = Net::new(Faults::default());
  net.borrow_mut().lobby = true;
  let mut stage = Stage::new([1600, 1000], Net::end(&net), None);
  assert!(signing(&stage) && !stage.play().open());
  assert_eq!(stage.cursor(), Some(Cursor::Default));
  for key in ["H", "e", "l", "l", "o"].map(letter) {
    stage.key(&key, true, true);
    stage.key(&key, false, true);
  }
  assert!(!stage.play().open());
  stage.key(&enter(), true, true);
  assert!(stage.play().open() && signing(&stage));
  let mut shown = stage.frame(0.0);
  for step in 1..4 {
    net.borrow_mut().step();
    shown = stage.frame(f64::from(step) / 40.0);
  }
  assert!(!signing(&stage));
  assert_eq!((stage.play().title().as_str(), stage.play().name()), ("arena: lobby", Some("Hello")));
  stage.point([950.0, 79.0]);
  stage.button(true);
  stage.button(false);
  for step in 4..8 {
    net.borrow_mut().step();
    shown = stage.frame(f64::from(step) / 40.0);
  }
  assert_eq!(stage.play().title(), "arena: connected");
  assert_eq!(
    shown.names.iter().map(|named| (named.name.as_str(), named.size)).collect::<Vec<_>>(),
    [("Hello", 12.0)]
  );
  stage.key(&letter("+"), true, true);
  assert!((stage.play().view().scale() - 2f64.powf(0.25)).abs() < 1e-12);
  stage.point([400.0, 300.0]);
  assert!(stage.frame(0.1).pointer.is_some());
  stage.leave_window();
  assert_eq!(stage.frame(0.1).pointer, None);
}

#[test]
fn a_name_that_the_server_changed_waits_for_enter_and_a_key_that_changes_the_field_ends_the_link() {
  let script = Script::new();
  let mut stage = Stage::new([1600, 1000], Rc::clone(&script), Some("hello"));
  assert_eq!(script.borrow().opens, 1);
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined("Hello_1")]);
  stage.frame(0.0);
  let taken = |asked: &str, given: &str| {
    Some(Fault::Taken { asked: asked.to_owned(), given: given.to_owned() })
  };
  assert_eq!(fault(&stage), taken("hello", "Hello_1"));
  stage.frame(0.025);
  assert_eq!(fault(&stage), taken("hello", "Hello_1"));
  stage.key(&letter("2"), true, true);
  assert_eq!((script.borrow().closes, stage.play().open(), fault(&stage)), (1, false, None));
  stage.key(&enter(), true, true);
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined("Hello_3")]);
  stage.frame(0.05);
  assert_eq!(fault(&stage), taken("hello2", "Hello_3"));
  stage.key(&enter(), true, true);
  assert!(!signing(&stage));
  assert_eq!((script.borrow().opens, script.borrow().closes), (2, 1));
  assert_eq!(hellos(&script.borrow()), ["hello", "hello2"]);
}

#[test]
fn a_refusal_or_a_lost_server_shows_the_sign_in_screen_again_with_its_reason_and_the_name() {
  let script = Script::new();
  let mut stage = Stage::new([1600, 1000], Rc::clone(&script), Some("Hello"));
  script
    .borrow_mut()
    .heard
    .push_back(vec![Heard::Opened, welcome(Answer::Refused(Refusal::Version))]);
  stage.frame(0.0);
  let refused = "The server refused the player: it speaks another version of the protocol.";
  assert_eq!(fault(&stage), Some(Fault::Server(refused.to_owned())));
  stage.key(&enter(), true, true);
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined("Hello")]);
  stage.frame(0.025);
  assert!(!signing(&stage));
  script.borrow_mut().heard.push_back(vec![Heard::Closed("reset by the peer".to_owned())]);
  stage.frame(0.05);
  assert_eq!(fault(&stage), Some(Fault::Server("Reset by the peer.".to_owned())));
  assert!(matches!(stage.showing(), Showing::Login(login) if login.name() == "Hello"));
  assert_eq!(stage.cursor(), Some(Cursor::Default));
}

#[test]
fn the_pointer_sends_the_box_with_its_button_and_moves_the_play_once_the_player_plays() {
  let script = Script::new();
  let mut stage = Stage::new([700, 500], Rc::clone(&script), None);
  stage.key(&letter("H"), true, true);
  stage.key(&letter("H"), false, true);
  stage.key(&letter("i"), true, true);
  stage.wheel(true);
  stage.point([350.0, 283.6]);
  stage.button(true);
  assert_eq!(script.borrow().opens, 0);
  stage.button(false);
  assert_eq!(hellos(&script.borrow()), Vec::<String>::new());
  assert_eq!(script.borrow().opens, 1);
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined("Hi")]);
  stage.frame(0.0);
  assert!(matches!(stage.showing(), Showing::Lobby(..)));
  assert_eq!(stage.cursor(), Some(Cursor::Default));
  stage.point([112.5, 459.0]);
  assert_eq!(stage.cursor(), Some(Cursor::Text));
  for key in [letter("y"), enter()] {
    stage.key(&key, true, true);
    stage.key(&key, false, true);
  }
  stage.wheel(true);
  stage.point([425.0, 39.6]);
  assert_eq!(stage.cursor(), Some(Cursor::Hand));
  stage.button(true);
  stage.button(false);
  let sent = |script: &Shared<Script>| script.borrow().sent[1..].to_vec();
  assert_eq!(sent(&script), [Client::Chat("y".to_owned()), Client::QuickJoin]);
  script.borrow_mut().heard.push_back(vec![entered()]);
  stage.frame(0.0);
  assert_eq!((stage.cursor(), stage.play().playing()), (None, true));
  stage.resize([800, 500]);
  assert_eq!(stage.play().view().size(), [800, 500]);
  stage.key(&Key::Named(NamedKey::ArrowRight), true, true);
  stage.point([400.0, 250.0]);
  stage.button(true);
  stage.wheel(true);
  stage.frame(0.05);
  let last = script.borrow().sent.last().cloned();
  let Some(Client::Intents(steps)) = last else { panic!("{last:?}") };
  let intents = steps.intents[2];
  assert_eq!((intents.button, intents.slot, intents.keys[3]), (true, 2, true));
  stage.key(&Key::Named(NamedKey::Escape), true, true);
  stage.key(&Key::Named(NamedKey::Escape), false, true);
  assert_eq!(script.borrow().sent.last(), Some(&Client::Leave));
  let lobby = Heard::Message(Server::Lobby(Lobby::default()).encode());
  script.borrow_mut().heard.push_back(vec![lobby]);
  stage.frame(0.075);
  assert!(matches!(stage.showing(), Showing::Lobby(..)));
  stage.key(&Key::Named(NamedKey::ArrowRight), false, true);
  stage.button(false);
  stage.point([425.0, 39.6]);
  stage.button(true);
  stage.button(false);
  script.borrow_mut().heard.push_back(vec![entered()]);
  stage.frame(0.1);
  let last = script.borrow().sent.last().cloned();
  let Some(Client::Intents(steps)) = last else { panic!("{last:?}") };
  assert_eq!((steps.intents[2].button, steps.intents[2].keys[3]), (false, false));
}

/// The intents of the last step that the client sent, with its sequence.
fn intents(script: &Script) -> Option<(u32, Intents)> {
  match script.sent.last() {
    Some(Client::Intents(steps)) => Some((steps.sequence, steps.intents[2])),
    _ => None,
  }
}

/// A window that loses the focus or stops to show lets go each key and the button of the play,
/// and sends these intents at once, with no frame. That step counts as one that the time owes, and
/// the pointer of the game keeps its place.
#[test]
fn a_window_that_goes_away_lets_go_each_key_and_the_button_and_sends_it_at_once() {
  let script = Script::new();
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined("Hello"), entered()]);
  let mut stage = Stage::new([1600, 1000], Rc::clone(&script), Some("Hello"));
  stage.frame(-0.5 / 40.0);
  assert!(!signing(&stage));
  stage.point([800.0, 500.0]);
  stage.key(&Key::Named(NamedKey::ArrowRight), true, true);
  stage.key(&letter("w"), true, true);
  stage.button(true);
  stage.frame(1.0 / 40.0);
  let (sequence, held) = intents(&script.borrow()).expect("the client sent a step");
  let mut keys = [false; 5];
  (keys[Move::Right as usize], keys[Move::Up as usize]) = (true, true);
  assert_eq!((held.keys, held.button), (keys, true));
  stage.away();
  let released = Intents { keys: [false; 5], button: false, ..held };
  assert_eq!(intents(&script.borrow()), Some((sequence + 1, released)));
  let shown = stage.frame(2.0 / 40.0);
  assert_eq!(intents(&script.borrow()), Some((sequence + 1, released)));
  assert!(shown.pointer.is_some());
}
