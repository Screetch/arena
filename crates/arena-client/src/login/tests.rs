use winit::keyboard::{Key, NamedKey};

use super::logo::{SIDES, SVG, read};
use super::{Fault, Login, Sent, glowing, halo, logo, logo_rect, placed, wrap};
use crate::font::{Family, Font};
use crate::gpu::Halves;
use crate::picture::{Anchor, Line, Mark, Picture, outline};
use crate::stage::fit;

/// The advance of a text, as the drawing that the expected values come from measures it: 7 units
/// for each character.
fn width(text: &str, _: Font, _: f64) -> f64 {
  7.0 * f64::from(u8::try_from(text.chars().count()).expect("a text of a form is short"))
}

const WHITE: [u8; 3] = [0xff; 3];
const RED: [u8; 3] = [0xe3, 0x02, 0x02];
const UP: [[u8; 3]; 2] = [[0xe3, 0x02, 0x02], [0x7d, 0x01, 0x01]];
const OVER: [[u8; 3]; 2] = [[0xff, 0x2a, 0x2a], [0x97, 0x01, 0x01]];
const DOWN: [[u8; 3]; 2] = [[0x7d, 0x01, 0x01], [0xc0, 0x02, 0x02]];

fn line(text: &str, at: [f64; 2], size: f64, colour: [u8; 3], bold: bool, anchor: Anchor) -> Mark {
  let font = Font { bold, ..Family::Arial.into() };
  Mark::Text(Line { text: text.to_owned(), at, font, size, colour, anchor })
}

/// The marks of a form at a scale of 2 that holds `value`, with its caret at `caret` when it
/// shows, the button in `button`, and the lines of a fault, in the order of its parts: the label,
/// the field, its text, the caret, the button and the lines.
fn shown(value: &str, caret: Option<f64>, button: [[u8; 3]; 2], fault: &[&str]) -> Vec<Mark> {
  let [top, bottom] = button;
  let mut marks = vec![line("Login name :", [144.0, 5.0], 10.0, WHITE, true, Anchor::Centre)];
  if fault.is_empty() {
    let glow = Mark::Glow { rect: [54.0, 17.0, 180.0, 22.0], blur: 20.0, colour: RED };
    marks.push(Mark::Faded { opacity: 0.5, marks: vec![glow] });
  }
  marks.push(Mark::Round { rect: [54.0, 17.0, 180.0, 22.0], radius: 4.5, colour: [0x22; 3] });
  marks.push(if fault.is_empty() {
    Mark::Stroke { segments: outline([54.5, 17.5, 179.0, 21.0], 4.5), width: 1.0, colour: RED }
  } else {
    let segments = outline([55.0, 18.0, 178.0, 20.0], 4.5);
    Mark::Stroke { segments, width: 2.0, colour: [0xe0, 0x31, 0x31] }
  });
  if !value.is_empty() {
    let text = line(value, [60.0, 28.5], 11.0, WHITE, false, Anchor::Middle);
    marks.push(Mark::Clipped { rect: [55.0, 18.0, 178.0, 20.0], marks: vec![text] });
  }
  if let Some(x) = caret {
    marks.push(Mark::Fill { rect: [x, 22.0, 1.0, 12.0], colour: WHITE });
  }
  let glow = Mark::Glow { rect: [99.0, 48.0, 90.0, 23.0], blur: 28.0, colour: RED };
  marks.push(Mark::Faded { opacity: 0.45, marks: vec![glow] });
  marks.push(Mark::Gradient { rect: [99.0, 48.0, 90.0, 23.0], radius: 4.5, top, bottom });
  marks.push(line("LOGIN !", [144.0, 60.0], 11.0, WHITE, true, Anchor::Centre));
  for (at, text) in (0_u32..).zip(fault) {
    let y = 81.0 + 12.0 * f64::from(at);
    marks.push(line(text, [144.0, y], 10.0, [0xff, 0x6b, 0x6b], false, Anchor::Centre));
  }
  marks
}

