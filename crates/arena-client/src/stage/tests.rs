use std::rc::Rc;

use std::cell::RefCell;
use std::collections::BTreeMap;

use arena_protocol::{
  Answer, Change, Channel, Client, Declined, Hello, Lobby, MapId, Member, Mode, Refusal, Room,
  RoomId, Said, Server, Settings, Shared as Sent, Talk, VERSION, Welcome,
};
use arena_sim::map::FIRST;
use arena_sim::moves::{Id, Intents, Key as Move, Seeded, Team, World};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

use super::{Showing, Stage};
use crate::font::Font;
use crate::lobby::Cursor;
use crate::login::Fault;
use crate::online::fake::{End, Faults, Net, Script};
use crate::online::{Heard, Transport};
use crate::picture::Mark;
use crate::play::Shown;
use crate::scores::Scores;

/// A key as the window gives it: its place on the keyboard, and the key that the layout gives
/// there.
type Pressed = (PhysicalKey, Key);

fn letter(place: KeyCode, text: &str) -> Pressed {
  (PhysicalKey::Code(place), Key::Character(text.into()))
}

fn named(place: KeyCode, key: NamedKey) -> Pressed {
  (PhysicalKey::Code(place), Key::Named(key))
}

fn enter() -> Pressed {
  named(KeyCode::Enter, NamedKey::Enter)
}

/// Holds or lets go `key` on `stage`, with no modifier.
fn give<T: Transport>(stage: &mut Stage<T>, (place, key): &Pressed, pressed: bool) {
  stage.key(*place, key, pressed, ModifiersState::empty());
}

fn welcome(answer: Answer) -> Heard {
  Heard::Message(Server::Welcome(Welcome { version: VERSION, answer }).encode())
}

type Shared<T> = Rc<RefCell<T>>;

fn entered() -> Heard {
  let settings = Settings::new("Quiet Harbor".to_owned());
  let room = Room { id: RoomId(1), settings, creator: String::new(), players: 1 };
  Heard::Message(Server::Entered(room).encode())
}

fn joined() -> Heard {
  welcome(Answer::Joined { player: Id(1) })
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
  for key in [
    letter(KeyCode::KeyH, "H"),
    letter(KeyCode::KeyE, "e"),
    letter(KeyCode::KeyL, "l"),
    letter(KeyCode::KeyL, "l"),
    letter(KeyCode::KeyO, "o"),
  ] {
    give(&mut stage, &key, true);
    give(&mut stage, &key, false);
  }
  assert!(!stage.play().open());
  give(&mut stage, &enter(), true);
  assert!(stage.play().open() && signing(&stage));
  let mut shown = stage.frame(0.0);
  for step in 1..4 {
    net.borrow_mut().step();
    shown = stage.frame(f64::from(step) / 40.0);
  }
  assert!(!signing(&stage));
  assert_eq!((stage.play().title().as_str(), stage.play().connected()), ("arena: lobby", true));
  stage.point([950.0, 79.0]);
  stage.button(true);
  stage.button(false);
  for step in 4..8 {
    net.borrow_mut().step();
    shown = stage.frame(f64::from(step) / 40.0);
  }
  assert!(matches!(stage.showing(), Showing::Menu(..)) && shown.names.is_empty());
  press(&mut stage, &letter(KeyCode::Digit1, "1"));
  assert!(matches!(stage.showing(), Showing::Play));
  for step in 8..20 {
    net.borrow_mut().step();
    shown = stage.frame(f64::from(step) / 40.0);
  }
  assert_eq!(stage.play().title(), "arena: connected");
  assert_eq!(
    shown.names.iter().map(|named| (named.name.as_str(), named.size)).collect::<Vec<_>>(),
    [("Hello", 12.0)]
  );
  give(&mut stage, &letter(KeyCode::Equal, "+"), true);
  assert!((stage.play().view().scale() - 2f64.powf(0.25)).abs() < 1e-12);
  stage.point([400.0, 300.0]);
  assert!(stage.frame(0.1).pointer.is_some());
  stage.leave_window();
  assert_eq!(stage.frame(0.1).pointer, None);
}

#[test]
fn a_name_that_a_player_holds_shows_its_refusal_until_the_player_sends_another_name() {
  let script = Script::new();
  let mut stage = Stage::new([1600, 1000], Rc::clone(&script), Some("hello"));
  assert_eq!(script.borrow().opens, 1);
  let taken = welcome(Answer::Refused(Refusal::Taken));
  script.borrow_mut().heard.push_back(vec![Heard::Opened, taken]);
  stage.frame(0.0);
  let held = "The server refused the player: a player of the server holds the name hello.";
  assert_eq!(fault(&stage), Some(Fault::Server(held.to_owned())));
  stage.frame(0.025);
  assert_eq!(fault(&stage), Some(Fault::Server(held.to_owned())));
  give(&mut stage, &letter(KeyCode::KeyA, "a"), true);
  assert_eq!(fault(&stage), None);
  give(&mut stage, &enter(), true);
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined()]);
  stage.frame(0.05);
  assert!(!signing(&stage));
  assert_eq!(script.borrow().opens, 2);
  assert_eq!(hellos(&script.borrow()), ["hello", "helloa"]);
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
  give(&mut stage, &enter(), true);
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined()]);
  stage.frame(0.025);
  assert!(!signing(&stage));
  script.borrow_mut().heard.push_back(vec![Heard::Closed("reset by the peer".to_owned())]);
  stage.frame(0.05);
  assert_eq!(fault(&stage), Some(Fault::Server("Reset by the peer.".to_owned())));
  assert!(matches!(stage.showing(), Showing::Login(login) if login.name() == "Hello"));
  assert_eq!(stage.cursor(), Some(Cursor::Default));
}

