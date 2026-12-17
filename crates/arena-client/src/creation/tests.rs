use arena_protocol::{Declined, Lobby as Listed, MapId, Mode, Room, RoomId, Settings};
use winit::keyboard::{Key, NamedKey};

use super::{Creation, List, dropped};
use crate::font::{Family, Font};
use crate::lobby::{Asked, Cursor, Hall};
use crate::picture::{Anchor, Line, Mark, outline};
use crate::stage::{Choice, Part};

/// The advance of a text, as the drawing that the expected values come from measures it: 7 units
/// for each character.
fn width(text: &str, _: Font, _: f64) -> f64 {
  7.0 * f64::from(u16::try_from(text.chars().count()).expect("a line is short"))
}

const WHITE: [u8; 3] = [0xff; 3];
const HEAD: [u8; 3] = [0xcc; 3];
const NOTE: [u8; 3] = [0x99; 3];
const EDGE: [u8; 3] = [0x55; 3];
const RED: [u8; 3] = [0xe0, 0x31, 0x31];
const START: [f64; 2] = [428.95, 28.0];
const CANCEL: [f64; 2] = [601.95, 28.0];
const PLAYERS: [f64; 2] = [200.0, 115.0];
const MODE: [f64; 2] = [500.0, 115.0];
const MAP: [f64; 2] = [500.0, 150.0];

fn text(words: &str, at: [f64; 2], size: f64, colour: [u8; 3], anchor: Anchor) -> Mark {
  let font = Family::Arial.into();
  Mark::Text(Line { text: words.to_owned(), at, font, size, colour, anchor })
}

fn head(words: &str, at: [f64; 2], size: f64) -> Mark {
  text(words, at, size, HEAD, Anchor::Baseline)
}

/// The part of a line of text alone, in its box.
fn alone(words: &str, [x, y]: [f64; 2], size: f64, colour: [u8; 3]) -> Part {
  let rect = [x, y - size, width(words, Family::Arial.into(), size), 1.25 * size];
  Part { rect, marks: vec![text(words, [x, y], size, colour, Anchor::Baseline)] }
}

fn room(id: u64, name: &str, players: u8) -> Room {
  Room { id: RoomId(id), settings: Settings::new(name.to_owned()), creator: String::new(), players }
}

fn hall(rooms: Vec<Room>) -> Hall {
  let mut hall = Hall::default();
  hall.list(Listed { rooms, players: Vec::new() });
  hall
}

fn key(creation: &mut Creation, key: &Key) -> Option<Choice> {
  creation.key(key, true)
}

fn named(key: NamedKey) -> Key {
  Key::Named(key)
}

fn click(creation: &mut Creation, at: [f64; 2]) -> Option<Choice> {
  creation.press(at);
  creation.release(at)
}

fn parts(creation: &Creation, hall: &Hall) -> Vec<Part> {
  creation.parts(hall, 1.0, width)
}

/// The ground: the marks that no state changes.
fn ground() -> Part {
  let arrow = vec![
    [[313.0, 28.0], [343.0, 28.0]],
    [[336.0, 22.5], [343.0, 28.0]],
    [[343.0, 28.0], [336.0, 33.5]],
  ];
  let panel = |rect| Mark::Round { rect, radius: 5.0, colour: [0x33; 3] };
  let marks = vec![
    Mark::Fill { rect: [0.0, 0.0, 700.0, 500.0], colour: [0; 3] },
    Mark::Round { rect: [9.95, 9.0, 679.0, 38.45], radius: 5.0, colour: [0x22; 3] },
    Mark::Faded { opacity: 0.749, marks: vec![panel([10.5, 53.45, 678.95, 237.0])] },
    Mark::Faded { opacity: 0.749, marks: vec![panel([10.5, 296.9, 678.95, 193.0])] },
    text("Set up your room, then click START !", [26.0, 32.4], 15.5, WHITE, Anchor::Baseline),
    Mark::Stroke { segments: arrow, width: 2.0, colour: WHITE },
    head("Room name:", [28.25, 79.2], 16.0),
    head("Players:", [28.25, 119.0], 13.5),
    head("Health packs:", [28.25, 191.0], 13.5),
    head("Mode:", [372.0, 119.0], 13.5),
    head("Map:", [372.0, 155.0], 13.5),
    head("Commands:", [372.0, 191.0], 13.5),
    text("Escape menu", [475.0, 191.0], 13.0, WHITE, Anchor::Baseline),
    text(
      "One map for now. The team modes split the room in two halves, blue and red.",
      [28.25, 262.0],
      12.0,
      NOTE,
      Anchor::Baseline,
    ),
    head("Your room in the list:", [28.25, 320.0], 13.5),
    head("Room name:", [28.25, 345.0], 13.5),
    head("Type:", [408.65, 345.0], 13.5),
    head("Players:", [490.95, 345.0], 13.5),
    head("Map:", [570.95, 345.0], 13.5),
    Mark::Fill { rect: [130.0, 64.0, 545.5, 21.05], colour: [0x14; 3] },
  ];
  Part { rect: [0.0, 0.0, 700.0, 500.0], marks }
}

