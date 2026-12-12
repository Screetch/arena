use std::collections::BTreeMap;

use arena_sim::moves::{Flagged, Id, Limits, Line as Logged, Mode, Team, TeamPoints};

use super::{BAR_BLUR, GLOW_BLUR, Note, Notes, Place, Pose, Tally};
use crate::font::{Family, Font};
use crate::picture::{Anchor, Line};

/// The advance of a text, as the drawing that the expected values come from measures it: 7 units
/// for each character, whatever its font and its size.
fn width(text: &str, _: Font, _: f64) -> f64 {
  7.0 * f64::from(u16::try_from(text.chars().count()).expect("a text is short"))
}

/// The view of a window of 1440 by 900 points at a density of 2.
const VIEW: [u32; 2] = [2880, 1800];

const ME: Id = Id(4);
const OTHER: Id = Id(5);

fn names() -> BTreeMap<Id, String> {
  BTreeMap::from([(ME, "Hello".to_owned()), (OTHER, "Other".to_owned())])
}

/// The texts of the notes that show, the oldest first.
fn texts(notes: &Notes) -> Vec<&str> {
  notes.shown().iter().map(|note| note.text.as_str()).collect()
}

/// The note that `noted` shows on notes with none.
fn one(make: impl FnOnce(&mut Notes)) -> Note {
  let mut notes = Notes::default();
  make(&mut notes);
  let [note] = notes.shown() else { panic!("one note shows") };
  note.clone()
}

/// The note `note` after `steps` steps.
fn aged(mut note: Note, steps: u32) -> Note {
  note.age = steps;
  note
}

/// Each event of a flag shows the note that it has for a player of the red team, and for a player
/// with no team, as a spectator, in its colour and the colour of its glow.
#[test]
fn each_event_of_a_flag_shows_the_note_of_the_team_of_the_player() {
  let taken = |team, by| Flagged::Taken { team, by };
  let cases = [
    (
      taken(Team::Red, OTHER),
      Some(Team::Red),
      Some(("The enemy has your flag !", [0xff, 0xff, 0x99], [0xcc, 0x99, 0x00])),
    ),
    (
      taken(Team::Blue, ME),
      Some(Team::Red),
      Some(("You have the enemy flag !", [0xb9, 0xff, 0x9e], [0x33, 0x99, 0x00])),
    ),
    (taken(Team::Blue, OTHER), Some(Team::Red), None),
    (
      Flagged::Returned(Team::Blue),
      Some(Team::Red),
      Some(("Flag returned to its place", [0xc6, 0xd1, 0xd2], [0x64, 0xa2, 0xce])),
    ),
    (
      Flagged::Returned(Team::Red),
      None,
      Some(("Flag returned to its place", [0xc6, 0xd1, 0xd2], [0x64, 0xa2, 0xce])),
    ),
    (
      Flagged::Captured(Team::Blue),
      Some(Team::Red),
      Some(("+1 for your team !", [0xff; 3], [0x00, 0xff, 0x00])),
    ),
    (
      Flagged::Captured(Team::Red),
      Some(Team::Red),
      Some(("They stole your flag =(", [0xff, 0x4a, 0x4a], [0x99, 0x33, 0x00])),
    ),
    (Flagged::Captured(Team::Red), None, None),
    (taken(Team::Red, OTHER), None, None),
  ];
  for (flagged, team, look) in cases {
    let mut notes = Notes::default();
    notes.flag(flagged, ME, team);
    let shown: Vec<_> = notes
      .shown()
      .iter()
      .map(|note| (note.text.as_str(), note.colour, note.glow, note.place))
      .collect();
    let want: Vec<_> =
      look.into_iter().map(|(text, colour, glow)| (text, colour, glow, Place::Flag)).collect();
    assert_eq!(shown, want, "{flagged:?} for {team:?}");
  }
}

/// Each line that ends a round shows its note at the place of a win, but the win of a team for a
/// spectator, and no other line shows a note.
#[test]
fn each_end_of_a_round_shows_its_note_and_a_spectator_sees_no_win_of_a_team() {
  let cases = [
    (
      Logged::TeamWon(Team::Blue),
      false,
      Some(("BLUE TEAM WINS", [0x4d, 0x8d, 0xff], [0x00, 0x66, 0xff])),
    ),
    (
      Logged::TeamWon(Team::Red),
      false,
      Some(("RED TEAM WINS", [0xff, 0x40, 0x40], [0xff, 0x00, 0x00])),
    ),
    (Logged::TeamWon(Team::Blue), true, None),
    (Logged::Won(ME), false, Some(("YOU WIN", [0xff, 0xd2, 0x7a], [0xff, 0xcc, 0x00]))),
    (Logged::Won(OTHER), false, Some(("OTHER WINS", [0xe6; 3], [0xcc; 3]))),
    (Logged::Won(OTHER), true, Some(("OTHER WINS", [0xe6; 3], [0xcc; 3]))),
    (Logged::Won(Id(9)), false, Some((" WINS", [0xe6; 3], [0xcc; 3]))),
    (Logged::Ended, true, Some(("ROUND ENDED", [0xcc; 3], [0x99; 3]))),
    (Logged::Killed { by: ME, of: OTHER }, false, None),
    (Logged::ChangedMap(ME), false, None),
  ];
  for (line, watching, look) in cases {
    let mut notes = Notes::default();
    notes.line(line, (ME, watching), &names());
    let shown: Vec<_> = notes
      .shown()
      .iter()
      .map(|note| (note.text.as_str(), note.colour, note.glow, note.place))
      .collect();
    let want: Vec<_> =
      look.into_iter().map(|(text, colour, glow)| (text, colour, glow, Place::Win)).collect();
    assert_eq!(shown, want, "{line:?}, watching {watching}");
  }
}