/// The button of the sign-in form takes a click where it shows on a window of each size, and the
/// gap between the field and the button takes none.
#[test]
fn the_button_of_the_form_takes_a_click_where_it_shows_on_each_size_of_the_window() {
  for (size, inside, above) in
    [([700, 500], [350.0, 340.0], [350.0, 328.5]), ([1400, 2000], [700.0, 1180.0], [700.0, 1157.0])]
  {
    let script = Script::new();
    let mut stage = Stage::new(size, Rc::clone(&script), None);
    give(&mut stage, &letter(KeyCode::KeyH, "H"), true);
    stage.point(above);
    stage.button(true);
    stage.button(false);
    assert_eq!(script.borrow().opens, 0, "{size:?}");
    stage.point(inside);
    stage.button(true);
    stage.button(false);
    assert_eq!(script.borrow().opens, 1, "{size:?}");
  }
}

#[test]
fn the_pointer_sends_the_box_with_its_button_and_moves_the_play_once_the_player_plays() {
  let script = Script::new();
  let mut stage = Stage::new([700, 500], Rc::clone(&script), None);
  give(&mut stage, &letter(KeyCode::KeyH, "H"), true);
  give(&mut stage, &letter(KeyCode::KeyH, "H"), false);
  give(&mut stage, &letter(KeyCode::KeyI, "i"), true);
  stage.wheel(true);
  stage.point([350.0, 340.0]);
  stage.button(true);
  assert_eq!(script.borrow().opens, 0);
  stage.button(false);
  assert_eq!(hellos(&script.borrow()), Vec::<String>::new());
  assert_eq!(script.borrow().opens, 1);
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined()]);
  stage.frame(0.0);
  assert!(matches!(stage.showing(), Showing::Lobby(..)));
  assert_eq!(stage.cursor(), Some(Cursor::Default));
  stage.point([112.5, 459.0]);
  assert_eq!(stage.cursor(), Some(Cursor::Text));
  for key in [letter(KeyCode::KeyY, "y"), enter()] {
    give(&mut stage, &key, true);
    give(&mut stage, &key, false);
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
  continued(&mut stage);
  assert_eq!((stage.cursor(), stage.play().playing()), (None, true));
  stage.resize([800, 500]);
  assert_eq!(stage.play().view().size(), [800, 500]);
  give(&mut stage, &named(KeyCode::ArrowRight, NamedKey::ArrowRight), true);
  stage.point([400.0, 250.0]);
  stage.button(true);
  stage.wheel(true);
  stage.frame(0.05);
  let last = script.borrow().sent.last().cloned();
  let Some(Client::Intents(steps)) = last else { panic!("{last:?}") };
  let intents = steps.intents[2];
  assert_eq!((intents.button, intents.slot, intents.keys[3]), (true, 2, true));
  left_by_the_menu(&mut stage, &script, [639.35, 39.1]);
  let lobby = Heard::Message(Server::Lobby(Lobby::default()).encode());
  script.borrow_mut().heard.push_back(vec![lobby]);
  stage.frame(0.075);
  assert!(matches!(stage.showing(), Showing::Lobby(..)));
  give(&mut stage, &named(KeyCode::ArrowRight, NamedKey::ArrowRight), false);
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

/// Escape in the room opens the menu and sends at once the intents with each key and the button
/// let go, and Exit on the menu, at the pixel `exit` of the window, sends the leave.
fn left_by_the_menu<T: Transport>(stage: &mut Stage<T>, script: &Shared<Script>, exit: [f64; 2]) {
  give(stage, &named(KeyCode::Escape, NamedKey::Escape), true);
  give(stage, &named(KeyCode::Escape, NamedKey::Escape), false);
  assert!(matches!(stage.showing(), Showing::Menu(..)));
  let last = script.borrow().sent.last().cloned();
  let Some(Client::Intents(steps)) = last else { panic!("{last:?}") };
  assert_eq!((steps.intents[2].button, steps.intents[2].keys), (false, [false; 5]));
  stage.point(exit);
  assert_eq!(stage.cursor(), Some(Cursor::Hand));
  stage.button(true);
  stage.button(false);
  assert_eq!(script.borrow().sent.last(), Some(&Client::Leave));
}

/// The menu that opens at the entry of a room shows, and Escape closes it.
fn continued<T: Transport>(stage: &mut Stage<T>) {
  assert!(matches!(stage.showing(), Showing::Menu(..)));
  press(stage, &named(KeyCode::Escape, NamedKey::Escape));
  assert!(matches!(stage.showing(), Showing::Play));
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
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined(), entered()]);
  let mut stage = Stage::new([1600, 1000], Rc::clone(&script), Some("Hello"));
  stage.frame(-0.5 / 40.0);
  assert!(!signing(&stage));
  continued(&mut stage);
  stage.point([800.0, 500.0]);
  give(&mut stage, &named(KeyCode::ArrowRight, NamedKey::ArrowRight), true);
  give(&mut stage, &letter(KeyCode::KeyW, "w"), true);
  stage.button(true);
  stage.frame(2.0 / 40.0);
  let (sequence, held) = intents(&script.borrow()).expect("the client sent a step");
  let mut keys = [false; 5];
  (keys[Move::Right as usize], keys[Move::Up as usize]) = (true, true);
  assert_eq!((held.keys, held.button), (keys, true));
  stage.away();
  let released = Intents { keys: [false; 5], button: false, ..held };
  assert_eq!(intents(&script.borrow()), Some((sequence + 1, released)));
  let shown = stage.frame(3.0 / 40.0);
  assert_eq!(intents(&script.borrow()), Some((sequence + 1, released)));
  assert!(shown.pointer.is_some());
}

/// The pixel of a window of 700 by 500 pixels over the point `[x, y]` of the stage.
fn on_stage([x, y]: [f64; 2]) -> [f64; 2] {
  [17.5 + 0.95 * x, 12.5 + 0.95 * y]
}

fn click<T: Transport>(stage: &mut Stage<T>, at: [f64; 2]) {
  stage.point(on_stage(at));
  stage.button(true);
  stage.button(false);
}

fn press<T: Transport>(stage: &mut Stage<T>, key: &Pressed) {
  give(stage, key, true);
  give(stage, key, false);
}

/// Says whether `mark` is a text of `words`, or holds one in the marks that it clips.
fn holds(mark: &Mark, words: &str) -> bool {
  match mark {
    Mark::Text(line) => line.text == words,
    Mark::Clipped { marks, .. } | Mark::Faded { marks, .. } => {
      marks.iter().any(|mark| holds(mark, words))
    }
    _ => false,
  }
}

