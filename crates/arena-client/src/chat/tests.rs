use arena_protocol::{Channel, Declined, Heard, ROOM_LINE_MOST, Talk};
use arena_sim::moves::Team;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::{ASCENT, Chat, DESCENT, Keyed, LOG_AT, PITCH, ROWS, SIZE, Talked, shadow, wrap};
use crate::font::Font;
use crate::picture::Mark;
use crate::stage::Part;

/// The advance of a text as the measure of the reference gives it: 7 units for each character.
fn width(text: &str, _: Font, _: f64) -> f64 {
  f64::from(u32::try_from(text.chars().count()).unwrap_or(u32::MAX)) * 7.0
}

/// A mark of the chat in plain values, as a canvas draws it: a fill or an edge with its rectangle,
/// its colour and its opacity, or a text with its left edge, its baseline, its colour, its size and
/// its opacity.
#[derive(Clone, Debug, PartialEq)]
enum Drawn {
  Fill([f64; 4], [u8; 3], f64),
  Edge([f64; 4], [u8; 3], f64),
  Text(String, [f64; 2], [u8; 3], f64, f64),
}

fn drawn(mark: &Mark, opacity: f64, out: &mut Vec<Drawn>) {
  match mark {
    Mark::Fill { rect, colour } => out.push(Drawn::Fill(*rect, *colour, opacity)),
    Mark::Stroke { segments, width, colour } => {
      assert!((*width - 1.0).abs() < 1e-12);
      let ends = segments.iter().flatten();
      let low = [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(f64::INFINITY, f64::min));
      let high =
        [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(f64::NEG_INFINITY, f64::max));
      let rect = [low[0], low[1], high[0] - low[0], high[1] - low[1]];
      out.push(Drawn::Edge(rect, *colour, opacity));
    }
    Mark::Text(line) => {
      out.push(Drawn::Text(line.text.clone(), line.at, line.colour, line.size, opacity));
    }
    Mark::Faded { opacity: more, marks } => {
      for mark in marks {
        drawn(mark, opacity * more, out);
      }
    }
    Mark::Clipped { marks, .. } => {
      for mark in marks {
        drawn(mark, opacity, out);
      }
    }
    other => panic!("the chat draws no {other:?}"),
  }
}

fn flat(parts: &[Part]) -> Vec<Drawn> {
  let mut out = Vec::new();
  for mark in parts.iter().flat_map(|part| &part.marks) {
    drawn(mark, 1.0, &mut out);
  }
  out
}

/// Asserts that `got` holds the marks of `want`, each number within a billionth.
fn same(got: &[Drawn], want: &[Drawn]) {
  let near = |one: f64, other: f64| (one - other).abs() < 1e-9;
  let close = |ones: &[f64], others: &[f64]| {
    ones.len() == others.len() && ones.iter().zip(others).all(|(one, other)| near(*one, *other))
  };
  let alike = |got: &Drawn, want: &Drawn| match (got, want) {
    (Drawn::Fill(place, ink, shown), Drawn::Fill(spot, hue, seen))
    | (Drawn::Edge(place, ink, shown), Drawn::Edge(spot, hue, seen)) => {
      close(place, spot) && ink == hue && near(*shown, *seen)
    }
    (Drawn::Text(words, place, ink, size, shown), Drawn::Text(said, spot, hue, big, seen)) => {
      words == said && close(place, spot) && ink == hue && near(*size, *big) && near(*shown, *seen)
    }
    _ => false,
  };
  assert!(
    got.len() == want.len() && got.iter().zip(want).all(|(got, want)| alike(got, want)),
    "{got:#?}\nwants\n{want:#?}"
  );
}

fn text(words: &str, at: [f64; 2], colour: [u8; 3]) -> Drawn {
  Drawn::Text(words.to_owned(), at, colour, 11.0, 1.0)
}

fn heard(name: &str, team: Option<Team>, channel: Channel, line: &str) -> Talked {
  Talked::Heard(Heard {
    name: name.to_owned(),
    team,
    talk: Talk { channel, line: line.to_owned() },
  })
}

fn key(chat: &mut Chat, pressed: &Key) -> Keyed {
  chat.key(pressed, ModifiersState::empty())
}

fn enter() -> Key {
  Key::Named(NamedKey::Enter)
}

fn typed(chat: &mut Chat, words: &str) {
  for one in words.chars() {
    key(chat, &Key::Character(one.to_string().into()));
  }
}

const WHITE: [u8; 3] = [0xff; 3];
const BLUE: [u8; 3] = [0x89, 0xad, 0xfe];
const QUIET: [u8; 3] = [0x7d, 0x86, 0x9c];
const EDGE: [u8; 3] = [0x6a, 0x74, 0x90];
const BACK: [u8; 3] = [20, 22, 30];

