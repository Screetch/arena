use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use arena_protocol::{
  Answer, Client, Member, Mode, Room, RoomId, Server, Settings, VERSION, Welcome,
};
use arena_sim::clip::Clip;
use arena_sim::map::FIRST;
use arena_sim::moves::{
  Burst, Fighter, Flag, Id, Intents, Key as Move, Limits, PackKind, Placing, SPAWNS, Spray, Team,
  TeamPoints, World,
};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

use super::{FEET, Play, Shown};
use crate::cells::Patch;
use crate::font::Font;
use crate::hit::corner;
use crate::hud::{HEALTH_LOOK, health};
use crate::menu::Quality;
use crate::notes::Tally;
use crate::online::fake::{End, Faults, Net, Script};
use crate::online::{Heard, Transport};
use crate::picture::Mark;
use crate::sample::mul;
use crate::scores::{Board, Scores};
use crate::sprites::{Drawn, FIGURE, Frame, PACK, Sprite, figure, flag};
use crate::streak;

/// A frame of a window of 1600 by 1000 pixels at the best quality, as the bar of life draws it.
const HIGH: Frame = Frame { screen: [1600.0, 1000.0], time: 0.0, quality: Quality::High };

type Shared<T> = Rc<RefCell<T>>;

/// A key as the window gives it: its place on the keyboard, and the key that the layout gives
/// there.
type Pressed = (PhysicalKey, Key);

fn named(place: KeyCode, key: NamedKey) -> Pressed {
  (PhysicalKey::Code(place), Key::Named(key))
}

fn letter(place: KeyCode, text: &str) -> Pressed {
  (PhysicalKey::Code(place), Key::Character(text.into()))
}

/// Holds or lets go `key` on `play`, and says whether the play takes it.
fn give<T: Transport>(play: &mut Play<T>, (place, key): &Pressed, pressed: bool) -> bool {
  play.key(*place, key, pressed)
}

/// A play on a window of `size` pixels, on a server with no delay and no loss.
fn online(size: [u32; 2]) -> (Play<End>, Shared<Net>) {
  let net = Net::new(Faults::default());
  let mut play = Play::new(size, Net::end(&net));
  play.join("Player", true);
  play.choose(1);
  (play, net)
}

/// A play that got its first state, whose fighter rose at the first of the [`SPAWNS`].
fn joined(size: [u32; 2]) -> (Play<End>, Shared<Net>) {
  let (mut play, net) = online(size);
  play_steps(&mut play, &net, 3);
  net.borrow_mut().rise_at(Id(1), 1, SPAWNS[0]);
  play_steps(&mut play, &net, 3);
  (play, net)
}

fn fighter<T: Transport>(play: &Play<T>) -> &Fighter {
  play.session.me().expect("the client predicts its fighter")
}

/// Plays `steps` steps, one frame of the client and one step of the server for each. The first
/// frame owes half a step, so that each later frame owes one step whatever the rounding of its
/// time.
fn play_steps<T: Transport>(play: &mut Play<T>, net: &Shared<Net>, steps: u32) {
  let start = if let Some(last) = play.last {
    last
  } else {
    play.frame(-0.5 / 40.0, Quality::High);
    0.0
  };
  for step in 1..=steps {
    play.frame(start + f64::from(step) / 40.0, Quality::High);
    net.borrow_mut().step();
  }
}

/// A transport that keeps what each call of [`Transport::heard`] gave.
struct Tape {
  end: End,
  heard: Shared<Vec<Vec<Heard>>>,
}

impl Transport for Tape {
  fn open(&mut self) {
    self.end.open();
  }

  fn send(&mut self, bytes: Vec<u8>) {
    self.end.send(bytes);
  }

  fn heard(&mut self) -> Vec<Heard> {
    let heard = self.end.heard();
    self.heard.borrow_mut().push(heard.clone());
    heard
  }
}

#[test]
fn a_play_shows_the_map_alone_until_the_server_gives_its_fighter() {
  let (mut play, net) = online([1600, 1000]);
  play_steps(&mut play, &net, 2);
  assert_eq!((play.sprites(HIGH, 0.0), play.names()), (vec![], vec![]));
  assert_eq!((play.connected(), play.title().as_str()), (true, "arena: connected"));
  play_steps(&mut play, &net, 1);
  let (mine, theirs) = (fighter(&play), net.borrow_mut().world().fighters()[&Id(1)].clone());
  assert_eq!(mine, &theirs);
  assert_eq!((mine.x, mine.role, mine.weapon), (SPAWNS[5][0], 1, 1));
  assert_eq!(play.view().size(), [1600, 1000]);
}

#[test]
fn the_time_of_the_window_plays_40_steps_a_second_and_at_most_5_in_a_frame() {
  let script = Script::new();
  let answer = Answer::Joined { player: Id(1) };
  let welcome = Server::Welcome(Welcome { version: VERSION, answer }).encode();
  let settings = Settings::new("Quiet Harbor".to_owned());
  let room = Room { id: RoomId(1), settings, creator: String::new(), players: 1 };
  let entered = Heard::Message(Server::Entered(room).encode());
  script.borrow_mut().heard.push_back(vec![Heard::Opened, Heard::Message(welcome), entered]);
  let mut play = Play::new([1600, 1000], Rc::clone(&script));
  play.join("Player", true);
  let steps = |script: &Shared<Script>| match script.borrow().sent.last() {
    Some(Client::Intents(steps)) => steps.sequence,
    _ => 0,
  };
  for (now, played) in [(1.0, 0), (1.0625, 2), (1.125, 5), (11.125, 10), (11.1375, 10), (11.15, 11)]
  {
    play.frame(now, Quality::High);
    assert_eq!(steps(&script), played, "{now}");
  }
}

/// The places of W, A, S and D move the fighter, as the arrows do, whatever character the layout
/// gives there: W, A, S and D on a QWERTY keyboard, Z, Q, S and D on an AZERTY one. The characters
/// W and A at other places move nothing.
#[test]
fn the_arrows_and_the_places_of_w_a_s_d_move_the_fighter_on_each_layout() {
  let (mut play, net) = joined([1600, 1000]);
  play_steps(&mut play, &net, 30);
  for (key, way) in [
    (named(KeyCode::ArrowRight, NamedKey::ArrowRight), 1.0),
    (letter(KeyCode::KeyD, "D"), 1.0),
    (named(KeyCode::ArrowLeft, NamedKey::ArrowLeft), -1.0),
    (letter(KeyCode::KeyA, "a"), -1.0),
    (letter(KeyCode::KeyA, "q"), -1.0),
  ] {
    let x = fighter(&play).x;
    assert!(give(&mut play, &key, true));
    play_steps(&mut play, &net, 10);
    assert!(give(&mut play, &key, false));
    play_steps(&mut play, &net, 10);
    assert!((fighter(&play).x - x) * way > 0.0, "{key:?}");
  }
  let up = named(KeyCode::ArrowUp, NamedKey::ArrowUp);
  for key in [up, letter(KeyCode::KeyW, "w"), letter(KeyCode::KeyW, "z")] {
    give(&mut play, &key, true);
    play_steps(&mut play, &net, 8);
    give(&mut play, &key, false);
    assert!(fighter(&play).y < 1700.0, "{key:?}");
    play_steps(&mut play, &net, 60);
  }
  for key in [named(KeyCode::ArrowDown, NamedKey::ArrowDown), letter(KeyCode::KeyS, "s")] {
    give(&mut play, &key, true);
    play_steps(&mut play, &net, 4);
    let body = fighter(&play).figure().named("spr").and_then(Clip::label);
    assert_eq!(body, Some("sit"), "{key:?}");
    give(&mut play, &key, false);
    play_steps(&mut play, &net, 4);
  }
  for key in [letter(KeyCode::KeyZ, "w"), letter(KeyCode::KeyQ, "a")] {
    assert!(!give(&mut play, &key, true), "{key:?}");
    assert_eq!(play.intents.keys, [false; 5], "{key:?}");
    assert!(!give(&mut play, &key, false), "{key:?}");
  }
  let escape = named(KeyCode::Escape, NamedKey::Escape);
  assert!(!give(&mut play, &escape, true) && !give(&mut play, &escape, false));
  play_steps(&mut play, &net, 4);
  assert!(play.playing());
}

/// Space, Shift and 0 of the numpad play the special. 1, 2 and 3 of the row and of the numpad take
/// a weapon by their place, whatever character the layout or Num Lock gives there. The wheel takes
/// a weapon too. C is no key of the play: it asks no role, and the fighter keeps its role and its
/// weapon.
#[test]
fn the_keys_of_the_special_and_of_the_weapons_and_the_wheel_take_a_weapon_and_c_takes_nothing() {
  let (mut play, net) = joined([1600, 1000]);
  play_steps(&mut play, &net, 30);
  for key in [
    named(KeyCode::Space, NamedKey::Space),
    named(KeyCode::ShiftLeft, NamedKey::Shift),
    letter(KeyCode::Numpad0, "0"),
    named(KeyCode::Numpad0, NamedKey::Insert),
  ] {
    assert!(give(&mut play, &key, true));
    play_steps(&mut play, &net, 1);
    assert!(give(&mut play, &key, false));
    assert!((fighter(&play).energy - 40.0).abs() < 1e-9, "{key:?}");
    play_steps(&mut play, &net, 59);
  }
  let weapon = |play: &mut Play<End>| {
    play_steps(play, &net, 1);
    fighter(play).weapon
  };
  for (key, taken) in [
    (letter(KeyCode::Digit2, "2"), 2),
    (letter(KeyCode::Numpad3, "3"), 3),
    (letter(KeyCode::Digit1, "&"), 1),
    (named(KeyCode::Numpad2, NamedKey::ArrowDown), 2),
    (letter(KeyCode::Numpad1, "1"), 1),
    (letter(KeyCode::Digit3, "\""), 3),
    (letter(KeyCode::Numpad2, "2"), 2),
  ] {
    assert!(give(&mut play, &key, true) && give(&mut play, &key, false));
    assert_eq!(weapon(&mut play), taken, "{key:?}");
  }
  play.wheel(true);
  assert_eq!(weapon(&mut play), 3);
  play.wheel(false);
  assert_eq!(weapon(&mut play), 2);
  assert!(
    !give(&mut play, &letter(KeyCode::KeyC, "C"), true)
      && !give(&mut play, &letter(KeyCode::KeyC, "c"), false)
  );
  assert_eq!(weapon(&mut play), 2);
  assert_eq!((play.intents.role, fighter(&play).role, fighter(&play).slot), (1, 1, 2));
  assert!(
    !give(&mut play, &letter(KeyCode::KeyX, "x"), true)
      && !give(&mut play, &named(KeyCode::Enter, NamedKey::Enter), true)
  );
}