/// Says whether the screen that creates a room shows a text of `words`.
fn creation_shows<T: Transport>(stage: &Stage<T>, words: &str) -> bool {
  let width = |text: &str, _: Font, _: f64| f64::from(u16::try_from(text.len()).unwrap_or(0));
  let Showing::Creation(creation, hall) = stage.showing() else { return false };
  let mut marks = creation.parts(hall, 1.0, width).into_iter().flat_map(|part| part.marks);
  marks.any(|mark| holds(&mark, words))
}

/// The list of the lobby with one room, whose name is `name`.
fn listed(name: &str) -> Heard {
  let settings = Settings::new(name.to_owned());
  let room = Room { id: RoomId(2), settings, creator: "Bob".to_owned(), players: 1 };
  Heard::Message(Server::Lobby(Lobby { rooms: vec![room], players: Vec::new() }).encode())
}

/// Gives the screen that creates a room the name Duel in place of its name, and a limit of 16
/// players, a limit of 40 kills and no packs from its lists, with the keys and the pointer, and
/// the settings that it chose.
fn chosen<T: Transport>(stage: &mut Stage<T>) -> Settings {
  stage.point(on_stage([140.0, 75.0]));
  assert_eq!(stage.cursor(), Some(Cursor::Text));
  let erased = std::iter::repeat_n(named(KeyCode::Backspace, NamedKey::Backspace), 23);
  for key in erased.chain([
    letter(KeyCode::KeyD, "D"),
    letter(KeyCode::KeyU, "u"),
    letter(KeyCode::KeyE, "e"),
    letter(KeyCode::KeyL, "l"),
  ]) {
    press(stage, &key);
  }
  let players = [[200.0, 115.0], [200.0, 256.0]];
  for at in
    players.into_iter().chain([[200.0, 151.0], [200.0, 212.0], [200.0, 187.0], [200.0, 228.0]])
  {
    click(stage, at);
  }
  Settings { limit: 16, kills: 40, packs: false, ..Settings::new("Duel".to_owned()) }
}

/// "Create a new room" opens the screen and sends nothing, Escape and Cancel show the lobby again
/// with its chat and send nothing, the preview shows the first room of each new list of the
/// server, START sends the create of the name, the limit, the kills and the packs that the player
/// chose, a refusal shows on the screen, and the room that the server gives starts the game.
#[test]
fn the_screen_that_creates_a_room_sends_only_its_create_and_the_room_starts_the_game() {
  let script = Script::new();
  let mut stage = Stage::new([700, 500], Rc::clone(&script), None);
  for key in [letter(KeyCode::KeyH, "H"), letter(KeyCode::KeyI, "i"), enter()] {
    press(&mut stage, &key);
  }
  let said = Said { name: "Bob".to_owned(), line: "hello".to_owned() };
  let chat = Heard::Message(Server::Chat(vec![said]).encode());
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined(), chat]);
  stage.frame(0.0);
  let sent = |script: &Shared<Script>| script.borrow().sent.len();
  let creating = |stage: &Stage<Shared<Script>>| matches!(stage.showing(), Showing::Creation(..));
  let lobby = |stage: &Stage<Shared<Script>>| matches!(stage.showing(), Showing::Lobby(_, hall) if hall.lines().map(|(line, _)| line).eq(["Bob: hello".to_owned()]));
  assert_eq!((sent(&script), stage.title().as_str()), (1, "arena: lobby"));
  for back in [
    |stage: &mut Stage<_>| press(stage, &named(KeyCode::Escape, NamedKey::Escape)),
    |stage: &mut Stage<_>| click(stage, [601.95, 28.0]),
  ] {
    click(&mut stage, [601.95, 28.0]);
    stage.frame(0.025);
    assert!(creating(&stage));
    assert_eq!(
      (stage.title().as_str(), stage.cursor()),
      ("arena: create a room", Some(Cursor::Hand))
    );
    back(&mut stage);
    assert!(lobby(&stage) && sent(&script) == 1);
  }
  click(&mut stage, [601.95, 28.0]);
  for (time, shown, gone) in [(0.03, "Night Fort", "Red Lake"), (0.04, "Red Lake", "Night Fort")] {
    script.borrow_mut().heard.push_back(vec![listed(shown)]);
    stage.frame(time);
    assert!(creation_shows(&stage, shown) && !creation_shows(&stage, gone));
  }
  let created = Client::Create(chosen(&mut stage));
  click(&mut stage, [428.95, 28.0]);
  assert_eq!(script.borrow().sent[1..], *std::slice::from_ref(&created));
  let full = Heard::Message(Server::Declined(Declined::Full).encode());
  script.borrow_mut().heard.push_back(vec![full.clone()]);
  stage.frame(0.05);
  assert!(creation_shows(&stage, "The room is full."));
  press(&mut stage, &enter());
  click(&mut stage, [601.95, 28.0]);
  script.borrow_mut().heard.push_back(vec![full]);
  stage.frame(0.075);
  assert!(lobby(&stage) && !creation_shows(&stage, "The room is full."));
  click(&mut stage, [601.95, 28.0]);
  press(&mut stage, &enter());
  let again = Client::Create(Settings::new("Come and join my room !".to_owned()));
  assert_eq!(script.borrow().sent[1..], [created.clone(), created, again]);
  script.borrow_mut().heard.push_back(vec![entered()]);
  stage.frame(0.1);
  continued(&mut stage);
  assert_eq!(stage.title(), "arena: connected");
  press(&mut stage, &named(KeyCode::Escape, NamedKey::Escape));
  assert!(matches!(stage.showing(), Showing::Menu(..)));
  click(&mut stage, [601.95, 28.0]);
  let back = Heard::Message(Server::Lobby(Lobby::default()).encode());
  script.borrow_mut().heard.push_back(vec![back]);
  stage.frame(0.125);
  assert!(matches!(stage.showing(), Showing::Lobby(..)));
}

