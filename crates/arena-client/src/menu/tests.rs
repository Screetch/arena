use arena_protocol::{Change, Declined, MapId, Member, Mode};
use arena_sim::moves::Id;
use winit::keyboard::{Key, NamedKey};

use super::{Menu, Options, Picked, Quality, Roster};
use crate::creation::combo;
use crate::font::Family;
use crate::lobby::Cursor;
use crate::picture::{Anchor, Line, Mark, outline};
use crate::stage::Part;

/// The advance of a text, as the drawing that the expected values come from measures it: 7 units
/// for each character.
fn width(text: &str, _: Family, _: f64) -> f64 {
  7.0 * f64::from(u16::try_from(text.chars().count()).expect("a line is short"))
}

const WHITE: [u8; 3] = [0xff; 3];
const HEAD: [u8; 3] = [0xcc; 3];
const CONTINUE: [f64; 2] = [400.0, 25.0];
const EXIT: [f64; 2] = [600.0, 25.0];
const MUTE: [f64; 2] = [35.0, 255.0];
const KICK: [f64; 2] = [600.0, 95.0];
const CHANGE_MAP: [f64; 2] = [600.0, 205.0];
const CHANGE_MODE: [f64; 2] = [600.0, 240.0];
const GREY_UP: [[u8; 3]; 2] = [[0x9d; 3], [0x6a; 3]];
const GREY_OVER: [[u8; 3]; 2] = [[0xc4; 3], [0x6a; 3]];
const GREY_DOWN: [[u8; 3]; 2] = [[0x6a; 3], [0xbb; 3]];
const RED_UP: [[u8; 3]; 2] = [[0x87, 0x34, 0x34], [0x77, 0x23, 0x23]];

/// The players `Name`, `Cible 1`, `Cible 2` and `Cible 3`, the first `count`, each with its index
/// as its id.
fn players(count: usize) -> Vec<Member> {
  let names = ["Name", "Cible 1", "Cible 2", "Cible 3"];
  let made =
    names.iter().zip(0..).map(|(name, id)| Member { id: Id(id), name: (*name).to_owned() });
  made.take(count).collect()
}

fn roster(players: &[Member], me: u32) -> Roster<'_> {
  Roster { me: Id(me), players }
}

fn parts(menu: &Menu, roster: Roster<'_>, options: Options) -> Vec<Part> {
  menu.parts(roster, options, 1.0, width)
}

fn click(
  menu: &mut Menu,
  at: [f64; 2],
  roster: Roster<'_>,
  options: &mut Options,
) -> Option<Picked> {
  menu.press(at, roster);
  menu.release(at, roster, options)
}

fn text(words: &str, at: [f64; 2], size: f64, colour: [u8; 3], anchor: Anchor) -> Mark {
  Mark::Text(Line { text: words.to_owned(), at, family: Family::Arial, size, colour, anchor })
}

/// The part of a line of text alone, in its box.
fn alone(words: &str, [x, y]: [f64; 2], size: f64, colour: [u8; 3]) -> Part {
  let rect = [x, y - size, width(words, Family::Arial, size), 1.25 * size];
  Part { rect, marks: vec![text(words, [x, y], size, colour, Anchor::Baseline)] }
}

fn faded(part: Part, opacity: f64) -> Part {
  Part { rect: part.rect, marks: vec![Mark::Faded { opacity, marks: part.marks }] }
}

/// CONTINUE in the colours of a look, with its glow under each of its two fills.
fn continued([top, bottom]: [[u8; 3]; 2]) -> Part {
  let rect = [350.55, 17.07, 156.8, 21.87];
  let glow = Mark::Glow { rect, blur: 4.0, colour: [0, 0xff, 0] };
  let fill = Mark::Gradient { rect, radius: 0.0, top, bottom };
  let label =
    text("CONTINUE", [428.950_000_000_000_05, 28.505_000_000_000_003], 15.0, WHITE, Anchor::Centre);
  let marks = vec![glow.clone(), fill.clone(), glow, fill, label];
  Part { rect: [344.55, 11.07, 168.8, 33.870_000_000_000_005], marks }
}

