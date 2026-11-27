use winit::keyboard::{Key, NamedKey};

use super::{Fault, Login, Sent, placed, wrap};
use crate::font::Family;
use crate::picture::{Anchor, Line, Mark};

/// The advance of a text, as the drawing that the expected values come from measures it: 7 pixels
/// for each character.
fn width(text: &str, _: Family, _: f64) -> f64 {
  7.0 * f64::from(u8::try_from(text.chars().count()).expect("a text of a field is short"))
}

fn line(text: &str, at: [f64; 2], size: f64, colour: [u8; 3], anchor: Anchor) -> Mark {
  Mark::Text(Line { text: text.to_owned(), at, family: Family::Arial, size, colour, anchor })
}

/// The marks of a box that holds `value`, with its caret at `caret` when it shows, the button in
/// `button`, and the message of a fault when it has one, in the order of its parts: the ground with
/// the fault, the button, the text of the field and the caret.
fn shown(value: &str, caret: Option<f64>, button: [[u8; 3]; 2], fault: Option<&str>) -> Vec<Mark> {
  const BACK: [u8; 3] = [0x22, 0x22, 0x22];
  const WHITE: [u8; 3] = [0xff; 3];
  let mut marks = vec![Mark::Round { rect: [0.0, 0.0, 288.0, 122.9], radius: 4.5, colour: BACK }];
  if fault.is_some() {
    marks.push(Mark::Round { rect: [0.0, 112.9, 288.0, 32.0], radius: 4.5, colour: BACK });
  }
  marks.push(line("Login name :", [15.0, 24.0], 13.0, WHITE, Anchor::Top));
  marks.push(Mark::Fill { rect: [14.85, 42.5, 256.0, 20.8], colour: WHITE });
  marks.push(if fault.is_some() {
    Mark::Frame { rect: [15.85, 43.5, 254.0, 18.8], width: 2.0, colour: [0xe0, 0x31, 0x31] }
  } else {
    Mark::Frame { rect: [15.35, 43.0, 255.0, 19.8], width: 1.0, colour: [0; 3] }
  });
  if let Some(message) = fault {
    marks.push(line(message, [15.0, 124.9], 12.0, [0xff, 0x6b, 0x6b], Anchor::Top));
  }
  let [top, bottom] = button;
  marks.push(Mark::Gradient { rect: [58.25, 86.3, 171.5, 21.0], top, bottom });
  marks.push(line("LOGIN !", [144.0, 97.3], 16.0, WHITE, Anchor::Centre));
  marks.push(line(value, [18.85, 44.5], 15.0, [0; 3], Anchor::Top));
  if let Some(x) = caret {
    marks.push(Mark::Fill { rect: [x, 45.5, 1.0, 14.8], colour: [0; 3] });
  }
  marks
}

/// The marks of each part of the box, in their order.
fn marks(login: &Login) -> Vec<Mark> {
  login.parts(width).into_iter().flat_map(|part| part.marks).collect()
}

const UP: [[u8; 3]; 2] = [[0x9d; 3], [0x6a; 3]];
const OVER: [[u8; 3]; 2] = [[0xc4; 3], [0x6a; 3]];
const DOWN: [[u8; 3]; 2] = [[0x6a; 3], [0xbb; 3]];

fn letter(text: &str) -> Key {
  Key::Character(text.into())
}

fn typed(login: &mut Login, text: &str) {
  for character in text.chars() {
    assert_eq!(login.key(&letter(&character.to_string()), true), None);
  }
}

#[test]
#[expect(clippy::float_cmp, reason = "the box adds exact sums of its sizes")]
fn the_box_draws_the_marks_of_each_fault_at_their_places_sizes_and_colours() {
  let mut login = Login::default();
  assert_eq!(marks(&login), shown("", Some(19.85), UP, None));
  assert_eq!(login.parts(width)[0].rect[3], 122.9);
  assert_eq!(login.key(&Key::Named(NamedKey::Enter), true), None);
  assert_eq!(marks(&login), shown("", Some(19.85), UP, Some("Type a name first.")));
  assert_eq!(login.parts(width)[0].rect[3], 144.9);
  typed(&mut login, "Hello");
  assert_eq!(marks(&login), shown("Hello", Some(54.85), UP, None));
  typed(&mut login, "_");
  let character = Some("Only letters A to Z and digits.");
  assert_eq!(marks(&login), shown("Hello", Some(54.85), UP, character));
  let mut login = Login::new("ABCDEFGHIJKL");
  assert_eq!(login.key(&Key::Named(NamedKey::Space), true), None);
  assert_eq!(login.fault(), Some(&Fault::Character));
  typed(&mut login, "M");
  let long = Some("A name has 12 characters at most.");
  assert_eq!(marks(&login), shown("ABCDEFGHIJKL", Some(103.85), UP, long));
}

#[test]
fn the_box_stands_at_the_centre_of_a_stage_that_fills_95_percent_of_the_window() {
  let near = |got: (f64, [f64; 2]), want: (f64, [f64; 2])| {
    let (a, b) = (got.0 - want.0, [got.1[0] - want.1[0], got.1[1] - want.1[1]]);
    assert!(a.abs() < 1e-9 && b.iter().all(|d| d.abs() < 1e-9), "{got:?} is not {want:?}");
  };
  near(placed([700, 500]), (0.95, [213.2, 191.6225]));
  near(placed([1400, 500]), (0.95, [563.2, 191.6225]));
  near(placed([1400, 2000]), (1.9, [426.4, 883.245]));
}