/// Says whether the menu shows a text of `words`.
fn menu_shows<T: Transport>(stage: &Stage<T>, words: &str) -> bool {
  let width = |text: &str, _: Font, _: f64| f64::from(u16::try_from(text.len()).unwrap_or(0));
  let Showing::Menu(menu, roster, options) = stage.showing() else { return false };
  let mut marks = menu.parts(roster, options, 1.0, width).into_iter().flat_map(|part| part.marks);
  marks.any(|mark| holds(&mark, words))
}

/// The messages that the client sent but its intents, from the `from`th.
fn ruled(script: &Shared<Script>, from: usize) -> Vec<Client> {
  let sent = script.borrow().sent[from..].to_vec();
  sent.into_iter().filter(|sent| !matches!(sent, Client::Intents(_))).collect()
}

/// The creator kicks the player of the chosen row from the menu, which stays open, and its rows
/// follow the roster that the server sends next. A refusal shows its reason in the note, and one
/// that comes while the menu is closed shows nowhere. Change map, Change mode and Change limit each
/// send their change: Change mode keeps the menu open, and the two others close it. A guest sends
/// nothing from the room panel.
#[test]
fn the_room_panel_of_the_menu_sends_the_kick_and_the_changes_of_the_creator_alone() {
  let script = Script::new();
  let mut stage = Stage::new([700, 500], Rc::clone(&script), None);
  for key in [letter(KeyCode::KeyH, "H"), letter(KeyCode::KeyI, "i"), enter()] {
    press(&mut stage, &key);
  }
  let member = |id: u32, name: &str| Member { id: Id(id), name: name.to_owned() };
  let roster = |members| Heard::Message(Server::Roster(members).encode());
  let declined = |why| Heard::Message(Server::Declined(why).encode());
  let host = roster(vec![member(1, "Hi"), member(2, "Bob")]);
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined()]);
  stage.frame(0.0);
  click(&mut stage, [428.95, 28.0]);
  script.borrow_mut().heard.push_back(vec![entered(), host]);
  stage.frame(0.0);
  continued(&mut stage);
  let escape = named(KeyCode::Escape, NamedKey::Escape);
  press(&mut stage, &escape);
  let from = script.borrow().sent.len();
  click(&mut stage, [300.0, 120.0]);
  click(&mut stage, [600.0, 95.0]);
  assert_eq!(ruled(&script, from), [Client::Kick(Id(2))]);
  assert!(menu_shows(&stage, "Bob"));
  script.borrow_mut().heard.push_back(vec![roster(vec![member(1, "Hi")])]);
  stage.frame(0.025);
  assert!(matches!(stage.showing(), Showing::Menu(..)) && !menu_shows(&stage, "Bob"));
  script.borrow_mut().heard.push_back(vec![declined(Declined::Absent)]);
  stage.frame(0.05);
  assert!(menu_shows(&stage, "The player is not in the room."));
  let from = script.borrow().sent.len();
  click(&mut stage, [600.0, 205.0]);
  assert!(matches!(stage.showing(), Showing::Play));
  script.borrow_mut().heard.push_back(vec![declined(Declined::Map)]);
  stage.frame(0.075);
  press(&mut stage, &escape);
  assert!(!menu_shows(&stage, "The game holds no such map."));
  click(&mut stage, [600.0, 240.0]);
  assert!(matches!(stage.showing(), Showing::Menu(..)));
  click(&mut stage, [400.0, 275.0]);
  click(&mut stage, [400.0, 336.0]);
  click(&mut stage, [600.0, 275.0]);
  assert!(matches!(stage.showing(), Showing::Play));
  let changes = [Change::Map(MapId(0)), Change::Mode(Mode::DeathMatch), Change::Kills(40)];
  assert_eq!(ruled(&script, from), changes.map(Client::Change));
  script.borrow_mut().heard.push_back(vec![roster(vec![member(2, "Bob"), member(1, "Hi")])]);
  stage.frame(0.1);
  press(&mut stage, &escape);
  let from = script.borrow().sent.len();
  for at in [[300.0, 120.0], [600.0, 95.0], [600.0, 205.0], [600.0, 240.0], [600.0, 275.0]] {
    click(&mut stage, at);
  }
  assert_eq!(ruled(&script, from), []);
  assert!(menu_shows(&stage, "You're not the host"));
}

/// Escape in a room opens the menu and sends at once the intents with each key and the button let
/// go. While it shows, a key of the game moves nothing and the wheel takes no weapon, a guest who
/// clicks the part of the room sees the note, and the part turns live once the server makes him
/// the creator. Escape and CONTINUE close the menu, the button of the sound sets the options of
/// the session, and Exit sends the leave.
#[test]
fn escape_opens_the_menu_which_keeps_the_keys_from_the_play_until_escape_continue_or_exit() {
  let script = Script::new();
  let mut stage = Stage::new([700, 500], Rc::clone(&script), None);
  for key in [letter(KeyCode::KeyH, "H"), letter(KeyCode::KeyI, "i"), enter()] {
    press(&mut stage, &key);
  }
  let member = |id: u32, name: &str| Member { id: Id(id), name: name.to_owned() };
  let roster = |members| Heard::Message(Server::Roster(members).encode());
  let guest = roster(vec![member(2, "Bob"), member(1, "Hi")]);
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined()]);
  stage.frame(0.0);
  click(&mut stage, [428.95, 28.0]);
  script.borrow_mut().heard.push_back(vec![entered(), guest]);
  stage.frame(0.0);
  continued(&mut stage);
  let escape = named(KeyCode::Escape, NamedKey::Escape);
  let right = named(KeyCode::ArrowRight, NamedKey::ArrowRight);
  give(&mut stage, &right, true);
  stage.point(on_stage([350.0, 400.0]));
  stage.button(true);
  stage.frame(0.05);
  let held = intents(&script.borrow()).map(|(_, intents)| (intents.keys[3], intents.button));
  assert_eq!(held, Some((true, true)));
  give(&mut stage, &escape, true);
  let (sequence, away) = intents(&script.borrow()).expect("the menu sends the intents at once");
  assert_eq!((away.keys, away.button), ([false; 5], false));
  give(&mut stage, &escape, false);
  give(&mut stage, &right, false);
  stage.button(false);
  assert!(menu_shows(&stage, "Room settings: for its creator alone"));
  assert_eq!(stage.cursor(), Some(Cursor::Default));
  give(&mut stage, &letter(KeyCode::KeyD, "d"), true);
  give(&mut stage, &named(KeyCode::Space, NamedKey::Space), true);
  stage.wheel(true);
  stage.frame(0.1);
  let (later, still) = intents(&script.borrow()).expect("the play goes on under the menu");
  assert!(later > sequence);
  assert_eq!((still.keys, still.button, still.slot), ([false; 5], false, away.slot));
  give(&mut stage, &letter(KeyCode::KeyD, "d"), false);
  give(&mut stage, &named(KeyCode::Space, NamedKey::Space), false);
  stage.point(on_stage([600.0, 205.0]));
  assert_eq!(stage.cursor(), Some(Cursor::Hand));
  click(&mut stage, [600.0, 205.0]);
  assert!(menu_shows(&stage, "You're not the host"));
  script.borrow_mut().heard.push_back(vec![roster(vec![member(1, "Hi")])]);
  stage.frame(0.125);
  assert!(menu_shows(&stage, "Room settings:") && menu_shows(&stage, "Hi  (you)"));
  click(&mut stage, [35.0, 255.0]);
  assert_eq!(stage.options().volume, 0);
  press(&mut stage, &escape);
  assert!(matches!(stage.showing(), Showing::Play));
  assert_eq!(stage.cursor(), None);
  press(&mut stage, &escape);
  click(&mut stage, [400.0, 25.0]);
  assert!(matches!(stage.showing(), Showing::Play));
  press(&mut stage, &escape);
  let sent = script.borrow().sent.len();
  click(&mut stage, [600.0, 25.0]);
  assert_eq!(script.borrow().sent[sent..], [Client::Leave]);
  assert!(matches!(stage.showing(), Showing::Play));
  assert_eq!(stage.options().volume, 0);
}

