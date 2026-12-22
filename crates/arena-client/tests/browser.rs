//! What differs in a browser, run in a headless browser by `sh script/web.sh test`: the glyphs that
//! the 2D text of a canvas draws, the drawing of the client, of its flags, of its lobby, of its
//! screen that creates a room, of its menu, of the board of its scores, of the line of the score
//! and of a note on the WebGL2 of the page, with the texts of the browser on their baselines, Tab
//! on the canvas of its window, which stays in the page, and the WebSocket of the page, which joins
//! the server of arena that listens at the port of the protocol on the host of the page, answers
//! its pings, and enters a room as a spectator, whose menu and view the stage of the client shows.
//! The other tests of the client build only for a system, so these stand apart from their modules.
#![cfg(target_arch = "wasm32")]
#![expect(
  clippy::expect_used,
  reason = "a test fails at once when the page gives no canvas, no graphics adapter or no server"
)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;

use arena_client::cells::{BACK, Glyph, RAMP};
use arena_client::creation::Creation;
use arena_client::font::{CanvasFont, Family, Font, Glyphs, PAD, Writing};
use arena_client::halo::Halo;
use arena_client::lobby::{Hall, Lobby};
use arena_client::menu::{Menu, Options, Quality, Roster};
use arena_client::notes::{Notes, Tally};
use arena_client::online::{Heard, Socket, Transport};
use arena_client::paint::{Painter, Plan};
use arena_client::play::{Play, Shown};
use arena_client::scores::{Board, Row, Scores};
use arena_client::screen::Screen;
use arena_client::sprites::{Frame, Sprite, figure, flag};
use arena_client::stage::{Showing, Stage};
use arena_client::view::View;
use arena_protocol::{Answer, Client, Hello, Member, Mode, Server, VERSION, Welcome};
use arena_sim::clip::{At, Clip};
use arena_sim::map::{FIRST, Map};
use arena_sim::moves::{Flag, Id, Limits, Line, Team, TeamPoints, World};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys, WindowExtWebSys};
use winit::window::{Window, WindowId};

wasm_bindgen_test_configure!(run_in_browser);

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The longest wait of a test for the server, in milliseconds, which a loaded runner does not
/// cross.
const LIMIT: f64 = 15_000.0;

#[wasm_bindgen_test]
async fn the_socket_of_the_page_joins_the_server_and_sees_its_fighter_in_a_state() {
  let mut socket = Socket::page();
  socket.open();
  assert_eq!(until(&mut socket, |heard| !heard.is_empty()).await, [Heard::Opened]);
  let name = "Page".to_owned();
  socket.send(Client::Hello(Hello { version: VERSION, name }).encode());
  socket.send(Client::QuickJoin.encode());
  until(&mut socket, joined).await;
}

/// The socket of the page sends no intents for 8 seconds, past the 5 seconds after which the
/// server ends a connection that sends nothing: the browser answers each ping of the server, so the
/// connection stays, and the last state still holds the fighter of the player.
#[wasm_bindgen_test]
async fn the_socket_of_the_page_answers_the_pings_and_stays_in_the_game_with_no_intents() {
  let clock = web_sys::window().and_then(|window| window.performance()).expect("a clock");
  let mut socket = Socket::page();
  socket.open();
  until(&mut socket, |heard| !heard.is_empty()).await;
  let name = "Quiet".to_owned();
  socket.send(Client::Hello(Hello { version: VERSION, name }).encode());
  socket.send(Client::QuickJoin.encode());
  let start = clock.now();
  let heard = until(&mut socket, |heard| joined(heard) && clock.now() > start + 8_000.0).await;
  let messages: Vec<&Heard> =
    heard.iter().filter(|heard| matches!(heard, Heard::Message(_))).collect();
  let (first, last) = (messages[0].clone(), messages[messages.len() - 1].clone());
  assert!(joined(&[first, last]), "the last state holds no fighter of the player");
}

#[wasm_bindgen_test]
fn the_canvas_of_the_browser_draws_each_character_of_the_ramp_but_the_space() {
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let ink = |character: char, side: u32| {
    let mask = font.draw(character, [side, side]);
    assert_eq!(mask.len(), (side * side) as usize, "{character}");
    mask.iter().map(|&coverage| u32::from(coverage)).sum::<u32>()
  };
  for (level, &character) in RAMP.iter().enumerate() {
    assert_eq!(ink(character, 16) == 0, level == 0, "{character}");
  }
  assert!(ink('.', 16) < ink('@', 16));
  assert!(ink('@', 8) > 0);
}

