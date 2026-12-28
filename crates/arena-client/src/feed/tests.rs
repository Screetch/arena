//! The rules of the log and of the message of a kill, and their drawing, with the values of check
//! runs of the log as plain numbers, measured with a width of 7 units for each character.

use std::collections::BTreeMap;

use arena_sim::moves::{Id, Level, Line, Team};

use super::{Block, FADE, Feed, HOLD, HURT, MINE, OTHER};
use crate::font::{Family, Font};

/// The fighter of the player.
const ME: Id = Id(1);

/// The fighters of a fight, `0` to `3`, which take the ids from 1, the player first.
fn fighters() -> BTreeMap<Id, String> {
  (0..4).map(|n| (Id(n + 1), n.to_string())).collect()
}

/// A line of the log as a check gives it: the names of its fighters, its verb and its colour.
type Row = (&'static str, &'static str, &'static str, [u8; 3]);

/// The width of `text` in units of a stage, 7 for each character, as a check measures it.
fn width(text: &str, _: Font, _: f64) -> f64 {
  7.0 * f64::from(u8::try_from(text.len()).expect("a short text"))
}

/// The rows of the log of `feed`.
fn rows(feed: &Feed) -> Vec<(String, &'static str, String, [u8; 3])> {
  let row = |line: &super::Logged| {
    (
      line.subject.clone().unwrap_or_default(),
      line.verb,
      line.object.clone().unwrap_or_default(),
      line.colour,
    )
  };
  feed.lines().iter().map(row).collect()
}

/// Plays `steps` steps of a death in which the step `at` logs `line`, and asserts at each step the
/// log and the message of a kill: no line before `at`, and `row` from `at`, with the message of the
/// kill of `said` from `at`, at the age of 1 there.
fn death(steps: u32, at: u32, line: Line, row: Row, said: Option<&str>) {
  let (mut feed, names) = (Feed::default(), fighters());
  for step in 1..=steps {
    if step == at {
      feed.add(line, ME, None, &names);
    }
    feed.step();
    let logged = rows(&feed);
    let shown = feed.said().map(|said| (said.name.as_str(), said.age));
    if step < at {
      assert_eq!((logged, shown), (Vec::new(), None), "step {step}");
      continue;
    }
    let (subject, verb, object, colour) = row;
    let wanted = vec![(subject.to_owned(), verb, object.to_owned(), colour)];
    assert_eq!(logged, wanted, "step {step}");
    assert_eq!(shown, said.map(|name| (name, step - at + 1)), "step {step}");
  }
}

/// The player kills the target 1 at the step 17 of 283: his line shows in his colour, and the
/// message of his kill from the age 1.
#[test]
fn a_kill_by_the_player_logs_his_line_and_says_the_name_of_the_fighter_that_he_killed() {
  let line = Line::Killed { by: ME, of: Id(2) };
  death(283, 17, line, ("0", "killed", "1", MINE), Some("1"));
}

/// The target 1 kills the player at the step 21 of 200, and the target 3 kills him in the air at
/// the step 6 of 155: each line shows in the colour of a death of the player, with no message.
#[test]
fn a_kill_of_the_player_logs_its_line_in_the_colour_of_his_death() {
  death(200, 21, Line::Killed { by: Id(2), of: ME }, ("1", "killed", "0", HURT), None);
  death(155, 6, Line::Killed { by: Id(4), of: ME }, ("3", "killed", "0", HURT), None);
}

/// The player falls out of the world at the step 11 of 180.
#[test]
fn a_fall_of_the_player_out_of_the_world_logs_its_line_in_the_colour_of_his_death() {
  death(180, 11, Line::FellOffMap(ME), ("0", "fell off map", "", HURT), None);
}

/// The fighter of the player wins the round at the step 5 of 50, and then another fighter wins
/// it: each line shows with no message, in yellow for the player and in grey for the other.
#[test]
fn the_end_of_a_round_logs_its_line_in_yellow_for_the_player_and_in_grey_else() {
  death(50, 5, Line::Won(ME), ("0", "won the round", "", MINE), None);
  death(50, 5, Line::Won(Id(3)), ("2", "won the round", "", OTHER), None);
}

/// The fighter of the player changes the map of the room at the step 5 of 50, then its mode, and
/// another fighter does each: each line shows with no message, in yellow for the player and in
/// grey for the other.
#[test]
fn a_change_of_the_map_or_of_the_mode_logs_its_line_in_yellow_for_the_player_and_in_grey_else() {
  death(50, 5, Line::ChangedMap(ME), ("0", "changed the map", "", MINE), None);
  death(50, 5, Line::ChangedMode(ME), ("0", "changed the mode", "", MINE), None);
  death(50, 5, Line::ChangedMap(Id(3)), ("2", "changed the map", "", OTHER), None);
  death(50, 5, Line::ChangedMode(Id(3)), ("2", "changed the mode", "", OTHER), None);
}

/// The log keeps the last 4 lines, each in its colour, with an empty name for a fighter with no
/// name, and a second kill starts the message again with its name.
#[test]
fn the_log_keeps_the_last_4_lines_and_a_new_kill_starts_its_message_again() {
  let (mut feed, names) = (Feed::default(), fighters());
  let lines = [
    Line::Killed { by: ME, of: Id(2) },
    Line::Doomed(ME),
    Line::Doomed(Id(3)),
    Line::FlewTooNearTheSun(Id(9)),
    Line::Killed { by: Id(2), of: Id(3) },
  ];
  for line in lines {
    feed.add(line, ME, None, &names);
    feed.step();
  }
  let wanted = [
    ("0", "may R.I.P", "", HURT),
    ("2", "may R.I.P", "", OTHER),
    ("", "flew too near the sun", "", OTHER),
    ("1", "killed", "2", OTHER),
  ];
  let wanted: Vec<_> =
    wanted.map(|(a, verb, b, colour)| (a.to_owned(), verb, b.to_owned(), colour)).into();
  assert_eq!(rows(&feed), wanted);
  assert_eq!(feed.said().map(|said| (said.name.as_str(), said.age)), Some(("1", 5)));
  feed.add(Line::Killed { by: ME, of: Id(4) }, ME, None, &names);
  assert_eq!(feed.said().map(|said| (said.name.as_str(), said.age)), Some(("3", 0)));
}

/// What a check draws of a log of `lines` of [`LINES`] after `age` steps on a view of `size`
/// pixels: the shadow of the log in pixels, the opacity of the message of a kill, and each text
/// with its left edge, its baseline, its colour and its font, as a canvas names them.
struct Shot {
  lines: usize,
  age: u32,
  size: [u32; 2],
  shadow: [f64; 2],
  alpha: f64,
  texts: &'static [(&'static str, f64, f64, &'static str, &'static str)],
}