/// The wheel of the pointer under the menu takes no weapon and changes no zoom of the view: the
/// intents that the play goes on to send keep the weapon, and the wheel takes the next weapon again
/// once the menu is closed.
#[test]
fn a_wheel_under_the_menu_takes_no_weapon_and_changes_no_zoom() {
  let script = Script::new();
  let mut stage = Stage::new([700, 500], Rc::clone(&script), None);
  for key in [letter(KeyCode::KeyH, "H"), letter(KeyCode::KeyI, "i"), enter()] {
    press(&mut stage, &key);
  }
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined()]);
  stage.frame(0.0);
  click(&mut stage, [428.95, 28.0]);
  script.borrow_mut().heard.push_back(vec![entered()]);
  stage.frame(0.0);
  continued(&mut stage);
  let escape = named(KeyCode::Escape, NamedKey::Escape);
  press(&mut stage, &escape);
  assert!(matches!(stage.showing(), Showing::Menu(..)));
  let scale = stage.play().view().scale().to_bits();
  let (sequence, away) = intents(&script.borrow()).expect("the menu sends the intents at once");
  for down in [true, false, true] {
    stage.wheel(down);
  }
  stage.frame(0.1);
  let (later, still) = intents(&script.borrow()).expect("the play goes on under the menu");
  assert!(later > sequence);
  assert_eq!((still.slot, away.slot), (1, 1));
  assert_eq!(stage.play().view().scale().to_bits(), scale);
  press(&mut stage, &escape);
  assert!(matches!(stage.showing(), Showing::Play));
  stage.wheel(true);
  stage.frame(0.15);
  let (_, taken) = intents(&script.borrow()).expect("the play sends its intents");
  assert_eq!(taken.slot, 2);
  assert_eq!(stage.play().view().scale().to_bits(), scale);
}

/// The role that the menu shows as chosen, or 0 while the menu does not show.
fn class<T: Transport>(stage: &Stage<T>) -> u8 {
  match stage.showing() {
    Showing::Menu(_, roster, _) => roster.role,
    _ => 0,
  }
}

/// A choice of a role on the menu: a click on its card or a press of its key.
type Pick = fn(&mut Stage<Shared<Script>>);

/// C in a room sends no role. On the menu, a click on the card of a role, or its key of the row or
/// of the numpad by its place, closes the menu, as CONTINUE does, and the next step sends that
/// role with the weapon that the player asked, also the role that he asked already, and no key
/// that he held before the menu opened. The key 0 sends nothing, and the menu stays open, while a
/// click on the card of the spectator closes the menu and sends the role 0.
#[test]
fn a_card_or_its_key_on_the_menu_sends_its_role_and_closes_the_menu_and_c_sends_none() {
  let script = Script::new();
  let mut stage = Stage::new([700, 500], Rc::clone(&script), None);
  for key in [letter(KeyCode::KeyH, "H"), letter(KeyCode::KeyI, "i"), enter()] {
    press(&mut stage, &key);
  }
  let me = Member { id: Id(1), name: "Hi".to_owned() };
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined()]);
  stage.frame(0.0);
  click(&mut stage, [428.95, 28.0]);
  script
    .borrow_mut()
    .heard
    .push_back(vec![entered(), Heard::Message(Server::Roster(vec![me]).encode())]);
  stage.frame(0.0);
  continued(&mut stage);
  press(&mut stage, &letter(KeyCode::KeyC, "c"));
  let (escape, up) = (named(KeyCode::Escape, NamedKey::Escape), letter(KeyCode::KeyW, "z"));
  // Each frame comes half a step after a step that the time owes, so that it owes one step
  // whatever the rounding of its time, past the step that the menu played at the entry.
  let mut now = 0.0375;
  let mut step = |stage: &mut Stage<_>| {
    now += 0.025;
    stage.frame(now);
    intents(&script.borrow()).map(|(_, intents)| (intents.role, intents.slot, intents.keys))
  };
  let picks: [(Pick, u8); 12] = [
    (|stage| click(stage, [106.0, 112.0]), 1),
    (|stage| click(stage, [160.0, 112.0]), 2),
    (|stage| click(stage, [214.0, 112.0]), 3),
    (|stage| press(stage, &letter(KeyCode::Digit1, "&")), 1),
    (|stage| press(stage, &letter(KeyCode::Numpad1, "1")), 1),
    (|stage| press(stage, &letter(KeyCode::Digit2, "\u{e9}")), 2),
    (|stage| press(stage, &letter(KeyCode::Numpad2, "2")), 2),
    (|stage| press(stage, &letter(KeyCode::Digit3, "\"")), 3),
    (|stage| press(stage, &letter(KeyCode::Numpad3, "3")), 3),
    (|stage| press(stage, &letter(KeyCode::Digit0, "\u{e0}")), 0),
    (|stage| click(stage, [52.0, 112.0]), 0),
    (|stage| press(stage, &letter(KeyCode::Numpad0, "0")), 0),
  ];
  let mut played = 0;
  for (pick, role) in picks {
    give(&mut stage, &up, true);
    press(&mut stage, &letter(KeyCode::Digit3, "3"));
    press(&mut stage, &escape);
    assert!(matches!(stage.showing(), Showing::Menu(..)), "role {role}");
    pick(&mut stage);
    assert!(matches!(stage.showing(), Showing::Play), "role {role}");
    // The menu played a step at Escape, which the next frame owes, so that frame plays none.
    let sent = [step(&mut stage), step(&mut stage)];
    assert_eq!(sent, [Some((played, 3, [false; 5])), Some((role, 3, [false; 5]))], "role {role}");
    give(&mut stage, &up, false);
    played = role;
  }
}