/// Each family of the text, normal and bold, draws its ink after its origin, and the bold of a
/// family takes more ink.
#[wasm_bindgen_test]
fn the_canvas_of_the_browser_writes_a_text_after_its_origin_with_its_advance() {
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  for family in [Family::Arial, Family::Verdana, Family::SansSerif] {
    let mut inks: Vec<u32> = Vec::new();
    for bold in [false, true] {
      let text = Font { family, bold };
      let written = font.write("Hello", text, 15.0);
      let [width, height] = written.size;
      assert_eq!(written.mask.len(), (width * height) as usize);
      inks.push(written.mask.iter().map(|&coverage| u32::from(coverage)).sum());
      assert!((written.width - font.width("Hello", text, 15.0)).abs() < 1e-9);
      assert!(written.width > font.width("Hell", text, 15.0));
      assert!(written.origin.iter().all(|&at| at >= f64::from(PAD)));
    }
    assert!(0 < inks[0] && inks[0] < inks[1], "{family:?}: {inks:?}");
  }
}

#[wasm_bindgen_test]
fn a_glyph_leaves_no_ink_on_the_next_one() {
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  assert_ne!(font.draw('@', [16, 16]), vec![0; 256]);
  assert_eq!(font.draw(' ', [16, 16]), vec![0; 256]);
  assert_eq!(font.draw('@', [3, 4]).len(), 12);
}

#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_the_figure_over_the_map_and_one_frame_the_same_twice() {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let mut screen = Screen::new(Painter::new(device.clone(), queue.clone(), FORMAT, font));
  let mut view = View::new(&FIRST, [320, 200]);
  let [width, height] = view.shown();
  view.follow([-width / 2.0, -height / 2.0]);
  let frame = Frame { screen: [320.0, 200.0], time: 0.0, quality: Quality::High };
  let drawn = figure(&Clip::figure(), view.matrix(), frame);
  let sprites: Vec<_> = drawn.into_iter().map(Sprite::Cells).collect();
  assert_eq!(sprites.len(), 1);
  let (map, shown) = (Shown::default(), Shown { sprites, ..Shown::default() });
  let map = painted(&device, &queue, [320, 200], |target| screen.draw(&view, &map, target)).await;
  let figure =
    painted(&device, &queue, [320, 200], |target| screen.draw(&view, &shown, target)).await;
  let again =
    painted(&device, &queue, [320, 200], |target| screen.draw(&view, &shown, target)).await;
  assert_ne!(map, figure);
  assert_eq!(figure, again);
}

/// The WebGL2 of the page draws the red flag at its spot over the map, and the figure with the
/// blue flag on its back otherwise than the bare figure, as the native client does.
#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_a_flag_at_its_spot_and_on_the_back_of_a_figure() {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let mut screen = Screen::new(Painter::new(device.clone(), queue.clone(), FORMAT, font));
  let mut view = View::new(&FIRST, [320, 200]);
  let [width, height] = view.shown();
  view.follow([-width / 2.0, -height / 2.0]);
  let frame = Frame { screen: [320.0, 200.0], time: 0.0, quality: Quality::High };
  let planted = Flag { team: Team::Red, x: 0, y: 0, carrier: None }.clip();
  let mut carrier = Clip::figure();
  let back = carrier.named_mut("flag").expect("the figure holds its flag");
  back.visible = true;
  back.stop_at(At::Frame(2));
  let parts = [
    flag(&planted, view.matrix(), frame),
    figure(&Clip::figure(), view.matrix(), frame),
    figure(&carrier, view.matrix(), frame),
  ];
  let map = Shown::default();
  let map = painted(&device, &queue, [320, 200], |target| screen.draw(&view, &map, target)).await;
  let mut drawn = Vec::new();
  for part in parts {
    let sprites = vec![Sprite::Cells(part.expect("each part stands in the screen"))];
    let shown = Shown { sprites, ..Shown::default() };
    drawn.push(
      painted(&device, &queue, [320, 200], |target| screen.draw(&view, &shown, target)).await,
    );
  }
  assert!(drawn.iter().all(|one| *one != map));
  assert_ne!(drawn[1], drawn[2]);
}

