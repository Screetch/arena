use arena_protocol::{
  Declined, LINE_MOST, Lobby as Listed, MapId, Mode, Room, RoomId, Said, Settings,
};
use winit::keyboard::{Key, NamedKey};

use super::{Asked, CHAT_KEEP, Cursor, Hall, Lobby, Part, wrapped};
use crate::font::{Family, Font};
use crate::picture::{Anchor, Line, Mark};
use crate::stage::Choice;

/// The advance of a text, as the drawing that the expected values come from measures it: 7 units
/// for each character.
fn width(text: &str, _: Font, _: f64) -> f64 {
  7.0 * f64::from(u16::try_from(text.chars().count()).expect("a line is short"))
}

const WHITE: [u8; 3] = [0xff; 3];
const HEAD: [u8; 3] = [0xcc; 3];
const UP: [[u8; 3]; 2] = [[0x9d; 3], [0x6a; 3]];
const OVER: [[u8; 3]; 2] = [[0xc4; 3], [0x6a; 3]];
const DOWN: [[u8; 3]; 2] = [[0x6a; 3], [0xbb; 3]];

fn text(text: &str, at: [f64; 2], size: f64, colour: [u8; 3], anchor: Anchor) -> Mark {
  Mark::Text(Line { text: text.to_owned(), at, font: Family::Arial.into(), size, colour, anchor })
}

fn white(words: &str, at: [f64; 2], size: f64) -> Mark {
  text(words, at, size, WHITE, Anchor::Baseline)
}

fn room(id: u64, name: &str) -> Room {
  let settings = Settings { limit: 16, ..Settings::new(name.to_owned()) };
  let players = u8::try_from(id).expect("a few");
  Room { id: RoomId(id), settings, creator: String::new(), players }
}

fn hall(rooms: Vec<Room>, players: &[&str]) -> Hall {
  let mut hall = Hall::default();
  hall.list(Listed { rooms, players: players.iter().map(|&name| name.to_owned()).collect() });
  hall
}

fn said(name: &str, line: &str) -> Said {
  Said { name: name.to_owned(), line: line.to_owned() }
}

/// The two gradients of the buttons, Quick Join and "Create a new room".
fn looks(parts: &[Part]) -> [[[u8; 3]; 2]; 2] {
  let gradient = |mark: &Mark| match mark {
    Mark::Gradient { top, bottom, .. } => [*top, *bottom],
    Mark::Faded { marks, .. } => match &marks[..] {
      [Mark::Gradient { top, bottom, .. }] => [*top, *bottom],
      other => panic!("{other:?}"),
    },
    other => panic!("{other:?}"),
  };
  [gradient(&parts[1].marks[1]), gradient(&parts[2].marks[0])]
}

fn clipped(mark: &Mark) -> &[Mark] {
  match mark {
    Mark::Clipped { marks, .. } => marks,
    other => panic!("{other:?}"),
  }
}

#[test]
fn an_empty_lobby_draws_each_mark_of_the_stage_at_its_place_size_and_colour() {
  let parts = Lobby::default().parts(&hall(Vec::new(), &["Name"]), width);
  assert_eq!(parts, empty());
}

/// The parts of a lobby with no room, no line and the player `Name`, with its caret, as the
/// drawing that the expected values come from draws them.
fn empty() -> Vec<Part> {
  let edge =
    Mark::Frame { rect: [350.175, 16.695, 157.55, 22.62], width: 0.75, colour: [0, 0xff, 0] };
  let [top, bottom] = UP;
  let quick = vec![
    Mark::Faded { opacity: 0.45, marks: vec![edge] },
    Mark::Gradient { rect: [350.55, 17.07, 156.8, 21.87], radius: 0.0, top, bottom },
    text(
      "Quick Join",
      [428.950_000_000_000_05, 28.505_000_000_000_003],
      15.0,
      WHITE,
      Anchor::Centre,
    ),
  ];
  let create = vec![
    Mark::Faded {
      opacity: 0.4,
      marks: vec![Mark::Gradient { rect: [523.55, 17.07, 156.8, 21.87], radius: 0.0, top, bottom }],
    },
    text(
      "Create a new room",
      [601.949_999_999_999_9, 28.505_000_000_000_003],
      16.0,
      WHITE,
      Anchor::Centre,
    ),
  ];
  vec![
    ground(),
    Part { rect: [349.8, 16.32, 158.3, 23.37], marks: quick },
    Part { rect: [523.55, 17.07, 156.8, 21.87], marks: create },
  ]
  .into_iter()
  .chain(lower())
  .collect()
}