/// START in the colours of a look, with its glow under each of its two fills.
fn start(top: [u8; 3], bottom: [u8; 3]) -> Part {
  let rect = [350.55, 17.07, 156.8, 21.87];
  let glow = Mark::Glow { rect, blur: 4.0, colour: [0, 0xff, 0] };
  let fill = Mark::Gradient { rect, radius: 0.0, top, bottom };
  let label =
    text("START", [428.950_000_000_000_05, 28.505_000_000_000_003], 15.0, WHITE, Anchor::Centre);
  let marks = vec![glow.clone(), fill.clone(), glow, fill, label];
  Part { rect: [344.55, 11.07, 168.8, 33.870_000_000_000_005], marks }
}

/// Cancel in the colours of a look.
fn cancel(top: [u8; 3], bottom: [u8; 3]) -> Part {
  let rect = [523.55, 17.07, 156.8, 21.87];
  let marks = vec![
    Mark::Faded { opacity: 0.4, marks: vec![Mark::Gradient { rect, radius: 0.0, top, bottom }] },
    text("Cancel", [601.949_999_999_999_9, 28.505_000_000_000_003], 16.0, WHITE, Anchor::Centre),
  ];
  Part { rect, marks }
}

/// The parts of a row of the preview at the height `top`: its back of `back`, its name, the code of
/// its mode, its count and its map.
fn row(top: f64, back: Vec<Mark>, [name, code, count]: [&str; 3]) -> Vec<Part> {
  let white =
    |words: &str, x: f64, down: f64| text(words, [x, top + down], 12.0, WHITE, Anchor::Baseline);
  let clipped = |right: f64, mark: Mark| {
    let rect = [24.0, top, right, 23.0];
    Part { rect, marks: vec![Mark::Clipped { rect, marks: vec![mark] }] }
  };
  vec![
    Part { rect: [24.0, top, 647.95, 23.0], marks: back },
    clipped(406.95, white(name, 32.0, 14.9)),
    Part { rect: [436.95, top, 54.0, 23.0], marks: vec![white(code, 436.95, 13.4)] },
    Part {
      rect: [490.95, top, 80.000_000_000_000_06, 23.0],
      marks: vec![white(count, 490.95, 13.4)],
    },
    clipped(641.95, white("Grey map", 570.95, 13.4)),
  ]
}

/// The row of the room of the player in the first mode, with `name` and a limit of `limit` players.
fn mine(name: &str, limit: &str) -> Vec<Part> {
  mine_in(name, "DM", limit)
}

/// The row of the room of the player, with `name`, the `code` of its mode and a limit of `limit`
/// players.
fn mine_in(name: &str, code: &str, limit: &str) -> Vec<Part> {
  let back = vec![
    Mark::Round { rect: [24.0, 352.0, 647.95, 23.0], radius: 3.0, colour: [0x80, 0x55, 0x55] },
    Mark::Stroke {
      segments: outline([24.5, 352.5, 646.95, 22.0], 3.0),
      width: 1.0,
      colour: [0xa8, 0x6a, 0x6a],
    },
  ];
  row(352.0, back, [name, code, &format!("1/{limit}")])
}

/// The row of a room of the server under the row of the player.
fn other(name: &str, count: &str) -> Vec<Part> {
  let back = vec![Mark::Round {
    rect: [24.0, 377.0, 647.95, 23.0],
    radius: 3.0,
    colour: [0x76, 0x34, 0x34],
  }];
  row(377.0, back, [name, "DM", count])
}