/// The closed log shows the five newest lines, the newest at the top, each name, " : " and line
/// of a speaker with no team in white, joined in one text, with the left edges and the baselines
/// that the reference gives for seven lines.
#[test]
fn the_closed_log_shows_the_five_newest_lines_the_newest_at_the_top() {
  let mut chat = Chat::default();
  let words = ["one", "two", "three", "four", "five", "six", "seven"];
  chat.hear(words.map(|line| heard("Name", None, Channel::All, line)));
  let want = [
    text("Name : seven", [54.0, 10.955], WHITE),
    text("Name : six", [54.0, 22.741_999_999_999_997], WHITE),
    text("Name : five", [54.0, 34.528_999_999_999_996], WHITE),
    text("Name : four", [54.0, 46.315_999_999_999_995], WHITE),
    text("Name : three", [54.0, 58.102_999_999_999_994], WHITE),
  ];
  same(&flat(&chat.log(width)), &want);
  assert!(chat.field(width).is_empty());
}

/// A player of the blue team who opens the field on the channel Team: the log moves under the
/// field, each line on Team starts with [team] and the name in blue, and the tab Team and the edge
/// of the field take the blue, with the hint and the caret of an empty field, as the reference
/// draws them.
#[test]
fn the_open_field_of_a_player_of_the_blue_team_on_the_channel_team() {
  let mut chat = Chat::default();
  chat.hold(Some(Team::Blue));
  chat
    .hear(["hello team", "plain"].map(|line| heard("Name", Some(Team::Blue), Channel::Team, line)));
  assert_eq!(key(&mut chat, &enter()), Keyed::Opened);
  assert_eq!(key(&mut chat, &Key::Named(NamedKey::Tab)), Keyed::Taken);
  let log = [
    text("[team] Name", [54.0, 46.955], BLUE),
    text(" : plain", [131.0, 46.955], WHITE),
    text("[team] Name", [54.0, 58.742], BLUE),
    text(" : hello team", [131.0, 58.742], WHITE),
  ];
  same(&flat(&chat.log(width)), &log);
  let base = 28.104_999_999_999_997;
  let field = [
    Drawn::Fill([52.75, 2.0, 37.0, 14.0], BACK, 0.45),
    Drawn::Edge([53.25, 2.5, 36.0, 14.0], EDGE, 0.5),
    Drawn::Text("All".to_owned(), [60.75, 12.5], QUIET, 10.0, 1.0),
    Drawn::Fill([91.75, 2.0, 44.0, 14.0], BACK, 0.88),
    Drawn::Edge([92.25, 2.5, 43.0, 14.0], BLUE, 1.0),
    Drawn::Text("Team".to_owned(), [99.75, 12.5], BLUE, 10.0, 1.0),
    Drawn::Fill([52.75, 16.15, 300.0, 17.7], BACK, 0.88),
    Drawn::Edge([53.25, 16.65, 299.0, 16.7], BLUE, 1.0),
    Drawn::Text(
      "Tab: switch \u{b7} Enter: send \u{b7} Esc: cancel".to_owned(),
      [346.75 - 39.0 * 7.0, base],
      QUIET,
      10.0,
      1.0,
    ),
    text("|", [55.25, base], WHITE),
  ];
  same(&flat(&chat.field(width)), &field);
}

/// A player with no team who opens the field: the channel is All, the tab Team shows at 40
/// percent, and the edge of the field keeps its grey, as the reference draws them.
#[test]
fn the_open_field_of_a_player_with_no_team_fades_the_tab_team() {
  let mut chat = Chat::default();
  chat.hear([heard("Name", None, Channel::All, "hi")]);
  key(&mut chat, &enter());
  same(&flat(&chat.log(width)), &[text("Name : hi", [54.0, 46.955], WHITE)]);
  let field = flat(&chat.field(width));
  let want = [
    Drawn::Fill([52.75, 2.0, 37.0, 14.0], BACK, 0.88),
    Drawn::Edge([53.25, 2.5, 36.0, 14.0], EDGE, 1.0),
    Drawn::Text("All".to_owned(), [60.75, 12.5], WHITE, 10.0, 1.0),
    Drawn::Fill([91.75, 2.0, 44.0, 14.0], BACK, 0.45 * 0.4),
    Drawn::Edge([92.25, 2.5, 43.0, 14.0], EDGE, 0.5 * 0.4),
    Drawn::Text("Team".to_owned(), [99.75, 12.5], QUIET, 10.0, 0.4),
    Drawn::Fill([52.75, 16.15, 300.0, 17.7], BACK, 0.88),
    Drawn::Edge([53.25, 16.65, 299.0, 16.7], EDGE, 1.0),
  ];
  same(&field[..8], &want);
}

