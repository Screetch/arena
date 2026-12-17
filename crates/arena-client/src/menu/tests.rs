use arena_protocol::{Change, Declined, MapId, Member, Mode};
use arena_sim::map::{DUSK, FIRST};
use arena_sim::moves::{Id, Limits, Team};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

use super::{Drop, Menu, Options, Picked, Quality, Roster};
use crate::creation::{Limit, Shade, combo, values};
use crate::font::{Family, Font};
use crate::lobby::Cursor;
use crate::picture::{Anchor, Line, Mark, curve, outline};
use crate::sprites::tests::{cases, field, number, thousandths};
use crate::sprites::{Frame, figure};
use crate::stage::Part;

/// The advance of a text, as the drawing that the expected values come from measures it: 7 units
/// for each character.
fn width(text: &str, _: Font, _: f64) -> f64 {
  7.0 * f64::from(u16::try_from(text.chars().count()).expect("a line is short"))
}

const WHITE: [u8; 3] = [0xff; 3];
const HEAD: [u8; 3] = [0xcc; 3];
const CONTINUE: [f64; 2] = [400.0, 25.0];
const EXIT: [f64; 2] = [600.0, 25.0];
const MUTE: [f64; 2] = [35.0, 255.0];
const KICK: [f64; 2] = [600.0, 95.0];
const CHANGE_MAP: [f64; 2] = [600.0, 205.0];
const MAP_LIST: [f64; 2] = [400.0, 205.0];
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

/// The roster of the player `me` of `players` in a room of [`Mode::DeathMatch`] with the limits and
/// the map of the settings that a player gets when he changes none: 20 kills, 200 points and the
/// first map.
fn roster(players: &[Member], me: u32) -> Roster<'_> {
  let limits = Limits { kills: 20, score: 200 };
  Roster { me: Id(me), players, role: 1, team: None, mode: Mode::DeathMatch, limits, map: FIRST }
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
  Mark::Text(Line { text: words.to_owned(), at, font: Family::Arial.into(), size, colour, anchor })
}