/// The field with `name`, framed in red when `empty`, and its caret at `caret`, when it shows.
fn field(name: &str, empty: bool, caret: Option<f64>) -> Vec<Part> {
  let inside = [131.0, 65.0, 543.5, 19.05];
  let frame = if empty {
    Mark::Frame { rect: [131.0, 65.0, 543.5, 19.05], width: 2.0, colour: RED }
  } else {
    Mark::Frame { rect: [130.5, 64.5, 544.5, 20.05], width: 1.0, colour: [0x8a; 3] }
  };
  let typed = text(name, [133.0, 75.025], 13.0, WHITE, Anchor::Middle);
  let mut parts = vec![
    Part { rect: [130.0, 64.0, 545.5, 21.05], marks: vec![frame] },
    Part { rect: inside, marks: vec![Mark::Clipped { rect: inside, marks: vec![typed] }] },
  ];
  parts.extend(caret.map(|x| {
    let rect = [x, 67.0, 1.0, 15.05];
    let caret = vec![Mark::Fill { rect, colour: WHITE }];
    Part { rect, marks: vec![Mark::Clipped { rect: inside, marks: caret }] }
  }));
  parts
}

/// A list on `rect` with `value`, grey and faded when `fixed`, with an edge of `edge` units in
/// `colour`.
fn list(rect: [f64; 4], value: &str, fixed: bool, (edge, colour): (f64, [u8; 3])) -> Vec<Part> {
  let [x, y, w, h] = rect;
  let arrow = x + w - 22.0;
  let opener = vec![
    Mark::Fill { rect: [arrow, y + 4.0, 1.0, h - 8.0], colour: EDGE },
    Mark::Polygon {
      points: vec![[arrow + 7.0, y + 8.5], [arrow + 15.0, y + 8.5], [arrow + 11.0, y + 13.5]],
      colour: [0xcc; 3],
    },
  ];
  let ink = if fixed { [0x8a; 3] } else { [0xe6; 3] };
  let back = vec![
    Mark::Gradient { rect, radius: 3.0, top: [0x26; 3], bottom: [0x1b; 3] },
    Mark::Faded { opacity: if fixed { 0.3 } else { 1.0 }, marks: opener },
  ];
  let line = Mark::Stroke {
    segments: outline([x + 0.5, y + 0.5, w - 1.0, h - 1.0], 3.0),
    width: edge,
    colour,
  };
  let shown = [x + 1.0, y, w - 24.0, h];
  let value = text(value, [x + 6.0, y + 11.5], 12.0, ink, Anchor::Middle);
  vec![
    Part { rect, marks: back },
    Part { rect: [x - 0.25, y - 0.25, w + 0.5, h + 0.5], marks: vec![line] },
    Part { rect: shown, marks: vec![Mark::Clipped { rect: shown, marks: vec![value] }] },
  ]
}

const UP: (f64, [u8; 3]) = (1.0, EDGE);
const OVER: (f64, [u8; 3]) = (1.5, [0x80, 0x55, 0x55]);
const DOWN: (f64, [u8; 3]) = (1.5, [0x76, 0x34, 0x34]);

/// The five lists with the values of the first four, in the looks of `looks`, and the list of the
/// maps on the first map: the second is the list of the limit, which holds "None" alone and does
/// not open in a mode with no limit.
fn lists(values: [&str; 4], looks: [(f64, [u8; 3]); 4]) -> Vec<Part> {
  [
    list([130.0, 104.0, 150.0, 22.0], values[0], false, looks[0]),
    list([130.0, 140.0, 150.0, 22.0], values[1], values[1] == "None", looks[1]),
    list([130.0, 176.0, 150.0, 22.0], values[2], false, looks[2]),
    list([475.0, 104.0, 200.0, 22.0], values[3], false, looks[3]),
    list([475.0, 140.0, 200.0, 22.0], "Grey map", false, UP),
  ]
  .concat()
}

/// The label of the list of the limit, `words`, which follows the mode.
fn limit(words: &str) -> Part {
  alone(words, [28.25, 155.0], 13.5, HEAD)
}

/// The values of the first four lists by default.
const CHOSEN: [&str; 4] = ["10", "20", "Health packs", "DeathMatch"];