#[test]
fn plus_and_minus_zoom_and_the_fighter_aims_at_the_pointer() {
  let (mut play, net) = joined([1600, 1000]);
  assert!(give(&mut play, &letter(KeyCode::Equal, "+"), true));
  assert!(!give(&mut play, &letter(KeyCode::Equal, "+"), false));
  assert!((play.view().scale() - 2f64.powf(0.25)).abs() < 1e-12);
  assert!(give(&mut play, &letter(KeyCode::Minus, "-"), true));
  play.resize([800, 500]);
  play.point([400.0, 100.0]);
  let [left, top] = play.camera;
  play_steps(&mut play, &net, 1);
  let fighter_now = fighter(&play);
  assert!(
    (fighter_now.aim_x - left - 800.0).abs() < 1e-9
      && (fighter_now.aim_y - top - 200.0).abs() < 1e-9
  );
  play.button(true);
  play_steps(&mut play, &net, 1);
  assert!(fighter(&play).pressed);
  play.button(false);
  play_steps(&mut play, &net, 1);
  assert!(!fighter(&play).pressed);
}

/// A view wider and higher than the map centres the camera on it, and the camera moves a quarter
/// of the way at the first step that has the fighter.
#[test]
#[expect(clippy::float_cmp, reason = "the camera moves by exact quarters")]
fn a_view_larger_than_the_map_centres_the_camera() {
  let (mut play, net) = online([4800, 1000]);
  for _ in 0..4 {
    assert!(give(&mut play, &letter(KeyCode::Minus, "-"), true));
  }
  assert_eq!(play.view().shown(), [9600.0, 2000.0]);
  play_steps(&mut play, &net, 3);
  assert_eq!(play.camera, [-600.0, 525.0]);
}

/// The view of a spectator wider and higher than the map stays centred on it, whatever key of a
/// move he holds.
#[test]
fn a_view_of_a_spectator_larger_than_the_map_stays_centred() {
  let (mut play, net) = watching([4800, 1000]);
  for _ in 0..4 {
    assert!(give(&mut play, &letter(KeyCode::Minus, "-"), true));
  }
  give(&mut play, &letter(KeyCode::KeyD, "d"), true);
  play_steps(&mut play, &net, 2);
  let level = [FIRST.width, FIRST.height].map(f64::from);
  let centre = [0, 1].map(|axis| (level[axis] - play.view().shown()[axis]) / 2.0);
  assert_eq!((play.watching(), play.camera), (true, centre));
}

#[test]
fn a_frame_measures_the_stuck_shots_the_stains_the_figure_the_shots_the_effects_and_the_drops() {
  let (mut play, net) = joined([1600, 1000]);
  play_steps(&mut play, &net, 30);
  play.point([500.0, 1000.0]);
  play.button(true);
  play_steps(&mut play, &net, 2);
  play.button(false);
  play_steps(&mut play, &net, 60);
  let burst = |spray, count, at| Burst { spray, count, at, rotation: 0.0, by: None };
  for (spray, count, at) in [
    (Spray::Splash, 3, [300.0, 1700.0]),
    (Spray::Embers, 3, [300.0, 300.0]),
    (Spray::Splash, 1, [4000.0, 1000.0]),
  ] {
    net.borrow_mut().world().burst(burst(spray, count, at));
  }
  play_steps(&mut play, &net, 46);
  give(&mut play, &named(KeyCode::Space, NamedKey::Space), true);
  play_steps(&mut play, &net, 6);
  let sprites = play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High).sprites;
  let drawn = characters(&sprites);
  let figure = drawn.iter().position(|drawn| drawn.look == FIGURE).expect("the figure shows");
  let scene = play.session.scene().expect("the scene");
  let counts = [scene.stuck.len(), scene.drops.stamps().len(), scene.effects.len()];
  assert_eq!((counts, scene.drops.live().len()), ([1, 3, 3], 4));
  assert_eq!(figure, 4, "the stuck arrow and the stains lie under the figure");
  assert_eq!(drawn.len(), figure + 2 + 3 + 2, "2 drops lie out of the view and show nothing");
}

/// The player walks onto the heal of the spot at x 700 of the server: the frame shows the packs of
/// the server near the camera, then, from the step at which the client predicts it, the take of
/// that heal in place of the heal, until the clip of the take ends.
#[test]
fn a_frame_shows_the_packs_near_the_camera_and_the_take_of_a_heal() {
  let (mut play, net) = online([1600, 1000]);
  net.borrow_mut().world().place(Placing::Spots);
  play_steps(&mut play, &net, 3);
  net.borrow_mut().rise_at(Id(1), 1, SPAWNS[0]);
  play_steps(&mut play, &net, 3);
  let shown = |play: &mut Play<End>| {
    let sprites = play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High).sprites;
    let scene = play.session.scene().expect("the scene");
    let packs = characters(&sprites).into_iter().filter(|drawn| drawn.look == PACK).count();
    (scene.packs.len(), scene.takes.len(), packs)
  };
  let mut seen = Vec::new();
  for step in 0..100 {
    give(&mut play, &named(KeyCode::ArrowRight, NamedKey::ArrowRight), step < 47);
    give(&mut play, &named(KeyCode::ArrowUp, NamedKey::ArrowUp), (27..37).contains(&step));
    seen.push(shown(&mut play));
    net.borrow_mut().step();
  }
  seen.dedup();
  assert_eq!(seen, [(0, 0, 0), (5, 0, 2), (4, 1, 2), (4, 0, 1)], "the heal at x 1500 shows too");
}

/// A fighter of the server strikes the fighter of the player with lightnings: the frame shows the
/// life of the server for each fighter, the life of the player too, and the bar of that life over
/// the fighter of the player alone.
#[test]
fn each_fighter_shows_the_life_that_the_server_gives_it_and_the_player_his_own_bar() {
  const OTHER: Id = Id(9);
  let (mut play, net) = joined([1600, 1000]);
  net.borrow_mut().rise_at(OTHER, 3, SPAWNS[0]);
  let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0];
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  assert!(net.borrow_mut().world().intend(OTHER, firing));
  play_steps(&mut play, &net, 40);
  let shown = play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High);
  let scene = play.session.scene().expect("the scene");
  let lives = |fighters: &BTreeMap<Id, Fighter>| {
    fighters.iter().map(|(&id, fighter)| (id, fighter.life)).collect::<Vec<_>>()
  };
  assert_eq!(lives(&scene.fighters), [(Id(1), 40), (OTHER, 100)]);
  assert_eq!(fighter(&play).life, 30, "the prediction runs ahead of the shown step");
  let mine = &scene.fighters[&Id(1)];
  let bar = health(mine.life, mine.most(), [mine.x, mine.y], play.view().matrix(), HIGH);
  let bars: Vec<_> =
    characters(&shown.sprites).into_iter().filter(|drawn| drawn.look == HEALTH_LOOK).collect();
  assert_eq!(bars, [bar.as_ref().expect("the bar of the player shows")]);
  let names = &shown.names;
  assert_eq!(names.iter().map(|named| named.name.as_str()).collect::<Vec<_>>(), ["Player"]);
}

/// The pointer of the game shows at the pointer of the window while it stands over the play. A held
/// bow charges it, a release shows its first frame again at once, and the wheel shows for 20 steps
/// after each change of the weapon.
#[test]
fn the_pointer_of_the_game_follows_the_window_with_its_charge_and_its_wheel() {
  let (mut play, net) = joined([1600, 1000]);
  let now = |play: &Play<End>| play.last.unwrap_or(0.0);
  assert_eq!(play.frame(now(&play), Quality::High).pointer, None);
  play.point([800.0, 500.0]);
  play_steps(&mut play, &net, 30);
  let rest =
    play.frame(now(&play), Quality::High).pointer.expect("the pointer shows over the play");
  assert_eq!((rest.patch.x0, rest.patch.y0), (723.0, 424.0));
  play.button(true);
  play_steps(&mut play, &net, 10);
  assert_ne!(
    play.frame(now(&play), Quality::High).pointer.as_ref(),
    Some(&rest),
    "the bow charges"
  );
  play.button(false);
  assert_eq!(
    play.frame(now(&play), Quality::High).pointer.as_ref(),
    Some(&rest),
    "a release ends the charge"
  );
  play_steps(&mut play, &net, 60);
  assert!(give(&mut play, &letter(KeyCode::Digit2, "2"), true));
  play_steps(&mut play, &net, 19);
  assert_ne!(
    play.frame(now(&play), Quality::High).pointer.as_ref(),
    Some(&rest),
    "the wheel shows"
  );
  play_steps(&mut play, &net, 1);
  assert_eq!(
    play.frame(now(&play), Quality::High).pointer.as_ref(),
    Some(&rest),
    "the wheel hides"
  );
  play.leave_window();
  assert_eq!(play.frame(now(&play), Quality::High).pointer, None);
}