/// "Exit to the lobby" in the colours of a look, at 40 percent.
fn exit([top, bottom]: [[u8; 3]; 2]) -> Part {
  let rect = [523.55, 17.07, 156.8, 21.87];
  let at = [601.949_999_999_999_9, 28.505_000_000_000_003];
  let marks = vec![
    Mark::Faded { opacity: 0.4, marks: vec![Mark::Gradient { rect, radius: 0.0, top, bottom }] },
    text("Exit to the lobby", at, 15.0, WHITE, Anchor::Centre),
  ];
  Part { rect, marks }
}

/// The point of the speaker at `at` in its own units, which it draws at the scale 0.35 about the
/// point 38.6, 257.3.
fn spoken([x, y]: [f64; 2]) -> [f64; 2] {
  [38.6 + x * 0.35, 257.3 + y * 0.35]
}

/// The button of the sound in the colours of a look, with its speaker, crossed when `muted`.
fn mute([top, bottom]: [[u8; 3]; 2], muted: bool) -> Part {
  let rect = [28.0, 249.3, 22.0, 16.0];
  let ink = [0xcc; 3];
  let body = [[-6.75, -4.65], [-0.1, -10.3], [-0.1, 10.2], [-6.75, 3.2]];
  let mut marks = vec![
    Mark::Faded { opacity: 0.4, marks: vec![Mark::Gradient { rect, radius: 0.0, top, bottom }] },
    Mark::Fill {
      rect: [spoken([-14.8, -4.65])[0], spoken([0.0, -4.65])[1], 6.65 * 0.35, 7.85 * 0.35],
      colour: ink,
    },
    Mark::Polygon { points: body.map(spoken).to_vec(), colour: ink },
  ];
  if muted {
    let cross = [[14.15, -16.35], [17.0, -13.55], [-12.65, 16.35], [-15.5, 13.55]];
    marks.push(Mark::Polygon { points: cross.map(spoken).to_vec(), colour: ink });
  }
  Part { rect, marks }
}

/// The marks of `part` but its strokes, which the waves of the speaker are.
fn unstroked(part: &Part) -> Part {
  let marks = part.marks.iter().filter(|mark| !matches!(mark, Mark::Stroke { .. })).cloned();
  Part { rect: part.rect, marks: marks.collect() }
}

/// The thumb of a slider whose left end stands at `origin`, `along` units from it, hot or up.
fn thumb([x, y]: [f64; 2], along: f64, hot: bool) -> Part {
  let scale = 10.0 / 13.0;
  let x = x + along;
  let at = |points: [[f64; 2]; 6]| points.map(|[a, d]| [x + a * scale, y + d * scale]).to_vec();
  let colours: [[u8; 3]; 4] = if hot {
    [[0x76, 0x34, 0x34], [0xa8, 0x6a, 0x6a], [0x80, 0x55, 0x55], [0xa8, 0x6a, 0x6a]]
  } else {
    [[0x6a; 3], [0x9d; 3], [0x26; 3], [0x3a; 3]]
  };
  let bottom = y + 13.0 * scale;
  let shape = [[1.6, 0.0], [6.5, 10.0], [4.5, 13.0], [-4.5, 13.0], [-6.5, 10.0], [-1.6, 0.0]];
  let core = [[4.5, 10.0], [3.5, 11.0], [-3.5, 11.0], [-4.5, 10.0], [-0.55, 2.0], [0.55, 2.0]];
  let marks = vec![
    Mark::Slope { points: at(shape), ends: [(bottom, colours[0]), (y, colours[1])] },
    Mark::Slope { points: at(core), ends: [(bottom, colours[2]), (y, colours[3])] },
  ];
  Part { rect: [x - 6.5 * scale, y, 13.0 * scale, 13.0 * scale], marks }
}