const NAME: &str = "Come and join my room !";
const RULE: [f64; 2] = [28.25, 240.0];
const SUMMARY: [f64; 2] = [28.25, 428.0];
const HELP: [f64; 2] = [28.25, 450.0];
const SUMMARY_LINE: &str =
  "Players 10   ·   Kills 20   ·   Health packs yes   ·   DeathMatch   ·   Grey map";
const HELP_LINE: &str = "START creates the room and puts you in it. Cancel goes back to the lobby.";
const GREEN_UP: [[u8; 3]; 2] = [[0x8c, 0xad, 0x62], [0x6c, 0x8d, 0x42]];
const GREY_UP: [[u8; 3]; 2] = [[0x9d; 3], [0x6a; 3]];

/// The parts of the screen with its defaults and the room "Cibles (local)" of the server, which
/// holds 4 players of 10, as the drawing that the expected values come from draws them.
fn defaults() -> Vec<Part> {
  let rule = "DeathMatch: each fighter plays alone, and the first to 20 kills wins the round.";
  let summary = SUMMARY_LINE;
  let mut parts = vec![
    ground(),
    start(GREEN_UP[0], GREEN_UP[1]),
    cancel(GREY_UP[0], GREY_UP[1]),
    alone(rule, RULE, 13.0, WHITE),
  ];
  parts.extend(mine(NAME, "10"));
  parts.extend(other("Cibles (local)", "4/10"));
  parts.extend([alone(summary, SUMMARY, 12.0, HEAD), alone(HELP_LINE, HELP, 12.0, NOTE)]);
  parts.extend(field(NAME, false, Some(295.0)));
  parts.extend(lists(CHOSEN, [UP; 4]));
  parts.push(limit("Kills limit:"));
  parts
}

fn cibles() -> Hall {
  hall(vec![room(7, "Cibles (local)", 4)])
}

#[test]
fn the_defaults_draw_each_mark_of_the_screen_at_its_place_size_and_colour() {
  let creation = Creation::default();
  assert_eq!(parts(&creation, &cibles()), defaults());
  let settings = Settings::new(NAME.to_owned());
  assert_eq!(creation.settings(), settings);
}

#[test]
fn the_preview_shows_the_room_of_the_player_then_the_first_room_of_the_server() {
  let creation = Creation::default();
  let summary = SUMMARY_LINE;
  let empty = parts(&creation, &hall(Vec::new()));
  let mut alone_mine = mine(NAME, "10");
  alone_mine.push(alone(summary, SUMMARY, 12.0, HEAD));
  assert_eq!(empty[4..10], alone_mine);
  let two = hall(vec![room(7, "Cibles (local)", 4), room(8, "Second", 1)]);
  assert_eq!(parts(&creation, &two), defaults());
}

#[test]
fn the_field_takes_50_characters_and_the_preview_clips_the_name_before_the_type() {
  let mut creation = Creation::default();
  for _ in 0..NAME.len() {
    key(&mut creation, &named(NamedKey::Backspace));
  }
  for _ in 0..60 {
    key(&mut creation, &Key::Character("W".into()));
  }
  key(&mut creation, &Key::Character("xy".into()));
  creation.key(&Key::Character("x".into()), false);
  let long = "W".repeat(50);
  let shown = parts(&creation, &cibles());
  assert_eq!(shown[4..9], mine(&long, "10"));
  assert_eq!(shown[16..19], field(&long, false, Some(484.0)));
  key(&mut creation, &named(NamedKey::Space));
  key(&mut creation, &named(NamedKey::Backspace));
  key(&mut creation, &named(NamedKey::Space));
  assert_eq!(creation.name, format!("{} ", "W".repeat(49)));
}

#[test]
fn start_with_an_empty_name_frames_the_field_in_red_and_a_key_takes_the_red_off() {
  let mut creation = Creation::default();
  for _ in 0..NAME.len() {
    key(&mut creation, &named(NamedKey::Backspace));
  }
  key(&mut creation, &named(NamedKey::Space));
  assert_eq!(click(&mut creation, START), None);
  assert_eq!(key(&mut creation, &named(NamedKey::Enter)), None);
  assert_eq!(parts(&creation, &cibles())[16..19], field(" ", true, Some(141.0)));
  key(&mut creation, &Key::Character("A".into()));
  assert_eq!(parts(&creation, &cibles())[16..19], field(" A", false, Some(148.0)));
  let settings = Settings { name: "A".to_owned(), ..Settings::new(String::new()) };
  assert_eq!(click(&mut creation, START), Some(Choice::Ask(Asked::Create(settings))));
}