/// The lobby draws its texts with the glyphs of the browser, each on its baseline, over its bar.
#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_the_lobby_with_its_texts_on_their_baselines() {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let mut screen = Screen::new(Painter::new(device.clone(), queue.clone(), FORMAT, font));
  let (lobby, hall) = (Lobby::default(), Hall::default());
  let pixels =
    painted(&device, &queue, [700, 500], |target| screen.lobby(&lobby, &hall, [700, 500], target))
      .await;
  let at = |x: usize, y: usize| pixels[y * 700 + x];
  assert_eq!(at(340, 23), [0x22, 0x22, 0x22, 255]);
  let ink = |rows: Range<usize>| {
    rows.flat_map(|y| (42..150).map(move |x| (x, y))).filter(|&(x, y)| at(x, y)[0] > 128).count()
  };
  assert!(ink(30..44) > 50 && ink(46..52) == 0, "{} {}", ink(30..44), ink(46..52));
}

/// The screen that creates a room draws its texts with the glyphs of the browser, each on its
/// baseline, over its bar, and the green glow of START about the button.
#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_the_screen_that_creates_a_room_with_its_texts_and_glow() {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let mut screen = Screen::new(Painter::new(device.clone(), queue.clone(), FORMAT, font));
  let (creation, hall) = (Creation::default(), Hall::default());
  let pixels = painted(&device, &queue, [700, 500], |target| {
    screen.creation(&creation, &hall, [700, 500], target);
  })
  .await;
  let at = |x: usize, y: usize| pixels[y * 700 + x];
  assert_eq!(at(340, 23), [0x22, 0x22, 0x22, 255]);
  let ink = |rows: Range<usize>| {
    rows.flat_map(|y| (42..150).map(move |x| (x, y))).filter(|&(x, y)| at(x, y)[0] > 128).count()
  };
  assert!(ink(30..44) > 50 && ink(46..52) == 0, "{} {}", ink(30..44), ink(46..52));
  let glow = at(348, 39);
  assert!(glow[1] > glow[0] + 20, "{glow:?}");
}

/// The menu draws over the world: its veil darkens the back of the world, and its texts show with
/// the glyphs of the browser, each on its baseline, over its bar.
#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_the_menu_over_the_world_with_its_texts_on_their_baselines() {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let map = Map { blocks: &[], ramps: &[], ..FIRST };
  let mut screen = Screen::new(Painter::new(device.clone(), queue.clone(), FORMAT, font));
  let players = [Member { id: Id(1), name: "Hello".to_owned() }];
  let limits = Limits { kills: 20, score: 200 };
  let roster = Roster {
    me: Id(1),
    players: &players,
    role: 1,
    team: None,
    mode: Mode::DeathMatch,
    limits,
    map: FIRST,
  };
  let (menu, view, shown) = (Menu::default(), View::new(&map, [700, 500]), Shown::default());
  let pixels = painted(&device, &queue, [700, 500], |target| {
    screen.menu(&view, &shown, &menu, (roster, Options::default()), target);
  })
  .await;
  let at = |x: usize, y: usize| pixels[y * 700 + x];
  assert_eq!(at(340, 23), [0x22, 0x22, 0x22, 255]);
  let veiled = at(22, 17);
  let near =
    veiled.iter().zip([8, 9, 11, 255]).all(|(&got, want): (&u8, u8)| got.abs_diff(want) <= 1);
  assert!(near, "{veiled:?}");
  let ink = |rows: Range<usize>| {
    rows.flat_map(|y| (42..150).map(move |x| (x, y))).filter(|&(x, y)| at(x, y)[0] > 128).count()
  };
  assert!(ink(30..44) > 50 && ink(46..52) == 0, "{} {}", ink(30..44), ink(46..52));
}

/// The pixels of a view of 700 by 500 pixels on which the WebGL2 of the page draws the open
/// `board` over a world with no block, the board at the scale 0.9 from the pixel `[59.75, 25]`.
async fn board_drawn(board: Board) -> Vec<[u8; 4]> {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let map = Map { blocks: &[], ramps: &[], ..FIRST };
  let mut screen = Screen::new(Painter::new(device.clone(), queue.clone(), FORMAT, font));
  let shown = Shown { scores: Some(Scores::Open(board)), ..Shown::default() };
  let view = View::new(&map, [700, 500]);
  painted(&device, &queue, [700, 500], |target| screen.draw(&view, &shown, target)).await
}

/// The row of a player with 2 kills, 1 death and a score of 3 in `team`.
fn hello(me: bool, team: Option<Team>) -> Row {
  let name = "Hello".to_owned();
  Row { me, dead: false, name, role: 1, kills: 2, deaths: 1, score: 3, team, flag: None }
}