/// The part of a line of text alone, in its box.
fn alone(words: &str, [x, y]: [f64; 2], size: f64, colour: [u8; 3]) -> Part {
  let rect = [x, y - size, width(words, Family::Arial.into(), size), 1.25 * size];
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

/// The edge of a list: its width and its colour.
type Edge = (f64, [u8; 3]);
const UP: Edge = (1.0, [0x55; 3]);
const OVER: Edge = (1.5, [0x80, 0x55, 0x55]);
const DOWN: Edge = (1.5, [0x76, 0x34, 0x34]);

/// The lists of the map, of the mode and of the limit with their buttons, in the looks of `looks`,
/// the list of the maps on the first map with no light, the list of the modes with the name of a
/// mode and an edge, and the list of the limit with its value and an edge. The lists of the map and
/// of the mode show at the opacity of a guest unless `host`, and the list of the limit unless
/// `host` and the mode has a limit, which "None" says it has not.
fn lists(
  looks: [[[u8; 3]; 2]; 3],
  host: bool,
  (mode, look): (&str, Edge),
  (limit, edge): (&str, Edge),
) -> Vec<Part> {
  let limited = host && limit != "None";
  let mut parts = Vec::new();
  for ((rect, value, (fixed, edge), live, change, words), looks) in [
    (
      [310.0, 196.0, 242.0, 22.0],
      "Grey map",
      (!host, UP),
      host,
      [562.0, 196.0, 110.0, 22.0],
      "Change map",
    ),
    (MODE_BOX, mode, (!host, look), host, [562.0, 230.0, 110.0, 22.0], "Change mode"),
    (LIMIT_BOX, limit, (!limited, edge), limited, [562.0, 264.0, 110.0, 22.0], "Change limit"),
  ]
  .into_iter()
  .zip(looks)
  {
    let list = combo(rect, value, Shade { faded: true, fixed, edge });
    parts.extend(list.map(|part| if live { part } else { faded(part, 0.45) }));
    parts.push(button(change, words, looks, !live));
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
  changes: [[[u8; 3]; 2]; 3],
  mode: (&'static str, Edge),
  limit: (&'static str, Edge),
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
      changes: [GREY_UP; 3],
      mode: ("DeathMatch", UP),
      limit: ("20 kills", UP),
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
    ];
    parts.extend(classes(1, None));
    parts.extend([
      alone(title, [262.0, 72.0], 16.0, HEAD),
      alone("Map:", [262.0, 211.0], 13.5, head),
      alone("Mode:", [262.0, 245.0], 13.5, head),
      alone("Limit:", [262.0, 279.0], 13.5, if self.limit.0 == "None" { [0x77; 3] } else { head }),
    ]);
    parts.extend(rows(&self.names, self.chosen, self.over, self.host));
    let kick = self.kick.map_or_else(|| (RED_UP, true), |look| (look, false));
    parts.push(button([562.0, 88.0, 110.0, 23.0], "Kick", kick.0, kick.1));
    let changes = if self.host { self.changes } else { [GREY_UP; 3] };
    parts.extend(lists(changes, self.host, self.mode, self.limit));
    parts
  }
}

/// The parts that the menu draws but its ground, with the speaker without its waves.
fn drawn(menu: &Menu, roster: Roster<'_>, options: Options) -> Vec<Part> {
  let mut parts = parts(menu, roster, options);
  parts.drain(..GROUND);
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

/// The panel of the room with one and with two players: its creator alone has Kick dead, and
/// lives once he chooses the row of the other player; a guest sees the whole panel dead.
#[test]
fn the_panel_of_the_room_with_one_and_two_players_serves_its_creator_and_its_guest() {
  let (one, two) = (players(1), players(2));
  let mut options = Options::default();
  let solo = Shape { names: vec!["Name  (you)"], ..Shape::default() };
  assert_eq!(drawn(&Menu::default(), roster(&one, 0), options), solo.parts());
  let mut menu = Menu::default();
  let mut shape = Shape { names: vec!["Name  (you)", "Cible 1"], ..Shape::default() };
  assert_eq!(drawn(&menu, roster(&two, 0), options), shape.parts());
  assert_eq!(click(&mut menu, KICK, roster(&two, 0), &mut options), None);
  assert_eq!(click(&mut menu, [300.0, 125.0], roster(&two, 0), &mut options), None);
  shape = Shape { chosen: 1, kick: Some(RED_UP), ..shape };
  assert_eq!(drawn(&menu, roster(&two, 0), options), shape.parts());
  let kick = Some(Picked::Kick(Id(1)));
  assert_eq!(click(&mut menu, KICK, roster(&two, 0), &mut options), kick);
  assert_eq!(menu.note, None);
  let guest = Shape { host: false, names: vec!["Name", "Cible 1  (you)"], ..Shape::default() };
  let mut menu = Menu::default();
  assert_eq!(drawn(&menu, roster(&two, 1), options), guest.parts());
  assert_eq!(click(&mut menu, [300.0, 100.0], roster(&two, 1), &mut options), None);
  assert_eq!(menu.chosen, None);
  assert_eq!(click(&mut menu, KICK, roster(&two, 1), &mut options), None);
  assert_eq!(options, Options::default());
}

/// The count of the parts of the ground, which no state changes.
const GROUND: usize = 66;

#[test]
fn the_ground_draws_the_veil_the_bar_the_panels_and_the_heads_each_as_a_part() {
  let four = players(4);
  let parts = parts(&Menu::default(), roster(&four, 0), Options::default());
  let stage = [0.0, 0.0, 700.0, 500.0];
  let veil = Mark::Fill { rect: stage, colour: [0; 3] };
  let bar = [9.95, 9.0, 679.0, 38.45];
  let panel = |rect| {
    let round = Mark::Round { rect, radius: 5.0, colour: [0x33; 3] };
    faded(Part { rect, marks: vec![round] }, 0.749)
  };
  let arrow = vec![
    [[313.0, 28.0], [343.0, 28.0]],
    [[336.0, 22.5], [343.0, 28.0]],
    [[343.0, 28.0], [336.0, 33.5]],
  ];
  let split = vec![[[250.5, 62.0], [250.5, 282.0]]];
  let soft = [0x99; 3];
  let footed = |words: &str, [x, y]: [f64; 2]| {
    let advance = width(words, Family::Arial.into(), 9.0);
    let marks = vec![text(words, [x, y], 9.0, soft, Anchor::Foot)];
    Part { rect: [x - advance / 2.0, y - 9.0, advance, 11.25], marks }
  };
  assert_eq!(
    parts[..12],
    [
      faded(Part { rect: stage, marks: vec![veil] }, 0.8118),
      Part { rect: bar, marks: vec![Mark::Round { rect: bar, radius: 5.0, colour: [0x22; 3] }] },
      panel([10.5, 53.45, 678.95, 237.0]),
      panel([10.5, 296.9, 678.95, 193.0]),
      Part {
        rect: bar,
        marks: vec![text(
          "Escape, or click CONTINUE !",
          [26.0, 32.4],
          15.5,
          WHITE,
          Anchor::Baseline
        )],
      },
      Part {
        rect: [312.0, 21.5, 32.0, 13.0],
        marks: vec![Mark::Stroke { segments: arrow, width: 2.0, colour: WHITE }],
      },
      Part {
        rect: [250.0, 61.5, 1.0, 221.0],
        marks: vec![Mark::Stroke { segments: split, width: 1.0, colour: [0x66; 3] }],
      },
      alone("Class:", [28.25, 72.0], 16.0, HEAD),
      alone("Sound", [64.0, 252.0], 9.0, soft),
      alone("Graphics", [162.0, 252.0], 9.0, soft),
      footed("Low", [234.0, 284.0]),
      footed("High", [170.0, 284.0]),
    ]
  );
}

#[test]
#[expect(
  clippy::float_cmp,
  reason = "the ticks of the quality stand at whole units and halves, which an f64 holds exactly"
)]
fn the_ground_draws_the_rails_and_the_help_in_parts_that_hold_their_marks_closely() {
  let four = players(4);
  let parts = parts(&Menu::default(), roster(&four, 0), Options::default());
  let fill = |rect, colour| Mark::Fill { rect, colour };
  let [volume, quality] = [&parts[12], &parts[13]];
  assert_eq!((volume.rect, quality.rect), ([71.5, 256.0, 65.0, 5.0], [169.5, 256.0, 65.0, 5.0]));
  assert_eq!(
    volume.marks[..2],
    [fill([72.0, 259.0, 64.0, 2.0], [0x55; 3]), fill([73.0, 259.5, 62.0, 1.0], [0x1b; 3])]
  );
  let ticks = [-0.5, 5.9, 12.3, 18.7, 25.1, 31.5, 37.9, 44.3, 50.7, 57.1, 63.5];
  for (tick, at) in ticks.into_iter().zip(&volume.marks[2..]) {
    let Mark::Fill { rect: [got, ..], .. } = *at else { panic!("{at:?}") };
    assert!((got - 72.0 - tick).abs() < 1e-9, "{got} is not {}", 72.0 + tick);
  }
  for (tick, at) in [63.5, 31.5, -0.5].into_iter().zip(&quality.marks[2..]) {
    assert_eq!(*at, fill([170.0 + tick, 256.0, 1.0, 2.0], [0x77; 3]));
  }
  let help = &parts[14..GROUND];
  let texts: Vec<(String, [f64; 2], f64, Family)> = help
    .iter()
    .flat_map(|part| &part.marks)
    .filter_map(|mark| match mark {
      Mark::Text(line) => Some((line.text.clone(), line.at, line.size, line.font.family)),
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
  assert_eq!(
    help[1],
    Part {
      rect: [133.25, 323.7 - 11.23, 21.0, 21.0],
      marks: vec![Mark::Frame {
        rect: [133.75, 324.2 - 11.23, 20.0, 20.0],
        width: 1.0,
        colour: WHITE
      }],
    }
  );
  assert_eq!(help[5].rect, [138.5, 327.95 - 11.23, 10.75, 5.5]);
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
  let mut shape = Shape { changes: [GREY_OVER, GREY_UP, GREY_UP], ..Shape::default() };
  assert_eq!(shown(&menu, options), shape.parts());
  menu.press(CHANGE_MODE, roster(&four, 0));
  shape.changes = [GREY_UP, GREY_DOWN, GREY_UP];
  assert_eq!(shown(&menu, options), shape.parts());
}

/// A click chooses a row, Kick shows its looks on the row of another player and picks his kick,
/// and Change map, Change mode and Change limit pick the map, the mode and the limit that their
/// lists hold.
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
    (LIMIT_LIST, None),
    (CHANGE_LIMIT, Some(Picked::Change(Change::Kills(20)))),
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
  assert_eq!(parts(&menu, roster(&four, 1), options).len(), GROUND + 54);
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
    (None, Some([562.0, 264.0, 110.0, 22.0]))
  );
}

#[test]
fn continue_escape_and_exit_pick_and_a_press_out_of_its_part_picks_nothing() {
  let four = players(4);
  let mut options = Options::default();
  let mut menu = Menu::default();
  assert_eq!(click(&mut menu, CONTINUE, roster(&four, 1), &mut options), Some(Picked::Continue));
  assert_eq!(click(&mut menu, EXIT, roster(&four, 1), &mut options), Some(Picked::Exit));
  let escape = PhysicalKey::Code(KeyCode::Escape);
  assert_eq!(menu.key(escape, &Key::Named(NamedKey::Escape)), Some(Picked::Continue));
  assert_eq!(menu.key(PhysicalKey::Code(KeyCode::KeyA), &Key::Character("a".into())), None);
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

/// A line of `words` of `size` in bold Arial on its baseline at `at`.
fn bolded(words: &str, at: [f64; 2], size: f64, colour: [u8; 3], anchor: Anchor) -> Line {
  let font = Font { family: Family::Arial, bold: true };
  Line { text: words.to_owned(), at, font, size, colour, anchor }
}

const GREY_NUMBER: [u8; 3] = [0x77; 3];
const GREY_NAME: [u8; 3] = [0xbb; 3];

/// The look of a card: the grey of its back, the width of its edge, 1.5 for the red edge of the
/// chosen card, the colours of its number and of its name, and the opacity of the eye of the
/// spectator.
type Card = (u8, f64, [u8; 3], [u8; 3], f64);

/// The parts of the card of `role` in its look.
fn card(role: u8, (back, edge, number, name, eye): Card) -> [Part; 3] {
  let x = 28.0 + 54.0 * f64::from(role);
  let rect = [x, 80.0, 48.0, 64.0];
  let segments = outline([x + 0.6, 80.6, 46.8, 62.8], 5.0);
  let edge = if edge > 1.2 {
    Mark::Stroke { segments, width: 1.5, colour: [0xa8, 0x6a, 0x6a] }
  } else {
    Mark::Faded { opacity: 0.5, marks: vec![Mark::Stroke { segments, width: 1.2, colour: [3; 3] }] }
  };
  let mut marks = vec![Mark::Round { rect, radius: 5.0, colour: [back; 3] }, edge];
  if role == 0 {
    let at = |[across, down]: [f64; 2]| [52.0 + across * 0.55, 108.8 + down * 0.55];
    let lids =
      [[[-14.0, 0.0], [0.0, -13.0], [14.0, 0.0]], [[14.0, 0.0], [0.0, 13.0], [-14.0, 0.0]]];
    let mut segments = Vec::new();
    for [from, control, to] in lids {
      let points = curve(at(from), at(control), at(to));
      segments.extend(points.windows(2).map(|pair| [pair[0], pair[1]]));
    }
    let pupil = (0..32_u32)
      .map(|step| {
        let angle = std::f64::consts::TAU * f64::from(step) / 32.0;
        at([4.5 * angle.cos(), 4.5 * angle.sin()])
      })
      .collect();
    let ink = [0x9a; 3];
    let eye_marks = vec![
      Mark::Stroke { segments, width: 1.1, colour: ink },
      Mark::Polygon { points: pupil, colour: ink },
    ];
    marks.push(Mark::Faded { opacity: eye, marks: eye_marks });
  }
  let digit = role.to_string();
  let number = bolded(&digit, [x + 5.0, 91.0], 9.0, number, Anchor::Baseline);
  let words = ["SPECTATOR", "NINJA", "WARRIOR", "MAGE"][usize::from(role)];
  let advance = width(words, Family::Arial.into(), 9.0);
  let name = bolded(words, [x + 24.0, 155.0], 9.0, name, Anchor::Foot);
  [
    Part { rect, marks },
    Part { rect: [x + 5.0, 82.0, 7.0, 11.25], marks: vec![Mark::Text(number)] },
    Part { rect: [x + 24.0 - advance / 2.0, 146.0, advance, 11.25], marks: vec![Mark::Text(name)] },
  ]
}

/// The parts of the box of the powers of the class `name`, with its `life` at `info`, its `mark`,
/// and each line of a key: the bold name of the key and the rest of the line at its x, which the
/// box cuts at its right edge, 234.
fn powers(
  name: &str,
  (life, info): (&str, f64),
  mark: [u8; 3],
  lines: &[(&str, &str, f64)],
) -> Vec<Part> {
  let rect = [28.0, 161.0, 210.0, 72.0];
  let segments = outline([28.6, 161.6, 208.8, 70.8], 5.0);
  let back = vec![
    Mark::Round { rect, radius: 5.0, colour: [0x1f; 3] },
    Mark::Faded {
      opacity: 0.5,
      marks: vec![Mark::Stroke { segments, width: 1.2, colour: [3; 3] }],
    },
  ];
  let bar = [29.0, 167.0, 3.0, 60.0];
  let head = Part {
    rect: [38.0, 163.5, width(name, Family::Arial.into(), 10.5), 13.125],
    marks: vec![Mark::Text(bolded(name, [38.0, 174.0], 10.5, WHITE, Anchor::Baseline))],
  };
  let mut parts = vec![
    Part { rect, marks: back },
    Part { rect: bar, marks: vec![Mark::Fill { rect: bar, colour: mark }] },
    head,
    alone(life, [info, 174.0], 9.0, HEAD),
  ];
  for ((key, rest, x), at) in lines.iter().zip(0_u32..) {
    let y = 187.0 + 12.0 * f64::from(at);
    if !key.is_empty() {
      let named = bolded(key, [38.0, y], 9.0, WHITE, Anchor::Baseline);
      let rect = [38.0, y - 9.0, width(key, Family::Arial.into(), 9.0), 11.25];
      parts.push(Part { rect, marks: vec![Mark::Text(named)] });
    }
    let mut part = alone(rest, [*x, y], 9.0, GREY_NAME);
    if part.rect[0] + part.rect[2] > 234.0 {
      let clip = Mark::Clipped { rect: [34.0, 161.0, 200.0, 72.0], marks: part.marks };
      part = Part { rect: [*x, y - 9.0, 234.0 - x, 11.25], marks: vec![clip] };
    }
    parts.push(part);
  }
  parts
}

/// The box of the powers of each class, with the mark of the chosen class or the lighter one.
fn powers_of(role: u8, mark: [u8; 3]) -> Vec<Part> {
  match role {
    0 => powers(
      "SPECTATOR",
      ("No life, no weapon", 107.0),
      mark,
      &[
        ("", "Watch the round from anywhere.", 38.0),
        ("", "The arrows move the view.", 38.0),
        ("", "Choose a class to fight again.", 38.0),
      ],
    ),
    1 => powers(
      "NINJA",
      ("100 HP \u{b7} runs faster", 79.0),
      mark,
      &[
        ("Space:", "teleport to where you aim.", 87.0),
        ("1", "Shurikens: thrown stars, hold to charge.", 52.0),
        ("2", "Dagger: quick cut, double-click: special.", 52.0),
        ("3", "Smoke bomb: stuns the ones it hits.", 52.0),
      ],
    ),
    2 => powers(
      "WARRIOR",
      ("150 HP", 93.0),
      mark,
      &[
        ("Space in the air:", "double jump.", 164.0),
        ("1", "Sword: fast cuts, double-click: special.", 52.0),
        ("2", "Spears: thrown, stick in walls, hold to charge.", 52.0),
        ("3", "Shield: blocks blows and bashes.", 52.0),
      ],
    ),
    _ => powers(
      "MAGE",
      ("100 HP", 72.0),
      mark,
      &[
        ("Space held:", "thrust flight.", 122.0),
        ("1", "Fireball: hold to charge it.", 52.0),
        ("2", "Lightning: a quick strike.", 52.0),
        ("3", "Shockwave: pushes the others away.", 52.0),
      ],
    ),
  }
}

/// The cards of the classes and the box of the powers, as the player who asks `role` sees them
/// with the card of `over` under the pointer.
fn classes(role: u8, over: Option<u8>) -> Vec<Part> {
  const RED: [u8; 3] = [0x76, 0x34, 0x34];
  const LIGHT: [u8; 3] = [0x80, 0x55, 0x55];
  let mut parts = Vec::new();
  for index in 0..4 {
    let (on, pointed) = (index == role, over == Some(index));
    let back = if pointed { 0x3c } else { 0x2b };
    let number = if on || pointed { WHITE } else { GREY_NUMBER };
    let look = (
      back,
      if on { 1.5 } else { 1.2 },
      number,
      if on { WHITE } else { GREY_NAME },
      if pointed { 1.0 } else { 0.4 },
    );
    parts.extend(card(index, look));
  }
  let shown = over.unwrap_or(role);
  parts.extend(powers_of(shown, if shown == role { RED } else { LIGHT }));
  parts
}

/// The cards and the box of the powers show as the drawing that the expected values come from
/// draws them, for each chosen class and each card under the pointer: the chosen card with its
/// red edge, its white number and its white name, the card under the pointer with the lighter
/// back and the white number, the eye of the spectator in full light only under the pointer, and
/// the box of the class under the pointer, else of the chosen class, with the lighter mark while
/// it shows another class than the chosen one.
#[test]
fn the_cards_and_the_box_show_the_chosen_class_and_the_class_under_the_pointer() {
  let one = players(1);
  for role in 1..=3 {
    for over in [None, Some(0), Some(1), Some(2), Some(3)] {
      let mut menu = Menu::default();
      let at = over.map_or([5.0, 5.0], |over| [52.0 + 54.0 * f64::from(over), 112.0]);
      let seat = Roster { role, ..roster(&one, 0) };
      menu.point(at, seat);
      let drawn = parts(&menu, seat, Options::default());
      let want = classes(role, over);
      assert_eq!(drawn.len(), GROUND + 24 + want.len(), "role {role}, over {over:?}");
      for (index, (got, want)) in drawn[GROUND + 5..].iter().zip(want).enumerate() {
        assert_eq!(got, &want, "role {role}, over {over:?}, part {index}");
      }
    }
  }
}

/// A click on the card of a role, or its key of the row or of the numpad, picks that role, and a
/// click on the card of the spectator, which a hand points to, or the key 0 of the row or of
/// the numpad, picks the role 0.
#[test]
fn a_card_or_its_key_picks_its_role_and_the_card_of_the_spectator_picks_the_role_0() {
  let one = players(1);
  let mut options = Options::default();
  let mut menu = Menu::default();
  for role in 0..=3 {
    let at = [52.0 + 54.0 * f64::from(role), 112.0];
    assert_eq!(click(&mut menu, at, roster(&one, 0), &mut options), Some(Picked::Role(role)));
  }
  assert_eq!(menu.cursor(), Cursor::Hand);
  assert_eq!(options, Options::default());
  let keys = [
    (KeyCode::Digit1, "1", Some(Picked::Role(1))),
    (KeyCode::Numpad2, "2", Some(Picked::Role(2))),
    (KeyCode::Digit3, "\"", Some(Picked::Role(3))),
    (KeyCode::Numpad3, "3", Some(Picked::Role(3))),
    (KeyCode::Digit0, "\u{e0}", Some(Picked::Role(0))),
    (KeyCode::Numpad0, "0", Some(Picked::Role(0))),
  ];
  for (place, text, picked) in keys {
    assert_eq!(menu.key(PhysicalKey::Code(place), &Key::Character(text.into())), picked, "{text}");
  }
}

/// The figure of the chosen card, after each count of steps of the world, shows the characters of
/// the drawing that the expected values come from, at the scale 1 of a stage at the top left
/// corner of the screen: each cell with its place, its character, its ink and its fill. The
/// figures of the other cards stay still, at 40 percent.
#[test]
fn the_figure_of_the_chosen_card_moves_at_each_step_and_the_others_stay_still() {
  for (head, lines) in cases(include_str!("figures.txt"), "figure") {
    let words: Vec<&str> = head.split(' ').collect();
    let (role, steps): (u8, u32) = (field(&words, 1), field(&words, 2));
    let mut menu = Menu::default();
    for _ in 0..steps {
      menu.step(role, 0.0);
    }
    let figures = menu.figures(role);
    let shown = figures.map(|one| (one.steps, one.opacity));
    let mut still = [(0, 0.4); 3];
    still[usize::from(role - 1)] = (steps, 1.0);
    assert_eq!(shown, still, "{head}");
    let one = figures[usize::from(role - 1)];
    let frame = Frame { screen: [700.0, 500.0], time: one.time, quality: Quality::High };
    let drawn = figure(one.clip, one.matrix, frame).expect("it shows");
    let patch = drawn.patch;
    let got: Vec<Vec<f64>> = drawn
      .glyphs
      .iter()
      .map(|glyph| {
        let x = patch.x0 + f64::from(glyph.column) * f64::from(patch.width);
        let y = patch.y0 + f64::from(glyph.row) * f64::from(patch.height);
        let [ink, fill] = [glyph.ink, glyph.fill].map(|colour| colour.map(f64::from));
        vec![
          x,
          y,
          f64::from(glyph.level),
          ink[0],
          ink[1],
          ink[2],
          thousandths(glyph.opacity),
          fill[0],
          fill[1],
          fill[2],
          thousandths(glyph.fill_opacity),
        ]
      })
      .collect();
    let want: Vec<Vec<f64>> =
      lines.iter().map(|line| line.split(' ').map(number).collect()).collect();
    assert_eq!(got, want, "{head}");
  }
}

const MODES: [(Mode, &str); 5] = [
  (Mode::DeathMatch, "DeathMatch"),
  (Mode::TeamDeathMatch, "Team DeathMatch"),
  (Mode::TeamDeathMatchNoRespawn, "Team DeathMatch w/ no respawn"),
  (Mode::CaptureTheFlag, "Capture The Flag"),
  (Mode::LastManStanding, "Last Man Standing"),
];
const MODE_LIST: [f64; 2] = [400.0, 240.0];
const MODE_BOX: [f64; 4] = [310.0, 230.0, 242.0, 22.0];

/// The open list of the five modes under its box, with the mode `chosen` and the mode `lit`.
fn open(chosen: usize, lit: usize) -> Vec<Part> {
  values(MODE_BOX, &MODES.map(|(_, name)| name.to_owned()), chosen, lit)
}

/// The value of the list of the limit of `mode` at a limit of 40 kills and of 600 points.
fn limit_of(mode: Mode) -> &'static str {
  match mode {
    Mode::DeathMatch => "40 kills",
    Mode::TeamDeathMatch => "600 points",
    Mode::TeamDeathMatchNoRespawn | Mode::CaptureTheFlag | Mode::LastManStanding => "None",
  }
}

/// The list of the modes shows the mode of the room, and the row of the limit its limit, which
/// follows the mode: its head, its list and its button show dead in a mode with no limit. A guest
/// sees each list grey.
#[test]
fn the_lists_of_the_mode_and_of_the_limit_show_the_room_and_a_guest_sees_them_grey() {
  let four = players(4);
  let limits = Limits { kills: 40, score: 600 };
  for (mode, name) in MODES {
    let limit = (limit_of(mode), UP);
    let host = Roster { mode, limits, ..roster(&four, 0) };
    let shape = Shape { mode: (name, UP), limit, ..Shape::default() };
    assert_eq!(drawn(&Menu::default(), host, Options::default()), shape.parts());
    let guest = Roster { mode, limits, ..roster(&four, 1) };
    let names = vec!["Name", "Cible 1  (you)", "Cible 2", "Cible 3"];
    let shape = Shape { host: false, names, mode: (name, UP), limit, ..Shape::default() };
    assert_eq!(drawn(&Menu::default(), guest, Options::default()), shape.parts());
  }
}

#[test]
fn the_creator_opens_the_list_of_the_modes_lights_and_chooses_a_mode_and_change_mode_sends_it() {
  let four = players(4);
  let room = Roster { mode: Mode::CaptureTheFlag, ..roster(&four, 0) };
  let mut options = Options::default();
  let mut menu = Menu::default();
  menu.point(MODE_LIST, room);
  assert_eq!(menu.cursor(), Cursor::Hand);
  let none = ("None", UP);
  let over = Shape { mode: ("Capture The Flag", OVER), limit: none, ..Shape::default() };
  assert_eq!(drawn(&menu, room, options), over.parts());
  assert_eq!(click(&mut menu, MODE_LIST, room, &mut options), None);
  menu.point([400.0, 285.0], room);
  let mut shown =
    Shape { mode: ("Capture The Flag", DOWN), limit: none, ..Shape::default() }.parts();
  shown.extend(open(3, 1));
  assert_eq!(drawn(&menu, room, options), shown);
  assert_eq!(click(&mut menu, [400.0, 285.0], room, &mut options), None);
  let chosen = Shape { mode: ("Team DeathMatch", UP), limit: none, ..Shape::default() };
  assert_eq!(drawn(&menu, room, options), chosen.parts());
  let sent = Some(Picked::Change(Change::Mode(Mode::TeamDeathMatch)));
  assert_eq!(click(&mut menu, CHANGE_MODE, room, &mut options), sent);
  click(&mut menu, MODE_LIST, room, &mut options);
  let escape = PhysicalKey::Code(KeyCode::Escape);
  for (step, lit) in [(NamedKey::ArrowDown, 2), (NamedKey::ArrowDown, 3), (NamedKey::ArrowUp, 2)] {
    assert_eq!(menu.key(PhysicalKey::Code(KeyCode::KeyA), &Key::Named(step)), None);
    assert_eq!(menu.open, Some((Drop::Mode, lit)));
  }
  assert_eq!(menu.key(escape, &Key::Named(NamedKey::Tab)), None);
  assert_eq!(menu.key(escape, &Key::Named(NamedKey::Enter)), None);
  assert_eq!((menu.open, menu.mode), (None, Some(Mode::TeamDeathMatchNoRespawn)));
  click(&mut menu, MODE_LIST, room, &mut options);
  assert_eq!(menu.key(escape, &Key::Named(NamedKey::Escape)), None);
  assert_eq!(menu.open, None);
  click(&mut menu, MODE_LIST, room, &mut options);
  assert_eq!(click(&mut menu, MODE_LIST, room, &mut options), None);
  assert_eq!(menu.open, None);
  click(&mut menu, MODE_LIST, room, &mut options);
  menu.press([400.0, 330.0], room);
  assert_eq!(menu.release([20.0, 480.0], room, &mut options), None);
  assert_eq!(menu.open, None);
  assert_eq!(menu.key(escape, &Key::Named(NamedKey::Escape)), Some(Picked::Continue));
}

const LIMIT_LIST: [f64; 2] = [400.0, 275.0];
const CHANGE_LIMIT: [f64; 2] = [600.0, 275.0];
const LIMIT_BOX: [f64; 4] = [310.0, 264.0, 242.0, 22.0];
const KILLS_SHOWN: [&str; 6] =
  ["10 kills", "20 kills", "40 kills", "60 kills", "80 kills", "100 kills"];
const SCORES_SHOWN: [&str; 6] =
  ["100 points", "200 points", "400 points", "600 points", "800 points", "1000 points"];

/// The creator opens the list of the limit of the mode that plays, on the limit of the room, which
/// opens under its row: the pointer lights a value, a click chooses it, and Change limit sends it.
/// The arrows and Enter choose a value as in the list of the modes.
#[test]
fn the_creator_opens_the_list_of_the_limit_chooses_a_limit_and_change_limit_sends_it() {
  let four = players(4);
  let mut options = Options::default();
  for (mode, name, limit, shown, [chosen, keyed]) in [
    (
      Mode::DeathMatch,
      "DeathMatch",
      Limit::Kills,
      KILLS_SHOWN,
      [Change::Kills(80), Change::Kills(100)],
    ),
    (
      Mode::TeamDeathMatch,
      "Team DeathMatch",
      Limit::Score,
      SCORES_SHOWN,
      [Change::Score(800), Change::Score(1000)],
    ),
  ] {
    let room = Roster { mode, ..roster(&four, 0) };
    let shape = |limit| Shape { mode: (name, UP), limit, ..Shape::default() }.parts();
    let mut menu = Menu::default();
    menu.point(LIMIT_LIST, room);
    assert_eq!(drawn(&menu, room, options), shape((shown[1], OVER)));
    assert_eq!(click(&mut menu, LIMIT_LIST, room, &mut options), None);
    menu.point([400.0, 376.0], room);
    let mut open = shape((shown[1], DOWN));
    open.extend(values(LIMIT_BOX, &shown.map(str::to_owned), 1, 4));
    assert_eq!(drawn(&menu, room, options), open);
    assert_eq!(click(&mut menu, [400.0, 376.0], room, &mut options), None);
    assert_eq!(drawn(&menu, room, options), shape((shown[4], UP)));
    assert_eq!(click(&mut menu, CHANGE_LIMIT, room, &mut options), Some(Picked::Change(chosen)));
    click(&mut menu, LIMIT_LIST, room, &mut options);
    assert_eq!(menu.open, Some((Drop::Limit(limit), 4)));
    let key = PhysicalKey::Code(KeyCode::KeyA);
    assert_eq!(menu.key(key, &Key::Named(NamedKey::ArrowDown)), None);
    assert_eq!(menu.key(key, &Key::Named(NamedKey::Enter)), None);
    assert_eq!(menu.open, None);
    assert_eq!(click(&mut menu, CHANGE_LIMIT, room, &mut options), Some(Picked::Change(keyed)));
  }
  assert_eq!((options, Menu::default().note), (Options::default(), None));
}

/// In a mode with no limit, the list of the limit, "None", opens nothing for the creator, and
/// Change limit sends nothing, with no note. A guest who clicks the row of the limit sends nothing
/// and sees the note.
#[test]
fn the_row_of_the_limit_sends_nothing_in_a_mode_with_no_limit_and_for_a_guest() {
  let four = players(4);
  let mut options = Options::default();
  let room = Roster { mode: Mode::CaptureTheFlag, ..roster(&four, 0) };
  let mut menu = Menu::default();
  menu.point(LIMIT_LIST, room);
  let shape = Shape { mode: ("Capture The Flag", UP), limit: ("None", UP), ..Shape::default() };
  assert_eq!(drawn(&menu, room, options), shape.parts());
  for at in [LIMIT_LIST, CHANGE_LIMIT] {
    assert_eq!(click(&mut menu, at, room, &mut options), None);
  }
  assert_eq!((menu.open, menu.note), (None, None));
  for at in [LIMIT_LIST, CHANGE_LIMIT] {
    assert_eq!(click(&mut menu, at, roster(&four, 1), &mut options), None);
  }
  assert_eq!((menu.open, menu.note), (None, Some((Declined::NotCreator, 120))));
}

/// The list of the limit follows the mode that plays in the room, not the mode that the list of
/// the modes holds: an open list of the limit of a mode that no longer plays neither shows nor
/// takes the pointer, and the list of each limit keeps the choice of the creator while the mode
/// changes and comes back.
#[test]
fn the_list_of_the_limit_follows_the_mode_that_plays_and_keeps_the_choice_of_each_limit() {
  let four = players(4);
  let mut options = Options::default();
  let death = roster(&four, 0);
  let teams = Roster { mode: Mode::TeamDeathMatch, ..death };
  let mut menu = Menu::default();
  click(&mut menu, LIMIT_LIST, death, &mut options);
  click(&mut menu, [400.0, 336.0], death, &mut options);
  click(&mut menu, LIMIT_LIST, death, &mut options);
  let shape =
    Shape { mode: ("Team DeathMatch", UP), limit: ("200 points", OVER), ..Shape::default() };
  assert_eq!(drawn(&menu, teams, options), shape.parts());
  assert_eq!(click(&mut menu, [400.0, 336.0], teams, &mut options), None);
  assert_eq!(menu.open, None);
  let score = Some(Picked::Change(Change::Score(200)));
  assert_eq!(click(&mut menu, CHANGE_LIMIT, teams, &mut options), score);
  let kills = Some(Picked::Change(Change::Kills(40)));
  assert_eq!(click(&mut menu, CHANGE_LIMIT, death, &mut options), kills);
}

#[test]
fn a_guest_opens_no_list_of_the_modes_and_sees_the_note() {
  let four = players(4);
  let guest = Roster { mode: Mode::LastManStanding, ..roster(&four, 1) };
  let mut menu = Menu::default();
  assert_eq!(click(&mut menu, MODE_LIST, guest, &mut Options::default()), None);
  assert_eq!((menu.open, menu.note), (None, Some((Declined::NotCreator, 120))));
}

const TEAM: [f64; 2] = [270.0, 28.0];

/// The roster of the player `me` of `players`, whose fighter rises next in `team` in `mode`.
fn teamed(players: &[Member], team: Team, mode: Mode) -> Roster<'_> {
  Roster { team: Some(team), mode, ..roster(players, 0) }
}