/// A word wider than the log breaks before the character that passes it, the white space stays at
/// the end of its row, and a run of spaces inside a row stays whole, as the reference wraps them.
#[test]
fn a_word_wider_than_the_log_breaks_before_the_character_that_passes_it() {
  let mut chat = Chat::default();
  let word = format!("Supercalifragilisticexpialidocious{}", "x".repeat(51));
  chat.hear([heard("Name", None, Channel::All, &format!("{word} tail   end"))]);
  let want = [
    text("Name : ", [54.0, 10.955], WHITE),
    text(&word[..68], [54.0, 22.741_999_999_999_997], WHITE),
    text(&format!("{} tail   end", &word[68..]), [54.0, 34.528_999_999_999_996], WHITE),
  ];
  same(&flat(&chat.log(width)), &want);
}

/// The rows of the log are the whole pitches in its height less its two gutters, and each row
/// ends in the log.
#[test]
fn the_rows_of_the_log_fill_its_height() {
  for (rows, [top, height]) in ROWS.into_iter().zip(LOG_AT) {
    let rows = f64::from(u32::try_from(rows).unwrap_or(0));
    assert!(rows * PITCH <= height - 4.0 && height - 4.0 < (rows + 1.0) * PITCH);
    let bottom = top + SIZE * ASCENT + (rows - 1.0) * PITCH + SIZE * DESCENT;
    assert!(bottom <= top - 2.0 + height);
  }
}

/// The open log shows the newest 13 rows, and the log keeps the last 100 lines, a refusal of the
/// server as a sentence in white.
#[test]
fn the_log_keeps_the_last_lines_and_shows_a_refusal_as_a_sentence() {
  let mut chat = Chat::default();
  chat.hear((0..120).map(|at| heard("Name", None, Channel::All, &at.to_string())));
  chat.hear([Talked::Declined(Declined::NoTeam)]);
  assert_eq!(chat.lines.len(), 100);
  assert_eq!(chat.lines.front(), Some(&heard("Name", None, Channel::All, "21")));
  key(&mut chat, &enter());
  let log = flat(&chat.log(width));
  assert_eq!(log.len(), 13);
  let refusal = "Only a fighter of a team says a line to his team.";
  same(
    &log[..2],
    &[text(refusal, [54.0, 46.955], WHITE), text("Name : 119", [54.0, 58.742], WHITE)],
  );
  assert!(Talked::refused(Declined::EmptyLine) && Talked::refused(Declined::LongTalk));
  assert!(Talked::refused(Declined::TalkControl) && !Talked::refused(Declined::Full));
}

/// A speaker of the red team says a line on All in red, with no [team].
#[test]
fn a_line_of_the_red_team_on_all_shows_the_name_in_red() {
  let mut chat = Chat::default();
  chat.hear([heard("Rouge", Some(Team::Red), Channel::All, "go")]);
  let red = [0xfe, 0x89, 0x89];
  same(
    &flat(&chat.log(width)),
    &[text("Rouge", [54.0, 10.955], red), text(" : go", [89.0, 10.955], WHITE)],
  );
}

/// While the field is closed, Enter opens it unless Shift, Command or Control is held, and the
/// chat takes no other key. While it is open, it takes each key: a character adds to the text,
/// Backspace takes off the last one, a key with Control or Command changes nothing, Escape closes
/// the field with no line, and Enter sends a line that holds a character, or closes the field.
#[test]
fn the_keys_of_the_field() {
  let mut chat = Chat::default();
  for held in [ModifiersState::SHIFT, ModifiersState::SUPER, ModifiersState::CONTROL] {
    assert_eq!(chat.key(&enter(), held), Keyed::Passed);
  }
  assert_eq!(key(&mut chat, &Key::Named(NamedKey::Escape)), Keyed::Passed);
  assert_eq!(key(&mut chat, &Key::Character("a".into())), Keyed::Passed);
  assert!(!chat.open());
  assert_eq!(chat.key(&enter(), ModifiersState::ALT), Keyed::Opened);
  typed(&mut chat, "/kill");
  key(&mut chat, &Key::Named(NamedKey::Space));
  key(&mut chat, &Key::Character("xy".into()));
  assert_eq!(chat.key(&Key::Character("v".into()), ModifiersState::CONTROL), Keyed::Taken);
  assert_eq!(chat.key(&Key::Character("v".into()), ModifiersState::ALT), Keyed::Taken);
  typed(&mut chat, "!x");
  assert_eq!(key(&mut chat, &Key::Named(NamedKey::Backspace)), Keyed::Taken);
  assert_eq!(chat.field.as_deref(), Some("/kill !"));
  let said = Talk { channel: Channel::All, line: "/kill !".to_owned() };
  assert_eq!(key(&mut chat, &enter()), Keyed::Said(said));
  assert!(!chat.open());
  key(&mut chat, &enter());
  typed(&mut chat, "gone");
  assert_eq!(key(&mut chat, &Key::Named(NamedKey::Escape)), Keyed::Taken);
  assert!(!chat.open());
  key(&mut chat, &enter());
  assert_eq!(key(&mut chat, &enter()), Keyed::Taken);
  assert!(!chat.open());
  key(&mut chat, &enter());
  typed(&mut chat, &"x".repeat(ROOM_LINE_MOST + 5));
  assert_eq!(chat.field.as_ref().map(|text| text.chars().count()), Some(ROOM_LINE_MOST));
}