/// The chosen card of the menu shows the role that the player asked last: the spectator on the
/// menu that opens at the entry, then the role that a card or its key asked, once the menu opens
/// again, while his fighter keeps the role that it plays until its next rise, and the spectator
/// once its card asked it. C asks nothing. The figure of each card has played the steps that its
/// card was chosen or under the pointer since the menu opened.
#[test]
fn the_chosen_card_shows_the_role_that_the_player_asked_last() {
  let net = Net::new(Faults::default());
  net.borrow_mut().lobby = true;
  let mut stage = Stage::new([700, 500], Net::end(&net), None);
  for key in [letter(KeyCode::KeyH, "H"), letter(KeyCode::KeyI, "i"), enter()] {
    press(&mut stage, &key);
  }
  let escape = named(KeyCode::Escape, NamedKey::Escape);
  // The first frame owes half a step, so that each later frame owes one step whatever the
  // rounding of its time.
  stage.frame(-0.0125);
  let mut now = 0.0;
  let mut step = |stage: &mut Stage<End>| {
    now += 0.025;
    stage.frame(now);
    net.borrow_mut().step();
    class(stage)
  };
  let hall = (1..20).find(|_| {
    step(&mut stage);
    stage.play().lobby().is_some()
  });
  assert!(hall.is_some());
  click(&mut stage, [428.95, 28.0]);
  let entered = (1..20).find(|_| {
    step(&mut stage);
    stage.play().playing()
  });
  assert!(entered.is_some());
  assert_eq!(class(&stage), 0);
  click(&mut stage, [106.0, 112.0]);
  for _ in 0..4 {
    step(&mut stage);
  }
  let role = |net: &Shared<Net>| net.borrow_mut().world().fighters()[&Id(1)].role;
  assert_eq!(role(&net), 1);
  press(&mut stage, &letter(KeyCode::KeyC, "c"));
  press(&mut stage, &escape);
  assert_eq!(class(&stage), 1);
  press(&mut stage, &letter(KeyCode::Numpad3, "3"));
  for _ in 0..4 {
    step(&mut stage);
  }
  assert_eq!(role(&net), 1);
  press(&mut stage, &escape);
  assert_eq!([class(&stage), step(&mut stage), step(&mut stage)], [3, 3, 3]);
  let Showing::Menu(menu, roster, _) = stage.showing() else { panic!("the menu shows") };
  assert_eq!(menu.figures(roster.role).map(|figure| figure.steps), [0, 0, 1]);
  click(&mut stage, [52.0, 112.0]);
  for _ in 0..4 {
    step(&mut stage);
  }
  press(&mut stage, &escape);
  assert_eq!((class(&stage), role(&net)), (0, 1));
}

/// The menu hides the button and the board of the scores, and takes Tab: once it closes, the board
/// shows only while the pointer stands over the button.
#[test]
fn the_menu_hides_the_scores_and_takes_tab() {
  let net = Net::new(Faults::default());
  let mut stage = Stage::new([2880, 1800], Net::end(&net), Some("Player"));
  let mut now = 0.0;
  let mut opened = |stage: &mut Stage<End>| {
    now += 0.025;
    let scores = stage.frame(now).scores;
    net.borrow_mut().step();
    scores.map(|scores| matches!(scores, Scores::Open(_)))
  };
  for _ in 0..5 {
    opened(&mut stage);
  }
  continued(&mut stage);
  let escape = named(KeyCode::Escape, NamedKey::Escape);
  let tab = named(KeyCode::Tab, NamedKey::Tab);
  stage.point([400.0, 400.0]);
  let mut seen = vec![opened(&mut stage)];
  give(&mut stage, &escape, true);
  give(&mut stage, &escape, false);
  seen.push(opened(&mut stage));
  give(&mut stage, &tab, true);
  seen.push(opened(&mut stage));
  give(&mut stage, &escape, true);
  give(&mut stage, &escape, false);
  seen.push(opened(&mut stage));
  give(&mut stage, &tab, false);
  stage.point([40.0, 40.0]);
  seen.push(opened(&mut stage));
  give(&mut stage, &escape, true);
  seen.push(opened(&mut stage));
  assert_eq!(seen, [Some(false), None, None, Some(false), Some(true), None]);
}

/// A player who enters a room enters it as a spectator, and the menu opens at once on the cards of
/// the classes, with the card of the spectator chosen. Escape closes it, and he stays a spectator,
/// with the pointer of the system over the view and no pointer of the game.
#[test]
fn a_player_enters_a_room_as_a_spectator_on_the_menu() {
  let net = Net::new(Faults::default());
  let mut stage = Stage::new([700, 500], Net::end(&net), Some("Hi"));
  let mut now = 0.0;
  for _ in 0..6 {
    now += 0.025;
    stage.frame(now);
    net.borrow_mut().step();
  }
  assert!(matches!(stage.showing(), Showing::Menu(..)));
  assert_eq!(class(&stage), 0);
  press(&mut stage, &named(KeyCode::Escape, NamedKey::Escape));
  stage.point([350.0, 250.0]);
  let shown = stage.frame(now + 0.025);
  assert!(matches!(stage.showing(), Showing::Play) && stage.play().watching());
  assert_eq!((stage.cursor(), shown.pointer), (Some(Cursor::Default), None));
  assert!(net.borrow_mut().world().spectators().contains_key(&Id(1)));
}