/// The button of the team, whose rect, gradient, font, size and middle of its label are those of
/// the drawing of the reference, with `words` from the unit `left` and the two arrows from `from`
/// to `to`, their heads back to `heads`, which strokes draw.
fn team_button(
  words: &str,
  [left, from, to]: [f64; 3],
  heads: [f64; 2],
  looks: [[u8; 3]; 2],
) -> Part {
  let rect = [204.35, 17.07, 130.0, 21.87];
  let [top, bottom] = looks;
  let font = Font { family: Family::Arial, bold: true };
  let at = [left, 28.505_000_000_000_003];
  let line =
    Line { text: words.to_owned(), at, font, size: 13.0, colour: WHITE, anchor: Anchor::Middle };
  let [right, back] = heads;
  let [high, low] = [25.905, 31.105_000_000_000_004];
  let segments = vec![
    [[from, high], [to, high]],
    [[right, 24.189], [to, high]],
    [[to, high], [right, 27.621_000_000_000_002]],
    [[to, low], [from, low]],
    [[back, 29.389_000_000_000_003], [from, low]],
    [[from, low], [back, 32.821_000_000_000_005]],
  ];
  let marks = vec![
    Mark::Gradient { rect, radius: 0.0, top, bottom },
    Mark::Text(line),
    Mark::Stroke { segments, width: 1.3, colour: WHITE },
  ];
  Part { rect, marks }
}