/// The ground of [`empty`]: the marks that no state changes.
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
    white("No time to choose ? Click QUICK JOIN !", [26.0, 32.4], 15.5),
    Mark::Stroke { segments: arrow, width: 2.0, colour: WHITE },
    text("Room name:", [28.25, 79.2], 16.0, HEAD, Anchor::Baseline),
    text("Type:", [408.65, 75.5], 13.5, HEAD, Anchor::Baseline),
    text("Players:", [490.95, 75.7], 13.5, HEAD, Anchor::Baseline),
    text("Map:", [570.95, 75.7], 13.5, HEAD, Anchor::Baseline),
    Mark::Stroke {
      segments: vec![[[524.95, 305.45], [524.95, 483.25]]],
      width: 1.0,
      colour: [0x66; 3],
    },
    text("Players in lobby:", [534.9, 310.6], 12.0, HEAD, Anchor::Baseline),
    Mark::Fill { rect: [533.5, 317.8, 146.0, 165.45], colour: [0x1b; 3] },
    Mark::Frame { rect: [534.0, 318.3, 145.0, 164.45], width: 1.0, colour: [0x55; 3] },
    Mark::Fill { rect: [18.0, 462.2, 497.0, 21.05], colour: [0x14; 3] },
    Mark::Frame { rect: [18.5, 462.7, 496.0, 20.05], width: 1.0, colour: [0x66; 3] },
  ];
  Part { rect: [0.0, 0.0, 700.0, 500.0], marks }
}

/// The parts of [`empty`] from the chat on, which holds no line.
fn lower() -> Vec<Part> {
  let name = Line {
    text: "Name".to_owned(),
    at: [538.5, 327.8],
    font: Family::Verdana.into(),
    size: 11.0,
    colour: [0xe6; 3],
    anchor: Anchor::Middle,
  };
  let (inside, caret) = ([19.0, 463.2, 495.0, 19.05], [21.0, 465.2, 1.0, 15.05]);
  let typed = white("", [20.0, 475.969_999_999_999_97], 13.0);
  let caret_marks = vec![Mark::Fill { rect: caret, colour: WHITE }];
  vec![
    Part { rect: [534.5, 317.8, 144.0, 20.0], marks: vec![Mark::Text(name)] },
    Part { rect: inside, marks: vec![Mark::Clipped { rect: inside, marks: vec![typed] }] },
    Part { rect: caret, marks: vec![Mark::Clipped { rect: inside, marks: caret_marks }] },
  ]
}