#[test]
fn two_clients_that_get_the_same_messages_show_the_same_cells() {
  const OTHER: Id = Id(9);
  let net = Net::new(Faults { delay: 3, spread: 2, loss: 0.1 });
  net.borrow_mut().rise_at(Id(1), 1, SPAWNS[0]);
  net.borrow_mut().rise_at(OTHER, 1, SPAWNS[0]);
  let heard = Rc::new(RefCell::new(Vec::new()));
  let mut one = Play::new([1600, 1000], Tape { end: Net::end(&net), heard: Rc::clone(&heard) });
  let script = Script::new();
  let mut two = Play::new([1600, 1000], Rc::clone(&script));
  one.join("One", true);
  two.join("Two", true);
  one.choose(1);
  two.choose(1);
  let (mut figures, mut effects) = (0, 0);
  for step in 0..300 {
    let mut keys = [false; 5];
    keys[Move::Special as usize] = step % 50 == 12;
    let intents =
      Intents { keys, aim: [600.0, 1500.0], button: step % 20 < 3, slot: 1, role: 1, team: None };
    assert!(net.borrow_mut().world().intend(OTHER, intents));
    hold(&mut one, step);
    hold(&mut two, step);
    let now = f64::from(step) / 40.0;
    let drawn = one.frame(now, Quality::High);
    script.borrow_mut().heard.extend(heard.borrow_mut().drain(..));
    assert_eq!(two.frame(now, Quality::High), drawn, "step {step}");
    let shown = characters(&drawn.sprites);
    figures = figures.max(shown.into_iter().filter(|drawn| drawn.look == FIGURE).count());
    effects += one.session.scene().map_or(0, |scene| scene.effects.len());
    net.borrow_mut().step();
  }
  assert_eq!(figures, 2);
  assert!(effects > 0);
}

/// The fighter of no client that kills the fighter of the player in [`killed`].
const OTHER: Id = Id(9);

/// A play whose fighter a fighter of the server of the role 3, under `name` if any, killed with
/// lightnings at the last frame, and the intents of the killer.
fn killed(name: Option<&str>) -> (Play<End>, Shared<Net>, Intents) {
  let (mut play, net) = joined([1600, 1000]);
  net.borrow_mut().rise_at(OTHER, 3, SPAWNS[0]);
  if let Some(name) = name {
    net.borrow_mut().name(OTHER, name);
  }
  let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0];
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  assert!(net.borrow_mut().world().intend(OTHER, firing));
  let mut steps = 0;
  while play.frame(play.last.unwrap_or(0.0), Quality::High).down.is_none() {
    play_steps(&mut play, &net, 1);
    steps += 1;
    assert!(steps < 100, "the fighter of the player dies");
  }
  (play, net, firing)
}

/// In [`Mode::TeamDeathMatch`], the roster gives the team of the next rise of the fighter of the
/// player, blue, the team of his fighter. He asks the red team: the roster gives it at once, the
/// intents of the next step alone carry the ask, and the world that the client predicts keeps it
/// after that step. The split of a change of the mode takes the ask away, so the roster gives the
/// blue team of the split, and in [`Mode::DeathMatch`] it gives no team.
#[test]
fn an_ask_of_a_team_goes_in_one_step_and_the_roster_gives_the_team_of_the_next_rise() {
  let (mut play, net) = joined([1600, 1000]);
  let team = |play: &Play<End>| play.roster().and_then(|roster| roster.team);
  assert_eq!(team(&play), None);
  net.borrow_mut().world().play(Mode::TeamDeathMatch);
  play_steps(&mut play, &net, 10);
  assert_eq!(team(&play), Some(Team::Blue));
  play.choose_team(Team::Red);
  assert_eq!((play.intents.team, team(&play)), (Some(Team::Red), Some(Team::Red)));
  play_steps(&mut play, &net, 1);
  assert_eq!((play.intents.team, team(&play)), (None, Some(Team::Red)));
  play_steps(&mut play, &net, 10);
  let fought = net.borrow_mut().world().fighters()[&Id(1)].team;
  assert_eq!((fought, team(&play)), (Some(Team::Blue), Some(Team::Red)));
  net.borrow_mut().world().play(Mode::CaptureTheFlag);
  play_steps(&mut play, &net, 10);
  assert_eq!(team(&play), Some(Team::Blue));
  net.borrow_mut().world().play(Mode::DeathMatch);
  play_steps(&mut play, &net, 10);
  assert_eq!(team(&play), None);
}

/// The fighter of the player, killed in the role 1 while its player asks the role 2 on the menu,
/// rises in the role 2 with its first weapon, and the pointer of the game shows its round aim with
/// no wheel, as long after the rise. The wheel shows once the player takes a weapon, by its key or
/// by the wheel of the mouse.
#[test]
fn a_rise_in_a_new_role_shows_no_wheel_and_a_weapon_taken_shows_it() {
  let (mut play, net, _) = killed(None);
  net.borrow_mut().leave(OTHER);
  play.choose(2);
  play.point([800.0, 500.0]);
  let mut steps = 0;
  while fighter(&play).downed() {
    play_steps(&mut play, &net, 1);
    steps += 1;
    assert!(steps < 200, "the fighter of the player rises");
  }
  assert_eq!((fighter(&play).role, fighter(&play).slot), (2, 1));
  let pointer = |play: &mut Play<End>| play.frame(play.last.unwrap_or(0.0), Quality::High).pointer;
  play_steps(&mut play, &net, 8);
  let risen = pointer(&mut play);
  play_steps(&mut play, &net, 30);
  let round = pointer(&mut play);
  assert!(round.is_some());
  assert_eq!(risen, round);
  assert!(give(&mut play, &letter(KeyCode::Digit2, "2"), true));
  play_steps(&mut play, &net, 1);
  assert_eq!(fighter(&play).slot, 2);
  assert_ne!(pointer(&mut play), round);
  play_steps(&mut play, &net, 30);
  assert_eq!(pointer(&mut play), round);
  play.wheel(true);
  play_steps(&mut play, &net, 1);
  assert_eq!(fighter(&play).slot, 3);
  assert_ne!(pointer(&mut play), round);
}

/// A killer that no name names shows the death of the fighter of the player as one with no killer,
/// and the camera stays on the fighter of the player.
#[test]
fn a_killer_with_no_name_shows_the_death_as_one_with_no_killer() {
  let (mut play, net, _) = killed(None);
  play_steps(&mut play, &net, 40);
  assert_eq!(
    play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High).down,
    Some(super::Down { killer: None })
  );
  let (width, mine) = (play.view().shown()[0], fighter(&play).x);
  let followed = super::framed(mine - width / 2.0, width, f64::from(FIRST.width));
  assert!((play.camera[0] - followed).abs() < 1.0);
}

/// A named fighter of the server kills the fighter of the player with lightnings. While the shown
/// step holds his fighter down, the frame shows the death screen with the name of the killer, his
/// fighter, its name and his bar at half opacity, and the camera follows the killer. The killer
/// then leaves: the screen keeps its name, and the camera comes back to the fighter of the player,
/// which rises after 100 steps down with no screen.
#[test]
fn the_player_whose_fighter_is_killed_sees_his_killer_until_his_fighter_rises() {
  let (mut play, net, firing) = killed(Some("Killer"));
  let mut walk = Intents { button: false, ..firing };
  walk.keys[Move::Right as usize] = true;
  assert!(net.borrow_mut().world().intend(OTHER, walk));
  play_steps(&mut play, &net, 20);
  assert!(net.borrow_mut().world().intend(OTHER, Intents { keys: [false; 5], ..walk }));
  play_steps(&mut play, &net, 30);
  let shown = play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High);
  let killer = Some(super::Down { killer: Some("Killer".to_owned()) });
  assert_eq!(shown.down, killer);
  let scene = play.session.scene().expect("the scene");
  let (mine, other) = (&scene.fighters[&Id(1)], &scene.fighters[&OTHER]);
  assert_eq!((mine.life, mine.opacity(), other.opacity()), (0, 0.5, 1.0));
  let opacities: Vec<f64> = shown.names.iter().map(|named| named.opacity).collect();
  assert_eq!(opacities, [0.5, 1.0]);
  let matrix = play.view().matrix();
  let bar = health(mine.life, mine.most(), [mine.x, mine.y], matrix, HIGH);
  let bars: Vec<_> =
    characters(&shown.sprites).into_iter().filter(|drawn| drawn.look == HEALTH_LOOK).collect();
  assert_eq!(bars, [&bar.expect("the bar shows").faded(0.5)]);
  let width = play.view().shown()[0];
  let watched = super::framed(other.x - width / 2.0, width, f64::from(FIRST.width));
  assert!(other.x - mine.x > 200.0 && (play.camera[0] - watched).abs() < 1.0, "{other:?}");
  net.borrow_mut().leave(OTHER);
  play_steps(&mut play, &net, 25);
  assert_eq!(play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High).down, killer);
  let mine = fighter(&play).x;
  let followed = super::framed(mine - width / 2.0, width, f64::from(FIRST.width));
  assert!((play.camera[0] - followed).abs() < 1.0);
  play_steps(&mut play, &net, 40);
  let shown = play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High);
  let mine = &play.session.scene().expect("the scene").fighters[&Id(1)];
  assert_eq!((shown.down, mine.life, mine.opacity()), (None, 100, 1.0));
}