/// The marks of each part of the form at a scale of 2, in their order.
fn marks(login: &Login) -> Vec<Mark> {
  login.parts(2.0, width).into_iter().flat_map(|part| part.marks).collect()
}

fn letter(text: &str) -> Key {
  Key::Character(text.into())
}

fn typed(login: &mut Login, text: &str) {
  for character in text.chars() {
    assert_eq!(login.key(&letter(&character.to_string()), true), None);
  }
}

#[test]
fn the_form_draws_the_marks_of_each_state_at_their_places_sizes_and_colours() {
  let mut login = Login::default();
  assert_eq!(marks(&login), shown("", Some(61.0), UP, &[]));
  assert_eq!(login.key(&Key::Named(NamedKey::Enter), true), None);
  assert_eq!(marks(&login), shown("", Some(61.0), UP, &["Type a name first."]));
  typed(&mut login, "Hello");
  assert_eq!(marks(&login), shown("Hello", Some(96.0), UP, &[]));
  typed(&mut login, "_");
  assert_eq!(marks(&login), shown("Hello", Some(96.0), UP, &["A name has only letters A to Z."]));
  let mut login = Login::new("ABCDEFGHIJKL");
  assert_eq!(login.key(&Key::Named(NamedKey::Space), true), None);
  assert_eq!(login.fault(), Some(&Fault::Character));
  typed(&mut login, "M");
  let long = ["A name has 12 characters at most."];
  assert_eq!(marks(&login), shown("ABCDEFGHIJKL", Some(145.0), UP, &long));
  let mut login = Login::new("Hello");
  login.point([99.0, 48.0]);
  assert_eq!(marks(&login), shown("Hello", Some(96.0), OVER, &[]));
  login.press([189.0, 71.0]);
  assert_eq!(marks(&login), shown("Hello", Some(96.0), DOWN, &[]));
}

/// Each part holds its marks: the label, the field with the reach of its glow, its text within
/// its border, the caret, the button with the reach of its glow, and each line of a fault.
#[test]
#[expect(clippy::float_cmp, reason = "the form adds exact sums of its sizes")]
fn each_part_of_the_form_holds_its_marks() {
  let mut login = Login::new("Hello");
  login.show(Fault::Empty);
  let rects: Vec<[f64; 4]> = login.parts(2.0, width).iter().map(|part| part.rect).collect();
  let fault = [
    [0.0, 0.0, 288.0, 10.0],
    [54.0, 17.0, 180.0, 22.0],
    [55.0, 18.0, 178.0, 20.0],
    [96.0, 22.0, 1.0, 12.0],
    [78.0, 27.0, 132.0, 65.0],
    [0.0, 76.0, 288.0, 12.0],
  ];
  assert_eq!(rects, fault);
  assert_eq!(login.key(&Key::Named(NamedKey::Backspace), true), None);
  assert_eq!(login.parts(2.0, width)[1].rect, [39.0, 2.0, 210.0, 52.0]);
}

#[test]
fn the_logo_and_the_form_stand_together_at_the_middle_of_the_stage() {
  let near = |got: &[f64], want: &[f64]| {
    let far = got.iter().zip(want).any(|(got, want)| (got - want).abs() > 1e-9);
    assert!(!far && got.len() == want.len(), "{got:?} is not {want:?}");
  };
  near(&logo_rect(), &[190.0, 143.766_666_666_666_67, 320.0, 119.466_666_666_666_67]);
  let flat = |(scale, [x, y]): (f64, [f64; 2])| [scale, x, y];
  near(&flat(placed([700, 500])), &[0.95, 213.2, 283.471_666_666_666_7]);
  near(&flat(placed([1400, 2000])), &[1.9, 426.4, 1_066.943_333_333_333_4]);
  let flat = |([x, y], radius): ([f64; 2], f64)| [x, y, radius];
  near(&flat(glowing([700, 500])), &[350.0, 178.75, 350.0_f64.hypot(321.25)]);
  near(&flat(glowing([1400, 2000])), &[700.0, 857.5, 700.0_f64.hypot(1142.5)]);
  near(&flat(halo([700, 500])), &[350.0, 205.825, 334.4]);
  near(&flat(halo([1400, 2000])), &[700.0, 911.65, 668.8]);
}