/// The lines of the log of a check: a kill by the player, a kill of the player, a fall of the
/// player out of the world, a leave of another fighter through the top of the world, and a kill
/// between two other fighters.
const LINES: [Line; 5] = [
  Line::Killed { by: ME, of: Id(2) },
  Line::Killed { by: Id(3), of: ME },
  Line::FellOffMap(ME),
  Line::FlewTooNearTheSun(Id(4)),
  Line::Killed { by: Id(5), of: Id(6) },
];

const SHOTS: [Shot; 6] = [
  Shot {
    lines: 1,
    age: 0,
    size: [700, 500],
    shadow: [0.707_119_122_420_343_2, 0.707_094_439_737_354_8],
    alpha: 1.0,
    texts: &[
      ("me", 617.95, 59.900_000_000_000_006, "#fbf09d", "bold 10px Arial"),
      (" killed", 631.95, 59.900_000_000_000_006, "#fbf09d", "10px Arial"),
      (" ", 680.95, 59.900_000_000_000_006, "#fbf09d", "10px Arial"),
      ("A", 687.95, 59.900_000_000_000_006, "#fbf09d", "bold 10px Arial"),
      ("You killed ", 308.975, 83.945, "#ffffff", "19px sans-serif"),
      ("A", 385.975, 83.945, "#fbf09d", "bold 19px sans-serif"),
    ],
  },
  Shot {
    lines: 2,
    age: 119,
    size: [1400, 800],
    shadow: [1.131_390_595_872_549_2, 1.131_351_103_579_767_6],
    alpha: 1.0,
    texts: &[
      ("me", 617.95, 50.730_000_000_000_004, "#fbf09d", "bold 10px Arial"),
      (" killed", 631.95, 50.730_000_000_000_004, "#fbf09d", "10px Arial"),
      (" ", 680.95, 50.730_000_000_000_004, "#fbf09d", "10px Arial"),
      ("A", 687.95, 50.730_000_000_000_004, "#fbf09d", "bold 10px Arial"),
      ("B", 617.95, 59.900_000_000_000_006, "#ff8181", "bold 10px Arial"),
      (" killed", 624.95, 59.900_000_000_000_006, "#ff8181", "10px Arial"),
      (" ", 673.95, 59.900_000_000_000_006, "#ff8181", "10px Arial"),
      ("me", 680.95, 59.900_000_000_000_006, "#ff8181", "bold 10px Arial"),
      ("You killed ", 308.975, 83.945, "#ffffff", "19px sans-serif"),
      ("A", 385.975, 83.945, "#fbf09d", "bold 19px sans-serif"),
    ],
  },
  Shot {
    lines: 3,
    age: 120,
    size: [1920, 1080],
    shadow: [1.527_377_304_427_941_5, 1.527_323_989_832_686_5],
    alpha: 1.0,
    texts: &[
      ("me", 617.95, 41.56, "#fbf09d", "bold 10px Arial"),
      (" killed", 631.95, 41.56, "#fbf09d", "10px Arial"),
      (" ", 680.95, 41.56, "#fbf09d", "10px Arial"),
      ("A", 687.95, 41.56, "#fbf09d", "bold 10px Arial"),
      ("B", 617.95, 50.730_000_000_000_004, "#ff8181", "bold 10px Arial"),
      (" killed", 624.95, 50.730_000_000_000_004, "#ff8181", "10px Arial"),
      (" ", 673.95, 50.730_000_000_000_004, "#ff8181", "10px Arial"),
      ("me", 680.95, 50.730_000_000_000_004, "#ff8181", "bold 10px Arial"),
      ("me", 589.95, 59.900_000_000_000_006, "#ff8181", "bold 10px Arial"),
      (" fell off map", 603.95, 59.900_000_000_000_006, "#ff8181", "10px Arial"),
      ("You killed ", 308.975, 83.945, "#ffffff", "19px sans-serif"),
      ("A", 385.975, 83.945, "#fbf09d", "bold 19px sans-serif"),
    ],
  },
  Shot {
    lines: 4,
    age: 200,
    size: [800, 1400],
    shadow: [0.808_136_139_908_963_7, 0.808_107_931_128_405_4],
    alpha: 0.25,
    texts: &[
      ("me", 617.95, 32.39, "#fbf09d", "bold 10px Arial"),
      (" killed", 631.95, 32.39, "#fbf09d", "10px Arial"),
      (" ", 680.95, 32.39, "#fbf09d", "10px Arial"),
      ("A", 687.95, 32.39, "#fbf09d", "bold 10px Arial"),
      ("B", 617.95, 41.56, "#ff8181", "bold 10px Arial"),
      (" killed", 624.95, 41.56, "#ff8181", "10px Arial"),
      (" ", 673.95, 41.56, "#ff8181", "10px Arial"),
      ("me", 680.95, 41.56, "#ff8181", "bold 10px Arial"),
      ("me", 589.95, 50.730_000_000_000_004, "#ff8181", "bold 10px Arial"),
      (" fell off map", 603.95, 50.730_000_000_000_004, "#ff8181", "10px Arial"),
      ("C", 533.95, 59.900_000_000_000_006, "#cccccc", "bold 10px Arial"),
      (" flew too near the sun", 540.95, 59.900_000_000_000_006, "#cccccc", "10px Arial"),
      ("You killed ", 308.975, 83.945, "#ffffff", "19px sans-serif"),
      ("A", 385.975, 83.945, "#fbf09d", "bold 19px sans-serif"),
    ],
  },
  Shot {
    lines: 5,
    age: 279,
    size: [2560, 1080],
    shadow: [1.527_377_304_427_941_5, 1.527_323_989_832_686_5],
    alpha: 0.000_039_062_499_999_853_45,
    texts: &[
      ("B", 617.95, 32.39, "#ff8181", "bold 10px Arial"),
      (" killed", 624.95, 32.39, "#ff8181", "10px Arial"),
      (" ", 673.95, 32.39, "#ff8181", "10px Arial"),
      ("me", 680.95, 32.39, "#ff8181", "bold 10px Arial"),
      ("me", 589.95, 41.56, "#ff8181", "bold 10px Arial"),
      (" fell off map", 603.95, 41.56, "#ff8181", "10px Arial"),
      ("C", 533.95, 50.730_000_000_000_004, "#cccccc", "bold 10px Arial"),
      (" flew too near the sun", 540.95, 50.730_000_000_000_004, "#cccccc", "10px Arial"),
      ("D", 624.95, 59.900_000_000_000_006, "#cccccc", "bold 10px Arial"),
      (" killed", 631.95, 59.900_000_000_000_006, "#cccccc", "10px Arial"),
      (" ", 680.95, 59.900_000_000_000_006, "#cccccc", "10px Arial"),
      ("E", 687.95, 59.900_000_000_000_006, "#cccccc", "bold 10px Arial"),
      ("You killed ", 308.975, 83.945, "#ffffff", "19px sans-serif"),
      ("A", 385.975, 83.945, "#fbf09d", "bold 19px sans-serif"),
    ],
  },
  Shot {
    lines: 5,
    age: 280,
    size: [700, 500],
    shadow: [0.707_119_122_420_343_2, 0.707_094_439_737_354_8],
    alpha: 0.0,
    texts: &[
      ("B", 617.95, 32.39, "#ff8181", "bold 10px Arial"),
      (" killed", 624.95, 32.39, "#ff8181", "10px Arial"),
      (" ", 673.95, 32.39, "#ff8181", "10px Arial"),
      ("me", 680.95, 32.39, "#ff8181", "bold 10px Arial"),
      ("me", 589.95, 41.56, "#ff8181", "bold 10px Arial"),
      (" fell off map", 603.95, 41.56, "#ff8181", "10px Arial"),
      ("C", 533.95, 50.730_000_000_000_004, "#cccccc", "bold 10px Arial"),
      (" flew too near the sun", 540.95, 50.730_000_000_000_004, "#cccccc", "10px Arial"),
      ("D", 624.95, 59.900_000_000_000_006, "#cccccc", "bold 10px Arial"),
      (" killed", 631.95, 59.900_000_000_000_006, "#cccccc", "10px Arial"),
      (" ", 680.95, 59.900_000_000_000_006, "#cccccc", "10px Arial"),
      ("E", 687.95, 59.900_000_000_000_006, "#cccccc", "bold 10px Arial"),
    ],
  },
];