/// Tab switches the channel only while the player has a team, the channel stays from one opening
/// of the field to the next while he has one, and each opening sets it to All while he has none.
#[test]
fn tab_switches_the_channel_only_for_a_player_of_a_team() {
  let mut chat = Chat::default();
  let tab = || Key::Named(NamedKey::Tab);
  let said = |chat: &mut Chat| {
    typed(chat, "x");
    match key(chat, &enter()) {
      Keyed::Said(talk) => talk.channel,
      other => panic!("Enter sent nothing: {other:?}"),
    }
  };
  key(&mut chat, &enter());
  key(&mut chat, &tab());
  assert_eq!(said(&mut chat), Channel::All);
  chat.hold(Some(Team::Red));
  key(&mut chat, &enter());
  key(&mut chat, &tab());
  assert_eq!(said(&mut chat), Channel::Team);
  key(&mut chat, &enter());
  assert_eq!(said(&mut chat), Channel::Team);
  key(&mut chat, &enter());
  chat.hold(None);
  assert_eq!(said(&mut chat), Channel::All);
  key(&mut chat, &enter());
  chat.hold(Some(Team::Red));
  assert_eq!(said(&mut chat), Channel::All);
  key(&mut chat, &enter());
  key(&mut chat, &tab());
  key(&mut chat, &tab());
  assert_eq!(said(&mut chat), Channel::All);
}

/// The caret blinks each 21 steps, and each key shows it again. A text that passes the field is
/// pushed left so that its end and the caret stay in it, and hides the hint.
#[test]
fn the_caret_blinks_and_a_long_text_is_pushed_left() {
  let mut chat = Chat::default();
  key(&mut chat, &enter());
  let caret = |chat: &Chat| {
    flat(&chat.field(width)).iter().any(|one| matches!(one, Drawn::Text(t, ..) if t == "|"))
  };
  let shown: Vec<bool> = (0..43)
    .map(|_| {
      let shown = caret(&chat);
      chat.step();
      shown
    })
    .collect();
  assert_eq!(shown.iter().filter(|shown| **shown).count(), 22);
  assert!(shown[20] && !shown[21] && !shown[41] && shown[42]);
  let field = flat(&chat.field(width));
  let hinted = |field: &[Drawn]| {
    field.iter().any(|one| matches!(one, Drawn::Text(t, ..) if t.starts_with("Tab:")))
  };
  assert!(hinted(&field));
  typed(&mut chat, "x");
  let field = flat(&chat.field(width));
  assert!(!hinted(&field));
  typed(&mut chat, &"x".repeat(49));
  let base = 28.104_999_999_999_997;
  let field = flat(&chat.field(width));
  let shift = 50.0 * 7.0 + 4.0 - 292.0;
  same(
    &field[8..],
    &[
      text(&"x".repeat(50), [54.75 - shift, base], WHITE),
      text("|", [54.75 - shift + 350.0 + 0.5, base], WHITE),
    ],
  );
}

/// The shadow of the log lies one unit away at 45 degrees with a blur of one unit, in pixels.
#[test]
fn the_shadow_of_the_log_follows_the_scale() {
  let (blur, [x, y]) = shadow(2.0);
  assert!((blur - 2.0).abs() < 1e-12);
  assert!((x - 2.0 * std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12 && (y - x).abs() < 1e-12);
}

/// White space starts no row, so a text of white space alone, or an empty text, gives no row.
#[test]
fn white_space_alone_gives_no_row() {
  let parts = [(String::new(), WHITE), (" \t ".to_owned(), BLUE)];
  assert!(wrap(&parts, 100.0, &|_: &str| 7.0).is_empty());
}