/// The button holds its edges, and the field too, and the rest of the form takes no press.
#[test]
fn the_pointer_lights_the_button_inverts_it_while_pressed_and_sends_on_a_release_over_it() {
  let mut login = Login::new("Hello");
  let button = |login: &Login| match &login.parts(1.0, width)[4].marks[1] {
    Mark::Gradient { top, bottom, .. } => [*top, *bottom],
    other => panic!("{other:?}"),
  };
  login.point([99.0, 48.0]);
  assert_eq!(button(&login), OVER);
  login.press([189.0, 71.0]);
  assert_eq!(button(&login), DOWN);
  login.point([60.0, 20.0]);
  assert_eq!(button(&login), UP);
  assert_eq!(login.release([60.0, 20.0]), None);
  login.press([144.0, 60.0]);
  assert_eq!(login.release([144.0, 60.0]), Some(Sent::Join("Hello".to_owned())));
  assert_eq!(button(&login), OVER);
  login.press([54.0, 39.0]);
  assert_eq!(login.release([144.0, 60.0]), None);
  login.press([144.0, 60.0]);
  assert_eq!(login.release([98.9, 60.0]), None);
  assert_eq!(button(&login), UP);
  login.press([144.0, 71.1]);
  assert_eq!(login.release([144.0, 60.0]), None);
}