/// The rows of `names`, the row `chosen` with its edge and the row `over` in its look, at the
/// opacity of a guest unless `host`.
fn rows(names: &[&str], chosen: usize, over: Option<usize>, host: bool) -> Vec<Part> {
  let mut parts = Vec::new();
  for ((index, name), at) in names.iter().enumerate().zip(0_u32..) {
    let top = 88.0 + 25.0 * f64::from(at);
    let rect = [262.0, top, 290.0, 23.0];
    let colour = if index == chosen {
      [0x80, 0x55, 0x55]
    } else if over == Some(index) {
      [0x7a, 0x44, 0x44]
    } else {
      [0x76, 0x34, 0x34]
    };
    let mut back = vec![Mark::Round { rect, radius: 3.0, colour }];
    if index == chosen {
      let segments = outline([262.5, top + 0.5, 289.0, 22.0], 3.0);
      back.push(Mark::Stroke { segments, width: 1.0, colour: [0xa8, 0x6a, 0x6a] });
    }
    let opacity = if host { 1.0 } else { 0.45 };
    let both = [Part { rect, marks: back }, alone(name, [270.0, top + 14.9], 12.0, WHITE)];
    parts.extend(both.map(|part| if host { part } else { faded(part, opacity) }));
  }
  parts
}

/// A button of the room on `rect` with `words` in the colours of a look, or dead.
fn button(rect: [f64; 4], words: &str, [top, bottom]: [[u8; 3]; 2], dead: bool) -> Part {
  let fill = Mark::Gradient { rect, radius: 0.0, top, bottom };
  let label =
    text(words, [rect[0] + 55.0, rect[1] + rect[3] / 2.0 + 0.5], 13.0, WHITE, Anchor::Centre);
  let marks = if dead {
    vec![
      Mark::Faded { opacity: 0.4, marks: vec![fill] },
      Mark::Faded { opacity: 0.5, marks: vec![label] },
    ]
  } else {
    vec![fill, label]
  };
  Part { rect, marks }
}

/// The lists of the map and of the mode with their buttons, in the looks of `looks`, at the
/// opacity of a guest unless `host`.
fn lists(looks: [[[u8; 3]; 2]; 2], host: bool) -> Vec<Part> {
  let mut parts = Vec::new();
  for ((rect, value, change, words), look) in [
    ([310.0, 196.0, 242.0, 22.0], "Grey map", [562.0, 196.0, 110.0, 22.0], "Change map"),
    ([310.0, 230.0, 242.0, 22.0], "DeathMatch", [562.0, 230.0, 110.0, 22.0], "Change mode"),
  ]
  .into_iter()
  .zip(looks)
  {
    let list = combo(rect, value, true, (1.0, [0x55; 3]));
    parts.extend(list.map(|part| if host { part } else { faded(part, 0.45) }));
    parts.push(button(change, words, look, !host));
  }
  parts
}

/// The parts of the menu but the ground and the speaker waves, for the creator `host` or a guest,
/// with the rows of `names`, as the drawing that the expected values come from draws them.
struct Shape {
  host: bool,
  names: Vec<&'static str>,
  chosen: usize,
  over: Option<usize>,
  looks: [[[u8; 3]; 2]; 3],
  mute: [[u8; 3]; 2],
  muted: bool,
  thumbs: [(f64, bool); 2],
  kick: Option<[[u8; 3]; 2]>,
  changes: [[[u8; 3]; 2]; 2],
}

impl Default for Shape {
  fn default() -> Self {
    let greens = [[0x8c, 0xad, 0x62], [0x6c, 0x8d, 0x42]];
    Self {
      host: true,
      names: vec!["Name  (you)", "Cible 1", "Cible 2", "Cible 3"],
      chosen: 0,
      over: None,
      looks: [greens, GREY_UP, GREY_UP],
      mute: GREY_UP,
      muted: false,
      thumbs: [(64.0, false), (0.0, false)],
      kick: None,
      changes: [GREY_UP; 2],
    }
  }
}