/// The board of the scores draws over the world: its veil darkens the world out of the board, and
/// its title shows with the glyphs of the browser on its baseline.
#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_the_board_of_the_scores_over_its_veil() {
  let (heading, room) = ("DeathMatch \u{b7} Grey map".to_owned(), "Quiet Harbor".to_owned());
  let rows = vec![hello(true, None)];
  let (mode, points) = (Mode::DeathMatch, TeamPoints::default());
  let pixels = board_drawn(Board { heading, room, step: 280, mode, points, pause: 0, rows }).await;
  let at = |x: usize, y: usize| pixels[y * 700 + x];
  let veiled = at(20, 250);
  let near =
    veiled.iter().zip([28, 31, 38, 255]).all(|(&got, want): (&u8, u8)| got.abs_diff(want) <= 1);
  assert!(near, "{veiled:?}");
  let ink = |rows: Range<usize>| {
    rows.flat_map(|y| (76..160).map(move |x| (x, y))).filter(|&(x, y)| at(x, y)[0] > 128).count()
  };
  assert!(ink(47..67) > 50 && ink(68..74) == 0, "{} {}", ink(47..67), ink(68..74));
}

/// During the pause at the end of a round of a mode of teams, the title "Round ended" shows with
/// the glyphs of the browser past the place where "Scores" ends, and the back of the row of a
/// player of the blue team is blue between its texts, in the column of that team.
#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_the_board_of_a_pause_with_the_rows_of_the_teams() {
  let heading = "Team DeathMatch \u{b7} Grey map".to_owned();
  let (room, mode) = ("Quiet Harbor".to_owned(), Mode::TeamDeathMatch);
  let (points, rows) = (TeamPoints { blue: 10, red: 0 }, vec![hello(false, Some(Team::Blue))]);
  let pixels = board_drawn(Board { heading, room, step: 280, mode, points, pause: 20, rows }).await;
  let at = |x: usize, y: usize| pixels[y * 700 + x];
  let blue = at(195, 166).map(u16::from);
  assert!(blue[2] > 80 && blue[2] > 3 * blue[0], "{blue:?}");
  let ink = (47..67)
    .flat_map(|y| (170..230).map(move |x| (x, y)))
    .filter(|&(x, y)| at(x, y)[0] > 128)
    .count();
  assert!(ink > 50, "{ink}");
}

/// A note of a win of the player at its full opacity and the line of a room of
/// [`Mode::TeamDeathMatch`] draw over the world on the WebGL2 of the page, with the glyphs of the
/// browser: the glyphs of the note show in its colour at the middle of the view, and the points of
/// the blue team show in its colour at the top of the view, at the left of its middle.
#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_a_note_and_the_line_of_the_score() {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let map = Map { blocks: &[], ramps: &[], ..FIRST };
  let mut screen = Screen::new(Painter::new(device.clone(), queue.clone(), FORMAT, font));
  let mut notes = Notes::default();
  notes.line(Line::Won(Id(1)), (Id(1), false), &BTreeMap::new());
  (0..40).for_each(|_| notes.step());
  let points = TeamPoints { blue: 10, red: 0 };
  let limits = Limits { kills: 20, score: 200 };
  let tally = Tally { mode: Mode::TeamDeathMatch, limits, points, alive: 2 };
  let shown = Shown { scores: Some(Scores::Shut(tally)), notes, ..Shown::default() };
  let view = View::new(&map, [700, 500]);
  let pixels =
    painted(&device, &queue, [700, 500], |target| screen.draw(&view, &shown, target)).await;
  let count = |rows: Range<usize>, columns: Range<usize>, near: fn([u8; 4]) -> bool| {
    rows
      .flat_map(|y| columns.clone().map(move |x| y * 700 + x))
      .filter(|&at| near(pixels[at]))
      .count()
  };
  let glyphs = count(220..280, 250..450, |pixel| pixel == [0xff, 0xd2, 0x7a, 255]);
  let blue = count(5..25, 250..340, |pixel| pixel[2] > 200 && pixel[0] < 120);
  assert!(glyphs > 100 && blue > 10, "{glyphs} {blue}");
}

/// The window of winit in the page, as the client opens it, and each key that it heard, at its
/// place and with its character.
struct Keyed {
  window: Rc<RefCell<Option<Window>>>,
  keys: Rc<RefCell<Vec<(PhysicalKey, Key)>>>,
}

impl ApplicationHandler for Keyed {
  fn resumed(&mut self, events: &ActiveEventLoop) {
    let window = events.create_window(Window::default_attributes().with_append(true));
    *self.window.borrow_mut() = Some(window.expect("the page opens the canvas of a window"));
  }

  fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
    if let WindowEvent::KeyboardInput { event, .. } = event {
      self.keys.borrow_mut().push((event.physical_key, event.logical_key));
    }
  }
}