/// A player of the role 3 fires lightnings at a fighter of the server that stands at his side,
/// until the frame shows "HIT!": the counter stands on its stage about the feet of his fighter, at
/// the scale of the view.
#[test]
#[expect(clippy::float_cmp, reason = "the matrix is the same product of the same doubles")]
fn a_hit_of_the_player_shows_the_counter_about_the_feet_of_his_fighter() {
  let (mut play, net) = joined([1600, 1000]);
  net.borrow_mut().rise_at(OTHER, 1, SPAWNS[0]);
  for key in [letter(KeyCode::KeyC, "c"), letter(KeyCode::KeyC, "c"), letter(KeyCode::Digit2, "2")]
  {
    give(&mut play, &key, true);
  }
  play.button(true);
  let mut steps = 0;
  let hit = loop {
    let scale = play.view().scale();
    let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0];
    play.point([0, 1].map(|axis| (aim[axis] - play.camera[axis]) * scale));
    play_steps(&mut play, &net, 1);
    if let Some(hit) = play.frame(play.last.unwrap_or(0.0), Quality::High).hit {
      break hit;
    }
    steps += 1;
    assert!(steps < 200, "a lightning strikes the other fighter");
  };
  let mine = fighter(&play);
  let [x, y] = corner([mine.x, mine.y], [FIRST.width, FIRST.height].map(f64::from));
  assert_eq!(hit.matrix, mul(play.view().matrix(), [1.0, 0.0, 0.0, 1.0, x, y]));
  assert_eq!(hit.clip.frame(), 2);
}

/// A player of the role 3 fires lightnings at a fighter of the server that stands at his side,
/// until his kill, the first of the round, shows the image of its level: the characters of the
/// second frame of its clip, on the stage of the message of a kill.
#[test]
fn the_first_kill_of_the_player_shows_the_image_of_its_level() {
  let (mut play, net) = joined([1600, 1000]);
  net.borrow_mut().rise_at(OTHER, 1, SPAWNS[0]);
  for key in [letter(KeyCode::KeyC, "c"), letter(KeyCode::KeyC, "c"), letter(KeyCode::Digit2, "2")]
  {
    give(&mut play, &key, true);
  }
  play.button(true);
  let mut steps = 0;
  let (shown, now) = loop {
    let scale = play.view().scale();
    let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0];
    play.point([0, 1].map(|axis| (aim[axis] - play.camera[axis]) * scale));
    play_steps(&mut play, &net, 1);
    let now = play.last.unwrap_or(0.0);
    let shown = play.frame(now, Quality::High);
    if shown.streak.is_some() {
      break (shown, now);
    }
    steps += 1;
    assert!(steps < 400, "a lightning kills the other fighter");
  };
  let clip = play.session.scene().expect("the scene").image.expect("the image").clone();
  assert_eq!((clip.frame(), clip.named("msg").map(Clip::frame)), (2, Some(1)));
  let size = play.view().size();
  let frame = Frame { screen: size.map(f64::from), time: now % 1000.0, quality: Quality::High };
  assert_eq!(shown.streak, streak::characters(&clip, streak::stage(size), frame));
}

/// Holds the keys of the step `step` of a player that runs and shoots.
fn hold<T: Transport>(play: &mut Play<T>, step: u32) {
  give(play, &named(KeyCode::ArrowRight, NamedKey::ArrowRight), step % 60 < 30);
  play.button(step % 25 < 4);
}

/// A play whose fighter stands under the doom of the air at x 1894, with no key held.
fn under_doom() -> (Play<End>, Shared<Net>) {
  let (mut play, net) = online([1600, 1000]);
  net.borrow_mut().world().place(Placing::Air(PackKind::Doom));
  play_steps(&mut play, &net, 3);
  net.borrow_mut().rise_at(Id(1), 1, SPAWNS[0]);
  play_steps(&mut play, &net, 3);
  give(&mut play, &named(KeyCode::ArrowRight, NamedKey::ArrowRight), true);
  let mut ran = 0;
  while fighter(&play).x < 1830.0 {
    play_steps(&mut play, &net, 1);
    ran += 1;
    assert!(ran < 200, "the fighter runs to the doom");
  }
  give(&mut play, &named(KeyCode::ArrowRight, NamedKey::ArrowRight), false);
  play_steps(&mut play, &net, 15);
  (play, net)
}

/// Plays steps, with a jump each 60, until the fighter is down as `down` says.
fn jump_until<T: Transport>(play: &mut Play<T>, net: &Shared<Net>, down: bool) {
  let mut step = 0;
  while fighter(play).downed() != down {
    give(play, &named(KeyCode::ArrowUp, NamedKey::ArrowUp), step % 60 < 3);
    play_steps(play, net, 1);
    step += 1;
    assert!(step < 400, "the fighter takes the doom and rises");
  }
  give(play, &named(KeyCode::ArrowUp, NamedKey::ArrowUp), false);
}

/// A player that asks the weapon 2 while his fighter is down sees it rise with its first weapon,
/// and takes the weapon 2 with its key once more.
#[test]
fn a_player_takes_a_weapon_again_with_its_key_once_his_fighter_rises() {
  let (mut play, net) = under_doom();
  jump_until(&mut play, &net, true);
  give(&mut play, &letter(KeyCode::Digit2, "2"), true);
  play_steps(&mut play, &net, 3);
  assert_eq!((fighter(&play).slot, fighter(&play).weapon), (1, 0));
  jump_until(&mut play, &net, false);
  play_steps(&mut play, &net, 3);
  assert_eq!((fighter(&play).slot, fighter(&play).weapon), (1, 1));
  give(&mut play, &letter(KeyCode::Digit2, "2"), true);
  play_steps(&mut play, &net, 3);
  assert_eq!((fighter(&play).slot, fighter(&play).weapon), (2, 2));
}

/// A player whose fighter took its weapon 2 and went down, and who pressed 1 while it was down,
/// sees it rise in the same role with its first weapon and the round aim of the pointer with no
/// wheel, as long after the rise: only a weapon that a fighter takes while it stands shows the
/// wheel.
#[test]
fn a_rise_in_the_same_role_after_a_key_pressed_while_down_shows_no_wheel() {
  let (mut play, net) = under_doom();
  play.point([800.0, 500.0]);
  give(&mut play, &letter(KeyCode::Digit2, "2"), true);
  play_steps(&mut play, &net, 3);
  assert_eq!(fighter(&play).slot, 2);
  jump_until(&mut play, &net, true);
  give(&mut play, &letter(KeyCode::Digit1, "1"), true);
  jump_until(&mut play, &net, false);
  assert_eq!((fighter(&play).role, fighter(&play).slot), (1, 1));
  let pointer = |play: &mut Play<End>| play.frame(play.last.unwrap_or(0.0), Quality::High).pointer;
  play_steps(&mut play, &net, 8);
  let risen = pointer(&mut play);
  play_steps(&mut play, &net, 30);
  let round = pointer(&mut play);
  assert!(round.is_some());
  assert_eq!(risen, round);
}

/// The player runs under the doom of the air at x 1894 and jumps into it: from the frame that shows
/// the take, each frame shows its line in the log, in the colour of a death of the player, with no
/// message of a kill.
#[test]
fn a_doom_that_the_player_takes_shows_its_line_in_the_log() {
  let (mut play, net) = under_doom();
  let (mut shown, mut least) = (Vec::new(), u32::MAX);
  for step in 0..400 {
    give(&mut play, &named(KeyCode::ArrowUp, NamedKey::ArrowUp), step % 60 < 3);
    let feed = play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High).feed;
    net.borrow_mut().step();
    assert!(feed.said().is_none());
    let line = |line: &crate::feed::Logged| {
      (line.subject.clone().unwrap_or_default(), line.verb, line.colour)
    };
    shown.push(feed.lines().iter().map(line).collect::<Vec<_>>());
    least = least.min(fighter(&play).life);
  }
  assert_eq!(least, 0);
  let first = shown.iter().position(|lines| !lines.is_empty()).expect("the take logs its line");
  let line = vec![("Player".to_owned(), "may R.I.P", [0xff, 0x81, 0x81])];
  assert!(first > 0 && shown[first..].iter().all(|lines| *lines == line), "{shown:?}");
}

/// The points at which the sprites of `shown` measure their clips, as their patches give them.
fn measured(shown: &Shown) -> u64 {
  let points = |patch: Patch| {
    let side = u64::from(patch.points);
    u64::from(patch.columns) * u64::from(patch.rows) * side * side
  };
  characters(&shown.sprites).into_iter().map(|drawn| points(drawn.patch)).sum()
}

/// The characters of `sprites`, in their order, with no halo.
fn characters<'a>(sprites: &'a [Sprite]) -> Vec<&'a Drawn> {
  let drawn = |sprite: &'a Sprite| match sprite {
    Sprite::Cells(drawn) => Some(drawn),
    Sprite::Halo(_) | Sprite::Living { .. } => None,
  };
  sprites.iter().filter_map(drawn).collect()
}