impl Shape {
  fn parts(&self) -> Vec<Part> {
    let (title, head) = if self.host {
      ("Room settings:", HEAD)
    } else {
      ("Room settings: for its creator alone", [0x77; 3])
    };
    let mut parts = vec![
      continued(self.looks[0]),
      exit(self.looks[1]),
      mute(self.mute, self.muted),
      thumb([72.0, 259.0], self.thumbs[0].0, self.thumbs[0].1),
      thumb([170.0, 259.0], self.thumbs[1].0, self.thumbs[1].1),
      alone(title, [262.0, 72.0], 16.0, HEAD),
      alone("Map:", [262.0, 211.0], 13.5, head),
      alone("Mode:", [262.0, 245.0], 13.5, head),
    ];
    parts.extend(rows(&self.names, self.chosen, self.over, self.host));
    let kick = self.kick.map_or_else(|| (RED_UP, true), |look| (look, false));
    parts.push(button([562.0, 88.0, 110.0, 23.0], "Kick", kick.0, kick.1));
    let changes = if self.host { self.changes } else { [GREY_UP; 2] };
    parts.extend(lists(changes, self.host));
    parts
  }
}

/// The parts that the menu draws but its ground, with the speaker without its waves.
fn drawn(menu: &Menu, roster: Roster<'_>, options: Options) -> Vec<Part> {
  let mut parts = parts(menu, roster, options);
  parts.remove(0);
  parts[2] = unstroked(&parts[2]);
  parts
}

#[test]
fn the_menu_of_the_creator_draws_each_part_at_its_place_size_and_colour() {
  let four = players(4);
  let menu = Menu::default();
  assert_eq!(drawn(&menu, roster(&four, 0), Options::default()), Shape::default().parts());
}

#[test]
fn a_guest_sees_the_part_of_the_room_at_45_percent_and_dead() {
  let four = players(4);
  let shape = Shape {
    host: false,
    names: vec!["Name", "Cible 1  (you)", "Cible 2", "Cible 3"],
    ..Shape::default()
  };
  assert_eq!(drawn(&Menu::default(), roster(&four, 1), Options::default()), shape.parts());
}

#[test]
fn the_rows_follow_the_players_of_the_room_and_the_kick_is_dead_for_the_player_alone() {
  for count in [1, 2, 4] {
    let some = players(count);
    let names = ["Name  (you)", "Cible 1", "Cible 2", "Cible 3"][..count].to_vec();
    let shape = Shape { names, ..Shape::default() };
    assert_eq!(drawn(&Menu::default(), roster(&some, 0), Options::default()), shape.parts());
  }
}

#[test]
#[expect(
  clippy::float_cmp,
  reason = "the edges of the stage are whole units, which an f64 holds exactly"
)]
fn the_ground_draws_the_veil_the_bar_the_panels_the_heads_the_rails_and_the_help() {
  let four = players(4);
  let ground = &parts(&Menu::default(), roster(&four, 0), Options::default())[0];
  assert_eq!(ground.rect, [0.0, 0.0, 700.0, 500.0]);
  let veil = Mark::Fill { rect: [0.0, 0.0, 700.0, 500.0], colour: [0; 3] };
  assert_eq!(ground.marks[0], Mark::Faded { opacity: 0.8118, marks: vec![veil] });
  assert_eq!(
    ground.marks[1],
    Mark::Round { rect: [9.95, 9.0, 679.0, 38.45], radius: 5.0, colour: [0x22; 3] }
  );
  let hint = text("Escape, or click CONTINUE !", [26.0, 32.4], 15.5, WHITE, Anchor::Baseline);
  assert_eq!(ground.marks[3], hint);
  let split = vec![[[250.5, 62.0], [250.5, 282.0]]];
  assert_eq!(ground.marks[5], Mark::Stroke { segments: split, width: 1.0, colour: [0x66; 3] });
  let soft = [0x99; 3];
  assert_eq!(
    ground.marks[6..11],
    [
      text("Class:", [28.25, 72.0], 16.0, HEAD, Anchor::Baseline),
      text("Sound", [64.0, 252.0], 9.0, soft, Anchor::Baseline),
      text("Graphics", [162.0, 252.0], 9.0, soft, Anchor::Baseline),
      text("Low", [234.0, 284.0], 9.0, soft, Anchor::Foot),
      text("High", [170.0, 284.0], 9.0, soft, Anchor::Foot),
    ]
  );
  let fill = |rect, colour| Mark::Fill { rect, colour };
  let ticks: Vec<f64> = [-0.5, 5.9, 12.3, 18.7, 25.1, 31.5, 37.9, 44.3, 50.7, 57.1, 63.5].to_vec();
  let mut rails =
    vec![fill([72.0, 259.0, 64.0, 2.0], [0x55; 3]), fill([73.0, 259.5, 62.0, 1.0], [0x1b; 3])];
  for tick in ticks {
    let [x, rect] = [72.0 + tick, 0.0];
    let at = ground.marks[11 + rails.len()].clone();
    let Mark::Fill { rect: [got, ..], .. } = at else { panic!("{at:?}") };
    assert!((got - x).abs() < 1e-9 + rect, "{got} is not {x}");
    rails.push(at);
  }
  for (tick, at) in [63.5, 31.5, -0.5].into_iter().zip(26..) {
    assert_eq!(ground.marks[at], fill([170.0 + tick, 256.0, 1.0, 2.0], [0x77; 3]));
  }
  let texts: Vec<(String, [f64; 2], f64, Family)> = ground.marks[29..]
    .iter()
    .filter_map(|mark| match mark {
      Mark::Text(line) => Some((line.text.clone(), line.at, line.size, line.family)),
      _ => None,
    })
    .collect();
  let lifted = |y: f64| y - 11.23;
  assert_eq!(texts.len(), 29);
  assert_eq!(texts[0], ("Movement :".to_owned(), [51.0, lifted(336.0)], 10.0, Family::Arial));
  assert_eq!(texts[2], ("Z/W".to_owned(), [143.0, lifted(383.4)], 9.0, Family::Verdana));
  assert_eq!(
    texts[28],
    (
      "won't be able to defend yourself properly.".to_owned(),
      [418.0, lifted(376.0)],
      9.0,
      Family::Arial
    )
  );
}