#[test]
fn the_panel_shows_8_rows_each_with_its_name_clipped_its_mode_count_and_map_and_lights_a_row() {
  let long = "A very long name of a room that runs past the column of the type of the room";
  let names = ["Room 2", "Room 3", "Room 4", "Room 5", "Room 6", "Room 7", "Room 8", "Room 9"];
  let rooms = [room(1, long)].into_iter().chain((2..).zip(names).map(|(id, name)| room(id, name)));
  let modes = [
    Mode::DeathMatch,
    Mode::TeamDeathMatch,
    Mode::TeamDeathMatchNoRespawn,
    Mode::CaptureTheFlag,
    Mode::LastManStanding,
  ];
  let rooms = rooms.zip(modes.into_iter().cycle()).map(|(mut room, mode)| {
    room.settings.mode = mode;
    room.settings.map = MapId(u8::from(room.id.0.is_multiple_of(2)));
    room
  });
  let hall = hall(rooms.collect(), &["Name"]);
  let codes = ["DM", "TDM", "TDMNR", "CTF", "LMS"];
  let maps = ["Grey map", "Dusk Valley"];
  let mut lobby = Lobby::default();
  lobby.point(&hall, [100.0, 140.0]);
  let parts = lobby.parts(&hall, width);
  let tops = [85.0, 110.0, 135.0, 160.0, 185.0, 210.0, 235.0, 260.0];
  let names_at = [99.9, 124.9, 149.9, 174.9, 199.9, 224.9, 249.9, 274.9];
  let texts_at = [98.4, 123.4, 148.4, 173.4, 198.4, 223.4, 248.4, 273.4];
  let mut expected = Vec::new();
  for (row, name) in [long].into_iter().chain(names.into_iter().take(7)).enumerate() {
    let (top, colour) = (tops[row], if row == 2 { [0x80, 0x55, 0x55] } else { [0x76, 0x34, 0x34] });
    let rect = [24.0, top, 647.95, 23.0];
    let clipped = |right: f64, mark: Mark| {
      let rect = [24.0, top, right, 23.0];
      Part { rect, marks: vec![Mark::Clipped { rect, marks: vec![mark] }] }
    };
    let count = format!("{}/16", row + 1);
    expected.extend([
      Part { rect, marks: vec![Mark::Round { rect, radius: 3.0, colour }] },
      clipped(406.95, white(name, [32.0, names_at[row]], 12.0)),
      Part {
        rect: [436.95, top, 54.0, 23.0],
        marks: vec![white(codes[row % 5], [436.95, texts_at[row]], 12.0)],
      },
      Part {
        rect: [490.95, top, 80.000_000_000_000_06, 23.0],
        marks: vec![white(&count, [490.95, texts_at[row]], 12.0)],
      },
      clipped(641.95, white(maps[row % 2], [570.95, texts_at[row]], 12.0)),
    ]);
  }
  assert_eq!(parts[3..43], expected);
  assert_eq!(lobby.cursor(), Cursor::Hand);
  lobby.press(&hall, [30.0, 280.0]);
  assert_eq!(lobby.release(&hall, [670.0, 260.0]), Some(Choice::Ask(Asked::Join(RoomId(8)))));
  lobby.press(&hall, [30.0, 300.0]);
  assert_eq!(lobby.release(&hall, [30.0, 300.0]), None);
  assert_eq!(lobby.cursor(), Cursor::Default);
}

#[test]
fn each_button_shows_its_look_up_over_and_down_and_a_press_and_a_release_on_it_ask_its_request() {
  let hall = hall(Vec::new(), &[]);
  let mut lobby = Lobby::default();
  assert_eq!(looks(&lobby.parts(&hall, width)), [UP, UP]);
  lobby.point(&hall, [400.0, 20.0]);
  assert_eq!(looks(&lobby.parts(&hall, width)), [OVER, UP]);
  lobby.press(&hall, [400.0, 20.0]);
  assert_eq!(looks(&lobby.parts(&hall, width)), [DOWN, UP]);
  lobby.point(&hall, [600.0, 20.0]);
  assert_eq!(looks(&lobby.parts(&hall, width)), [UP, OVER]);
  assert_eq!(lobby.release(&hall, [600.0, 20.0]), None);
  lobby.press(&hall, [600.0, 20.0]);
  assert_eq!(looks(&lobby.parts(&hall, width)), [UP, DOWN]);
  assert_eq!(
    (lobby.release(&hall, [600.0, 20.0]), lobby.cursor()),
    (Some(Choice::Create), Cursor::Hand)
  );
  lobby.press(&hall, [350.55, 17.07]);
  assert_eq!(lobby.release(&hall, [507.35, 38.94]), Some(Choice::Ask(Asked::Quick)));
  lobby.press(&hall, [100.0, 470.0]);
  assert_eq!((lobby.release(&hall, [100.0, 470.0]), lobby.cursor()), (None, Cursor::Text));
}