/// A transport that connects to nothing, for a play that only takes keys.
struct Unplugged;

impl Transport for Unplugged {
  fn open(&mut self) {}

  fn send(&mut self, _: Vec<u8>) {}

  fn heard(&mut self) -> Vec<Heard> {
    Vec::new()
  }
}

/// The keydown of `key` at the place `code`, which bubbles and which a listener can cancel.
fn keydown(key: &str, code: &str) -> web_sys::KeyboardEvent {
  let init = web_sys::KeyboardEventInit::new();
  init.set_key(key);
  init.set_code(code);
  init.set_bubbles(true);
  init.set_cancelable(true);
  web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
    .expect("the page makes a key event")
}

/// Tab and Enter on the canvas of the window reach the client, which opens the board of the scores
/// with Tab and the field of the chat of a room with Enter, and the canvas keeps the focus: the
/// window cancels what the browser does with each, as Tab moves the focus out of the canvas. C
/// reaches the client at its place and with its character, as on a system, and the play takes it
/// as no key of its own, so it asks no role, while the open field of the chat takes it. A page
/// holds one loop of the events of winit, so one test hears the three keys.
#[wasm_bindgen_test]
async fn tab_enter_and_c_on_the_canvas_reach_the_client_and_keep_the_focus_in_the_canvas() {
  let clock = web_sys::window().and_then(|window| window.performance()).expect("a clock");
  let end = clock.now() + LIMIT;
  let (window, keys) = (Rc::new(RefCell::new(None)), Rc::new(RefCell::new(Vec::new())));
  let events = EventLoop::new().expect("the page runs the loop of the events of a window");
  events.spawn_app(Keyed { window: Rc::clone(&window), keys: Rc::clone(&keys) });
  let canvas = loop {
    if let Some(canvas) = window.borrow().as_ref().and_then(WindowExtWebSys::canvas) {
      break canvas;
    }
    assert!(clock.now() < end, "the window opens in time");
    later().await;
  };
  canvas.focus().expect("the canvas takes the focus");
  let document = web_sys::window().and_then(|window| window.document()).expect("a document");
  for (key, code) in [("Tab", "Tab"), ("Enter", "Enter")] {
    let pressed = keydown(key, code);
    let went = canvas.dispatch_event(&pressed).expect("the canvas takes the key");
    assert!(!went && pressed.default_prevented(), "the window cancels what {key} does");
    let focused = document.active_element().expect("an element holds the focus");
    assert!(focused.is_same_node(Some(&canvas)), "the canvas keeps the focus after {key}");
  }
  canvas.dispatch_event(&keydown("c", "KeyC")).expect("the canvas takes the key");
  while keys.borrow().len() < 3 {
    assert!(clock.now() < end, "the client hears the keys in time");
    later().await;
  }
  let heard = keys.borrow().clone();
  assert_eq!(heard[0], (PhysicalKey::Code(KeyCode::Tab), Key::Named(NamedKey::Tab)));
  let (enter, held) = (Key::Named(NamedKey::Enter), ModifiersState::empty());
  assert_eq!(heard[1], (PhysicalKey::Code(KeyCode::Enter), enter.clone()));
  let (place, c) = &heard[2];
  assert_eq!((place, c), (&PhysicalKey::Code(KeyCode::KeyC), &Key::Character("c".into())));
  let mut play = Play::new([700, 500], Unplugged);
  assert!(!play.key(*place, c, true) && !play.key(*place, c, false));
  assert!(!play.talk(c, held) && play.talk(&enter, held) && play.talk(c, held));
}