/// A room that the player creates in each mode, with 40 kills and 400 points, plays that mode: the
/// menu that opens at the entry shows its name and its limit, which START sent. Its creator then
/// chooses Last Man Standing in the list of the modes of the menu, and Change mode sends it and
/// keeps the menu open: the world of the server plays it, and the menu shows it, with no limit.
#[test]
fn a_room_created_in_each_mode_plays_it_and_its_creator_changes_the_mode_from_the_menu() {
  use arena_protocol::{Member, Mode};
  let modes = [
    Mode::DeathMatch,
    Mode::TeamDeathMatch,
    Mode::TeamDeathMatchNoRespawn,
    Mode::CaptureTheFlag,
    Mode::LastManStanding,
  ];
  for (mode, row) in modes.into_iter().zip(0_u32..) {
    let net = Net::new(Faults::default());
    net.borrow_mut().lobby = true;
    let mut stage = Stage::new([700, 500], Net::end(&net), None);
    for key in [letter(KeyCode::KeyH, "H"), letter(KeyCode::KeyI, "i"), enter()] {
      press(&mut stage, &key);
    }
    let mut now = 0.0;
    let mut step = |stage: &mut Stage<End>| {
      now += 0.025;
      stage.frame(now);
      net.borrow_mut().step();
    };
    assert!((1..20).any(|_| {
      step(&mut stage);
      stage.play().lobby().is_some()
    }));
    click(&mut stage, [601.95, 28.0]);
    let (limits, third, modes) = ([200.0, 150.0], [200.0, 205.0], [575.0, 115.0]);
    let chosen = [575.0, 136.0 + 20.0 * f64::from(row)];
    for at in [limits, third, modes, [575.0, 156.0], limits, third, modes, chosen] {
      click(&mut stage, at);
    }
    click(&mut stage, [428.95, 28.0]);
    assert!((1..20).any(|_| {
      step(&mut stage);
      stage.play().playing()
    }));
    net.borrow_mut().roster(&[Member { id: Id(1), name: "Hi".to_owned() }]);
    for _ in 0..4 {
      step(&mut stage);
    }
    let Showing::Menu(_, roster, _) = stage.showing() else { panic!("the menu shows") };
    assert_eq!(roster.mode, mode);
    let limit = match mode {
      Mode::DeathMatch => "40 kills",
      Mode::TeamDeathMatch => "400 points",
      Mode::TeamDeathMatchNoRespawn | Mode::CaptureTheFlag | Mode::LastManStanding => "None",
    };
    assert!(menu_shows(&stage, mode.name()) && menu_shows(&stage, limit), "{mode:?}");
    click(&mut stage, [400.0, 241.0]);
    click(&mut stage, [400.0, 342.0]);
    click(&mut stage, [600.0, 241.0]);
    assert!(matches!(stage.showing(), Showing::Menu(..)));
    for _ in 0..16 {
      step(&mut stage);
    }
    assert_eq!(net.borrow_mut().world().state().mode(), Mode::LastManStanding);
    assert!(menu_shows(&stage, "Last Man Standing") && menu_shows(&stage, "None"));
    assert!(!menu_shows(&stage, " kills") && !menu_shows(&stage, " points"));
  }
}

/// Says whether the menu shows the button of the blue team and of the red team.
fn team_shown<T: Transport>(stage: &Stage<T>) -> (bool, bool) {
  (menu_shows(stage, "TEAM: BLUE"), menu_shows(stage, "TEAM: RED"))
}

/// The menu of a spectator in [`Mode::DeathMatch`] and in [`Mode::LastManStanding`] shows no button
/// of the team. When the server changes the mode to [`Mode::TeamDeathMatch`], it shows the blue
/// team, which his fighter would join. A click on it asks the red team: the button shows it at
/// once, the menu stays open, and the next step sends the ask, which the server keeps. A second
/// click asks the blue team back. His fighter then enters in the blue team, and he asks the red
/// team again: the split of the change to [`Mode::CaptureTheFlag`] takes the ask away, and the
/// button shows the blue team of his fighter.
#[test]
fn the_button_of_the_team_asks_the_other_team_and_follows_the_split() {
  let net = Net::new(Faults::default());
  let mut stage = Stage::new([700, 500], Net::end(&net), Some("Hi"));
  let mut now = 0.0;
  let mut steps = |stage: &mut Stage<End>, count: u32| {
    for _ in 0..count {
      now += 0.025;
      stage.frame(now);
      net.borrow_mut().step();
    }
  };
  steps(&mut stage, 6);
  assert!(matches!(stage.showing(), Showing::Menu(..)));
  assert!(menu_shows(&stage, "Escape, or click CONTINUE !"));
  assert_eq!(team_shown(&stage), (false, false));
  let mode = |mode: Mode| net.borrow_mut().world().play(mode);
  mode(Mode::LastManStanding);
  steps(&mut stage, 10);
  assert_eq!(team_shown(&stage), (false, false));
  mode(Mode::TeamDeathMatch);
  steps(&mut stage, 10);
  assert_eq!(team_shown(&stage), (true, false));
  assert!(menu_shows(&stage, "Escape, or CONTINUE !"));
  let rising = || net.borrow_mut().world().rising(Id(1));
  for (team, shown) in [(Team::Red, (false, true)), (Team::Blue, (true, false))] {
    click(&mut stage, [270.0, 28.0]);
    assert!(matches!(stage.showing(), Showing::Menu(..)), "{team:?}");
    assert_eq!(team_shown(&stage), shown, "{team:?}");
    steps(&mut stage, 4);
    assert_eq!((team_shown(&stage), rising()), (shown, Some(team)));
  }
  click(&mut stage, [106.0, 112.0]);
  steps(&mut stage, 4);
  press(&mut stage, &named(KeyCode::Escape, NamedKey::Escape));
  click(&mut stage, [270.0, 28.0]);
  steps(&mut stage, 4);
  let fought = net.borrow_mut().world().fighters()[&Id(1)].team;
  assert_eq!(
    (fought, rising(), team_shown(&stage)),
    (Some(Team::Blue), Some(Team::Red), (false, true))
  );
  mode(Mode::CaptureTheFlag);
  steps(&mut stage, 10);
  assert_eq!((rising(), team_shown(&stage)), (Some(Team::Blue), (true, false)));
}