/// The texts of `block` as a canvas names them: each with its left edge, its baseline, its colour
/// and its font.
fn texts(block: &Block) -> Vec<(String, f64, f64, String, String)> {
  let piece = |piece: &super::Piece| {
    let Font { family, bold } = piece.font;
    let names =
      [(Family::Arial, "Arial"), (Family::SansSerif, "sans-serif"), (Family::Verdana, "Verdana")];
    let family = names.iter().find(|(named, _)| *named == family).map_or("", |&(_, name)| name);
    let [red, green, blue] = piece.colour;
    let font = format!("{}{}px {family}", if bold { "bold " } else { "" }, piece.size);
    let [x, y] = piece.at;
    (piece.text.clone(), x, y, format!("#{red:02x}{green:02x}{blue:02x}"), font)
  };
  block.pieces.iter().map(piece).collect()
}

/// Each shot of a check gives the same texts at the same places, in the same fonts and colours,
/// with the same shadow and the same opacity, on stages at the top right of the view and at its
/// top, in its middle, at the least of its two stretches.
#[test]
#[expect(clippy::float_cmp, reason = "the log places each text as the check does, bit for bit")]
fn the_log_and_the_message_of_a_kill_draw_the_texts_of_each_shot_of_a_check() {
  let names: BTreeMap<Id, String> = ["me", "A", "B", "C", "D", "E"]
    .into_iter()
    .zip(1..)
    .map(|(name, id)| (Id(id), name.to_owned()))
    .collect();
  for shot in &SHOTS {
    let mut feed = Feed::default();
    for line in &LINES[..shot.lines] {
      feed.add(*line, ME, None, &names);
    }
    for _ in 0..shot.age {
      feed.step();
    }
    let at = format!("{} lines at the age {} on {:?}", shot.lines, shot.age, shot.size);
    let (log, message) = (feed.log(shot.size, width), feed.message(shot.size, width));
    let mut drawn = texts(&log);
    drawn.extend(message.iter().flat_map(texts));
    let wanted: Vec<_> = shot
      .texts
      .iter()
      .map(|&(text, x, y, colour, font)| {
        (text.to_owned(), x, y, colour.to_owned(), font.to_owned())
      })
      .collect();
    assert_eq!(drawn, wanted, "{at}");
    assert_eq!(feed.opacity(), shot.alpha, "{at}");
    let [width, height] = shot.size.map(f64::from);
    let scale = (width / 700.0).min(height / 500.0);
    let left = width - 700.0 * scale;
    let shadow = log.shadow.expect("the log casts a shadow");
    let near = |got: [f64; 2], want: [f64; 2]| {
      got.iter().zip(want).all(|(got, want)| (got - want).abs() < 1e-12)
    };
    assert!(near(shadow, shot.shadow), "{at}: {shadow:?}");
    assert_eq!((log.origin, log.scale), ([left, 0.0], scale), "{at}");
    if let Some(message) = message {
      assert_eq!(
        (message.origin, message.scale, message.shadow),
        ([left / 2.0, 0.0], scale, None),
        "{at}"
      );
    }
  }
}