#[test]
fn the_chat_wraps_each_line_to_its_width_and_shows_the_last_11_and_the_field_its_end() {
  let mut hall = hall(Vec::new(), &["Name"]);
  let lines: Vec<Said> = (1..=12).map(|line| said("Name", &format!("line {line}"))).collect();
  hall.hear(lines, false);
  hall.hear(vec![said("Bob", &["word"; 30].join(" "))], false);
  let mut lobby = Lobby::default();
  for _ in 0..80 {
    lobby.key(&Key::Character("x".into()), true);
  }
  for _ in 0..25 {
    lobby.tick();
  }
  let parts = lobby.parts(&hall, width);
  let words = |count: usize| ["word"; 14][..count].join(" ");
  let shown = [
    "Name: line 5".to_owned(),
    "Name: line 6".to_owned(),
    "Name: line 7".to_owned(),
    "Name: line 8".to_owned(),
    "Name: line 9".to_owned(),
    "Name: line 10".to_owned(),
    "Name: line 11".to_owned(),
    "Name: line 12".to_owned(),
    format!("Bob: {}", words(13)),
    words(14),
    words(3),
  ];
  let ys = [
    313.95,
    326.599_999_999_999_97,
    339.25,
    351.9,
    364.55,
    377.2,
    389.85,
    402.5,
    415.15,
    427.8,
    440.45,
  ];
  let expected: Vec<Vec<Mark>> =
    shown.iter().zip(ys).map(|(line, y)| vec![white(line, [22.75, y], 11.0)]).collect();
  let lines: Vec<Vec<Mark>> = parts[3..14].iter().map(|part| part.marks.clone()).collect();
  assert_eq!(lines, expected);
  assert_eq!(
    clipped(&parts[15].marks[0]),
    [white(&"x".repeat(80), [-51.0, 475.969_999_999_999_97], 13.0)]
  );
}

#[test]
fn each_line_of_the_chat_is_a_part_and_a_word_wider_than_the_chat_shows_only_in_it() {
  let mut hall = hall(Vec::new(), &[]);
  hall.hear(vec![said("Bob", &"x".repeat(80))], false);
  let parts = Lobby::default().parts(&hall, width);
  let (chat, height) = ([20.75, 302.0, 503.2, 151.95], 12.65 + 4.0);
  let long = white(&"x".repeat(80), [22.75, 326.599_999_999_999_97], 11.0);
  let expected = [
    Part { rect: [20.75, 302.0, 503.2, height], marks: vec![white("Bob:", [22.75, 313.95], 11.0)] },
    Part {
      rect: [20.75, 302.0 + 12.65, 503.2, height],
      marks: vec![Mark::Clipped { rect: chat, marks: vec![long] }],
    },
  ];
  assert_eq!(parts[3..5], expected);
}

#[test]
fn the_list_shows_the_players_in_their_order_while_their_rows_fit() {
  let wide = "W".repeat(21);
  let players = ["Name", &wide, "B2", "B3", "B4", "B5", "B6", "B7", "B8", "B9"];
  let parts = Lobby::default().parts(&hall(Vec::new(), &players), width);
  let row = |(name, row): (&str, u32)| {
    let top = 317.8 + f64::from(row) * 20.0;
    let (font, size, colour, anchor) = (Family::Verdana.into(), 11.0, [0xe6; 3], Anchor::Middle);
    let at = [538.5, top + 10.0];
    let named = Mark::Text(Line { text: name.to_owned(), at, font, size, colour, anchor });
    let inside = [534.5, 318.8, 144.0, 163.45];
    let marks =
      if row == 1 { vec![Mark::Clipped { rect: inside, marks: vec![named] }] } else { vec![named] };
    Part { rect: [534.5, top, 144.0, 20.0], marks }
  };
  let expected: Vec<Part> = players.into_iter().zip(0..8).map(row).collect();
  assert_eq!(parts[3..11], expected);
}