#[test]
fn the_caret_blinks_each_40_frames_and_a_key_or_a_press_shows_it_again() {
  let mut login = Login::new("Hi");
  let caret = |login: &Login| marks(login).len() == shown("Hi", Some(0.0), UP, None).len();
  for frame in 0..80 {
    assert_eq!(caret(&login), frame % 40 < 20, "frame {frame}");
    login.tick();
  }
  for _ in 0..25 {
    login.tick();
  }
  assert!(!caret(&login));
  assert_eq!(login.key(&Key::Named(NamedKey::Shift), true), None);
  assert!(caret(&login));
  for _ in 0..25 {
    login.tick();
  }
  login.press([0.0, 0.0]);
  assert!(caret(&login));
}

#[test]
fn the_field_takes_letters_and_digits_and_backspace_clears_a_fault() {
  let mut login = Login::new("a-b c9");
  assert_eq!((login.name(), login.fault()), ("abc9", None));
  assert_eq!(login.key(&letter("é"), true), None);
  assert_eq!(login.fault(), Some(&Fault::Character));
  assert_eq!(login.key(&letter("ab"), true), None);
  assert_eq!(login.key(&letter("x"), false), None);
  assert_eq!((login.name(), login.fault()), ("abc9", Some(&Fault::Character)));
  assert_eq!(login.key(&Key::Named(NamedKey::Backspace), true), None);
  assert_eq!((login.name(), login.fault()), ("abc", None));
  assert_eq!(login.key(&Key::Named(NamedKey::Enter), true), Some(Sent::Join("abc".to_owned())));
}

#[test]
fn the_pointer_lights_the_button_inverts_it_while_pressed_and_sends_on_a_release_over_it() {
  let mut login = Login::new("Hello");
  let button = |login: &Login| match &login.parts(width)[1].marks[0] {
    Mark::Gradient { top, bottom, .. } => [*top, *bottom],
    other => panic!("{other:?}"),
  };
  login.point([58.25, 86.3]);
  assert_eq!(button(&login), OVER);
  login.press([229.75, 107.3]);
  assert_eq!(button(&login), DOWN);
  login.point([20.0, 50.0]);
  assert_eq!(button(&login), UP);
  assert_eq!(login.release([20.0, 50.0]), None);
  login.press([100.0, 90.0]);
  assert_eq!(login.release([100.0, 90.0]), Some(Sent::Join("Hello".to_owned())));
  assert_eq!(button(&login), OVER);
  login.press([20.0, 50.0]);
  assert_eq!(login.release([100.0, 90.0]), None);
  login.press([100.0, 90.0]);
  assert_eq!(login.release([300.0, 90.0]), None);
  assert_eq!(button(&login), UP);
}

#[test]
fn a_name_that_the_server_changed_shows_as_a_fault_until_enter_accepts_it_or_a_key_changes_it() {
  let mut login = Login::new("Hello");
  let taken = Fault::Taken { asked: "Hello".to_owned(), given: "Hello_1".to_owned() };
  login.show(taken.clone());
  let message = Some("Hello is taken: you play as Hello_1.");
  assert_eq!(marks(&login), shown("Hello", Some(54.85), UP, message));
  assert_eq!(login.key(&Key::Named(NamedKey::Enter), true), Some(Sent::Accept));
  assert_eq!(login.fault(), None);
  login.show(taken);
  typed(&mut login, "2");
  assert_eq!(login.key(&Key::Named(NamedKey::Enter), true), Some(Sent::Join("Hello2".to_owned())));
  login.show(Fault::Server("The server is gone.".to_owned()));
  assert_eq!(marks(&login), shown("Hello2", Some(61.85), UP, Some("The server is gone.")));
}

fn red(text: &str, y: f64) -> Mark {
  line(text, [15.0, y], 12.0, [0xff, 0x6b, 0x6b], Anchor::Top)
}

#[test]
#[expect(clippy::float_cmp, reason = "the box adds exact sums of its sizes")]
fn a_long_reason_wraps_at_its_spaces_and_the_box_grows_by_a_line_for_each_line() {
  let mut login = Login::new("Hello");
  let why = "The server refused the player because the game holds too many fighters at this time, \
    try again later.";
  login.show(Fault::Server(why.to_owned()));
  let ground = login.parts(width).swap_remove(0).marks;
  let back = Mark::Round { rect: [0.0, 112.9, 288.0, 74.0], radius: 4.5, colour: [0x22; 3] };
  assert_eq!(ground[1], back);
  let lines = [
    red("The server refused the player", 124.9),
    red("because the game holds too many", 138.9),
    red("fighters at this time, try again", 152.9),
    red("later.", 166.9),
  ];
  assert_eq!(ground[ground.len() - 4..], lines);
  assert_eq!(login.parts(width)[0].rect[3], 186.9);
}

#[test]
#[expect(clippy::float_cmp, reason = "the box adds exact sums of its sizes")]
fn a_word_wider_than_a_line_breaks_between_its_characters() {
  let mut login = Login::new("Hello");
  login.show(Fault::Server(format!("ab {}", "x".repeat(40))));
  let ground = login.parts(width).swap_remove(0).marks;
  let lines = [red("ab", 124.9), red(&"x".repeat(36), 138.9), red("xxxx", 152.9)];
  assert_eq!(ground[ground.len() - 3..], lines);
  assert_eq!(login.parts(width)[0].rect[3], 112.9 + 60.0);
}

#[test]
fn a_message_wraps_to_its_lines_and_an_empty_one_makes_one_empty_line() {
  let fits = |line: &str| line.chars().count() <= 5;
  assert_eq!(wrap("", fits), [""]);
  assert_eq!(wrap("  ab   cd\nef ", fits), ["ab cd", "ef"]);
  assert_eq!(wrap("abcdefghijk l", fits), ["abcde", "fghij", "k l"]);
  assert_eq!(wrap("ab", |_: &str| false), ["a", "b"]);
}