/// A player signs in on the server of the page, and enters a room as a spectator: the menu opens
/// at once on the cards of the classes, with the card of the spectator chosen, hides the scores and
/// takes each key, so a key of a move moves nothing. Escape closes it, and he stays a spectator,
/// whose view starts at the top left corner of the world. The keys of a move, by their place,
/// whatever character the layout gives them, then move the view by 20 units at each step, at most
/// 150 units over the top of the world, and so do the arrows.
#[wasm_bindgen_test]
async fn a_player_of_the_page_enters_as_a_spectator_on_the_menu_and_moves_his_view_by_place() {
  let mut stage = Stage::new([1600, 1000], Socket::page(), Some("Watcher"));
  framed(&mut stage, |stage| {
    let listed = stage
      .play()
      .roster()
      .is_some_and(|roster| roster.players.iter().any(|member| member.id == roster.me));
    matches!(stage.showing(), Showing::Menu(..)) && listed && stage.play().watching()
  })
  .await;
  let Showing::Menu(_, roster, _) = stage.showing() else { panic!("the menu shows") };
  assert_eq!(roster.role, 0);
  assert!(roster.players.iter().any(|member| member.id == roster.me));
  assert!(stage.play().playing() && stage.play().watching());
  assert!(stage.frame(seconds()).scores.is_none());
  let [width, height] = stage.play().view().shown();
  let (right, bottom) = (f64::from(FIRST.width) - width, f64::from(FIRST.height) - height);
  assert!(right > 0.0 && bottom > 0.0, "the map is larger than the view");
  let d = Key::Character("d".into());
  pressed(&mut stage, KeyCode::KeyD, &d, true);
  played(&mut stage, 5).await;
  pressed(&mut stage, KeyCode::KeyD, &d, false);
  assert!(near(corner(&stage), [0.0, 0.0]), "{:?}", corner(&stage));
  assert!(matches!(stage.showing(), Showing::Menu(..)));
  let escape = Key::Named(NamedKey::Escape);
  pressed(&mut stage, KeyCode::Escape, &escape, true);
  pressed(&mut stage, KeyCode::Escape, &escape, false);
  stage.frame(seconds());
  assert!(matches!(stage.showing(), Showing::Play) && stage.play().watching());
  assert_eq!(stage.play().roster().map(|roster| roster.role), Some(0));
  pressed(&mut stage, KeyCode::KeyD, &d, true);
  let steps = played(&mut stage, 10).await;
  pressed(&mut stage, KeyCode::KeyD, &d, false);
  let left = (20.0 * f64::from(steps)).min(right);
  assert!(near(corner(&stage), [left, 0.0]), "{:?} {left}", corner(&stage));
  let z = Key::Character("z".into());
  pressed(&mut stage, KeyCode::KeyW, &z, true);
  let steps = played(&mut stage, 10).await;
  pressed(&mut stage, KeyCode::KeyW, &z, false);
  let top = -(20.0 * f64::from(steps)).min(150.0);
  assert!(near(corner(&stage), [left, top]), "{:?} {top}", corner(&stage));
  let down = Key::Named(NamedKey::ArrowDown);
  pressed(&mut stage, KeyCode::ArrowDown, &down, true);
  let steps = played(&mut stage, 10).await;
  pressed(&mut stage, KeyCode::ArrowDown, &down, false);
  let top = (top + 20.0 * f64::from(steps)).min(bottom);
  assert!(near(corner(&stage), [left, top]), "{:?} {top}", corner(&stage));
  assert!(stage.play().watching());
}

#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_blurs_the_glow_of_a_patch_about_its_cells() {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let mut painter = Painter::new(device.clone(), queue.clone(), FORMAT, font);
  let filled = Glyph {
    column: 0,
    row: 0,
    level: 1,
    ink: [0; 3],
    fill: [200, 100, 50],
    opacity: 0.0,
    fill_opacity: 1.0,
  };
  let tile =
    painter.bake(Plan { cells: [1, 1], cell: [16, 16], margin: 12, trim: [0; 4] }, &[filled]);
  let glow = painter.glow(&tile, 4.0, [1.0, 0.0, 0.0, 1.0]);
  let tiles = [(&glow, [0, 0]), (&tile, [0, 0])];
  let pixels =
    painted(&device, &queue, [40, 40], |target| painter.paint(target, [40, 40], BACK, &tiles))
      .await;
  let at = |x: u32, y: u32| pixels[(y * 40 + x) as usize];
  assert_eq!(at(20, 20), [200, 100, 50, 255]);
  let near = at(9, 20);
  assert!(near[0] > 43 && near[1] < 47 && near[2] < 58, "{near:?}");
}

/// The WebGL2 of the page fills the square of the halo of a team with its gradient, as the native
/// client draws it: the colour of the team in its middle and halfway to its radius over the map,
/// and the map alone past its radius.
#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_the_gradient_of_the_halo_of_a_team() {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let map = Map { blocks: &[], ramps: &[], ..FIRST };
  let mut screen = Screen::new(Painter::new(device.clone(), queue.clone(), FORMAT, font));
  let view = View::new(&map, [160, 160]);
  let rect = [10.0, 10.0, 136.5, 136.5];
  let halo = Halo { team: Team::Blue, rect, radius: 67.747_84, opacity: 1.0 };
  let shown = Shown { sprites: vec![Sprite::Halo(halo)], ..Shown::default() };
  let pixels =
    painted(&device, &queue, [160, 160], |target| screen.draw(&view, &shown, target)).await;
  let at = |x: usize, y: usize| pixels[y * 160 + x];
  assert_eq!(
    [at(78, 78), at(112, 78), at(14, 14)],
    [[31, 33, 128, 255], [37, 42, 92, 255], [43, 47, 58, 255]]
  );
}