/// A round that the team of the player wins logs `Blue team won the round` or `Red team won the
/// round` in yellow, a round that the other team wins, or a win of a team while the player has no
/// team, in grey, and a round that ends with no winner logs `The round ended` in grey, each with
/// no message.
#[test]
fn a_round_won_by_a_team_logs_its_line_in_yellow_for_its_players_and_in_grey_else() {
  let names = fighters();
  let logged = |line: Line, team: Option<Team>| {
    let mut feed = Feed::default();
    feed.add(line, ME, team, &names);
    let logged = feed.lines().iter().next().cloned().expect("the log holds the line");
    (logged.subject, logged.verb, logged.object, logged.colour, feed.said().is_some())
  };
  let (blue, red) = (Some(Team::Blue), Some(Team::Red));
  let team = |name: &str, colour| (Some(name.to_owned()), "won the round", None, colour, false);
  assert_eq!(logged(Line::TeamWon(Team::Blue), blue), team("Blue team", MINE));
  assert_eq!(logged(Line::TeamWon(Team::Red), red), team("Red team", MINE));
  assert_eq!(logged(Line::TeamWon(Team::Red), blue), team("Red team", OTHER));
  assert_eq!(logged(Line::TeamWon(Team::Blue), None), team("Blue team", OTHER));
  let ended = (None, "The round ended", None, OTHER, false);
  assert_eq!(logged(Line::Ended, blue), ended);
  assert_eq!(logged(Line::Ended, None), ended);
}