#[test]
fn each_button_shows_its_look_up_over_and_down() {
  let four = players(4);
  let mut options = Options::default();
  let green_over = [[0xa4, 0xc5, 0x7a], [0x6c, 0x8d, 0x42]];
  let green_down = [[0x6c, 0x8d, 0x42], [0x9e, 0xbf, 0x74]];
  let mut menu = Menu::default();
  let shown = |menu: &Menu, options: Options| drawn(menu, roster(&four, 0), options);
  menu.point(CONTINUE, roster(&four, 0));
  let mut shape = Shape::default();
  shape.looks[0] = green_over;
  assert_eq!(shown(&menu, options), shape.parts());
  menu.press(CONTINUE, roster(&four, 0));
  shape.looks[0] = green_down;
  assert_eq!(shown(&menu, options), shape.parts());
  menu.point(EXIT, roster(&four, 0));
  shape.looks = [Shape::default().looks[0], GREY_OVER, GREY_UP];
  assert_eq!(shown(&menu, options), shape.parts());
  menu.release(EXIT, roster(&four, 0), &mut options);
  menu.press(EXIT, roster(&four, 0));
  shape.looks[1] = GREY_DOWN;
  assert_eq!(shown(&menu, options), shape.parts());
  menu = Menu::default();
  menu.point(MUTE, roster(&four, 0));
  let mut shape = Shape { mute: GREY_OVER, ..Shape::default() };
  assert_eq!(shown(&menu, options), shape.parts());
  menu.press(MUTE, roster(&four, 0));
  shape.mute = GREY_DOWN;
  assert_eq!(shown(&menu, options), shape.parts());
  menu = Menu::default();
  menu.point(CHANGE_MAP, roster(&four, 0));
  let mut shape = Shape { changes: [GREY_OVER, GREY_UP], ..Shape::default() };
  assert_eq!(shown(&menu, options), shape.parts());
  menu.press(CHANGE_MODE, roster(&four, 0));
  shape.changes = [GREY_UP, GREY_DOWN];
  assert_eq!(shown(&menu, options), shape.parts());
}