#[test]
fn the_field_takes_characters_up_to_a_line_and_enter_says_it_with_no_space_at_its_ends() {
  let mut lobby = Lobby::default();
  let caret = |lobby: &Lobby| lobby.parts(&Hall::default(), width).len() == 5;
  for _ in 0..20 {
    lobby.tick();
  }
  assert!(!caret(&lobby));
  for key in [Key::Named(NamedKey::Space), Key::Character("h".into()), Key::Character("i".into())] {
    assert_eq!(lobby.key(&key, true), None);
  }
  assert!(caret(&lobby));
  for key in [Key::Character("x".into()), Key::Character("xy".into()), Key::Named(NamedKey::Space)]
  {
    assert_eq!(lobby.key(&key, false), None);
  }
  assert_eq!(lobby.key(&Key::Named(NamedKey::Tab), true), None);
  assert_eq!(lobby.key(&Key::Character("xy".into()), true), None);
  lobby.key(&Key::Character("!".into()), true);
  lobby.key(&Key::Named(NamedKey::Backspace), true);
  assert_eq!(lobby.key(&Key::Named(NamedKey::Enter), true), Some(Asked::Say("hi".to_owned())));
  assert_eq!(lobby.key(&Key::Named(NamedKey::Enter), true), None);
  for _ in 0..=LINE_MOST {
    lobby.key(&Key::Character("é".into()), true);
  }
  let said = Some(Asked::Say("é".repeat(LINE_MOST)));
  assert_eq!(lobby.key(&Key::Named(NamedKey::Enter), true), said);
  for _ in 0..20 {
    lobby.tick();
  }
  lobby.press(&Hall::default(), [0.0, 0.0]);
  assert!(caret(&lobby));
}

#[test]
fn the_chat_keeps_its_last_lines_and_an_arrival_adds_only_the_lines_after_those_that_it_holds() {
  let mut hall = Hall::default();
  hall.hear(vec![said("A", "1"), said("B", "2")], true);
  hall.declined(Declined::Unknown);
  hall.hear(vec![said("A", "1"), said("B", "2"), said("C", "3")], true);
  hall.hear(vec![said("C", "3")], false);
  hall.hear(vec![said("D", "4")], true);
  let lines: Vec<String> = hall.lines().map(|(line, _)| line).collect();
  assert_eq!(lines, ["A: 1", "B: 2", "The room does not exist.", "C: 3", "C: 3", "D: 4"]);
  for line in 0..CHAT_KEEP {
    hall.hear(vec![said("E", &line.to_string())], false);
  }
  let lines: Vec<String> = hall.lines().map(|(line, _)| line).collect();
  assert_eq!((lines.len(), lines[0].as_str()), (CHAT_KEEP, "E: 0"));
}

#[test]
fn the_line_of_a_kick_shows_in_grey() {
  let mut hall = hall(Vec::new(), &[]);
  hall.hear(vec![said("Bob", "hi")], false);
  hall.kicked("Mine".to_owned());
  let parts = Lobby::default().parts(&hall, width);
  let height = 12.65 + 4.0;
  let at = [22.75, 326.599_999_999_999_97];
  let kicked = text("You were kicked from Mine", at, 11.0, [0x99; 3], Anchor::Baseline);
  let expected = [
    Part {
      rect: [20.75, 302.0, 503.2, height],
      marks: vec![white("Bob: hi", [22.75, 313.95], 11.0)],
    },
    Part { rect: [20.75, 302.0 + 12.65, 503.2, height], marks: vec![kicked] },
  ];
  assert_eq!(parts[3..5], expected);
}

#[test]
fn a_line_breaks_at_its_spaces_and_at_its_line_ends_and_a_long_word_stands_alone() {
  let fits = |line: &str| line.chars().count() <= 5;
  assert_eq!(wrapped("", fits), [""]);
  assert_eq!(wrapped("ab cd ef\ngh", fits), ["ab cd", "ef", "gh"]);
  assert_eq!(wrapped("abcdefgh ij", fits), ["abcdefgh", "ij"]);
  assert_eq!(wrapped("ab abcdefgh", fits), ["ab", "abcdefgh"]);
}