/// Seven fighters of the server fight about the fighter of the player, with their shots, their
/// effects and their drops, on a small window that measures few cells, then on a window of 2880
/// by 1800 pixels. A frame of that scene measures the same cells at each quality, at 16 points in
/// each cell at High, 9 at Medium and 4 at Low.
#[test]
fn each_quality_measures_the_same_cells_of_a_busy_frame_at_fewer_points() {
  let (mut play, net) = joined([160, 100]);
  let others = [Id(2), Id(3), Id(4), Id(5), Id(6), Id(7), Id(8)];
  for (role, id) in [1, 2, 3].into_iter().cycle().zip(others) {
    net.borrow_mut().rise_at(id, role, SPAWNS[0]);
  }
  for step in 0..320_u32 {
    for (k, (role, id)) in (0_u32..).zip([1, 2, 3].into_iter().cycle().zip(others)) {
      let mut keys = [false; 5];
      keys[Move::Special as usize] = (step + k * 7) % 50 == 0;
      let aim = [SPAWNS[0][0] + 200.0 * f64::from(k) - 600.0, SPAWNS[0][1] - 100.0];
      let button = (step + k * 3) % 16 < 5;
      let slot = if role == 1 { 3 } else { 1 + u8::from(step % 40 >= 20) };
      assert!(
        net.borrow_mut().world().intend(id, Intents { keys, aim, button, slot, role, team: None })
      );
    }
    if step % 30 == 0 {
      let (spray, at) =
        (Spray::Splash, [SPAWNS[0][0] + f64::from(step) - 60.0, SPAWNS[0][1] - 109.0]);
      net.borrow_mut().world().burst(Burst { spray, count: 3, at, rotation: 0.0, by: None });
    }
    play.point([1440.0 + f64::from(step % 200), 800.0]);
    play.button(step % 12 < 4);
    play_steps(&mut play, &net, 1);
  }
  let mut more = 0;
  while play.session.scene().is_none_or(|scene| scene.shots.is_empty() || scene.effects.is_empty())
  {
    play_steps(&mut play, &net, 1);
    more += 1;
    assert!(more < 200, "the fight shows a shot and an effect");
  }
  play.resize([2880, 1800]);
  let now = play.last.unwrap_or(0.0);
  let shown =
    [Quality::High, Quality::Medium, Quality::Low].map(|quality| play.frame(now, quality));
  let cells = |shown: &Shown| {
    let drawn = characters(&shown.sprites).into_iter();
    drawn.map(|drawn| Patch { points: 0, ..drawn.patch }).collect::<Vec<_>>()
  };
  assert_eq!(cells(&shown[1]), cells(&shown[0]));
  assert_eq!(cells(&shown[2]), cells(&shown[0]));
  let scene = play.session.scene().expect("the scene");
  let counts =
    [scene.fighters.len(), scene.shots.len(), scene.effects.len(), scene.drops.live().len()];
  assert_eq!((counts, shown[0].sprites.len()), ([8, 5, 4, 19], 372));
  assert_eq!(shown.each_ref().map(measured), [16, 9, 4].map(|points| points * 164_074));
}

/// What the next frame of `play` shows of the scores: none, the button alone, or the board.
fn scores(play: &mut Play<End>) -> Option<Scores> {
  play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High).scores
}

/// Says whether the next frame of `play` shows the scores, and whether it shows their board.
fn opened(play: &mut Play<End>) -> Option<bool> {
  scores(play).map(|scores| matches!(scores, Scores::Open(_)))
}

/// The button of the scores shows from the first state of the room. The board shows in the next
/// frame while the pointer stands over the button and while the player holds Tab, and shuts in the
/// next frame once the pointer leaves the button or the window, once he lets Tab go, and once the
/// window loses the focus. A press over the button plays as anywhere else in the view.
#[test]
fn the_board_shows_while_the_pointer_stands_on_the_button_or_while_tab_is_held() {
  let (mut play, net) = online([2880, 1800]);
  let mut seen = vec![opened(&mut play)];
  play_steps(&mut play, &net, 3);
  seen.push(opened(&mut play));
  let tab = named(KeyCode::Tab, NamedKey::Tab);
  for event in [
    |play: &mut Play<End>| play.point([40.0, 40.0]),
    |play: &mut Play<End>| play.point([80.0, 40.0]),
    |play: &mut Play<End>| play.point([40.0, 40.0]),
    |play: &mut Play<End>| play.leave_window(),
  ] {
    event(&mut play);
    seen.push(opened(&mut play));
  }
  assert!(give(&mut play, &tab, true));
  seen.push(opened(&mut play));
  assert!(give(&mut play, &tab, false));
  seen.push(opened(&mut play));
  give(&mut play, &tab, true);
  play.away();
  seen.push(opened(&mut play));
  let (shut, open) = (Some(false), Some(true));
  assert_eq!(seen, [None, shut, open, shut, open, shut, open, shut, shut]);
  play.point([40.0, 40.0]);
  play.button(true);
  play_steps(&mut play, &net, 2);
  assert!(fighter(&play).pressed, "a press over the button presses the button of the fighter");
}

/// The name of a player of a room, and the role, the kills, the deaths, the score and the fall of
/// his fighter.
type Counted = (String, u8, u32, u32, i64, bool);

/// A fighter of the server strikes the fighter of the player with lightnings until it dies. At
/// each frame, the board shows the role, the kills, the deaths, the score and the fall of each
/// player of the roster as the state of the server at the shown step holds them, the most kills
/// first, and never as the prediction of the fighter of the player, which runs ahead of them.
#[test]
fn the_rows_of_the_board_follow_the_shown_state_of_the_server_and_not_the_prediction() {
  const OTHER: Id = Id(9);
  let (mut play, net) = joined([2880, 1800]);
  net.borrow_mut().name(OTHER, "Other");
  net.borrow_mut().rise_at(OTHER, 3, SPAWNS[0]);
  let members = [
    Member { id: Id(1), name: "Player".to_owned() },
    Member { id: OTHER, name: "Other".to_owned() },
  ];
  net.borrow_mut().roster(&members);
  let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0];
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  assert!(net.borrow_mut().world().intend(OTHER, firing));
  give(&mut play, &named(KeyCode::Tab, NamedKey::Tab), true);
  let (mut ahead, mut last): (bool, Vec<Counted>) = (false, Vec::new());
  for _ in 0..120 {
    let open = |scores| if let Some(Scores::Open(board)) = scores { Some(board) } else { None };
    let board = open(scores(&mut play)).expect("the board shows while Tab is held");
    let step = usize::try_from(board.step).expect("a step of a test");
    let world = World::from_state(FIRST, net.borrow().played[step - 1].state.clone());
    let mut decided: Vec<Counted> = members
      .iter()
      .map(|member| match world.fighters().get(&member.id) {
        Some(fighter) => {
          let (role, kills, deaths) = (fighter.role, fighter.kills, fighter.deaths);
          (member.name.clone(), role, kills, deaths, fighter.score(), fighter.downed())
        }
        None => (member.name.clone(), 0, 0, 0, 0, false),
      })
      .collect();
    decided.sort_by_key(|row| std::cmp::Reverse(row.2));
    let rows: Vec<Counted> = board
      .rows
      .iter()
      .map(|row| (row.name.clone(), row.role, row.kills, row.deaths, row.score, row.dead))
      .collect();
    assert_eq!(rows, decided, "step {step}");
    let mine = rows.iter().find(|row| row.0 == "Player").map_or(0, |row| row.3);
    ahead |= fighter(&play).deaths > mine;
    last = rows;
    net.borrow_mut().step();
  }
  assert!(ahead, "the prediction counts the death before the shown step");
  let counted: Vec<(&str, u32, u32, bool)> =
    last.iter().map(|row| (row.0.as_str(), row.2, row.3, row.5)).collect();
  assert_eq!(counted, [("Other", 1, 0, false), ("Player", 0, 1, true)]);
}

/// Two fighters stand at the first of the [`SPAWNS`] when their room changes to
/// [`Mode::TeamDeathMatch`] and ends its rounds at 1 kill: the fighter of the blue team on the
/// server strikes the fighter of the player, in the red team, until it dies, which ends the round.
/// At each frame, the board holds the points of each team, the seconds left of the pause and the
/// team of each row as the state of the server at the shown step holds them, the blue team first.
/// With no pointer over the button and no Tab, the board shows during the whole pause, whose
/// seconds fall from 20 to 1, and shuts at the next round, whose points start again from 0.
#[test]
fn a_board_of_teams_follows_the_server_and_shows_during_the_pause_alone() {
  const OTHER: Id = Id(9);
  let (mut play, net) = joined([2880, 1800]);
  {
    let mut server = net.borrow_mut();
    server.name(OTHER, "Other");
    server.rise_at(OTHER, 3, SPAWNS[0]);
    server.world().change(Id(1), arena_sim::moves::Change::Mode(Mode::TeamDeathMatch));
    server.world().end_rounds_at(Limits { kills: 1, score: 10 });
    let members = [
      Member { id: Id(1), name: "Player".to_owned() },
      Member { id: OTHER, name: "Other".to_owned() },
    ];
    server.roster(&members);
    let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 60.0];
    let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
    assert!(server.world().intend(OTHER, firing));
  }
  let (mut seconds, mut points) = (Vec::new(), Vec::new());
  for _ in 0..1200 {
    let open = scores(&mut play).is_some_and(|scores| matches!(scores, Scores::Open(_)));
    let board = play.session.board().expect("the board of the room");
    let step = usize::try_from(board.step).expect("a step of a test");
    let world = World::from_state(FIRST, net.borrow().played[step - 1].state.clone());
    let state = world.state();
    let teams = state.mode().teams();
    let decided = (state.mode(), state.team_points(), state.seconds_left());
    assert_eq!((board.mode, board.points, board.pause), decided, "step {step}");
    let of = |id| world.fighters().get(&id).and_then(|fighter| fighter.team);
    let rows: Vec<_> = board.rows.iter().map(|row| (row.name.as_str(), row.team)).collect();
    let decided = [("Other", of(OTHER)), ("Player", of(Id(1)))];
    if teams {
      assert_eq!(rows, decided, "step {step}");
      assert_eq!(decided.map(|(_, team)| team), [Some(Team::Blue), Some(Team::Red)]);
    }
    assert_eq!(open, board.pause > 0, "step {step}");
    if seconds.last() != Some(&board.pause) {
      seconds.push(board.pause);
    }
    if board.mode.teams() && points.last() != Some(&board.points) {
      points.push(board.points);
    }
    net.borrow_mut().step();
  }
  let mut wanted: Vec<u32> = (0..=20).rev().collect();
  wanted.insert(0, 0);
  assert_eq!(seconds, wanted);
  let (none, won) = (TeamPoints::default(), TeamPoints { blue: 10, red: 0 });
  assert_eq!(points, [none, won, none]);
}