/// The values of a list on `rect`, with the chosen one at `chosen` and the lit one at `lit`.
fn values(rect: [f64; 4], shown: &[&str], chosen: usize, lit: usize) -> Vec<Part> {
  let [x, top, w, h] = rect;
  let mut parts = vec![Part { rect, marks: vec![Mark::Fill { rect, colour: [0x1b; 3] }] }];
  for ((index, value), y) in
    shown.iter().enumerate().zip((0..).map(|row| top + 20.0 * f64::from(row)))
  {
    let row = [x, y, w, 20.0];
    let mut marks = Vec::new();
    if index == lit {
      marks.push(Mark::Fill { rect: row, colour: [0x76, 0x34, 0x34] });
    } else if index == chosen {
      marks.push(Mark::Fill { rect: row, colour: [0x2c; 3] });
    }
    let ink = if index == lit { WHITE } else { [0xe6; 3] };
    marks.push(text(value, [x + 6.0, y + 10.5], 12.0, ink, Anchor::Middle));
    parts.push(Part { rect: row, marks });
  }
  let frame =
    Mark::Frame { rect: [x + 0.5, top + 0.5, w - 1.0, h - 1.0], width: 1.0, colour: EDGE };
  parts.push(Part { rect, marks: vec![frame] });
  parts
}

const LIMITS: [&str; 7] = ["4", "6", "8", "10", "12", "14", "16"];
const KILLS: [&str; 6] = ["10", "20", "40", "60", "80", "100"];
const SCORES: [&str; 6] = ["100", "200", "400", "600", "800", "1000"];
const PACKS: [&str; 2] = ["Health packs", "No"];
const MODES: [&str; 5] = [
  "DeathMatch",
  "Team DeathMatch",
  "Team DeathMatch w/ no respawn",
  "Capture The Flag",
  "Last Man Standing",
];

#[test]
fn each_list_opens_its_values_under_it_with_its_chosen_value_lit_over_the_other_parts() {
  for (at, looks, rect, shown, chosen) in [
    (PLAYERS, [DOWN, UP, UP, UP], [130.0, 126.0, 150.0, 140.0], &LIMITS[..], 3),
    ([200.0, 150.0], [UP, DOWN, UP, UP], [130.0, 162.0, 150.0, 120.0], &KILLS[..], 1),
    ([200.0, 190.0], [UP, UP, DOWN, UP], [130.0, 198.0, 150.0, 40.0], &PACKS[..], 0),
    (MODE, [UP, UP, UP, DOWN], [475.0, 126.0, 200.0, 100.0], &MODES[..], 0),
  ] {
    let mut creation = Creation::default();
    assert_eq!(click(&mut creation, at), None);
    creation.point([0.0, 0.0]);
    let mut expected = defaults();
    expected.truncate(19);
    expected.extend(lists(CHOSEN, looks));
    expected.push(limit("Kills limit:"));
    expected.extend(values(rect, shown, chosen, chosen));
    assert_eq!(parts(&creation, &cibles()), expected);
  }
}