#[test]
fn the_caret_blinks_each_40_frames_and_a_key_or_a_press_shows_it_again() {
  let mut login = Login::new("Hi");
  let caret = |login: &Login| marks(login).len() == shown("Hi", Some(0.0), UP, &[]).len();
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
#[expect(clippy::float_cmp, reason = "the form adds exact sums of its sizes")]
fn the_caret_stops_at_the_right_end_of_the_field() {
  let mut login = Login::default();
  login.show(Fault::Empty);
  let wide = |text: &str, font: Font, size: f64| 20.0 * width(text, font, size);
  let parts = login.parts(1.0, wide);
  assert_eq!(parts[2].rect, [61.0, 22.0, 1.0, 12.0]);
  typed(&mut login, "Hello");
  assert_eq!(login.parts(1.0, wide)[3].rect, [230.0, 22.0, 1.0, 12.0]);
}

#[test]
fn the_field_takes_letters_alone_and_backspace_clears_a_fault() {
  let mut login = Login::new("a-b c9");
  assert_eq!((login.name(), login.fault()), ("abc", None));
  for refused in ["é", "9", "_"] {
    assert_eq!(login.key(&letter(refused), true), None);
    assert_eq!((login.name(), login.fault()), ("abc", Some(&Fault::Character)), "{refused}");
  }
  assert_eq!(login.key(&letter("ab"), true), None);
  assert_eq!(login.key(&letter("x"), false), None);
  assert_eq!((login.name(), login.fault()), ("abc", Some(&Fault::Character)));
  assert_eq!(login.key(&Key::Named(NamedKey::Backspace), true), None);
  assert_eq!((login.name(), login.fault()), ("ab", None));
  assert_eq!(login.key(&Key::Named(NamedKey::Enter), true), Some(Sent::Join("ab".to_owned())));
}

#[test]
fn a_long_reason_of_the_server_wraps_at_its_spaces_on_more_lines() {
  let mut login = Login::new("Hello");
  let why = "The server refused the player because the game holds too many fighters at this time, \
    try again later.";
  login.show(Fault::Server(why.to_owned()));
  let lines = [
    "The server refused the player because the",
    "game holds too many fighters at this",
    "time, try again later.",
  ];
  assert_eq!(marks(&login), shown("Hello", Some(96.0), UP, &lines));
  typed(&mut login, "s");
  assert_eq!(marks(&login), shown("Hellos", Some(103.0), UP, &[]));
}

#[test]
fn a_word_wider_than_a_line_breaks_between_its_characters() {
  let mut login = Login::new("Hello");
  login.show(Fault::Server(format!("ab {}", "x".repeat(45))));
  let lines = ["ab", &"x".repeat(41), "xxxx"];
  assert_eq!(marks(&login), shown("Hello", Some(96.0), UP, &lines));
}

#[test]
fn a_message_wraps_to_its_lines_and_an_empty_one_makes_one_empty_line() {
  let fits = |line: &str| line.chars().count() <= 5;
  assert_eq!(wrap("", fits), [""]);
  assert_eq!(wrap("  ab   cd\nef ", fits), ["ab cd", "ef"]);
  assert_eq!(wrap("abcdefghijk l", fits), ["abcde", "fghij", "k l"]);
  assert_eq!(wrap("ab", |_: &str| false), ["a", "b"]);
}

/// The logo at a scale of 2: the red of its strokes, the red of a drop, the red that the dark part
/// of a blade multiplies with itself at 55 percent, and nothing out of it.
#[test]
fn the_logo_shows_its_strokes_its_drops_and_its_dark_blades() {
  let mut picture = Picture::new([1400, 1000], 2.0, [0.0, 0.0]);
  picture.marks(&logo(), &Halves::default());
  let pixels = picture.bytes();
  let at = |x: u32, y: u32| pixels[(y * 1400 + x) as usize];
  for [x, y] in [[386, 476], [389, 470], [392, 464]] {
    assert_eq!(at(x, y), [0xe3, 0x02, 0x02, 255], "{x}, {y}");
  }
  assert_eq!(at(649, 417), [0xe3, 0x02, 0x02, 255]);
  for [x, y] in [[521, 455], [521, 458], [521, 461]] {
    assert_eq!(at(x, y), [213, 1, 1, 255], "{x}, {y}");
  }
  for [x, y] in [[10, 10], [700, 600], [379, 400]] {
    assert_eq!(at(x, y), [0, 0, 0, 0], "{x}, {y}");
  }
}

/// The file holds three layers of the same shapes, each of 66 strokes, 13 of them dark, and 9
/// drops, and the polygon of a circle stays within half a pixel of the circle on a window of 7680
/// by 4320 pixels.
#[test]
#[expect(clippy::float_cmp, reason = "the file holds its numbers exactly")]
fn the_logo_reads_each_shape_of_its_file() {
  let read = read(SVG).expect("the file reads");
  assert_eq!(read.size, [300.0, 112.0]);
  assert_eq!(read.shapes.len(), 3 * 75);
  let dark = read.shapes.iter().filter(|shape| shape.multiply && shape.opacity == 0.55).count();
  assert_eq!(dark, 3 * 13);
  let colours: Vec<[u8; 3]> = read.shapes.iter().step_by(75).map(|shape| shape.colour).collect();
  assert_eq!(colours, [[0x66, 0x01, 0x01], [0xaa, 0x02, 0x02], [0xe3, 0x02, 0x02]]);
  let [x, y] = read.shapes[0].points[0];
  assert!((x - 2.749_662_295_655_27).abs() < 1e-9 && (y - 94.9).abs() < 1e-9, "{x}, {y}");
  let largest = 3.26 * 320.0 / 300.0 * fit([7680, 4320]).0;
  assert!(largest * (1.0 - (std::f64::consts::PI / f64::from(SIDES)).cos()) < 0.5);
}

/// The file holds only what the client reads, and each other element, attribute or value is
/// refused with its reason.
#[test]
fn the_logo_refuses_what_it_does_not_read() {
  let svg = |body: &str| {
    format!(
      r##"<svg xmlns="x" width="3px" height="2px" viewBox="0 0 3 2"><g fill="#aa0202">{body}</g></svg>"##
    )
  };
  let refused = |text: &str| read(text).expect_err(text);
  assert_eq!(
    read(&svg(r#"<rect x="0" y="0" width="1" height="1"/>"#)).map(|logo| logo.shapes.len()),
    Ok(1)
  );
  assert_eq!(
    refused(&svg(r#"<path d="M0 0 C1 1 2 2 Z"/>"#)),
    "the number C1: invalid float literal"
  );
  assert_eq!(refused(&svg(r#"<path d="M0 0 L1 Z"/>"#)), "the path M0 0 L1 Z");
  assert_eq!(refused(&svg(r#"<path d="0 0 L1 1"/>"#)), "the path 0 0 L1 1");
  assert_eq!(refused(&svg(r#"<ellipse cx="1"/>"#)), r#"the tag <ellipse cx="1"/>"#);
  assert_eq!(refused(&svg(r#"<g stroke="red"></g>"#)), "the attribute stroke of a g");
  assert_eq!(
    refused(&svg(r#"<circle cx="1" cy="1" r="1" fill="red"/>"#)),
    "the attribute fill of a circle"
  );
  assert_eq!(refused(&svg(r#"<circle cx="1" cy="1"/>"#)), "no r");
  assert_eq!(refused(&svg(r#"<rect x="0" y="0" width="1"/>"#)), "no height");
  assert_eq!(
    refused(&svg(r#"<circle cx="a" cy="1" r="1"/>"#)),
    "the number a: invalid float literal"
  );
  assert_eq!(
    refused(&svg(r#"<rect x="a" y="0" width="1" height="1"/>"#)),
    "the number a: invalid float literal"
  );
  assert_eq!(refused(&svg(r#"<path d="M0 0 L1 1 Z" r="1"/>"#)), "the attribute r of a path");
  assert_eq!(refused(&svg(r#"<g style="opacity:0.5"></g>"#)), "the style opacity:0.5");
  assert_eq!(refused(&svg(r#"<g transform="rotate(4)"></g>"#)), "the transform rotate(4)");
  assert_eq!(refused(&svg(r#"<g transform="skewX(1,2)"></g>"#)), "the transform skewX(1,2)");
  assert_eq!(refused(&svg(r#"<g transform="scale"></g>"#)), "the transform scale");
  assert_eq!(refused(&svg(r#"<g fill="red"></g>"#)), "the colour red");
  assert_eq!(
    refused(&svg(r##"<g fill="#gg0000"></g>"##)),
    "the colour #gg0000: invalid digit found in string"
  );
  assert_eq!(
    refused(&svg(r#"<g fill-opacity="half"></g>"#)),
    "the number half: invalid float literal"
  );
  assert_eq!(refused(&svg("<g fill=#fff></g>")), "the attributes fill=#fff");
  assert_eq!(refused(&svg("text")), "a text out of a tag: text</g></svg>");
  assert_eq!(refused(&svg("</g><svg>")), "the tag <svg>");
  assert_eq!(refused(&svg("<path/>")), "no d");
  assert_eq!(refused(&svg(r#"<rect r="1"/>"#)), "the attribute r of a rect");
  assert_eq!(refused(&svg(r#"<g fill="red></g>"#)), r#"the attributes fill="red"#);
  assert_eq!(
    refused(&svg(r#"<g transform="translate(a,1)"></g>"#)),
    "the number a: invalid float literal"
  );
}

/// A file that is not one svg with a view of `0 0 <width> <height>` is refused with its reason.
#[test]
fn the_logo_refuses_a_file_that_is_not_one_svg_with_a_view() {
  let refused = |text: &str| read(text).expect_err(text);
  let bare = r#"<svg viewBox="0 0 3 2"><rect x="0" y="0" width="1" height="1"/></svg>"#;
  assert_eq!(refused(bare), "a rect with no fill");
  assert_eq!(refused(r#"<svg viewBox="1 0 3 2"></svg>"#), "the view 1 0 3 2");
  assert_eq!(refused(r#"<svg viewBox="0 0 a 2"></svg>"#), "the number a: invalid float literal");
  assert_eq!(refused(r#"<svg viewBox="0 0 3 2" x="1"></svg>"#), "the attribute x of a svg");
  assert_eq!(refused(r#"<svg viewBox="0 0 3 2">"#), "an svg that does not end");
  assert_eq!(refused(r#"<svg viewBox="0 0 3 2"></svg><g>"#), "the tag </svg>");
  assert_eq!(refused("<svg></svg>"), "no viewBox");
  assert_eq!(refused(""), "an svg that does not end");
}