/// The log draws the name of the team that won in bold and the rest of its line in the regular
/// face, and the line of an end with no winner whole in the regular face, each aligned right, with
/// a width of 7 units for each character.
#[test]
fn the_log_draws_the_name_of_a_team_in_bold_and_an_end_with_no_winner_in_the_regular_face() {
  let mut feed = Feed::default();
  feed.add(Line::TeamWon(Team::Blue), ME, Some(Team::Blue), &fighters());
  feed.add(Line::Ended, ME, Some(Team::Blue), &fighters());
  let drawn = texts(&feed.log([700, 500], width));
  let wanted = [
    ("Blue team", 533.95, 50.730_000_000_000_004, "#fbf09d", "bold 10px Arial"),
    (" won the round", 596.95, 50.730_000_000_000_004, "#fbf09d", "10px Arial"),
    ("The round ended", 589.95, 59.900_000_000_000_006, "#cccccc", "10px Arial"),
  ];
  let wanted: Vec<_> = wanted
    .iter()
    .map(|&(text, x, y, colour, font)| (text.to_owned(), x, y, colour.to_owned(), font.to_owned()))
    .collect();
  assert_eq!(drawn, wanted);
}

/// The message of `feed` on a view of 700 by 500 pixels: each text, its colour and whether it is
/// bold.
fn message(feed: &Feed) -> Vec<(String, [u8; 3], bool)> {
  let block = feed.message([700, 500], width);
  let pieces = block.map(|block| block.pieces).unwrap_or_default();
  pieces.into_iter().map(|piece| (piece.text, piece.colour, piece.font.bold)).collect()
}

/// The texts of a phrase, in red and not bold.
fn red(text: &str) -> Vec<(String, [u8; 3], bool)> {
  vec![(text.to_owned(), [0xff, 0x00, 0x00], false)]
}