/// The state of a world in [`Mode::TeamDeathMatch`] where the player 1 is a spectator, as the
/// server sends it after the step 1.
fn teams_state() -> Heard {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.play(Mode::TeamDeathMatch);
  world.add(Id(1));
  world.frame();
  let names = BTreeMap::from([(Id(1), "Hello".to_owned())]);
  let shared =
    Sent { map: MapId(0), world: world.state().clone(), starts: vec![Vec::new()], names };
  Heard::Message(shared.encode().state(0))
}

/// In a mode of teams, a click on the button of the team of the menu keeps the menu open, and the
/// intents of the next step alone carry the ask of the other team.
#[test]
fn a_click_on_the_button_of_the_team_sends_the_ask_in_the_intents_of_one_step() {
  let script = Script::new();
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined(), entered(), teams_state()]);
  let mut stage = Stage::new([700, 500], Rc::clone(&script), Some("Hello"));
  stage.frame(-0.5 / 40.0);
  assert!(menu_shows(&stage, "TEAM: BLUE"));
  click(&mut stage, [270.0, 28.0]);
  assert!(matches!(stage.showing(), Showing::Menu(..)) && menu_shows(&stage, "TEAM: RED"));
  let mut sent = Vec::new();
  for now in [1.5, 2.5] {
    stage.frame(now / 40.0);
    sent.push(intents(&script.borrow()).map(|(sequence, intents)| (sequence, intents.team)));
  }
  assert_eq!(sent, [Some((2, Some(Team::Red))), Some((3, None))]);
}

/// In a room, Enter opens the field of the chat, unless the menu shows, and sends at once the
/// intents with each key and the button let go. The field takes each key: a press fires no shot,
/// Escape closes it with no menu, and Enter sends its line on All, since the player has no team.
/// A line that the server sends and its refusal of a line show in the chat, and the chat forgets
/// them when the player stands in the lobby again, and stays empty in the next room.
#[test]
fn enter_opens_the_chat_of_a_room_whose_field_takes_each_key() {
  let script = Script::new();
  script.borrow_mut().heard.push_back(vec![Heard::Opened, joined(), entered()]);
  let mut stage = Stage::new([1600, 1000], Rc::clone(&script), Some("Hello"));
  stage.frame(0.0);
  continued(&mut stage);
  let escape = named(KeyCode::Escape, NamedKey::Escape);
  press(&mut stage, &escape);
  press(&mut stage, &enter());
  assert!(!stage.frame(0.0).chat.open());
  if matches!(stage.showing(), Showing::Menu(..)) {
    press(&mut stage, &escape);
  }
  stage.point([800.0, 500.0]);
  give(&mut stage, &letter(KeyCode::KeyW, "w"), true);
  stage.button(true);
  stage.frame(6.0 / 40.0);
  let (sequence, held) = intents(&script.borrow()).expect("the client sent a step");
  assert!(held.button && held.keys[Move::Up as usize]);
  press(&mut stage, &enter());
  let released = Intents { keys: [false; 5], button: false, ..held };
  assert_eq!(intents(&script.borrow()), Some((sequence + 1, released)));
  give(&mut stage, &letter(KeyCode::KeyW, "w"), false);
  stage.button(false);
  stage.button(true);
  press(&mut stage, &letter(KeyCode::KeyH, "h"));
  press(&mut stage, &letter(KeyCode::KeyI, "i"));
  assert!(stage.frame(8.0 / 40.0).chat.open());
  assert_eq!(intents(&script.borrow()).map(|(_, intents)| intents.button), Some(false));
  press(&mut stage, &escape);
  assert!(matches!(stage.showing(), Showing::Play));
  assert!(!stage.frame(9.0 / 40.0).chat.open());
  let from = script.borrow().sent.len();
  for key in [enter(), letter(KeyCode::KeyH, "h"), letter(KeyCode::KeyI, "i"), enter()] {
    press(&mut stage, &key);
  }
  let talk = Talk { channel: Channel::All, line: "hi".to_owned() };
  assert_eq!(ruled(&script, from), [Client::Talk(talk.clone())]);
  let said = arena_protocol::Heard { name: "Hello".to_owned(), team: None, talk };
  let declined = Server::Declined(Declined::LongTalk);
  let talked = [Server::Heard(said), declined].map(|one| Heard::Message(one.encode()));
  script.borrow_mut().heard.push_back(talked.into());
  let width = |text: &str, _: Font, _: f64| f64::from(u16::try_from(text.len()).unwrap_or(0));
  let lines = |shown: &Shown| -> Vec<String> {
    let marks = shown.chat.log(width).into_iter().flat_map(|part| part.marks);
    marks
      .filter_map(|mark| if let Mark::Text(line) = mark { Some(line.text) } else { None })
      .collect()
  };
  let shown = stage.frame(10.0 / 40.0);
  assert_eq!(lines(&shown), ["The line holds more than 150 characters.", "Hello : hi"]);
  let settings = Settings::new("Quiet Harbor".to_owned());
  let room = Room { id: RoomId(1), settings, creator: String::new(), players: 1 };
  script.borrow_mut().heard.push_back(vec![Heard::Message(Server::Kicked(room).encode())]);
  assert!(lines(&stage.frame(11.0 / 40.0)).is_empty());
  click(&mut stage, [428.95, 28.0]);
  script.borrow_mut().heard.push_back(vec![entered()]);
  assert!(lines(&stage.frame(16.0 / 40.0)).is_empty());
}