/// In each mode of teams, the bar shows the hint "Escape, or CONTINUE !" with no arrow, and the
/// button of the team after Exit, blue or red as the team of the next rise of the fighter of the
/// player, in its looks up, over and down, as the drawing of the reference gives them.
#[test]
fn the_bar_of_a_mode_of_teams_shows_the_button_of_the_team_in_its_looks() {
  let four = players(4);
  let blue = [
    [[0x5a, 0x7f, 0xe0], [0x33, 0x52, 0xa8]],
    [[0x73, 0x94, 0xee], [0x33, 0x52, 0xa8]],
    [[0x33, 0x52, 0xa8], [0x6f, 0x8f, 0xe6]],
  ];
  let red = [
    [[0xd0, 0x50, 0x50], [0x96, 0x2c, 0x2c]],
    [[0xe0, 0x6a, 0x6a], [0x96, 0x2c, 0x2c]],
    [[0x96, 0x2c, 0x2c], [0xd7, 0x64, 0x64]],
  ];
  let shapes = [
    (
      Team::Blue,
      "TEAM: BLUE",
      [222.15, 306.15, 316.549_999_999_999_95],
      [313.689_999_999_999_94, 309.01],
      blue,
    ),
    (
      Team::Red,
      "TEAM: RED",
      [225.65, 302.65, 313.049_999_999_999_95],
      [310.189_999_999_999_94, 305.51],
      red,
    ),
  ];
  let modes = [Mode::TeamDeathMatch, Mode::TeamDeathMatchNoRespawn, Mode::CaptureTheFlag];
  for ((team, words, at, heads, [up, over, down]), mode) in shapes.into_iter().zip(modes) {
    let roster = teamed(&four, team, mode);
    let mut menu = Menu::default();
    let mut shown = Vec::new();
    let events: [fn(&mut Menu, [f64; 2], Roster<'_>); 3] = [|_, _, _| {}, Menu::point, Menu::press];
    for event in events {
      event(&mut menu, TEAM, roster);
      let parts = parts(&menu, roster, Options::default());
      assert_eq!(parts.len(), 120, "{mode:?}");
      let hint = text("Escape, or CONTINUE !", [26.0, 32.4], 15.5, WHITE, Anchor::Baseline);
      assert_eq!((&parts[4].marks, parts[5].rect), (&vec![hint], [250.0, 61.5, 1.0, 221.0]));
      shown.push(parts[GROUND + 1].clone());
    }
    let looks = [up, over, down].map(|look| team_button(words, at, heads, look));
    assert_eq!(shown, looks, "{mode:?}");
  }
}

/// A click on the button of the team asks the other team, also on the menu of a guest, and the
/// menu stays open with no note, under the hand of the pointer. In [`Mode::DeathMatch`] and in
/// [`Mode::LastManStanding`], the bar shows no button of the team and the hint with its arrow, and
/// a click at its place picks nothing.
#[test]
fn a_click_on_the_button_of_the_team_asks_the_other_team_in_a_mode_of_teams_alone() {
  let four = players(4);
  let mut options = Options::default();
  for (team, other) in [(Team::Blue, Team::Red), (Team::Red, Team::Blue)] {
    for me in [0, 1] {
      let roster = Roster { me: Id(me), ..teamed(&four, team, Mode::TeamDeathMatch) };
      let mut menu = Menu::default();
      menu.point(TEAM, roster);
      assert_eq!(menu.cursor(), Cursor::Hand);
      assert_eq!(click(&mut menu, TEAM, roster, &mut options), Some(Picked::Team(other)));
      assert_eq!(menu.note, None);
    }
  }
  for mode in [Mode::DeathMatch, Mode::LastManStanding] {
    let roster = Roster { mode, ..roster(&four, 0) };
    let mut menu = Menu::default();
    let parts = parts(&menu, roster, Options::default());
    assert_eq!(parts.len(), 120, "{mode:?}");
    let arrow = [312.0, 21.5, 32.0, 13.0];
    assert_eq!((holds_hint(&parts[4]), parts[5].rect), (true, arrow), "{mode:?}");
    menu.point(TEAM, roster);
    assert_eq!(menu.cursor(), Cursor::Default);
    assert_eq!(click(&mut menu, TEAM, roster, &mut options), None);
  }
  assert_eq!(options, Options::default());
}

/// Says whether `part` holds the hint of the bar of a mode with no team.
fn holds_hint(part: &Part) -> bool {
  part.marks == [text("Escape, or click CONTINUE !", [26.0, 32.4], 15.5, WHITE, Anchor::Baseline)]
}

/// The list of the maps offers each map of the game and shows the map of the room until the
/// creator chooses another, which Change map sends.
#[test]
fn the_creator_chooses_a_map_in_its_list_and_change_map_sends_it() {
  assert_eq!(Drop::Map.values(), ["Grey map", "Dusk Valley"]);
  let four = players(4);
  let room = Roster { map: DUSK, ..roster(&four, 0) };
  let mut options = Options::default();
  let mut menu = Menu::default();
  let dusk = Some(Picked::Change(Change::Map(MapId(1))));
  assert_eq!(click(&mut menu, CHANGE_MAP, room, &mut options), dusk);
  assert_eq!(click(&mut menu, MAP_LIST, room, &mut options), None);
  assert_eq!(menu.open, Some((Drop::Map, 1)));
  assert_eq!(click(&mut menu, [400.0, 228.0], room, &mut options), None);
  let grey = Some(Picked::Change(Change::Map(MapId(0))));
  assert_eq!(click(&mut menu, CHANGE_MAP, room, &mut options), grey);
  click(&mut menu, MAP_LIST, room, &mut options);
  assert_eq!(menu.open, Some((Drop::Map, 0)));
}