#[test]
fn the_pointer_and_the_arrows_light_a_value_and_a_click_or_enter_chooses_it() {
  let mut creation = Creation::default();
  click(&mut creation, PLAYERS);
  creation.point([200.0, 240.0]);
  assert_eq!(creation.cursor(), Cursor::Hand);
  let rect = [130.0, 126.0, 150.0, 140.0];
  assert_eq!(parts(&creation, &cibles())[35..], values(rect, &LIMITS, 3, 5));
  for _ in 0..3 {
    key(&mut creation, &named(NamedKey::ArrowDown));
  }
  assert_eq!(parts(&creation, &cibles())[35..], values(rect, &LIMITS, 3, 6));
  key(&mut creation, &named(NamedKey::ArrowUp));
  key(&mut creation, &Key::Character("x".into()));
  assert_eq!(key(&mut creation, &named(NamedKey::Enter)), None);
  assert_eq!(parts(&creation, &cibles()).len(), 35);
  assert_eq!(creation.settings().limit, 14);
  click(&mut creation, PLAYERS);
  assert_eq!(click(&mut creation, [200.0, 266.0]), None);
  assert_eq!(creation.settings().limit, 16);
  click(&mut creation, [200.0, 150.0]);
  assert_eq!(click(&mut creation, [200.0, 250.0]), None);
  click(&mut creation, [200.0, 190.0]);
  click(&mut creation, [200.0, 230.0]);
  let settings = creation.settings();
  assert_eq!((settings.kills, settings.packs), (80, false));
  let summary = "Players 16   ·   Kills 80   ·   Health packs no   ·   DeathMatch   ·   Grey map";
  let rule = "DeathMatch: each fighter plays alone, and the first to 80 kills wins the round.";
  let shown = parts(&creation, &cibles());
  assert_eq!(
    [&shown[3], &shown[14]],
    [&alone(rule, RULE, 13.0, WHITE), &alone(summary, SUMMARY, 12.0, HEAD)]
  );
  assert_eq!(shown[4..9], mine(NAME, "16"));
  assert_eq!(shown[19..28], lists(["16", "80", "No", "DeathMatch"], [UP; 4])[..9]);
}

#[test]
fn a_list_closes_on_escape_on_a_second_click_or_on_a_click_out_of_it_and_the_fixed_lists_do_not_open()
 {
  let mut creation = Creation::default();
  click(&mut creation, PLAYERS);
  assert_eq!(key(&mut creation, &named(NamedKey::Tab)), None);
  assert!(creation.open.is_some());
  assert_eq!(key(&mut creation, &named(NamedKey::Escape)), None);
  assert!(creation.open.is_none());
  click(&mut creation, PLAYERS);
  assert!(creation.open.is_some());
  click(&mut creation, PLAYERS);
  assert!(creation.open.is_none());
  click(&mut creation, PLAYERS);
  creation.press([20.0, 480.0]);
  assert_eq!(creation.release([20.0, 480.0]), None);
  assert!(creation.open.is_none());
  click(&mut creation, PLAYERS);
  creation.press([200.0, 150.0]);
  creation.release([10.0, 480.0]);
  assert!(creation.open.is_none());
  click(&mut creation, MODE);
  click(&mut creation, [500.0, 176.0]);
  let fixed = [200.0, 150.0];
  click(&mut creation, fixed);
  creation.point(fixed);
  assert_eq!((creation.open, creation.cursor()), (None, Cursor::Default));
  creation.press([200.0, 150.0]);
  assert_eq!(creation.release(PLAYERS), None);
  assert!(creation.open.is_none());
}

#[test]
#[expect(
  clippy::float_cmp,
  reason = "each edge is a sum of whole units, which an f64 holds exactly"
)]
fn values_that_do_not_fit_under_their_list_open_over_it() {
  assert_eq!(dropped([10.0, 400.0, 100.0, 22.0], 4), [10.0, 320.0, 100.0, 80.0]);
  assert_eq!(dropped([10.0, 394.0, 100.0, 22.0], 4), [10.0, 416.0, 100.0, 80.0]);
}

#[test]
fn each_button_and_list_shows_its_look_up_over_and_down_and_the_pointer_of_its_part() {
  let mut creation = Creation::default();
  let green_over = [[0xa4, 0xc5, 0x7a], [0x6c, 0x8d, 0x42]];
  let green_down = [[0x6c, 0x8d, 0x42], [0x9e, 0xbf, 0x74]];
  creation.point(START);
  assert_eq!(parts(&creation, &cibles())[1], start(green_over[0], green_over[1]));
  assert_eq!(creation.cursor(), Cursor::Hand);
  creation.press(START);
  assert_eq!(parts(&creation, &cibles())[1], start(green_down[0], green_down[1]));
  creation.point(CANCEL);
  assert_eq!(
    parts(&creation, &cibles())[1..3],
    [start(GREEN_UP[0], GREEN_UP[1]), cancel([0xc4; 3], [0x6a; 3])]
  );
  creation.release(CANCEL);
  creation.press(CANCEL);
  assert_eq!(parts(&creation, &cibles())[2], cancel([0x6a; 3], [0xbb; 3]));
  creation.point(PLAYERS);
  assert_eq!(parts(&creation, &cibles())[19..28], lists(CHOSEN, [OVER, UP, UP, UP])[..9]);
  assert_eq!(creation.release(PLAYERS), None);
  creation.press(PLAYERS);
  creation.point(PLAYERS);
  assert_eq!(parts(&creation, &cibles())[19..28], lists(CHOSEN, [DOWN, UP, UP, UP])[..9]);
  creation.point([140.0, 75.0]);
  assert_eq!(creation.cursor(), Cursor::Text);
  creation.point([20.0, 480.0]);
  assert_eq!(creation.cursor(), Cursor::Default);
  creation.release([140.0, 75.0]);
  assert_eq!(click(&mut creation, [140.0, 75.0]), None);
}