/// A click chooses a row, Kick shows its looks on the row of another player and picks his kick,
/// and Change map and Change mode pick the map and the mode that their lists hold.
#[test]
fn a_click_chooses_a_row_whose_kick_kick_picks_and_each_change_picks_the_value_of_its_list() {
  let four = players(4);
  let mut options = Options::default();
  let mut menu = Menu::default();
  assert_eq!(click(&mut menu, KICK, roster(&four, 0), &mut options), None);
  assert_eq!(menu.note, None);
  assert_eq!(click(&mut menu, [300.0, 150.0], roster(&four, 0), &mut options), None);
  menu.point([300.0, 175.0], roster(&four, 0));
  let mut shape = Shape { chosen: 2, over: Some(3), kick: Some(RED_UP), ..Shape::default() };
  assert_eq!(drawn(&menu, roster(&four, 0), options), shape.parts());
  menu.point(KICK, roster(&four, 0));
  shape =
    Shape { chosen: 2, kick: Some([[0x94, 0x40, 0x40], [0x77, 0x23, 0x23]]), ..Shape::default() };
  assert_eq!(drawn(&menu, roster(&four, 0), options), shape.parts());
  menu.press(KICK, roster(&four, 0));
  shape.kick = Some([[0x77, 0x23, 0x23], [0x91, 0x3d, 0x3d]]);
  assert_eq!(drawn(&menu, roster(&four, 0), options), shape.parts());
  let picks = [
    (KICK, Some(Picked::Kick(Id(2)))),
    ([400.0, 205.0], None),
    (CHANGE_MAP, Some(Picked::Change(Change::Map(MapId(0))))),
    ([400.0, 240.0], None),
    (CHANGE_MODE, Some(Picked::Change(Change::Mode(Mode::DeathMatch)))),
  ];
  for (at, picked) in picks {
    assert_eq!(click(&mut menu, at, roster(&four, 0), &mut options), picked);
  }
  assert_eq!((menu.note, options), (None, Options::default()));
  let left = [four[0].clone(), four[1].clone(), four[3].clone()];
  let shape = Shape { names: vec!["Name  (you)", "Cible 1", "Cible 3"], ..Shape::default() };
  assert_eq!(
    drawn(&Menu { chosen: menu.chosen, ..Menu::default() }, roster(&left, 0), options),
    shape.parts()
  );
}

#[test]
fn a_drag_of_each_slider_moves_its_thumb_and_sets_its_value_once_let_go() {
  let four = players(4);
  let mut options = Options::default();
  let mut menu = Menu::default();
  menu.point([100.0, 260.0], roster(&four, 0));
  let shape = Shape { thumbs: [(64.0, true), (0.0, false)], ..Shape::default() };
  assert_eq!(drawn(&menu, roster(&four, 0), options), shape.parts());
  menu.press([130.0, 260.0], roster(&four, 0));
  menu.point([90.3, 300.0], roster(&four, 0));
  let shape = Shape { thumbs: [(18.56, true), (0.0, false)], ..Shape::default() };
  assert_eq!(drawn(&menu, roster(&four, 0), options), shape.parts());
  assert_eq!(menu.cursor(), Cursor::Default);
  assert_eq!(menu.release([90.3, 300.0], roster(&four, 0), &mut options), None);
  assert_eq!(options.volume, 29);
  menu.press([180.0, 260.0], roster(&four, 0));
  menu.point([203.0, 260.0], roster(&four, 0));
  let shape = Shape { thumbs: [(18.56, false), (32.0, true)], ..Shape::default() };
  assert_eq!(drawn(&menu, roster(&four, 0), options), shape.parts());
  menu.release([240.0, 260.0], roster(&four, 0), &mut options);
  assert_eq!(options.quality, Quality::Low);
  menu.press([180.0, 260.0], roster(&four, 0));
  menu.release([500.0, 260.0], roster(&four, 0), &mut options);
  assert_eq!(options, Options { volume: 29, quality: Quality::Low });
  menu.press([180.0, 260.0], roster(&four, 0));
  menu.release([0.0, 260.0], roster(&four, 0), &mut options);
  menu.press([180.0, 260.0], roster(&four, 0));
  menu.release([202.0, 260.0], roster(&four, 0), &mut options);
  assert_eq!(options.quality, Quality::Medium);
}