/// The device of the WebGL2 of the page, which a browser with no WebGPU draws with. The headless
/// browser of a runner gives no WebGPU.
async fn webgl() -> (wgpu::Device, wgpu::Queue) {
  let mut described = wgpu::InstanceDescriptor::new_without_display_handle();
  described.backends = wgpu::Backends::GL;
  let instance = wgpu::Instance::new(described);
  let canvas = web_sys::window()
    .and_then(|window| window.document())
    .and_then(|document| document.create_element("canvas").ok())
    .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok())
    .expect("the page gives a canvas");
  let surface = instance
    .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
    .expect("the canvas gives a surface of WebGL2");
  let adapter = instance
    .request_adapter(&wgpu::RequestAdapterOptions {
      compatible_surface: Some(&surface),
      ..wgpu::RequestAdapterOptions::default()
    })
    .await
    .expect("the page gives the adapter of WebGL2");
  let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
  adapter
    .request_device(&wgpu::DeviceDescriptor {
      required_limits: limits,
      ..wgpu::DeviceDescriptor::default()
    })
    .await
    .expect("the adapter gives a device")
}

/// Lets `draw` draw on a texture of `size` pixels, and reads its pixels back, row by row.
async fn painted(
  device: &wgpu::Device,
  queue: &wgpu::Queue,
  size: [u32; 2],
  draw: impl FnOnce(&wgpu::TextureView),
) -> Vec<[u8; 4]> {
  let [width, height] = size;
  let texture = device.create_texture(&wgpu::TextureDescriptor {
    label: None,
    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    mip_level_count: 1,
    sample_count: 1,
    dimension: wgpu::TextureDimension::D2,
    format: FORMAT,
    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    view_formats: &[],
  });
  draw(&texture.create_view(&wgpu::TextureViewDescriptor::default()));
  let row = (width * 4).next_multiple_of(256);
  let buffer = device.create_buffer(&wgpu::BufferDescriptor {
    label: None,
    size: u64::from(row * height),
    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
    mapped_at_creation: false,
  });
  let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
  let layout =
    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
  encoder.copy_texture_to_buffer(
    texture.as_image_copy(),
    wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
    texture.size(),
  );
  queue.submit([encoder.finish()]);
  let mapped = Rc::new(Cell::new(None));
  let told = Rc::clone(&mapped);
  buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| told.set(Some(result)));
  let result = loop {
    device.poll(wgpu::PollType::Poll).expect("the device polls");
    if let Some(result) = mapped.take() {
      break result;
    }
    later().await;
  };
  result.expect("the buffer maps");
  let bytes = buffer.slice(..).get_mapped_range().expect("the buffer is mapped");
  bytes
    .chunks(row as usize)
    .flat_map(|line| {
      line[..width as usize * 4]
        .chunks(4)
        .map(|pixel| pixel.try_into().expect("a pixel is 4 bytes"))
    })
    .collect()
}

/// What `socket` gives until `done` holds of it, which the test polls between two tasks of the
/// page, as the frames of a window do.
async fn until(socket: &mut Socket, done: impl Fn(&[Heard]) -> bool) -> Vec<Heard> {
  let clock = web_sys::window().and_then(|window| window.performance()).expect("a clock");
  let end = clock.now() + LIMIT;
  let mut heard = Vec::new();
  while !done(&heard) {
    assert!(clock.now() < end, "the socket gives no more in time: {heard:?}");
    heard.extend(socket.heard());
    later().await;
  }
  heard
}

/// Says whether a state after the welcome holds the player that the welcome gives, who enters
/// as a spectator and has no fighter. It fails at once when the server does not let the player
/// join, or ends the connection.
fn joined(heard: &[Heard]) -> bool {
  let mut messages = heard.iter().filter_map(|heard| match heard {
    Heard::Message(bytes) => Some(Server::decode(bytes).expect("a message of the server")),
    Heard::Opened => None,
    Heard::Closed(why) => panic!("the connection ended: {why}"),
  });
  let Some(welcome) = messages.next() else { return false };
  let Server::Welcome(Welcome { version: VERSION, answer: Answer::Joined { player, .. } }) =
    welcome
  else {
    panic!("{welcome:?} does not let the player join");
  };
  messages.any(|message| match message {
    Server::State(state) => {
      let world = World::from_state(FIRST, state.shared.world);
      world.spectators().contains_key(&player) && !world.fighters().contains_key(&player)
    }
    _ => false,
  })
}