#[test]
fn the_caret_blinks_off_after_20_frames_and_each_key_or_press_shows_it_again() {
  let mut creation = Creation::default();
  let caret = |creation: &Creation| parts(creation, &cibles()).len() == 35;
  for _ in 0..19 {
    creation.tick();
  }
  assert!(caret(&creation));
  creation.tick();
  assert!(!caret(&creation));
  key(&mut creation, &named(NamedKey::Shift));
  assert!(caret(&creation));
  for _ in 0..40 {
    creation.tick();
  }
  assert!(caret(&creation));
  for _ in 0..20 {
    creation.tick();
  }
  creation.press([0.0, 0.0]);
  assert!(caret(&creation));
}

#[test]
fn start_cancel_enter_and_escape_choose_the_create_of_the_settings_or_the_lobby() {
  let mut creation = Creation::default();
  let settings = Settings::new(NAME.to_owned());
  assert_eq!(click(&mut creation, START), Some(Choice::Ask(Asked::Create(settings.clone()))));
  assert_eq!(
    key(&mut creation, &named(NamedKey::Enter)),
    Some(Choice::Ask(Asked::Create(settings)))
  );
  assert_eq!(click(&mut creation, CANCEL), Some(Choice::Lobby));
  assert_eq!(key(&mut creation, &named(NamedKey::Escape)), Some(Choice::Lobby));
  creation.press(START);
  assert_eq!(creation.release(CANCEL), None);
}

#[test]
fn a_refusal_shows_its_reason_in_place_of_the_help_until_a_setting_changes() {
  let mut creation = Creation::default();
  let reason = alone("The room is full.", HELP, 12.0, RED);
  for change in [
    |creation: &mut Creation| {
      click(creation, PLAYERS);
      click(creation, [200.0, 136.0]);
    },
    |creation: &mut Creation| {
      key(creation, &named(NamedKey::Backspace));
    },
    |creation: &mut Creation| {
      key(creation, &Key::Character("!".into()));
    },
  ] {
    creation.refuse(Declined::Full);
    assert_eq!(parts(&creation, &cibles())[15], reason);
    click(&mut creation, MAP);
    click(&mut creation, MAP);
    assert_eq!(parts(&creation, &cibles())[15], reason);
    change(&mut creation);
    assert_eq!(parts(&creation, &cibles())[15], alone(HELP_LINE, HELP, 12.0, NOTE));
  }
}

#[test]
fn the_glow_of_start_reaches_6_pixels_at_each_scale() {
  let creation = Creation::default();
  let rect = |scale| creation.parts(&cibles(), scale, width)[1].rect;
  assert_eq!(
    [rect(2.0), rect(0.5)],
    [[347.55, 14.07, 162.8, 27.87], [338.55, 5.07, 180.8, 45.870_000_000_000_005]]
  );
}

#[test]
fn the_values_of_the_lists_follow_the_doors_of_the_protocol_and_of_the_game() {
  assert_eq!(List::Players.values(), LIMITS);
  assert_eq!(List::Kills.values(), KILLS);
  assert_eq!(List::Score.values(), SCORES);
  assert_eq!(List::Unlimited.values(), ["None"]);
  assert_eq!(List::Mode.values(), MODES);
  assert_eq!(List::Map.values(), ["Grey map", "Dusk Valley"]);
  let settings = Settings {
    mode: Mode::DeathMatch,
    packs: false,
    map: MapId(9),
    ..Settings::new(String::new())
  };
  assert_eq!([List::Packs.shown(&settings), List::Map.shown(&settings)], ["No", ""]);
}