/// The texts of the counts of the fighters alive of the two teams on `board`, as its parts draw
/// them, in the order of the columns.
fn alive_counts(board: &Board) -> Vec<String> {
  let width = |text: &str, _: Font, _: f64| 7.0 * f64::from(u16::try_from(text.len()).unwrap_or(0));
  let parts = board.parts([2880, 1800], width);
  let texts = parts.iter().flat_map(|part| &part.marks).filter_map(|mark| match mark {
    Mark::Text(line) if line.text.ends_with(" alive") => Some(line.text.clone()),
    _ => None,
  });
  texts.collect()
}

/// In each mode with no respawn, four fighters stand at three of the [`SPAWNS`]: the fighter of the
/// player and the fighter `MATE` in the red team in [`Mode::TeamDeathMatchNoRespawn`], since they
/// entered first, and the fighter `OTHER` strikes the fighter of the player with lightnings until
/// it dies, while three fighters stay alive, so the round goes on. At each frame, the row of the
/// player holds the fall, the role and the team of his fighter as the state of the server at the
/// shown step holds them, never the prediction. Once the server benches his fighter, 100 steps
/// after its death, the row stays the row of that fighter, down, with its role and in its team, for
/// 300 steps, until a change of the map ends the round and splits the fighters again: he shows as
/// a spectator through its pause, and the next round raises his fighter. In
/// [`Mode::TeamDeathMatchNoRespawn`], his death lowers the count of the alive of his team and keeps
/// the count of its players while he is benched.
#[test]
fn a_benched_player_keeps_the_row_of_his_fighter_down_until_the_next_round() {
  for mode in [Mode::TeamDeathMatchNoRespawn, Mode::LastManStanding] {
    let (mut play, net) = benching(mode);
    let (mut fought, mut benched, mut counts) = (None, Vec::new(), Vec::new());
    let mut watched = 0;
    for _ in 0..1400 {
      scores(&mut play);
      let board = play.session.board().expect("the board of the room");
      let step = usize::try_from(board.step).expect("a step of a test");
      let world = World::from_state(FIRST, net.borrow().played[step - 1].state.clone());
      let mine = board.rows.iter().find(|row| row.me).expect("the row of the player");
      let seen = (mine.dead, mine.role, mine.team);
      if let Some(fighter) = world.fighters().get(&Id(1)) {
        assert_eq!(seen, (fighter.downed(), fighter.role, fighter.team), "{mode:?} {step}");
        fought = Some((fighter.role, fighter.team));
      } else if let Some(role) = world.spectators()[&Id(1)].benched() {
        let (asked, team) = fought.expect("the player fought before his bench");
        assert_eq!((seen, role), ((true, asked, team), asked), "{mode:?} {step}");
        benched.push(step);
      } else {
        assert_eq!(seen, (false, 0, None), "{mode:?} {step}");
        watched += 1;
      }
      let count = alive_counts(&board);
      if !count.is_empty() && counts.last() != Some(&count) {
        counts.push(count);
      }
      if benched.len() == 300 {
        net.borrow_mut().world().change(Id(1), arena_sim::moves::Change::Map(FIRST));
      }
      net.borrow_mut().step();
    }
    assert_eq!(benched.len(), 300 + 4, "{mode:?}: the client shows the server 4 steps late");
    assert!(watched > 700, "{mode:?} shows the player as a spectator for {watched} steps");
    assert!(world_holds_fighter(&net, Id(1)), "{mode:?}: the next round raises the player");
    let alive = |red: &str| vec!["2 / 2 alive".to_owned(), format!("{red} alive")];
    let wanted = if mode == Mode::TeamDeathMatchNoRespawn {
      vec![alive("2 / 2"), alive("1 / 2"), alive("1 / 1"), alive("2 / 2")]
    } else {
      vec![]
    };
    assert_eq!(counts, wanted, "{mode:?}");
  }
}

/// A play of the player in a room of `mode` whose server holds three other fighters at three of
/// the [`SPAWNS`], `MATE`, `OTHER` and `FOURTH` in their order of entry, so that `MATE` joins the
/// team of the player in [`Mode::TeamDeathMatchNoRespawn`], and `OTHER` strikes the fighter of the
/// player with lightnings.
fn benching(mode: Mode) -> (Play<End>, Shared<Net>) {
  let (play, net) = joined([2880, 1800]);
  {
    let mut server = net.borrow_mut();
    let mut members = vec![Member { id: Id(1), name: "Player".to_owned() }];
    for (id, name, spawn) in [(Id(7), "Mate", 1), (Id(8), "Other", 0), (Id(9), "Fourth", 2)] {
      server.name(id, name);
      server.rise_at(id, 3, SPAWNS[spawn]);
      members.push(Member { id, name: name.to_owned() });
    }
    server.world().change(Id(1), arena_sim::moves::Change::Mode(mode));
    server.roster(&members);
    let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 60.0];
    let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
    assert!(server.world().intend(Id(8), firing));
  }
  (play, net)
}

/// Says whether the last state that the server played holds the fighter `id`.
fn world_holds_fighter(net: &Shared<Net>, id: Id) -> bool {
  let net = net.borrow();
  let last = net.played.last().expect("the server played");
  World::from_state(FIRST, last.state.clone()).fighters().contains_key(&id)
}

/// A room of [`Mode::DeathMatch`] changes to [`Mode::TeamDeathMatch`] under the limits of 1 kill
/// and of 10 points, and the other fighter, of the blue team, kills the fighter of the player, of
/// the red team. The line of the score shows while the board is shut, with the mode, the limits,
/// the points of the teams and the fighters alive of the world that the client shows as the server
/// decided it, so it shows the mode of the room before its change first, and the limit of 40 kills
/// that the server takes from its step 20 on. The kill that wins the round shows the note of the
/// win of the blue team at the shown step that logs it, and the board of the pause opens at the
/// next step, under the note for its 239 other steps.
#[test]
fn the_line_of_the_score_follows_the_server_and_the_win_of_a_team_shows_its_note() {
  const OTHER: Id = Id(9);
  let (mut play, net) = joined([2880, 1800]);
  {
    let mut server = net.borrow_mut();
    server.name(OTHER, "Other");
    server.rise_at(OTHER, 3, SPAWNS[0]);
    server.world().change(Id(1), arena_sim::moves::Change::Mode(Mode::TeamDeathMatch));
    server.world().end_rounds_at(Limits { kills: 1, score: 10 });
    let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 60.0];
    let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
    assert!(server.world().intend(OTHER, firing));
  }
  let (mut tallies, mut noted, mut over) = (Vec::new(), None, 0);
  for _ in 0..400 {
    let shown = play.frame(play.last.unwrap_or(0.0) + 0.025, Quality::High);
    let board = play.session.board().expect("the board of the room");
    let step = usize::try_from(board.step).expect("a step of a test");
    let world = World::from_state(FIRST, net.borrow().played[step - 1].state.clone());
    let state = world.state();
    let alive = world.fighters().values().filter(|fighter| fighter.life > 0).count();
    let limits = state.limits().unwrap_or(Settings::new(String::new()).limits());
    let tally = Tally { mode: state.mode(), limits, points: state.team_points(), alive };
    match shown.scores {
      Some(Scores::Shut(shut)) => {
        assert_eq!(shut, tally, "step {step}");
        if tallies.last() != Some(&shut) {
          tallies.push(shut);
        }
      }
      Some(Scores::Open(_)) => assert!(board.pause > 0, "step {step}"),
      None => panic!("the scores show from the first state"),
    }
    let texts: Vec<String> = shown.notes.shown().iter().map(|note| note.text.clone()).collect();
    if noted.is_none() && !texts.is_empty() {
      noted = Some((texts.clone(), shown.feed.lines().back().map(|line| line.verb)));
    }
    if matches!(shown.scores, Some(Scores::Open(_))) && !texts.is_empty() {
      over += 1;
    }
    if board.step >= 20 {
      net.borrow_mut().world().end_rounds_at(Limits { kills: 40, score: 10 });
    }
    net.borrow_mut().step();
  }
  let (red, won) = (TeamPoints::default(), TeamPoints { blue: 10, red: 0 });
  let tally =
    |mode, kills, score| Tally { mode, limits: Limits { kills, score }, points: red, alive: 2 };
  let first = [tally(Mode::DeathMatch, 20, 200), tally(Mode::TeamDeathMatch, 1, 10)];
  assert_eq!(tallies.get(..2), Some(first.as_slice()));
  assert!(tallies.contains(&tally(Mode::TeamDeathMatch, 40, 10)), "{tallies:?}");
  assert!(tallies.iter().all(|shut| shut.points != won), "the line shuts during the pause");
  assert_eq!(noted, Some((vec!["BLUE TEAM WINS".to_owned()], Some("won the round"))));
  assert_eq!(over, 239, "the note shows over the board of the pause until it goes");
}