/// The time of the page, in seconds.
fn seconds() -> f64 {
  web_sys::window().and_then(|window| window.performance()).expect("a clock").now() / 1000.0
}

/// Plays frames of `stage` on the clock of the page until `done` holds of it. It fails when `done`
/// does not hold in time, since the server did not answer.
async fn framed(stage: &mut Stage<Socket>, done: impl Fn(&Stage<Socket>) -> bool) {
  let end = seconds() + LIMIT / 1000.0;
  while !done(stage) {
    assert!(seconds() < end, "the stage shows no more in time");
    stage.frame(seconds());
    later().await;
  }
}

/// Plays frames of `stage` on the clock of the page until they played at least `steps` steps of
/// its world, and gives the steps that they played.
async fn played(stage: &mut Stage<Socket>, steps: u32) -> u32 {
  let (end, mut played) = (seconds() + LIMIT / 1000.0, 0);
  while played < steps {
    assert!(seconds() < end, "the stage plays no more steps in time");
    stage.frame(seconds());
    played += stage.play().stepped();
    later().await;
  }
  played
}

/// Holds or lets go the key at the place `place` of the keyboard, which the layout gives as `key`.
fn pressed(stage: &mut Stage<Socket>, place: KeyCode, key: &Key, down: bool) {
  stage.key(PhysicalKey::Code(place), key, down, ModifiersState::empty());
}

/// The top left corner of the world that the view of the stage shows, in units.
fn corner(stage: &Stage<Socket>) -> [f64; 2] {
  let [scale, _, _, _, x, y] = stage.play().view().matrix();
  [-x / scale, -y / scale]
}

/// Says whether two corners are the same, but for the error of a float.
fn near(got: [f64; 2], want: [f64; 2]) -> bool {
  got.iter().zip(want).all(|(got, want)| (got - want).abs() < 1e-6)
}

/// Waits for the next task of the page. WebGL2 tells that the GPU ended a copy only between two
/// tasks of the page, so a wait in one task never ends.
async fn later() {
  let tick = js_sys::Promise::new(&mut |done, _| {
    web_sys::window()
      .expect("the page has a window")
      .set_timeout_with_callback(&done)
      .expect("the page sets a timeout");
  });
  JsFuture::from(tick).await.expect("a timeout of the page resolves");
}

/// The open list of the modes of the menu draws over the help of the keys on the WebGL2 of the
/// page: the back of the lit mode in red, the chosen mode in grey, and the name of each mode with
/// the glyphs of the browser in its row.
#[wasm_bindgen_test]
async fn the_webgl2_of_the_page_draws_the_open_list_of_the_modes_of_the_menu() {
  let (device, queue) = webgl().await;
  let font = CanvasFont::new().expect("the page gives a canvas with a 2D context");
  let map = Map { blocks: &[], ramps: &[], ..FIRST };
  let mut screen = Screen::new(Painter::new(device.clone(), queue.clone(), FORMAT, font));
  let players = [Member { id: Id(1), name: "Hello".to_owned() }];
  let limits = Limits { kills: 20, score: 200 };
  let roster = Roster {
    me: Id(1),
    players: &players,
    role: 1,
    team: None,
    mode: Mode::DeathMatch,
    limits,
    map: FIRST,
  };
  let mut menu = Menu::default();
  let at = [400.0, 241.0];
  menu.press(at, roster);
  menu.release(at, roster, &mut Options::default());
  menu.key(PhysicalKey::Code(KeyCode::ArrowDown), &Key::Named(NamedKey::ArrowDown));
  let (view, shown) = (View::new(&map, [700, 500]), Shown::default());
  let pixels = painted(&device, &queue, [700, 500], |target| {
    screen.menu(&view, &shown, &menu, (roster, Options::default()), target);
  })
  .await;
  let at = |x: usize, y: usize| pixels[y * 700 + x];
  assert_eq!(at(530, 280), [0x76, 0x34, 0x34, 255]);
  assert_eq!(at(530, 261), [0x2c, 0x2c, 0x2c, 255]);
  for top in [252, 271, 290, 309, 328] {
    let ink = (top..top + 17).flat_map(|y| (318..420).map(move |x| (x, y)));
    assert!(ink.filter(|&(x, y)| at(x, y)[0] > 200).count() > 20, "the row at {top}");
  }
}