/// A note takes the place of the note at its place alone, and goes after its step 240.
#[test]
fn a_note_takes_the_place_of_the_note_at_its_place_and_goes_after_240_steps() {
  let mut notes = Notes::default();
  notes.flag(Flagged::Returned(Team::Red), ME, None);
  notes.line(Logged::Ended, (ME, false), &names());
  notes.flag(Flagged::Captured(Team::Blue), ME, Some(Team::Red));
  assert_eq!(texts(&notes), ["ROUND ENDED", "+1 for your team !"]);
  for _ in 0..240 {
    notes.step();
  }
  assert_eq!(texts(&notes), ["ROUND ENDED", "+1 for your team !"]);
  notes.line(Logged::Won(ME), (ME, false), &names());
  notes.step();
  assert_eq!(texts(&notes), ["YOU WIN"]);
}

/// The pose of a note at each step, the place of its middle, its scale and its opacity, and its
/// letters, the size and the advance of its text and the width of its bar, are those that the
/// drawing that the expected values come from gives at the same step on the same view. Its glow
/// blurs 14 pixels for each pixel of a unit, and its bar 6.
#[test]
#[expect(
  clippy::float_cmp,
  reason = "each value is the double that the expected drawing gives, to a millionth"
)]
fn each_note_comes_holds_and_fades_as_the_expected_drawing_draws_it() {
  let taken =
    one(|notes| notes.flag(Flagged::Taken { team: Team::Red, by: OTHER }, ME, Some(Team::Red)));
  let won = one(|notes| notes.line(Logged::Won(ME), (ME, false), &names()));
  let other = one(|notes| notes.line(Logged::Won(OTHER), (ME, false), &names()));
  let cases = [
    (&taken, 0, [1440.0, 361.44], 2.16, 0.0, 52.5),
    (&taken, 1, [1440.0, 370.80576], 2.16, 0.271, 85.6975),
    (&taken, 5, [1440.0, 391.68], 2.16, 0.875, 159.6875),
    (&taken, 10, [1440.0, 396.0], 2.16, 1.0, 175.0),
    (&taken, 40, [1440.0, 396.0], 2.16, 1.0, 175.0),
    (&taken, 100, [1440.0, 396.0], 2.16, 0.49, 175.0),
    (&taken, 240, [1440.0, 396.0], 2.16, 0.0, 175.0),
    (&won, 0, [1440.0, 900.0], 2.916, 0.0, 14.7),
    (&won, 5, [1440.0, 900.0], 2.2545, 0.875, 44.7125),
    (&won, 10, [1440.0, 900.0], 2.16, 1.0, 49.0),
    (&other, 1, [1440.0, 900.0], 2.711_124, 0.271, 34.279),
  ];
  let million = |value: f64| (value * 1e6).round() / 1e6;
  for (note, age, at, scale, opacity, bar) in cases {
    let note = aged(note.clone(), age);
    let letters = note.letters(width);
    let pose = note.pose(VIEW, letters.width);
    let Pose { at: [x, y], .. } = pose;
    let got =
      ([million(x), million(y)], million(pose.scale), million(pose.opacity), million(pose.bar));
    assert_eq!(got, (at, scale, opacity, bar), "{} at {age}", note.text);
  }
  let sizes = [&taken, &won, &other].map(|note| {
    let letters = note.letters(width);
    (letters.size, letters.width, letters.place.edge(), letters.place.bar())
  });
  assert_eq!(
    sizes,
    [
      (22.0, 175.0, 5.0, [19.0, 2.0]),
      (46.0, 49.0, 8.0, [31.0, 3.0]),
      (46.0, 70.0, 8.0, [31.0, 3.0])
    ]
  );
  assert_eq!([GLOW_BLUR, BAR_BLUR].map(|blur| million(blur * 2.16)), [30.24, 12.96]);
}

/// A text wider than 640 units takes the size, to a hundredth, at which it is 640 units wide, as
/// the expected drawing shrinks the note of a winner of a long name.
#[test]
fn a_text_wider_than_640_units_takes_a_smaller_font() {
  let long = BTreeMap::from([(OTHER, "w".repeat(100))]);
  let note = one(|notes| notes.line(Logged::Won(OTHER), (ME, false), &long));
  let letters = note.letters(width);
  assert_eq!((letters.size, letters.width), (40.05, 640.0));
}