/// The halos of the sprites of `shown`, in their order, each with the team and the opacity that
/// it shows.
fn halos(shown: &Shown) -> Vec<(Team, f64)> {
  let halo = |sprite: &Sprite| match sprite {
    Sprite::Halo(halo) => Some((halo.team, halo.opacity)),
    Sprite::Cells(_) | Sprite::Living { .. } => None,
  };
  shown.sprites.iter().filter_map(halo).collect()
}

/// In [`Mode::DeathMatch`], no fighter shows a halo. When the room changes to
/// [`Mode::TeamDeathMatch`], the server splits its fighters in their order of entry, and the
/// figure of each fighter stands over the halo of its team: the red team of the player, then the
/// blue team of the other fighter. A player who becomes a spectator has no fighter and so no halo,
/// while the other fighter keeps its own, and a change back to [`Mode::DeathMatch`] takes off each
/// halo.
#[test]
fn the_halo_of_each_fighter_follows_its_team_under_its_figure_in_a_mode_of_teams_alone() {
  const OTHER: Id = Id(9);
  let (mut play, net) = joined([1600, 1000]);
  {
    let mut server = net.borrow_mut();
    server.name(OTHER, "Other");
    server.rise_at(OTHER, 3, SPAWNS[0]);
  }
  play_steps(&mut play, &net, 6);
  let shown = |play: &mut Play<End>| play.frame(play.last.unwrap_or(0.0), Quality::High);
  assert_eq!(halos(&shown(&mut play)), []);
  let change = |net: &Shared<Net>, mode| {
    net.borrow_mut().world().change(Id(1), arena_sim::moves::Change::Mode(mode));
  };
  change(&net, Mode::TeamDeathMatch);
  play_steps(&mut play, &net, 20);
  let teams = shown(&mut play);
  assert_eq!(halos(&teams), [(Team::Red, 1.0), (Team::Blue, 1.0)]);
  let kind = |sprite: &Sprite| match sprite {
    Sprite::Halo(_) => Some("halo"),
    Sprite::Cells(drawn) if drawn.look == FIGURE => Some("figure"),
    _ => None,
  };
  let kinds: Vec<_> = teams.sprites.iter().filter_map(kind).collect();
  assert_eq!(kinds, ["halo", "figure", "halo", "figure"]);
  play.choose(0);
  assert!(net.borrow_mut().world().remove(Id(1)) && net.borrow_mut().world().add(Id(1)));
  play_steps(&mut play, &net, 6);
  assert!(play.watching());
  assert_eq!(halos(&shown(&mut play)), [(Team::Blue, 1.0)]);
  change(&net, Mode::DeathMatch);
  play_steps(&mut play, &net, 20);
  assert_eq!(halos(&shown(&mut play)), []);
}

/// The characters of the flag of `team` at its spot, as the last frame of `play` at `quality` would
/// draw it, none when it stands out of the screen, and the place of that flag among the characters
/// of `shown`, if it shows there.
fn planted(
  play: &Play<End>,
  shown: &Shown,
  team: Team,
  quality: Quality,
) -> (Option<Drawn>, Option<usize>) {
  let [x, y] = if team == Team::Blue { [330, 1773] } else { [4600, 1593] };
  let now = play.last.unwrap_or(0.0);
  let frame = Frame { screen: play.view.size().map(f64::from), time: now % 1000.0, quality };
  let clip = Flag { team, x, y, carrier: None }.clip();
  let drawn = flag(&clip, play.view.matrix(), frame);
  let at = characters(&shown.sprites).iter().position(|one| Some(*one) == drawn.as_ref());
  (drawn, at)
}

/// The figure of the fighter of the player in the scene of `play`, and the frame of the flag on its
/// back, or none while it hides it.
fn back(play: &Play<End>) -> (Clip, Option<u16>) {
  let scene = play.session.scene().expect("the scene");
  let clip = scene.fighters[&Id(1)].figure().clone();
  let flag = clip.named("flag").expect("the figure holds its flag");
  let frame = flag.visible.then(|| flag.frame());
  (clip, frame)
}

/// Checks that each quality draws the red flag at its spot, and not the blue flag, in the same
/// cells, over the figure and under the bar of life, at 16, 9 and 4 points in each cell.
fn each_quality_draws_the_red_flag_in_the_same_cells(play: &mut Play<End>) {
  let mut patches = Vec::new();
  for quality in [Quality::High, Quality::Medium, Quality::Low] {
    let shown = play.frame(play.last.unwrap_or(0.0), quality);
    let count = characters(&shown.sprites).len();
    let (red, at) = planted(play, &shown, Team::Red, quality);
    assert_eq!(at, Some(count - 2), "{quality:?}");
    assert_eq!(planted(play, &shown, Team::Blue, quality).1, None, "{quality:?}");
    patches.push(red.expect("the red flag stands in the screen").patch);
  }
  let cells: Vec<_> = patches.iter().map(|patch| Patch { points: 0, ..*patch }).collect();
  assert_eq!((cells[1], cells[2]), (cells[0], cells[0]));
  assert_eq!(patches.iter().map(|patch| patch.points).collect::<Vec<_>>(), [4, 3, 2]);
}

/// The flag that the board of `play` shows on the row of the player, and the flag that he carries
/// in the state of the server at the step that the board shows.
fn flagged(play: &Play<End>, net: &Shared<Net>) -> (Option<Team>, Option<Team>) {
  let board = play.session.board().expect("the board of the room");
  let step = usize::try_from(board.step).expect("a step of a test");
  let world = World::from_state(FIRST, net.borrow().played[step - 1].state.clone());
  let carrier = world.flags().iter().find(|flag| flag.carrier == Some(Id(1)));
  let mine = board.rows.iter().find(|row| row.me).and_then(|row| row.flag);
  (mine, carrier.map(|flag| flag.team))
}

/// Checks that the next frame of `play` shows the red flag on the back of the figure of the player,
/// whose characters differ from those of the bare figure, and not at its spot.
fn carries(play: &mut Play<End>) {
  let carried = play.frame(play.last.unwrap_or(0.0), Quality::High);
  let (clip, frame) = back(play);
  assert_eq!(frame, Some(3));
  assert_eq!(planted(play, &carried, Team::Red, Quality::High).1, None);
  let mut bare = clip.clone();
  bare.named_mut("flag").expect("the figure holds its flag").visible = false;
  let scene = play.session.scene().expect("the scene");
  let mine = &scene.fighters[&Id(1)];
  let feet = mul(play.view.matrix(), [1.0, 0.0, 0.0, 1.0, mine.x + FEET[0], mine.y + FEET[1]]);
  let time = play.last.unwrap_or(0.0) % 1000.0;
  let frame = Frame { screen: play.view.size().map(f64::from), time, quality: Quality::High };
  let drawn = characters(&carried.sprites);
  assert!(drawn.contains(&&figure(&clip, feet, frame).expect("the figure shows")));
  assert!(!drawn.contains(&&figure(&bare, feet, frame).expect("the figure shows")));
}

/// In [`Mode::DeathMatch`], no flag shows. When the room changes to [`Mode::CaptureTheFlag`], the
/// one fighter of the room stands where it stood, at the last red spawn, and joins the blue team.
/// The red flag shows at its spot near it, over the figure and under the bar of life, at 16, 9 and
/// 4 points in each of its cells at each quality, while the blue flag stands far from the view. The
/// fighter walks to the red flag and takes it: the flag shows no more at its spot, and shows on the
/// back of the figure, on the frame of the red flag, at once, while the board of the scores shows
/// the flag on his row once the state of the server that it shows holds him as the carrier. On a
/// window of 2880 by 1800 pixels, the flag
/// stands in 17 by 29 cells of 8 pixels. A change to [`Mode::TeamDeathMatch`] takes the flags off
/// the map and off the back.
#[test]
fn a_flag_shows_at_its_spot_and_on_the_back_of_its_carrier_in_capture_the_flag_alone() {
  let (mut play, net) = online([1600, 1000]);
  play_steps(&mut play, &net, 3);
  net.borrow_mut().rise_at(Id(1), 1, SPAWNS[8]);
  play_steps(&mut play, &net, 6);
  let shown = |play: &mut Play<End>, quality| play.frame(play.last.unwrap_or(0.0), quality);
  let change = |net: &Shared<Net>, mode| {
    net.borrow_mut().world().change(Id(1), arena_sim::moves::Change::Mode(mode));
  };
  let dm = shown(&mut play, Quality::High);
  assert_eq!(
    [Team::Blue, Team::Red].map(|team| planted(&play, &dm, team, Quality::High).1),
    [None; 2]
  );
  change(&net, Mode::CaptureTheFlag);
  play_steps(&mut play, &net, 20);
  each_quality_draws_the_red_flag_in_the_same_cells(&mut play);
  play.resize([2880, 1800]);
  let wide = shown(&mut play, Quality::High);
  let (red, at) = planted(&play, &wide, Team::Red, Quality::High);
  let patch = red.expect("the red flag stands in the screen").patch;
  let size = ([patch.columns, patch.rows], [patch.width, patch.height]);
  assert_eq!((at.is_some(), size), (true, ([17, 29], [8, 8])));
  play.resize([1600, 1000]);
  assert_eq!(back(&play).1, None);
  net.borrow_mut().roster(&[Member { id: Id(1), name: "Player".to_owned() }]);
  let right = letter(KeyCode::KeyD, "d");
  assert!(give(&mut play, &right, true));
  let mut steps = 0;
  while back(&play).1.is_none() {
    play_steps(&mut play, &net, 1);
    steps += 1;
    assert!(steps < 100, "the fighter reaches the red flag");
  }
  assert!(give(&mut play, &right, false));
  let mut flags = Vec::new();
  for _ in 0..10 {
    carries(&mut play);
    let (shown, decided) = flagged(&play, &net);
    assert_eq!(shown, decided);
    flags.push(shown);
    play_steps(&mut play, &net, 1);
  }
  assert_eq!((flags[0], flags[9]), (None, Some(Team::Red)), "the board follows the server");
  change(&net, Mode::TeamDeathMatch);
  play_steps(&mut play, &net, 10);
  let tdm = shown(&mut play, Quality::High);
  assert_eq!(planted(&play, &tdm, Team::Red, Quality::High).1, None);
  assert_eq!(back(&play).1, None);
}