/// The rule, the code of the preview, the label and the value of the list of the limit, and the
/// limit of the summary of each mode, at a limit of 40 kills and of 400 points, as the drawing
/// that the expected values come from draws them.
const RULES: [(&str, &str, [&str; 3]); 5] = [
  (
    "DeathMatch: each fighter plays alone, and the first to 40 kills wins the round.",
    "DM",
    ["Kills limit:", "40", "Kills 40   ·   "],
  ),
  (
    "Team DeathMatch: blue against red, 10 points a kill; the first team to 400 points wins.",
    "TDM",
    ["Score limit:", "400", "Score 400   ·   "],
  ),
  (
    "Team DeathMatch w/ no respawn: the dead wait for the next round; the last team standing wins.",
    "TDMNR",
    ["Limit:", "None", ""],
  ),
  (
    "Capture The Flag: bring the flag of the other team to your base; each capture is a point.",
    "CTF",
    ["Limit:", "None", ""],
  ),
  (
    "Last Man Standing: each fighter alone, with no respawn; the last one alive ends the round.",
    "LMS",
    ["Limit:", "None", ""],
  ),
];

/// The player chooses 40 kills in the first mode and 400 points in the second, then each mode:
/// the line of the limit, the rule, the preview and the summary follow it, each list of a limit
/// keeps its choice, and START sends the mode with the two limits that the two lists hold.
#[test]
fn each_mode_shows_its_rule_its_limit_its_code_and_its_name_and_start_sends_both_limits() {
  for (index, ((rule, code, [label, value, limited]), name)) in
    RULES.into_iter().zip(MODES).enumerate()
  {
    let mut creation = Creation::default();
    click(&mut creation, [200.0, 150.0]);
    click(&mut creation, [200.0, 205.0]);
    click(&mut creation, MODE);
    click(&mut creation, [500.0, 156.0]);
    click(&mut creation, [200.0, 150.0]);
    click(&mut creation, [200.0, 205.0]);
    click(&mut creation, MODE);
    let row = 126.0 + 20.0 * f64::from(u8::try_from(index).expect("five modes"));
    assert_eq!(click(&mut creation, [500.0, row + 10.0]), None);
    let summary = format!("Players 10   ·   {limited}Health packs yes   ·   {name}   ·   Grey map");
    let shown = parts(&creation, &cibles());
    assert_eq!(shown[3], alone(rule, RULE, 13.0, WHITE));
    assert_eq!(shown[4..9], mine_in(NAME, code, "10"));
    assert_eq!(shown[14], alone(&summary, SUMMARY, 12.0, HEAD));
    assert_eq!(shown[19..34], lists(["10", value, "Health packs", name], [UP; 4])[..]);
    assert_eq!(shown[34], limit(label));
    let Some(Choice::Ask(Asked::Create(settings))) = click(&mut creation, START) else {
      panic!("START asks the server for the room");
    };
    assert_eq!((settings.mode.name(), settings.kills, settings.score), (name, 40, 400));
  }
}

/// The list of the limit of a mode with no limit, "None", opens nothing and shows no hand.
#[test]
fn the_list_of_no_limit_opens_nothing() {
  let mut creation = Creation::default();
  click(&mut creation, MODE);
  click(&mut creation, [500.0, 196.0]);
  let none = [200.0, 150.0];
  assert_eq!(click(&mut creation, none), None);
  creation.point(none);
  assert_eq!((creation.open, creation.cursor()), (None, Cursor::Default));
}

/// The player chooses Dusk Valley in the list of the maps: the summary names it, and START asks
/// the server for a room on it.
#[test]
fn the_list_of_the_maps_offers_dusk_valley_and_start_sends_it() {
  let mut creation = Creation::default();
  click(&mut creation, MAP);
  assert_eq!(click(&mut creation, [500.0, 192.0]), None);
  let summary =
    "Players 10   ·   Kills 20   ·   Health packs yes   ·   DeathMatch   ·   Dusk Valley";
  assert_eq!(parts(&creation, &cibles())[14], alone(summary, SUMMARY, 12.0, HEAD));
  let Some(Choice::Ask(Asked::Create(settings))) = click(&mut creation, START) else {
    panic!("START asks the server for the room");
  };
  assert_eq!(settings.map, MapId(1));
}