/// Each level from 2 to 7 of a kill by another fighter shows the name of its killer and its
/// phrase as one red text, not bold, in the sans-serif font at 19 units, centred where the
/// message of a kill stands, with no shadow.
#[test]
fn each_level_from_2_to_7_shows_the_name_of_its_killer_and_its_phrase_in_red() {
  let levels = [
    (Level::Awesome, "2 is awesome", 308.975),
    (Level::Kicking, "2 is kicking your asses", 270.475),
    (Level::Insane, "2 is insanely awesome", 277.475),
    (Level::Owning, "2 is owning you all", 284.475),
    (Level::Ripping, "2 is ripping you all apart", 259.975),
    (Level::Devil, "2 is a freaking devil", 277.475),
  ];
  for (level, text, left) in levels {
    let mut feed = Feed::default();
    feed.add(Line::Killed { by: Id(3), of: Id(2) }, ME, None, &fighters());
    feed.streak(Id(3), level, &fighters());
    assert_eq!(message(&feed), red(text), "{level:?}");
    let block = feed.message([700, 500], width).expect("a phrase");
    let piece = &block.pieces[0];
    let font = Font { family: Family::SansSerif, bold: false };
    assert_eq!((piece.at, piece.font, piece.size), ([left, 83.945], font, 19.0), "{level:?}");
    assert_eq!((block.origin, block.scale, block.shadow), ([0.0; 2], 1.0, None), "{level:?}");
    assert_eq!(feed.said().map(|said| said.age), Some(0), "{level:?}");
  }
}

/// The first kill of a round has no phrase, and a kill with no level shows nothing: the message
/// of a kill by the player stays, and a kill by another fighter shows no message.
#[test]
fn the_first_kill_and_a_kill_with_no_level_show_no_phrase() {
  let mut feed = Feed::default();
  feed.add(Line::Killed { by: ME, of: Id(2) }, ME, None, &fighters());
  feed.streak(ME, Level::First, &fighters());
  let you = vec![("You killed ".to_owned(), [0xff; 3], false), ("1".to_owned(), MINE, true)];
  assert_eq!(message(&feed), you);
  let mut feed = Feed::default();
  feed.add(Line::Killed { by: Id(3), of: Id(2) }, ME, None, &fighters());
  feed.streak(Id(3), Level::First, &fighters());
  assert_eq!((message(&feed), feed.said()), (Vec::new(), None));
}

/// A kill of the player and its phrase at one step show the phrase, a later kill of the player
/// shows `You killed` again, and a later phrase takes the place of the phrase before it, each
/// from the age 0. A killer with no name shows an empty name.
#[test]
fn a_phrase_takes_the_place_of_the_message_before_it_and_a_later_kill_takes_its_place() {
  let (mut feed, names) = (Feed::default(), fighters());
  feed.add(Line::Killed { by: ME, of: Id(2) }, ME, None, &names);
  feed.streak(ME, Level::Awesome, &names);
  assert_eq!(message(&feed), red("0 is awesome"));
  feed.step();
  feed.add(Line::Killed { by: ME, of: Id(3) }, ME, None, &names);
  let you = vec![("You killed ".to_owned(), [0xff; 3], false), ("2".to_owned(), MINE, true)];
  assert_eq!((message(&feed), feed.said().map(|said| said.age)), (you, Some(0)));
  feed.step();
  feed.streak(Id(4), Level::Kicking, &names);
  feed.step();
  feed.streak(Id(9), Level::Devil, &names);
  assert_eq!(message(&feed), red(" is a freaking devil"));
  assert_eq!(feed.said().map(|said| said.age), Some(0));
}

/// A phrase holds 120 steps at the opacity 1, then fades over 160 steps at the opacity
/// `1 - t (2 - t)`, and goes at the step 280.
#[test]
fn a_phrase_holds_then_fades_as_the_message_of_a_kill() {
  let mut feed = Feed::default();
  feed.streak(Id(2), Level::Owning, &fighters());
  let mut seen = Vec::new();
  for age in 1..=HOLD + FADE {
    feed.step();
    seen.push((age, feed.opacity(), message(&feed).len()));
  }
  assert_eq!(seen[118], (119, 1.0, 1));
  assert_eq!(seen[119], (120, 1.0, 1));
  assert_eq!(seen[159], (160, 0.5625, 1));
  assert_eq!(seen[278], (279, 1.0 - (159.0 / 160.0) * (2.0 - 159.0 / 160.0), 1));
  assert_eq!(seen[279], (280, 0.0, 0));
}