/// A play of a player who enters a room as a spectator, on a window of `size` pixels, once it got
/// its first state.
fn watching(size: [u32; 2]) -> (Play<End>, Shared<Net>) {
  let net = Net::new(Faults::default());
  let mut play = Play::new(size, Net::end(&net));
  play.join("Player", true);
  play_steps(&mut play, &net, 3);
  (play, net)
}

/// Holds `key` and plays steps until the camera stands still, and gives the camera after each.
#[expect(clippy::float_cmp, reason = "the view of a spectator moves by whole units")]
fn looked(play: &mut Play<End>, net: &Shared<Net>, key: &Pressed) -> Vec<[f64; 2]> {
  give(play, key, true);
  let mut seen = vec![play.camera];
  while seen.len() < 2 || seen[seen.len() - 1] != seen[seen.len() - 2] {
    play_steps(play, net, 1);
    seen.push(play.camera);
  }
  give(play, key, false);
  seen
}

/// A spectator has no fighter to follow: his view starts at the top left corner of the world,
/// and the keys of a move, by their place, move it by 20 units at each step. It stays in the world
/// in x and at its bottom, and goes at most 150 units over its top, so it stops at each edge. He
/// sees no pointer of the game, no figure, no name and no bar of life, and the wheel takes no
/// weapon.
#[test]
#[expect(clippy::float_cmp, reason = "the view of a spectator moves by whole units")]
fn the_keys_of_a_move_move_the_view_of_a_spectator_by_20_units_a_step_in_its_bounds() {
  let (mut play, net) = watching([1600, 1000]);
  assert!(play.watching() && play.session.me().is_none());
  assert_eq!(play.camera, [0.0, 0.0]);
  let [width, height] = play.view().shown();
  let (right, bottom) = (f64::from(FIRST.width) - width, f64::from(FIRST.height) - height);
  let to = |seen: &[[f64; 2]]| (seen[1], seen[seen.len() - 1]);
  let d = letter(KeyCode::KeyD, "d");
  let seen = looked(&mut play, &net, &d);
  assert_eq!(to(&seen), ([20.0, 0.0], [right, 0.0]));
  assert!(seen.windows(2).all(|pair| pair[1][0] - pair[0][0] <= 20.0));
  let up = letter(KeyCode::KeyW, "z");
  assert_eq!(to(&looked(&mut play, &net, &up)), ([right, -20.0], [right, -150.0]));
  let down = named(KeyCode::ArrowDown, NamedKey::ArrowDown);
  assert_eq!(to(&looked(&mut play, &net, &down)), ([right, -130.0], [right, bottom]));
  let left = named(KeyCode::ArrowLeft, NamedKey::ArrowLeft);
  assert_eq!(to(&looked(&mut play, &net, &left)), ([right - 20.0, bottom], [0.0, bottom]));
  play.point([800.0, 500.0]);
  play.wheel(true);
  let shown = play.frame(1.0, Quality::High);
  assert_eq!((shown.pointer, shown.sprites, shown.names), (None, vec![], vec![]));
  assert_eq!(play.intents.slot, 1);
  assert!(play.watching());
}

/// A fighter that becomes a spectator, as one whose player asked the card of the spectator, takes
/// the view of a spectator from the top left corner of the world.
#[test]
#[expect(clippy::float_cmp, reason = "the view of a spectator starts at whole units")]
fn a_fighter_that_becomes_a_spectator_takes_his_view_from_the_top_left_corner() {
  let (mut play, net) = joined([1600, 1000]);
  play_steps(&mut play, &net, 20);
  assert!(!play.watching() && play.camera[1] > 0.0);
  play.choose(0);
  assert!(net.borrow_mut().world().remove(Id(1)) && net.borrow_mut().world().add(Id(1)));
  play_steps(&mut play, &net, 4);
  assert!(play.watching());
  assert_eq!(play.camera, [0.0, 0.0]);
}

/// The view of a spectator is the client's alone: while the keys move his view and the pointer
/// stands over the play, his intents aim at no point.
#[test]
fn a_spectator_sends_nothing_of_his_view() {
  let (mut play, net) = watching([1600, 1000]);
  play.point([800.0, 500.0]);
  give(&mut play, &letter(KeyCode::KeyD, "d"), true);
  play_steps(&mut play, &net, 10);
  assert_eq!((play.camera, play.intents.aim), ([200.0, 0.0], [0.0; 2]));
}

/// A spectator watches a fighter of the server strike another with lightnings until it dies: at
/// each frame he sees no veil, no "HIT!", no screen of death and no message of a kill, and the
/// log shows the kill. + and - zoom his view, and the button INFO and Tab open the board, as for
/// a fighter.
#[test]
#[expect(clippy::float_cmp, reason = "a spectator sees the veil at 0 and zooms back exactly")]
fn a_spectator_sees_no_veil_no_hit_no_death_and_no_kill_and_zooms_and_opens_the_board() {
  let (mut play, net) = watching([2880, 1800]);
  let target = Id(3);
  net.borrow_mut().rise_at(OTHER, 3, SPAWNS[0]);
  net.borrow_mut().rise_at(target, 1, SPAWNS[0]);
  let aim = [SPAWNS[0][0] + 100.0, SPAWNS[0][1] - 109.0];
  let firing = Intents { keys: [false; 5], aim, button: true, slot: 2, role: 3, team: None };
  assert!(net.borrow_mut().world().intend(OTHER, firing));
  let mut steps = 0;
  loop {
    play_steps(&mut play, &net, 1);
    let shown = play.frame(play.last.unwrap_or(0.0), Quality::High);
    assert_eq!(shown.veil, 0.0);
    assert_eq!((shown.down, shown.hit, shown.feed.said()), (None, None, None));
    assert_eq!(shown.streak, None);
    if !shown.feed.lines().is_empty() {
      break;
    }
    steps += 1;
    assert!(steps < 200, "the fighter of the server kills the other");
  }
  assert!(play.watching() && net.borrow_mut().world().fighters()[&target].downed());
  let shown = play.view().shown();
  assert!(give(&mut play, &letter(KeyCode::Equal, "+"), true));
  assert!(play.view().shown()[0] < shown[0]);
  assert!(give(&mut play, &letter(KeyCode::Minus, "-"), true));
  assert_eq!(play.view().shown(), shown);
  let tab = named(KeyCode::Tab, NamedKey::Tab);
  let mut seen = vec![opened(&mut play)];
  play.point([40.0, 40.0]);
  seen.push(opened(&mut play));
  play.leave_window();
  seen.push(opened(&mut play));
  assert!(give(&mut play, &tab, true));
  seen.push(opened(&mut play));
  assert!(give(&mut play, &tab, false));
  seen.push(opened(&mut play));
  assert_eq!(seen, [Some(false), Some(true), Some(false), Some(true), Some(false)]);
}

/// On Dusk Valley, a frame shows the scenery that lives on the map first, over the stuck shots,
/// which the client places at its first step on that map and keeps while another map plays, and
/// the grey map shows none.
#[test]
fn a_frame_on_dusk_valley_shows_the_scenery_that_lives_on_the_map() {
  let (mut play, net) = joined([1600, 1000]);
  let living = |play: &Play<End>| {
    let sprites = play.sprites(HIGH, 0.0);
    matches!(sprites.first(), Some(Sprite::Living { pieces, .. }) if !pieces.is_empty())
  };
  assert!(!living(&play) && play.living.is_none());
  for (id, map) in [(1, arena_sim::map::DUSK), (0, FIRST), (1, arena_sim::map::DUSK)] {
    play.change(arena_protocol::Change::Map(arena_protocol::MapId(id)));
    play_steps(&mut play, &net, 30);
    assert_eq!((play.map(), living(&play)), (map, map != FIRST), "{map:?}");
    assert!(play.living.is_some());
  }
}

/// A fighter that stands at a pond of Dusk Valley shows its figure in the scenery that lives on the
/// map, which its reflection takes.
#[test]
fn a_fighter_at_a_pond_of_dusk_valley_gives_its_figure_to_its_reflection() {
  let (mut play, net) = joined([1600, 1000]);
  net.borrow_mut().rise_at(Id(1), 1, SPAWNS[7]);
  play.change(arena_protocol::Change::Map(arena_protocol::MapId(1)));
  play_steps(&mut play, &net, 60);
  let sprites = play.sprites(HIGH, 0.0);
  let Some(Sprite::Living { pieces, figures }) = sprites.first() else {
    panic!("the scenery that lives on the map shows first");
  };
  let reflected =
    pieces.iter().filter(|piece| matches!(piece, crate::living::Piece::Reflection(_)));
  assert_eq!(reflected.count(), 1);
  assert_eq!(figures.iter().map(Option::is_some).collect::<Vec<_>>(), [true]);
}