/// The text of a note drawn at 2.16 pixels for each unit and shown 1.35 times larger, as a note
/// of a win at its first step, stands on the middle of its pose, on whole pixels.
#[test]
fn the_text_of_a_note_stretches_about_its_middle() {
  let pose = Pose { at: [1440.0, 900.0], scale: 2.916, opacity: 0.0, bar: 14.7 };
  assert_eq!(pose.text(2.16, [100.0, 50.0], [200, 100]), ([1305, 833], [270, 135]));
}

/// The bar of a note of a flag of 175 units at 2.16 pixels for each unit is cut into its left end,
/// the column of its middle and its right end, each with the 20 pixels of the reach of its glow:
/// whole, they stand at their places, and while the bar grows, the ends stand at its ends and the
/// middle stretches between them.
#[test]
fn the_bar_of_a_note_stretches_its_middle_between_its_ends() {
  let note = aged(one(|notes| notes.flag(Flagged::Returned(Team::Red), ME, None)), 10);
  let letters = note.letters(|_: &str, _, _| 175.0);
  let cut = letters.cut(2.16);
  assert_eq!((cut.left, cut.right, cut.rows), ([-209.0, 42.0], [167.0, 42.0], [21.0, 45.0]));
  let whole = note.pose(VIEW, 175.0);
  let pieces = [([1231, 417], [42, 45]), ([1273, 417], [334, 45]), ([1607, 417], [42, 45])];
  assert_eq!(whole.bar(2.16, &cut), pieces);
  let growing = Pose { bar: 52.5, ..whole };
  let pieces = [([1363, 417], [42, 45]), ([1405, 417], [70, 45]), ([1475, 417], [42, 45])];
  assert_eq!(growing.bar(2.16, &cut), pieces);
  let pictures = letters.bar(2.16).map(|picture| picture.size());
  assert_eq!(pictures, [[42, 45], [1, 45], [42, 45]]);
}

/// The line of the score in each mode holds the texts that the expected drawing draws, at the same
/// places, in the same fonts and colours, with a limit of 20 kills, 30 points of the blue team and
/// 10 of the red team, or 4 and 7 captures, and 3 fighters alive in Last Man Standing.
#[test]
fn the_line_of_the_score_shows_the_texts_of_each_mode_as_the_expected_drawing_draws_them() {
  const LIGHT: [u8; 3] = [0xcf, 0xd6, 0xe4];
  const DIM: [u8; 3] = [0xaa, 0xb2, 0xc2];
  const BLUE: [u8; 3] = [0x55, 0x88, 0xff];
  const RED: [u8; 3] = [0xff, 0x55, 0x55];
  let bold = Font { family: Family::Verdana, bold: true };
  let line = |text: &str, x: f64, y: f64, (size, bold): (f64, bool), colour| Line {
    text: text.to_owned(),
    at: [x, y],
    font: Font { family: Family::Verdana, bold },
    size,
    colour,
    anchor: Anchor::Top,
  };
  let (big, small) = ((14.0, true), (11.0, false));
  let points = TeamPoints { blue: 30, red: 10 };
  let limits = Limits { kills: 20, score: 600 };
  let tally = |mode, points| Tally { mode, limits, points, alive: 3 };
  let teams = |blue: &str, red: &str, mode: &str, left: f64| {
    vec![
      line(blue, -12.0 - width(blue, bold, 14.0), 8.0, big, BLUE),
      line("\u{b7}", -3.5, 8.0, big, LIGHT),
      line(red, 12.0, 8.0, big, RED),
      line(mode, left, 26.0, small, DIM),
    ]
  };
  let cases = [
    (
      tally(Mode::DeathMatch, points),
      vec![line("DeathMatch \u{b7} first to 20 kills", -105.0, 8.0, big, LIGHT)],
    ),
    (
      tally(Mode::TeamDeathMatch, points),
      teams("Blue 30", "10 Red", "Team DeathMatch \u{b7} first to 600", -105.0),
    ),
    (
      tally(Mode::TeamDeathMatchNoRespawn, points),
      teams("Blue 30", "10 Red", "Team DeathMatch w/ no respawn \u{b7} rounds won", -147.0),
    ),
    (
      tally(Mode::CaptureTheFlag, TeamPoints { blue: 4, red: 7 }),
      teams("Blue 4", "7 Red", "Capture The Flag \u{b7} captures", -94.5),
    ),
    (
      tally(Mode::LastManStanding, points),
      vec![line("Last Man Standing \u{b7} 3 alive", -94.5, 8.0, big, LIGHT)],
    ),
  ];
  for (tally, lines) in cases {
    assert_eq!(tally.lines(width), lines, "{:?}", tally.mode);
  }
}