#[test]
fn the_button_of_the_sound_mutes_it_and_gives_it_back_at_100() {
  let four = players(4);
  let mut options = Options { volume: 29, quality: Quality::High };
  let mut menu = Menu::default();
  assert_eq!(click(&mut menu, MUTE, roster(&four, 0), &mut options), None);
  assert_eq!(options.volume, 0);
  menu.point([0.0, 0.0], roster(&four, 0));
  let shape = Shape { muted: true, thumbs: [(0.0, false), (0.0, false)], ..Shape::default() };
  assert_eq!(drawn(&menu, roster(&four, 0), options), shape.parts());
  click(&mut menu, MUTE, roster(&four, 0), &mut options);
  assert_eq!(options.volume, 100);
}

#[test]
fn a_guest_who_clicks_a_part_of_the_room_sees_the_note_which_fades_in_its_last_20_frames() {
  let four = players(4);
  let mut options = Options::default();
  let mut menu = Menu::default();
  for at in [[300.0, 150.0], KICK, [400.0, 205.0], CHANGE_MAP, [400.0, 240.0], CHANGE_MODE] {
    menu.note = None;
    assert_eq!(click(&mut menu, at, roster(&four, 1), &mut options), None);
    assert_eq!(menu.note, Some((Declined::NotCreator, 120)));
  }
  assert_eq!(menu.chosen, None);
  let note = |opacity: f64| note("You're not the host", opacity);
  assert_eq!(parts(&menu, roster(&four, 1), options).last(), Some(&note(1.0)));
  for _ in 0..110 {
    menu.tick();
  }
  assert_eq!(parts(&menu, roster(&four, 1), options).last(), Some(&note(0.5)));
  for _ in 0..10 {
    menu.tick();
  }
  assert_eq!(parts(&menu, roster(&four, 1), options).len(), 26);
  menu.tick();
  assert_eq!(menu.note, None);
}

/// The note of `words` at `opacity`.
fn note(words: &str, opacity: f64) -> Part {
  let rect = [240.0, 200.0, 220.0, 40.0];
  let back = Mark::Faded { opacity: 0.85, marks: vec![Mark::Fill { rect, colour: [0; 3] }] };
  let words = text(words, [350.0, 220.0], 14.0, WHITE, Anchor::Centre);
  Part { rect, marks: vec![Mark::Faded { opacity, marks: vec![back, words] }] }
}

/// A refusal of the server shows its reason in the note, as a sentence, and the refusal of a
/// player who is not the creator shows the note of a guest.
#[test]
fn a_refusal_of_the_server_shows_its_reason_in_the_note_for_120_frames() {
  let four = players(4);
  let mut menu = Menu::default();
  menu.refuse(Declined::Absent);
  let shown = |menu: &Menu| parts(menu, roster(&four, 0), Options::default()).pop();
  assert_eq!(shown(&menu), Some(note("The player is not in the room.", 1.0)));
  menu.refuse(Declined::NotCreator);
  assert_eq!(shown(&menu), Some(note("You're not the host", 1.0)));
  (0..120).for_each(|_| menu.tick());
  assert_eq!(
    (menu.note, shown(&menu).map(|part| part.rect)),
    (None, Some([562.0, 230.0, 110.0, 22.0]))
  );
}

#[test]
fn continue_escape_and_exit_pick_and_a_press_out_of_its_part_picks_nothing() {
  let four = players(4);
  let mut options = Options::default();
  let mut menu = Menu::default();
  assert_eq!(click(&mut menu, CONTINUE, roster(&four, 1), &mut options), Some(Picked::Continue));
  assert_eq!(click(&mut menu, EXIT, roster(&four, 1), &mut options), Some(Picked::Exit));
  assert_eq!(menu.key(&Key::Named(NamedKey::Escape)), Some(Picked::Continue));
  assert_eq!(menu.key(&Key::Character("a".into())), None);
  menu.press(CONTINUE, roster(&four, 1));
  assert_eq!(menu.release(EXIT, roster(&four, 1), &mut options), None);
  assert_eq!(menu.cursor(), Cursor::Hand);
  menu.point([5.0, 5.0], roster(&four, 1));
  assert_eq!(menu.cursor(), Cursor::Default);
  assert_eq!(menu.release([5.0, 5.0], roster(&four, 1), &mut options), None);
}

#[test]
fn the_options_start_at_the_full_volume_and_the_best_quality() {
  assert_eq!(Options::default(), Options { volume: 100, quality: Quality::High });
}
