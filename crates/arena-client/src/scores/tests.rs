use std::collections::BTreeMap;

use arena_protocol::{Member, Settings};
use arena_sim::map::FIRST;
use arena_sim::moves::{Change, Id, Intents, Mode, Seeded, Team, TeamPoints, World};

use super::{Board, Row, Shown, board_at, button, button_at, over};
use crate::font::{Family, Font};
use crate::picture::{Anchor, Line, Mark, outline};
use crate::stage::Part;

/// The advance of a text, as the drawing that the expected values come from measures it: 7 units
/// for each character.
fn width(text: &str, _: Font, _: f64) -> f64 {
  7.0 * f64::from(u16::try_from(text.chars().count()).expect("a line is short"))
}

const WHITE: [u8; 3] = [0xff; 3];
const BLACK: [u8; 3] = [0x00; 3];
const SOFT: [u8; 3] = [0x99; 3];
const HEAD: [u8; 3] = [0x62; 3];
const GREY: [u8; 3] = [0x66; 3];
const MINE: [u8; 3] = [0xca, 0x79, 0x02];
const RANKED: [u8; 3] = [0xbb; 3];
const DEAD: [u8; 3] = [0x9a; 3];
const TIME: [u8; 3] = [0x54; 3];
const PAUSED: [u8; 3] = [0x8a; 3];
const COUNTDOWN: [u8; 3] = [0xff, 0xd2, 0x7a];

/// A player of a room: his name, and the kills, the deaths, the points in tenths, the role of his
/// fighter, from 1 to 3, or 0 when he has none, whether it is down, and its team.
#[derive(Clone, Copy)]
struct Player {
  name: &'static str,
  kills: u32,
  deaths: u32,
  points: i64,
  role: u8,
  down: bool,
  team: Option<Team>,
}

/// The player `name` whose fighter of the role 1 holds `kills`, `deaths` and `points` tenths of a
/// point, stands, and plays in no team.
const fn player(name: &'static str, kills: u32, deaths: u32, points: i64) -> Player {
  Player { name, kills, deaths, points, role: 1, down: false, team: None }
}

/// The world of `players` in their order, each with the id of his place from 1, which plays
/// [`Mode::TeamDeathMatch`] when a player plays in a team, else [`Mode::DeathMatch`].
fn world(players: &[Player]) -> World<Seeded> {
  let mut world = World::new(FIRST, Seeded::new(1));
  for (player, id) in players.iter().zip(1..) {
    let asking = Intents {
      keys: [false; 5],
      aim: [0.0; 2],
      button: false,
      slot: 1,
      role: player.role,
      team: None,
    };
    assert!(world.add(Id(id)) && world.intend(Id(id), asking));
  }
  world.frame();
  if players.iter().any(|player| player.team.is_some()) {
    world.play(Mode::TeamDeathMatch);
  }
  world
}

/// The board of the room `room` at `step`, whose roster holds `players` in their order, each with
/// the id of his place from 1, the player `me` among them, in the world of [`world`].
fn board(players: &[Player], me: u32, step: u64, room: &str) -> Board {
  Board { step, ..board_of(&world(players), players, me, room) }
}

/// The board of the room `room` that plays `world`, whose roster holds `players` in their order,
/// each with the id of his place from 1, the player `me` among them, with what each holds.
fn board_of(world: &World<Seeded>, players: &[Player], me: u32, room: &str) -> Board {
  let roster: Vec<Member> = players
    .iter()
    .zip(1..)
    .map(|(player, id)| Member { id: Id(id), name: player.name.to_owned() })
    .collect();
  let (mut fighters, mut spectators) = (world.fighters().clone(), world.spectators().clone());
  for (player, id) in players.iter().zip(1..) {
    if let Some(fighter) = fighters.get_mut(&Id(id)) {
      (fighter.kills, fighter.deaths, fighter.points) =
        (player.kills, player.deaths, player.points);
      fighter.down_time = u32::from(player.down) * 2;
      fighter.team = player.team;
    }
    if let Some(spectator) = spectators.get_mut(&Id(id)) {
      (spectator.kills, spectator.deaths, spectator.points) =
        (player.kills, player.deaths, player.points);
    }
  }
  let names: BTreeMap<Id, String> =
    roster.iter().map(|member| (member.id, member.name.clone())).collect();
  let settings = Settings { mode: world.state().mode(), ..Settings::new(room.to_owned()) };
  let shown =
    Shown { fighters: &fighters, spectators: &spectators, flags: world.flags(), names: &names };
  Board::new(&settings, world.state(), (Id(me), &roster), &shown)
}

/// The parts of `board` on a window of 2880 by 1800 pixels.
fn drawn(board: &Board) -> Vec<Part> {
  board.parts([2880, 1800], width)
}

/// The text `words` alone in Verdana of `size` units in `colour`, from its left edge `left` on
/// its baseline `y`.
fn text(words: &str, left: f64, y: f64, size: f64, colour: [u8; 3]) -> Part {
  let font = Family::Verdana.into();
  let line =
    Line { text: words.to_owned(), at: [left, y], font, size, colour, anchor: Anchor::Baseline };
  Part {
    rect: [left, y - size, width(words, font, size), 1.25 * size],
    marks: vec![Mark::Text(line)],
  }
}

/// The rectangle `rect` with round corners of `radius`, filled with a colour at an opacity, and
/// its edge stroked with a colour at an opacity in a width of units.
fn round(
  rect: [f64; 4],
  radius: f64,
  (fill, opacity): ([u8; 3], f64),
  (edge, seen, wide): ([u8; 3], f64, f64),
) -> Part {
  let faded = |opacity: f64, mark: Mark| {
    if opacity < 1.0 { Mark::Faded { opacity, marks: vec![mark] } } else { mark }
  };
  let [x, y, w, h] = rect;
  let marks = vec![
    faded(opacity, Mark::Round { rect, radius, colour: fill }),
    faded(seen, Mark::Stroke { segments: outline(rect, radius), width: wide, colour: edge }),
  ];
  Part { rect: [x - wide / 2.0, y - wide / 2.0, w + wide, h + wide], marks }
}

/// The parts of the board that do not change with its rows, from its back to its headings, at the
/// time `time` of four characters, for the room "Quiet Harbor".
fn head(time: &str) -> Vec<Part> {
  vec![
    round([4.15, 5.0, 636.8, 491.95], 3.0, (BLACK, 0.8), (BLACK, 1.0, 2.0)),
    text("Scores", 18.0, 46.0, 24.0, WHITE),
    text("DeathMatch \u{b7} Grey map", 18.0, 70.0, 13.0, SOFT),
    text("Time", 291.474_999_999_999_97, 46.0, 12.0, TIME),
    text(time, 325.474_999_999_999_97, 46.0, 16.0, SOFT),
    text("Quiet Harbor", 538.4, 46.0, 13.0, SOFT),
    text("#", 29.4, 94.4, 12.0, HEAD),
    text("Name", 46.4, 94.4, 12.0, HEAD),
    text("Class", 342.9, 94.4, 12.0, HEAD),
    text("Kills", 455.25, 94.4, 12.0, HEAD),
    text("Deaths", 501.95, 94.4, 12.0, HEAD),
    text("Score", 584.75, 94.4, 12.0, HEAD),
  ]
}

/// The parts of a row whose top lies at `top`, orange when it is the row of the player: its back,
/// then the rank in its colour, and the name, the class, the kills, the deaths and the score in
/// their ink, each text with its left edge.
fn row(
  top: f64,
  me: bool,
  texts: [(&str, f64); 6],
  (ranked, ink): ([u8; 3], [u8; 3]),
) -> Vec<Part> {
  let back = if me { MINE } else { GREY };
  let mut parts = vec![round([12.4, top, 620.15, 23.0], 2.0, (back, 0.5), (BLACK, 0.5, 1.0))];
  let sizes = [13.0, 16.0, 15.0, 15.0, 15.0, 15.0];
  let colours = [ranked, ink, ink, ink, ink, ink];
  for (((words, left), size), colour) in texts.into_iter().zip(sizes).zip(colours) {
    parts.push(text(words, left, top + 17.0, size, colour));
  }
  parts
}

/// The parts of a board that come after its veil.
fn shown(board: &Board) -> Vec<Part> {
  drawn(board).split_off(1)
}

/// A board of one player draws the marks of the reference: its back, its texts and the orange row
/// of the player, his points in tenths as a whole score.
#[test]
fn the_board_of_one_player_draws_the_marks_of_the_reference() {
  let one = board(&[player("Player", 2, 1, 370)], 1, 280, "Quiet Harbor");
  let mut wanted = head("0:07");
  let texts =
    [("1", 29.4), ("Player", 46.4), ("Ninja", 342.9), ("2", 478.4), ("1", 517.9), ("37", 608.4)];
  wanted.extend(row(100.0, true, texts, (WHITE, WHITE)));
  assert_eq!(shown(&one), wanted);
}

/// The rows follow the kills, the most first, and keep the order of the roster for the same kills:
/// the class of each role, the grey rank of another player and a score under 0.
#[test]
fn the_rows_follow_the_kills_and_the_order_of_the_roster_for_a_tie() {
  let players = [
    Player { role: 2, ..player("Ann", 3, 2, 120) },
    Player { role: 3, ..player("Bob", 5, 0, 500) },
    player("Cid", 3, 4, -40),
  ];
  let mut wanted = head("0:00");
  let bob =
    [("1", 29.4), ("Bob", 46.4), ("Mage", 342.9), ("5", 478.4), ("0", 517.9), ("50", 608.4)];
  wanted.extend(row(100.0, false, bob, (RANKED, WHITE)));
  let ann =
    [("2", 29.4), ("Ann", 46.4), ("Warrior", 342.9), ("3", 478.4), ("2", 517.9), ("12", 608.4)];
  wanted.extend(row(125.0, false, ann, (RANKED, WHITE)));
  let cid =
    [("3", 29.4), ("Cid", 46.4), ("Ninja", 342.9), ("3", 478.4), ("4", 517.9), ("-4", 608.4)];
  wanted.extend(row(150.0, true, cid, (WHITE, WHITE)));
  assert_eq!(shown(&board(&players, 3, 0, "Quiet Harbor")), wanted);
}

/// The texts of a fighter that is down are grey, and its name ends with " *dead*". A player with
/// no fighter shows as a spectator with nothing counted.
#[test]
fn a_fighter_that_is_down_shows_grey_and_a_player_with_no_fighter_as_a_spectator() {
  let players = [
    player("Ann", 1, 0, 90),
    Player { role: 2, down: true, ..player("Bob", 0, 1, -50) },
    Player { role: 0, ..player("Cid", 0, 0, 0) },
  ];
  let ann =
    [("1", 29.4), ("Ann", 46.4), ("Ninja", 342.9), ("1", 478.4), ("0", 517.9), ("9", 615.4)];
  let mut wanted = row(100.0, true, ann, (WHITE, WHITE));
  let bob = [
    ("2", 29.4),
    ("Bob *dead*", 46.4),
    ("Warrior", 342.9),
    ("0", 478.4),
    ("1", 517.9),
    ("-5", 608.4),
  ];
  wanted.extend(row(125.0, false, bob, (RANKED, DEAD)));
  let cid =
    [("3", 29.4), ("Cid", 46.4), ("Spectator", 342.9), ("0", 478.4), ("0", 517.9), ("0", 615.4)];
  wanted.extend(row(150.0, false, cid, (RANKED, WHITE)));
  assert_eq!(shown(&board(&players, 1, 0, "Quiet Harbor")).split_off(12), wanted);
}

/// The spectators come after each fighter, also a fighter with fewer kills, the most kills first,
/// each with Spectator and the kills, the deaths and the score that he holds in the round.
#[test]
fn the_spectators_come_last_with_what_they_hold_in_the_round() {
  let players = [
    Player { role: 0, ..player("Ann", 4, 2, 30) },
    player("Bob", 1, 0, 10),
    Player { role: 0, ..player("Cid", 6, 1, 0) },
    player("Dan", 0, 1, -50),
  ];
  let bob =
    [("1", 29.4), ("Bob", 46.4), ("Ninja", 342.9), ("1", 478.4), ("0", 517.9), ("1", 615.4)];
  let mut wanted = row(100.0, true, bob, (WHITE, WHITE));
  let dan =
    [("2", 29.4), ("Dan", 46.4), ("Ninja", 342.9), ("0", 478.4), ("1", 517.9), ("-5", 608.4)];
  wanted.extend(row(125.0, false, dan, (RANKED, WHITE)));
  let cid =
    [("3", 29.4), ("Cid", 46.4), ("Spectator", 342.9), ("6", 478.4), ("1", 517.9), ("0", 615.4)];
  wanted.extend(row(150.0, false, cid, (RANKED, WHITE)));
  let ann =
    [("4", 29.4), ("Ann", 46.4), ("Spectator", 342.9), ("4", 478.4), ("2", 517.9), ("3", 615.4)];
  wanted.extend(row(175.0, false, ann, (RANKED, WHITE)));
  assert_eq!(shown(&board(&players, 2, 0, "Quiet Harbor")).split_off(12), wanted);
}

/// In [`Mode::DeathMatch`] and in [`Mode::LastManStanding`], the head draws the marks of the
/// reference: while a round plays, "Scores" and the time after its label, the two together at the
/// middle of the rows on the line of the title, and the name of the room at the right edge of the
/// scores on that line; during the pause at the end of a round, which a change of the map starts
/// with 20 seconds, "Round ended", and the words "Next round in" in grey, 6 units before the
/// seconds left in yellow, in place of the time, at 20 seconds and at 1.
#[test]
fn the_head_centres_the_time_or_the_seconds_left_of_the_pause_on_the_line_of_the_title() {
  let players = [player("Player", 0, 0, 0)];
  let room = text("Quiet Harbor", 538.4, 46.0, 13.0, SOFT);
  let modes = [
    (Mode::DeathMatch, "DeathMatch \u{b7} Grey map"),
    (Mode::LastManStanding, "Last Man Standing \u{b7} Grey map"),
  ];
  for (mode, heading) in modes {
    let mut paused = world(&players);
    paused.play(mode);
    let heading = text(heading, 18.0, 70.0, 13.0, SOFT);
    let wanted = [
      text("Scores", 18.0, 46.0, 24.0, WHITE),
      heading.clone(),
      text("Time", 291.474_999_999_999_97, 46.0, 12.0, TIME),
      text("0:00", 325.474_999_999_999_97, 46.0, 16.0, SOFT),
      room.clone(),
    ];
    assert_eq!(shown(&board_of(&paused, &players, 1, "Quiet Harbor"))[1..6], wanted);
    paused.change(Id(1), Change::Map(FIRST));
    let one = board_of(&paused, &players, 1, "Quiet Harbor");
    assert_eq!(one.pause, 20);
    let wanted = [
      text("Round ended", 18.0, 46.0, 24.0, WHITE),
      heading,
      text("Next round in", 259.974_999_999_999_97, 46.0, 12.0, PAUSED),
      text("20 s", 356.974_999_999_999_97, 46.0, 16.0, COUNTDOWN),
      room.clone(),
    ];
    assert_eq!(shown(&one)[1..6], wanted);
    let last = [
      text("Next round in", 263.474_999_999_999_97, 46.0, 12.0, PAUSED),
      text("1 s", 360.474_999_999_999_97, 46.0, 16.0, COUNTDOWN),
    ];
    assert_eq!(shown(&Board { pause: 1, ..one })[3..5], last);
  }
}

/// The time counts the steps of the world in whole seconds, in minutes and seconds, and the head
/// centres it with its label at the middle of the rows, so that a longer time starts further left.
#[test]
fn the_time_shows_minutes_and_seconds_at_the_middle_of_the_rows() {
  let one = [player("Player", 0, 0, 0)];
  let times = [
    (0, "0:00", [291.474_999_999_999_97, 325.474_999_999_999_97]),
    (2399, "0:59", [291.474_999_999_999_97, 325.474_999_999_999_97]),
    (2600, "1:05", [291.474_999_999_999_97, 325.474_999_999_999_97]),
    (146_400, "61:00", [287.974_999_999_999_97, 321.974_999_999_999_97]),
  ];
  for (step, time, [label, value]) in times {
    let wanted = [text("Time", label, 46.0, 12.0, TIME), text(time, value, 46.0, 16.0, SOFT)];
    assert_eq!(shown(&board(&one, 1, step, "Quiet Harbor"))[3..5], wanted);
  }
}

/// A name or a room too long for its place ends with "…", as long as it fits with it.
#[test]
fn a_long_name_and_a_long_room_end_with_an_ellipsis() {
  let long = "Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz";
  let room = "A room whose name runs past three hundred units";
  let parts = shown(&board(&[player(long, 0, 0, 0)], 1, 0, room));
  assert_eq!(
    [&parts[5], &parts[14]],
    [
      &text("A room whose name runs past three hundred\u{2026}", 328.4, 46.0, 13.0, SOFT),
      &text("Abcdefghijklmnopqrstuvwxyzabcdefghijklmn\u{2026}", 46.4, 117.0, 16.0, WHITE),
    ]
  );
}

/// The head that stands aside, the form that a board of a mode of teams takes, ends the time at
/// the right edge of the scores on the line of the mode, with its label 6 units before it, or the
/// seconds left of the pause with their words, and keeps the mode and the map at 13 units while
/// they fit the width free, else shrinks them to the size that fits, rounded down to a half unit,
/// and to 9 units at least.
#[test]
fn the_head_aside_ends_the_time_on_the_line_of_the_mode_and_shrinks_the_mode_to_fit() {
  let quiet = board(&[player("Player", 0, 0, 0)], 1, 280, "Quiet Harbor");
  let aside = |heading: &str, pause: u32, free: f64| {
    Board { heading: heading.to_owned(), pause, ..quiet.clone() }.head(Some(free), &width)
  };
  let room = text("Quiet Harbor", 538.4, 46.0, 13.0, SOFT);
  let fits = "Team DeathMatch \u{b7} Grey map";
  let wanted = [
    text("Scores", 18.0, 46.0, 24.0, WHITE),
    text(fits, 18.0, 70.0, 13.0, SOFT),
    text("0:07", 594.4, 70.0, 16.0, SOFT),
    text("Time", 560.4, 70.0, 12.0, TIME),
    room.clone(),
  ];
  assert_eq!(aside(fits, 0, 222.475), wanted);
  let shrinks = "Team DeathMatch w/ no respawn \u{b7} Grey map";
  assert_eq!(aside(shrinks, 0, 257.475)[1], text(shrinks, 18.0, 70.0, 11.5, SOFT));
  let least = "Team DeathMatch w/ no respawn \u{b7} A map whose name runs far past the width";
  assert_eq!(aside(least, 0, 257.475)[1], text(least, 18.0, 70.0, 9.0, SOFT));
  let flags = "Capture The Flag \u{b7} Grey map";
  let wanted = [
    text("Round ended", 18.0, 46.0, 24.0, WHITE),
    text(flags, 18.0, 70.0, 13.0, SOFT),
    text("12 s", 594.4, 70.0, 16.0, COUNTDOWN),
    text("Next round in", 497.4, 70.0, 12.0, PAUSED),
    room,
  ];
  assert_eq!(aside(flags, 12, 257.475), wanted);
}

/// The players `P1` to `P16`, whose fighters hold 16 kills down to 1.
fn sixteen() -> Vec<Player> {
  const NAMES: [&str; 16] = [
    "P1", "P2", "P3", "P4", "P5", "P6", "P7", "P8", "P9", "P10", "P11", "P12", "P13", "P14", "P15",
    "P16",
  ];
  NAMES.iter().zip((1..=16).rev()).map(|(name, kills)| player(name, kills, 0, 0)).collect()
}

/// The backs of the 14 rows of `parts`, the parts of a board after its veil, with 7 parts for each
/// row after the 12 of its head.
fn backs(parts: &[Part]) -> Vec<&Part> {
  parts.iter().skip(12).step_by(7).take(14).collect()
}

/// The grey back of a row whose top lies at `top`, or the orange one of the player.
fn back(top: f64, me: bool) -> Part {
  row(top, me, [("", 0.0); 6], (WHITE, WHITE)).swap_remove(0)
}

/// With 16 players, the board shows 14 rows and the count of the others: the row of the player in
/// its place when he is among the first 14, else in place of the 14th.
#[test]
fn sixteen_players_show_fourteen_rows_with_the_row_of_the_player_and_the_count_of_the_others() {
  let tops = (0..14).map(|row| 100.0 + 25.0 * f64::from(row));
  let plus = text("+ 2 players", 46.4, 466.0, 13.0, SOFT);
  let among = shown(&board(&sixteen(), 4, 0, "Quiet Harbor"));
  let wanted: Vec<Part> = tops.clone().zip(0..).map(|(top, row)| back(top, row == 3)).collect();
  assert_eq!(backs(&among), wanted.iter().collect::<Vec<_>>());
  assert_eq!((among.len(), &among[among.len() - 1]), (12 + 14 * 7 + 1, &plus));
  let out = shown(&board(&sixteen(), 16, 0, "Quiet Harbor"));
  let wanted: Vec<Part> = tops.zip(0..).map(|(top, row)| back(top, row == 13)).collect();
  assert_eq!(backs(&out), wanted.iter().collect::<Vec<_>>());
  let last =
    [("16", 22.4), ("P16", 46.4), ("Ninja", 342.9), ("1", 478.4), ("0", 517.9), ("0", 615.4)];
  let mut end = row(425.0, true, last, (WHITE, WHITE));
  end.push(plus);
  assert_eq!(out[out.len() - 8..], end);
}

/// The button is black at 40 percent while the board is shut and white at 16 percent while it
/// shows, with its edge and INFO in white Arial in its middle.
#[test]
fn the_button_lights_while_the_board_shows() {
  let square = [-20.3, -21.9, 31.8, 31.8];
  let font = Family::Arial.into();
  let info = Line {
    text: "INFO".to_owned(),
    at: [-4.4, -1.7],
    font,
    size: 12.0,
    colour: WHITE,
    anchor: Anchor::Foot,
  };
  let info = Part { rect: [-18.4, -13.7, 28.0, 15.0], marks: vec![Mark::Text(info)] };
  let shut = round(square, 2.6, (BLACK, 0.4), (BLACK, 0.5, 2.0));
  assert_eq!(button(false, width), [shut, info.clone()]);
  let lit = round(square, 2.6, (WHITE, 0.16), (BLACK, 0.5, 2.0));
  assert_eq!(button(true, width), [lit, info]);
}

/// On a window of 2880 by 1800 pixels, the button stands at the scale 2.16 of the interface and
/// takes the pointer on its square and its edge, from 2.052 to 75.06 across and from 2.16 to
/// 75.168 down, and the board stands at the scale 3.24 at the centre, over a veil of black at 35
/// percent on the whole window.
#[test]
fn the_button_takes_the_pointer_on_its_edge_and_the_board_stands_at_the_centre_over_the_veil() {
  let size = [2880, 1800];
  assert_eq!(button_at(size), (2.16, [48.06, 51.624]));
  let inside = [[2.06, 2.17], [75.05, 75.16], [40.0, 40.0]];
  assert_eq!(inside.map(|at| over(at, size)), [true; 3]);
  let outside = [[2.04, 40.0], [75.07, 40.0], [40.0, 2.15], [40.0, 75.17]];
  assert_eq!(outside.map(|at| over(at, size)), [false; 4]);
  let (scale, corner) = board_at(size);
  assert_eq!((scale, corner), (3.24, [395.099_999_999_999_9, 90.0]));
  let veil = drawn(&board(&[player("Player", 0, 0, 0)], 1, 0, "Quiet Harbor")).swap_remove(0);
  let [x, y, w, h] = veil.rect;
  let pixels = [x * scale + corner[0], y * scale + corner[1], w * scale, h * scale];
  assert!(
    pixels.iter().zip([0.0, 0.0, 2880.0, 1800.0]).all(|(got, want)| (got - want).abs() < 1e-9)
  );
  let fill = Mark::Fill { rect: veil.rect, colour: BLACK };
  assert_eq!(veil.marks, [Mark::Faded { opacity: 0.35, marks: vec![fill] }]);
}

/// The marks of `board` after its veil, one line for each: a rectangle with round corners as F,
/// its colour with its opacity and its rectangle, a stroke as S, its colour, its width and the box
/// of its segments, and a text as T, the text, its left edge, its baseline, its size and its
/// colour, each number at 4 decimals, as the drawing of the reference prints them.
fn marks(board: &Board) -> Vec<String> {
  fn walk(mark: &Mark, opacity: f64, lines: &mut Vec<String>) {
    let at = |value: f64| format!("{:.4}", (value * 1e4).round() / 1e4);
    let ink = |[r, g, b]: [u8; 3]| format!("{r},{g},{b},{opacity}");
    match mark {
      Mark::Faded { opacity: seen, marks } => {
        for one in marks {
          walk(one, opacity * seen, lines);
        }
      }
      Mark::Round { rect, colour, .. } => {
        lines.push(format!("F|{}|{}", ink(*colour), rect.map(at).join("|")));
      }
      Mark::Stroke { segments, width, colour } => {
        let ends = segments.iter().flatten();
        let low = [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(f64::MAX, f64::min));
        let high = [0, 1].map(|axis| ends.clone().map(|end| end[axis]).fold(f64::MIN, f64::max));
        let rect = [low[0], low[1], high[0] - low[0], high[1] - low[1]].map(at).join("|");
        lines.push(format!("S|{}|{}|{rect}", ink(*colour), at(*width)));
      }
      Mark::Text(Line { text, at: [x, y], size, colour, .. }) => {
        let ink = ink(*colour);
        lines.push(format!("T|{text}|{}|{}|{}|{ink}", at(*x), at(*y), at(*size)));
      }
      other => panic!("the board draws no {other:?}"),
    }
  }
  let mut lines = Vec::new();
  for part in shown(board) {
    part.marks.iter().for_each(|mark| walk(mark, 1.0, &mut lines));
  }
  lines
}

/// The lines of `expected`, with no empty line.
fn lines(expected: &str) -> Vec<&str> {
  expected.lines().filter(|line| !line.is_empty()).collect()
}

/// A row of a fighter of the role 1, standing, carrying no flag, of the player `name` with his
/// kills and his deaths, his `score` and his `team`.
fn member(name: &str, [kills, deaths]: [u32; 2], score: i64, team: Option<Team>) -> Row {
  let name = name.to_owned();
  Row { me: false, dead: false, name, role: 1, kills, deaths, score, team, flag: None }
}

/// The board of `mode` for the room "Quiet Harbor" on the first map at the step 0, with no point
/// for a team and no pause, whose `rows` stand in the order of [`Board::new`].
fn faced(mode: Mode, rows: Vec<Row>) -> Board {
  let heading = format!("{} \u{b7} Grey map", mode.name());
  let (room, points) = ("Quiet Harbor".to_owned(), TeamPoints::default());
  Board { heading, room, step: 0, mode, points, pause: 0, rows }
}

/// In [`Mode::TeamDeathMatch`], a team of one, the player, faces a team of eight: the board draws
/// the marks of the reference. The head stands aside of the points of the teams, 0 and 0, with
/// their unit, each team has its column with its name, its headings and its rows, ranked in the
/// team, the most kills first and in the order of the roster for a tie, the row of the player with
/// its edge of orange, and a fighter that is down in grey with " *dead*".
#[test]
fn a_team_of_one_faces_a_team_of_eight_as_the_reference_draws_them() {
  let board = Board {
    step: 280,
    ..faced(
      Mode::TeamDeathMatch,
      vec![
        Row { me: true, ..member("Me", [2, 0], 2, Some(Team::Blue)) },
        Row { role: 3, ..member("Bob", [5, 0], 6, Some(Team::Red)) },
        Row { role: 2, ..member("Ann", [3, 1], 2, Some(Team::Red)) },
        member("Cid", [3, 2], -1, Some(Team::Red)),
        member("Gus", [2, 1], 1, Some(Team::Red)),
        member("Eve", [1, 0], 0, Some(Team::Red)),
        member("Hal", [1, 1], 0, Some(Team::Red)),
        Row { dead: true, ..member("Dan", [0, 4], -20, Some(Team::Red)) },
        member("Fay", [0, 0], 0, Some(Team::Red)),
      ],
    )
  };
  assert_eq!(marks(&board), lines(SMALL));
}

/// In [`Mode::TeamDeathMatchNoRespawn`], during the pause, with 3 and 12 points: under the name of
/// each team, the count of its fighters alive over the count of its rows, a fighter that is down
/// and a benched player, each grey with " *dead*" in the column of his team, the row of the player
/// in the red team, and the spectators under the deeper column, as the reference draws them.
#[test]
fn a_mode_with_no_respawn_counts_the_alive_of_each_team_and_keeps_the_benched_in_its_column() {
  let board = Board {
    step: 4000,
    pause: 12,
    points: TeamPoints { blue: 3, red: 12 },
    ..faced(
      Mode::TeamDeathMatchNoRespawn,
      vec![
        member("Ann", [4, 0], 4, Some(Team::Blue)),
        Row { dead: true, role: 2, ..member("Cid", [2, 1], 0, Some(Team::Blue)) },
        Row { dead: true, ..member("Bob", [1, 1], -3, Some(Team::Blue)) },
        Row { me: true, ..member("Me", [5, 0], 5, Some(Team::Red)) },
        member("Eve", [1, 2], 0, Some(Team::Red)),
        Row { role: 0, ..member("Fay", [3, 1], 2, None) },
        Row { role: 0, ..member("Gus", [0, 0], 0, None) },
      ],
    )
  };
  assert_eq!(marks(&board), lines(NORESPAWN));
}

/// In [`Mode::CaptureTheFlag`], the carrier of each flag shows the flag in the ink of its team
/// before his name, which ends with "…" 18 units sooner than a long name with no flag, and the row
/// of the player stands among the spectators, orange, as the reference draws them.
#[test]
fn the_carrier_of_each_flag_shows_it_and_the_player_stands_among_the_spectators() {
  let board = Board {
    step: 6000,
    points: TeamPoints { blue: 10, red: 7 },
    room: "A room whose name runs past three hundred units".to_owned(),
    ..faced(
      Mode::CaptureTheFlag,
      vec![
        Row {
          flag: Some(Team::Red),
          ..member("Abcdefghijklmnopqrstuvwxyzabcd", [2, 0], 3, Some(Team::Blue))
        },
        member("Abcdefghijklmnopqrstuvwxyzefgh", [1, 0], 1, Some(Team::Blue)),
        member("Abcdefghijklmnopqrstuvwxyzijkl", [3, 3], 0, Some(Team::Red)),
        Row { flag: Some(Team::Blue), ..member("Ann", [0, 1], 0, Some(Team::Red)) },
        Row { role: 0, ..member("Bob", [2, 0], 0, None) },
        Row { me: true, role: 0, ..member("Me", [0, 0], 0, None) },
      ],
    )
  };
  assert_eq!(marks(&board), lines(FLAGS));
}

/// A team of twelve over three spectators shows the rows that fit above the spectators, the first
/// eight and the row of the player, at his place among them or in place of the ninth when he is
/// out of them, and the count of the others under them, as the reference draws them.
#[test]
fn a_team_with_more_rows_than_fit_shows_the_row_of_the_player_and_the_count_of_the_others() {
  let out = Board {
    points: TeamPoints { blue: 40, red: 60 },
    ..faced(
      Mode::TeamDeathMatch,
      vec![
        member("B1", [19, 0], 1, Some(Team::Blue)),
        member("B2", [18, 0], 2, Some(Team::Blue)),
        member("B3", [17, 0], 3, Some(Team::Blue)),
        member("B4", [16, 0], 4, Some(Team::Blue)),
        member("B5", [15, 0], 5, Some(Team::Blue)),
        member("B6", [14, 0], 6, Some(Team::Blue)),
        member("B7", [13, 0], 7, Some(Team::Blue)),
        member("B8", [12, 0], 8, Some(Team::Blue)),
        member("B9", [11, 0], 9, Some(Team::Blue)),
        member("B10", [10, 0], 10, Some(Team::Blue)),
        member("B11", [9, 0], 11, Some(Team::Blue)),
        Row { me: true, ..member("B12", [8, 0], 12, Some(Team::Blue)) },
        member("R3", [3, 1], 0, Some(Team::Red)),
        member("R2", [2, 1], 0, Some(Team::Red)),
        member("R1", [1, 1], 0, Some(Team::Red)),
        Row { role: 0, ..member("S1", [0, 0], 0, None) },
        Row { role: 0, ..member("S2", [0, 0], 0, None) },
        Row { role: 0, ..member("S3", [0, 0], 0, None) },
      ],
    )
  };
  assert_eq!(marks(&out), lines(CROWD_OUT));
  let among = Board {
    points: TeamPoints { blue: 40, red: 60 },
    ..faced(
      Mode::TeamDeathMatch,
      vec![
        member("B1", [19, 0], 1, Some(Team::Blue)),
        member("B2", [18, 0], 2, Some(Team::Blue)),
        Row { me: true, ..member("B3", [17, 0], 3, Some(Team::Blue)) },
        member("B4", [16, 0], 4, Some(Team::Blue)),
        member("B5", [15, 0], 5, Some(Team::Blue)),
        member("B6", [14, 0], 6, Some(Team::Blue)),
        member("B7", [13, 0], 7, Some(Team::Blue)),
        member("B8", [12, 0], 8, Some(Team::Blue)),
        member("B9", [11, 0], 9, Some(Team::Blue)),
        member("B10", [10, 0], 10, Some(Team::Blue)),
        member("B11", [9, 0], 11, Some(Team::Blue)),
        member("B12", [8, 0], 12, Some(Team::Blue)),
        member("R3", [3, 1], 0, Some(Team::Red)),
        member("R2", [2, 1], 0, Some(Team::Red)),
        member("R1", [1, 1], 0, Some(Team::Red)),
        Row { role: 0, ..member("S1", [0, 0], 0, None) },
        Row { role: 0, ..member("S2", [0, 0], 0, None) },
        Row { role: 0, ..member("S3", [0, 0], 0, None) },
      ],
    )
  };
  assert_eq!(marks(&among), lines(CROWD_IN));
}

/// The marks of a board of [`Mode::TeamDeathMatch`] where a team of one, the player, faces a team
/// of eight.
const SMALL: &str = r"
F|0,0,0,0.8|4.1500|5.0000|636.8000|491.9500
S|0,0,0,1|2.0000|4.1500|5.0000|636.8000|491.9500
T|Scores|18.0000|46.0000|24.0000|255,255,255,1
T|Team DeathMatch · Grey map|18.0000|70.0000|13.0000|153,153,153,1
T|0:07|594.4000|70.0000|16.0000|153,153,153,1
T|Time|560.4000|70.0000|12.0000|84,84,84,1
T|Quiet Harbor|538.4000|46.0000|13.0000|153,153,153,1
T|:|318.9750|49.0000|30.0000|119,119,119,1
T|0|301.4750|52.0000|34.0000|85,136,255,1
T|0|336.4750|52.0000|34.0000|255,85,85,1
T|points · 10 per kill|252.4750|70.0000|11.0000|153,153,153,1
T|BLUE TEAM|134.4375|106.0000|17.0000|155,215,253,1
T|#|29.4000|140.4000|12.0000|98,98,98,1
T|Name|46.4000|140.4000|12.0000|98,98,98,1
T|Kills|166.4750|140.4000|12.0000|98,98,98,1
T|Deaths|215.4750|140.4000|12.0000|98,98,98,1
T|Score|276.4750|140.4000|12.0000|98,98,98,1
T|RED TEAM|451.0125|106.0000|17.0000|254,171,171,1
T|#|342.4750|140.4000|12.0000|98,98,98,1
T|Name|359.4750|140.4000|12.0000|98,98,98,1
T|Kills|479.5500|140.4000|12.0000|98,98,98,1
T|Deaths|528.5500|140.4000|12.0000|98,98,98,1
T|Score|589.5500|140.4000|12.0000|98,98,98,1
F|51,102,255,0.5|12.4000|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|146.0000|307.0750|23.0000
S|202,121,2,1|2.0000|13.4000|147.0000|305.0750|21.0000
T|1|29.4000|163.0000|13.0000|255,255,255,1
T|Me|46.4000|163.0000|15.0000|255,255,255,1
T|2|194.4750|163.0000|15.0000|255,255,255,1
T|0|250.4750|163.0000|15.0000|255,255,255,1
T|2|304.4750|163.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|146.0000|307.0750|23.0000
T|1|342.4750|163.0000|13.0000|221,221,221,1
T|Bob|359.4750|163.0000|15.0000|255,255,255,1
T|5|507.5500|163.0000|15.0000|255,255,255,1
T|0|563.5500|163.0000|15.0000|255,255,255,1
T|6|617.5500|163.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|171.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|171.0000|307.0750|23.0000
T|2|342.4750|188.0000|13.0000|221,221,221,1
T|Ann|359.4750|188.0000|15.0000|255,255,255,1
T|3|507.5500|188.0000|15.0000|255,255,255,1
T|1|563.5500|188.0000|15.0000|255,255,255,1
T|2|617.5500|188.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|196.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|196.0000|307.0750|23.0000
T|3|342.4750|213.0000|13.0000|221,221,221,1
T|Cid|359.4750|213.0000|15.0000|255,255,255,1
T|3|507.5500|213.0000|15.0000|255,255,255,1
T|2|563.5500|213.0000|15.0000|255,255,255,1
T|-1|610.5500|213.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|221.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|221.0000|307.0750|23.0000
T|4|342.4750|238.0000|13.0000|221,221,221,1
T|Gus|359.4750|238.0000|15.0000|255,255,255,1
T|2|507.5500|238.0000|15.0000|255,255,255,1
T|1|563.5500|238.0000|15.0000|255,255,255,1
T|1|617.5500|238.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|246.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|246.0000|307.0750|23.0000
T|5|342.4750|263.0000|13.0000|221,221,221,1
T|Eve|359.4750|263.0000|15.0000|255,255,255,1
T|1|507.5500|263.0000|15.0000|255,255,255,1
T|0|563.5500|263.0000|15.0000|255,255,255,1
T|0|617.5500|263.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|271.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|271.0000|307.0750|23.0000
T|6|342.4750|288.0000|13.0000|221,221,221,1
T|Hal|359.4750|288.0000|15.0000|255,255,255,1
T|1|507.5500|288.0000|15.0000|255,255,255,1
T|1|563.5500|288.0000|15.0000|255,255,255,1
T|0|617.5500|288.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|296.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|296.0000|307.0750|23.0000
T|7|342.4750|313.0000|13.0000|221,221,221,1
T|Dan *dead*|359.4750|313.0000|15.0000|154,154,154,1
T|0|507.5500|313.0000|15.0000|154,154,154,1
T|4|563.5500|313.0000|15.0000|154,154,154,1
T|-20|603.5500|313.0000|15.0000|154,154,154,1
F|255,0,0,0.5|325.4750|321.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|321.0000|307.0750|23.0000
T|8|342.4750|338.0000|13.0000|221,221,221,1
T|Fay|359.4750|338.0000|15.0000|255,255,255,1
T|0|507.5500|338.0000|15.0000|255,255,255,1
T|0|563.5500|338.0000|15.0000|255,255,255,1
T|0|617.5500|338.0000|15.0000|255,255,255,1
";

/// The marks of a board of [`Mode::TeamDeathMatchNoRespawn`] during the pause, with a fighter that
/// is down and a benched player in the blue team, the player in the red team, and two spectators.
const NORESPAWN: &str = r"
F|0,0,0,0.8|4.1500|5.0000|636.8000|491.9500
S|0,0,0,1|2.0000|4.1500|5.0000|636.8000|491.9500
T|Round ended|18.0000|46.0000|24.0000|255,255,255,1
T|Team DeathMatch w/ no respawn · Grey map|18.0000|70.0000|11.5000|153,153,153,1
T|12 s|594.4000|70.0000|16.0000|255,210,122,1
T|Next round in|497.4000|70.0000|12.0000|138,138,138,1
T|Quiet Harbor|538.4000|46.0000|13.0000|153,153,153,1
T|:|318.9750|49.0000|30.0000|119,119,119,1
T|3|301.4750|52.0000|34.0000|85,136,255,1
T|12|336.4750|52.0000|34.0000|255,85,85,1
T|rounds won|287.4750|70.0000|11.0000|153,153,153,1
T|BLUE TEAM|134.4375|106.0000|17.0000|155,215,253,1
T|1 / 3 alive|127.4375|122.0000|11.0000|153,153,153,1
T|#|29.4000|140.4000|12.0000|98,98,98,1
T|Name|46.4000|140.4000|12.0000|98,98,98,1
T|Kills|166.4750|140.4000|12.0000|98,98,98,1
T|Deaths|215.4750|140.4000|12.0000|98,98,98,1
T|Score|276.4750|140.4000|12.0000|98,98,98,1
T|RED TEAM|451.0125|106.0000|17.0000|254,171,171,1
T|2 / 2 alive|440.5125|122.0000|11.0000|153,153,153,1
T|#|342.4750|140.4000|12.0000|98,98,98,1
T|Name|359.4750|140.4000|12.0000|98,98,98,1
T|Kills|479.5500|140.4000|12.0000|98,98,98,1
T|Deaths|528.5500|140.4000|12.0000|98,98,98,1
T|Score|589.5500|140.4000|12.0000|98,98,98,1
F|51,102,255,0.5|12.4000|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|146.0000|307.0750|23.0000
T|1|29.4000|163.0000|13.0000|221,221,221,1
T|Ann|46.4000|163.0000|15.0000|255,255,255,1
T|4|194.4750|163.0000|15.0000|255,255,255,1
T|0|250.4750|163.0000|15.0000|255,255,255,1
T|4|304.4750|163.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|171.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|171.0000|307.0750|23.0000
T|2|29.4000|188.0000|13.0000|221,221,221,1
T|Cid *dead*|46.4000|188.0000|15.0000|154,154,154,1
T|2|194.4750|188.0000|15.0000|154,154,154,1
T|1|250.4750|188.0000|15.0000|154,154,154,1
T|0|304.4750|188.0000|15.0000|154,154,154,1
F|51,102,255,0.5|12.4000|196.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|196.0000|307.0750|23.0000
T|3|29.4000|213.0000|13.0000|221,221,221,1
T|Bob *dead*|46.4000|213.0000|15.0000|154,154,154,1
T|1|194.4750|213.0000|15.0000|154,154,154,1
T|1|250.4750|213.0000|15.0000|154,154,154,1
T|-3|297.4750|213.0000|15.0000|154,154,154,1
F|255,0,0,0.5|325.4750|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|146.0000|307.0750|23.0000
S|202,121,2,1|2.0000|326.4750|147.0000|305.0750|21.0000
T|1|342.4750|163.0000|13.0000|255,255,255,1
T|Me|359.4750|163.0000|15.0000|255,255,255,1
T|5|507.5500|163.0000|15.0000|255,255,255,1
T|0|563.5500|163.0000|15.0000|255,255,255,1
T|5|617.5500|163.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|171.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|171.0000|307.0750|23.0000
T|2|342.4750|188.0000|13.0000|221,221,221,1
T|Eve|359.4750|188.0000|15.0000|255,255,255,1
T|1|507.5500|188.0000|15.0000|255,255,255,1
T|2|563.5500|188.0000|15.0000|255,255,255,1
T|0|617.5500|188.0000|15.0000|255,255,255,1
T|Spectators|46.4000|237.4000|12.0000|98,98,98,1
F|102,102,102,0.5|12.4000|243.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|243.0000|620.1500|23.0000
T|Fay|46.4000|260.0000|16.0000|255,255,255,1
T|Spectator|342.9000|260.0000|15.0000|255,255,255,1
T|3|478.4000|260.0000|15.0000|255,255,255,1
T|1|517.9000|260.0000|15.0000|255,255,255,1
T|2|615.4000|260.0000|15.0000|255,255,255,1
F|102,102,102,0.5|12.4000|268.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|268.0000|620.1500|23.0000
T|Gus|46.4000|285.0000|16.0000|255,255,255,1
T|Spectator|342.9000|285.0000|15.0000|255,255,255,1
T|0|478.4000|285.0000|15.0000|255,255,255,1
T|0|517.9000|285.0000|15.0000|255,255,255,1
T|0|615.4000|285.0000|15.0000|255,255,255,1
";

/// The marks of a board of [`Mode::CaptureTheFlag`] with a carrier of each flag, long names, and
/// the player among the spectators.
const FLAGS: &str = r"
F|0,0,0,0.8|4.1500|5.0000|636.8000|491.9500
S|0,0,0,1|2.0000|4.1500|5.0000|636.8000|491.9500
T|Scores|18.0000|46.0000|24.0000|255,255,255,1
T|Capture The Flag · Grey map|18.0000|70.0000|13.0000|153,153,153,1
T|2:30|594.4000|70.0000|16.0000|153,153,153,1
T|Time|560.4000|70.0000|12.0000|84,84,84,1
T|A room whose name runs past three hundred…|328.4000|46.0000|13.0000|153,153,153,1
T|:|318.9750|49.0000|30.0000|119,119,119,1
T|10|294.4750|52.0000|34.0000|85,136,255,1
T|7|336.4750|52.0000|34.0000|255,85,85,1
T|captures|294.4750|70.0000|11.0000|153,153,153,1
T|BLUE TEAM|134.4375|106.0000|17.0000|155,215,253,1
T|#|29.4000|140.4000|12.0000|98,98,98,1
T|Name|46.4000|140.4000|12.0000|98,98,98,1
T|Kills|166.4750|140.4000|12.0000|98,98,98,1
T|Deaths|215.4750|140.4000|12.0000|98,98,98,1
T|Score|276.4750|140.4000|12.0000|98,98,98,1
T|RED TEAM|451.0125|106.0000|17.0000|254,171,171,1
T|#|342.4750|140.4000|12.0000|98,98,98,1
T|Name|359.4750|140.4000|12.0000|98,98,98,1
T|Kills|479.5500|140.4000|12.0000|98,98,98,1
T|Deaths|528.5500|140.4000|12.0000|98,98,98,1
T|Score|589.5500|140.4000|12.0000|98,98,98,1
F|51,102,255,0.5|12.4000|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|146.0000|307.0750|23.0000
T|1|29.4000|163.0000|13.0000|221,221,221,1
T|Abcdefghijkl…|46.4000|163.0000|15.0000|255,255,255,1
T|⚑|154.4750|163.0000|15.0000|255,85,85,1
T|2|194.4750|163.0000|15.0000|255,255,255,1
T|0|250.4750|163.0000|15.0000|255,255,255,1
T|3|304.4750|163.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|171.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|171.0000|307.0750|23.0000
T|2|29.4000|188.0000|13.0000|221,221,221,1
T|Abcdefghijklmno…|46.4000|188.0000|15.0000|255,255,255,1
T|1|194.4750|188.0000|15.0000|255,255,255,1
T|0|250.4750|188.0000|15.0000|255,255,255,1
T|1|304.4750|188.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|146.0000|307.0750|23.0000
T|1|342.4750|163.0000|13.0000|221,221,221,1
T|Abcdefghijklmno…|359.4750|163.0000|15.0000|255,255,255,1
T|3|507.5500|163.0000|15.0000|255,255,255,1
T|3|563.5500|163.0000|15.0000|255,255,255,1
T|0|617.5500|163.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|171.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|171.0000|307.0750|23.0000
T|2|342.4750|188.0000|13.0000|221,221,221,1
T|Ann|359.4750|188.0000|15.0000|255,255,255,1
T|⚑|467.5500|188.0000|15.0000|85,136,255,1
T|0|507.5500|188.0000|15.0000|255,255,255,1
T|1|563.5500|188.0000|15.0000|255,255,255,1
T|0|617.5500|188.0000|15.0000|255,255,255,1
T|Spectators|46.4000|212.4000|12.0000|98,98,98,1
F|102,102,102,0.5|12.4000|218.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|218.0000|620.1500|23.0000
T|Bob|46.4000|235.0000|16.0000|255,255,255,1
T|Spectator|342.9000|235.0000|15.0000|255,255,255,1
T|2|478.4000|235.0000|15.0000|255,255,255,1
T|0|517.9000|235.0000|15.0000|255,255,255,1
T|0|615.4000|235.0000|15.0000|255,255,255,1
F|202,121,2,0.5|12.4000|243.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|243.0000|620.1500|23.0000
T|Me|46.4000|260.0000|16.0000|255,255,255,1
T|Spectator|342.9000|260.0000|15.0000|255,255,255,1
T|0|478.4000|260.0000|15.0000|255,255,255,1
T|0|517.9000|260.0000|15.0000|255,255,255,1
T|0|615.4000|260.0000|15.0000|255,255,255,1
";

/// The marks of a board of [`Mode::TeamDeathMatch`] whose blue team of twelve holds the player at
/// its end.
const CROWD_OUT: &str = r"
F|0,0,0,0.8|4.1500|5.0000|636.8000|491.9500
S|0,0,0,1|2.0000|4.1500|5.0000|636.8000|491.9500
T|Scores|18.0000|46.0000|24.0000|255,255,255,1
T|Team DeathMatch · Grey map|18.0000|70.0000|13.0000|153,153,153,1
T|0:00|594.4000|70.0000|16.0000|153,153,153,1
T|Time|560.4000|70.0000|12.0000|84,84,84,1
T|Quiet Harbor|538.4000|46.0000|13.0000|153,153,153,1
T|:|318.9750|49.0000|30.0000|119,119,119,1
T|40|294.4750|52.0000|34.0000|85,136,255,1
T|60|336.4750|52.0000|34.0000|255,85,85,1
T|points · 10 per kill|252.4750|70.0000|11.0000|153,153,153,1
T|BLUE TEAM|134.4375|106.0000|17.0000|155,215,253,1
T|#|29.4000|140.4000|12.0000|98,98,98,1
T|Name|46.4000|140.4000|12.0000|98,98,98,1
T|Kills|166.4750|140.4000|12.0000|98,98,98,1
T|Deaths|215.4750|140.4000|12.0000|98,98,98,1
T|Score|276.4750|140.4000|12.0000|98,98,98,1
T|RED TEAM|451.0125|106.0000|17.0000|254,171,171,1
T|#|342.4750|140.4000|12.0000|98,98,98,1
T|Name|359.4750|140.4000|12.0000|98,98,98,1
T|Kills|479.5500|140.4000|12.0000|98,98,98,1
T|Deaths|528.5500|140.4000|12.0000|98,98,98,1
T|Score|589.5500|140.4000|12.0000|98,98,98,1
F|51,102,255,0.5|12.4000|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|146.0000|307.0750|23.0000
T|1|29.4000|163.0000|13.0000|221,221,221,1
T|B1|46.4000|163.0000|15.0000|255,255,255,1
T|19|187.4750|163.0000|15.0000|255,255,255,1
T|0|250.4750|163.0000|15.0000|255,255,255,1
T|1|304.4750|163.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|171.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|171.0000|307.0750|23.0000
T|2|29.4000|188.0000|13.0000|221,221,221,1
T|B2|46.4000|188.0000|15.0000|255,255,255,1
T|18|187.4750|188.0000|15.0000|255,255,255,1
T|0|250.4750|188.0000|15.0000|255,255,255,1
T|2|304.4750|188.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|196.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|196.0000|307.0750|23.0000
T|3|29.4000|213.0000|13.0000|221,221,221,1
T|B3|46.4000|213.0000|15.0000|255,255,255,1
T|17|187.4750|213.0000|15.0000|255,255,255,1
T|0|250.4750|213.0000|15.0000|255,255,255,1
T|3|304.4750|213.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|221.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|221.0000|307.0750|23.0000
T|4|29.4000|238.0000|13.0000|221,221,221,1
T|B4|46.4000|238.0000|15.0000|255,255,255,1
T|16|187.4750|238.0000|15.0000|255,255,255,1
T|0|250.4750|238.0000|15.0000|255,255,255,1
T|4|304.4750|238.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|246.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|246.0000|307.0750|23.0000
T|5|29.4000|263.0000|13.0000|221,221,221,1
T|B5|46.4000|263.0000|15.0000|255,255,255,1
T|15|187.4750|263.0000|15.0000|255,255,255,1
T|0|250.4750|263.0000|15.0000|255,255,255,1
T|5|304.4750|263.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|271.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|271.0000|307.0750|23.0000
T|6|29.4000|288.0000|13.0000|221,221,221,1
T|B6|46.4000|288.0000|15.0000|255,255,255,1
T|14|187.4750|288.0000|15.0000|255,255,255,1
T|0|250.4750|288.0000|15.0000|255,255,255,1
T|6|304.4750|288.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|296.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|296.0000|307.0750|23.0000
T|7|29.4000|313.0000|13.0000|221,221,221,1
T|B7|46.4000|313.0000|15.0000|255,255,255,1
T|13|187.4750|313.0000|15.0000|255,255,255,1
T|0|250.4750|313.0000|15.0000|255,255,255,1
T|7|304.4750|313.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|321.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|321.0000|307.0750|23.0000
S|202,121,2,1|2.0000|13.4000|322.0000|305.0750|21.0000
T|12|22.4000|338.0000|13.0000|255,255,255,1
T|B12|46.4000|338.0000|15.0000|255,255,255,1
T|8|194.4750|338.0000|15.0000|255,255,255,1
T|0|250.4750|338.0000|15.0000|255,255,255,1
T|12|297.4750|338.0000|15.0000|255,255,255,1
T|+ 4 players|46.4000|362.0000|13.0000|153,153,153,1
F|255,0,0,0.5|325.4750|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|146.0000|307.0750|23.0000
T|1|342.4750|163.0000|13.0000|221,221,221,1
T|R3|359.4750|163.0000|15.0000|255,255,255,1
T|3|507.5500|163.0000|15.0000|255,255,255,1
T|1|563.5500|163.0000|15.0000|255,255,255,1
T|0|617.5500|163.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|171.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|171.0000|307.0750|23.0000
T|2|342.4750|188.0000|13.0000|221,221,221,1
T|R2|359.4750|188.0000|15.0000|255,255,255,1
T|2|507.5500|188.0000|15.0000|255,255,255,1
T|1|563.5500|188.0000|15.0000|255,255,255,1
T|0|617.5500|188.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|196.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|196.0000|307.0750|23.0000
T|3|342.4750|213.0000|13.0000|221,221,221,1
T|R1|359.4750|213.0000|15.0000|255,255,255,1
T|1|507.5500|213.0000|15.0000|255,255,255,1
T|1|563.5500|213.0000|15.0000|255,255,255,1
T|0|617.5500|213.0000|15.0000|255,255,255,1
T|Spectators|46.4000|387.4000|12.0000|98,98,98,1
F|102,102,102,0.5|12.4000|393.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|393.0000|620.1500|23.0000
T|S1|46.4000|410.0000|16.0000|255,255,255,1
T|Spectator|342.9000|410.0000|15.0000|255,255,255,1
T|0|478.4000|410.0000|15.0000|255,255,255,1
T|0|517.9000|410.0000|15.0000|255,255,255,1
T|0|615.4000|410.0000|15.0000|255,255,255,1
F|102,102,102,0.5|12.4000|418.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|418.0000|620.1500|23.0000
T|S2|46.4000|435.0000|16.0000|255,255,255,1
T|Spectator|342.9000|435.0000|15.0000|255,255,255,1
T|0|478.4000|435.0000|15.0000|255,255,255,1
T|0|517.9000|435.0000|15.0000|255,255,255,1
T|0|615.4000|435.0000|15.0000|255,255,255,1
F|102,102,102,0.5|12.4000|443.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|443.0000|620.1500|23.0000
T|S3|46.4000|460.0000|16.0000|255,255,255,1
T|Spectator|342.9000|460.0000|15.0000|255,255,255,1
T|0|478.4000|460.0000|15.0000|255,255,255,1
T|0|517.9000|460.0000|15.0000|255,255,255,1
T|0|615.4000|460.0000|15.0000|255,255,255,1
";

/// The marks of a board of [`Mode::TeamDeathMatch`] whose blue team of twelve holds the player
/// third.
const CROWD_IN: &str = r"
F|0,0,0,0.8|4.1500|5.0000|636.8000|491.9500
S|0,0,0,1|2.0000|4.1500|5.0000|636.8000|491.9500
T|Scores|18.0000|46.0000|24.0000|255,255,255,1
T|Team DeathMatch · Grey map|18.0000|70.0000|13.0000|153,153,153,1
T|0:00|594.4000|70.0000|16.0000|153,153,153,1
T|Time|560.4000|70.0000|12.0000|84,84,84,1
T|Quiet Harbor|538.4000|46.0000|13.0000|153,153,153,1
T|:|318.9750|49.0000|30.0000|119,119,119,1
T|40|294.4750|52.0000|34.0000|85,136,255,1
T|60|336.4750|52.0000|34.0000|255,85,85,1
T|points · 10 per kill|252.4750|70.0000|11.0000|153,153,153,1
T|BLUE TEAM|134.4375|106.0000|17.0000|155,215,253,1
T|#|29.4000|140.4000|12.0000|98,98,98,1
T|Name|46.4000|140.4000|12.0000|98,98,98,1
T|Kills|166.4750|140.4000|12.0000|98,98,98,1
T|Deaths|215.4750|140.4000|12.0000|98,98,98,1
T|Score|276.4750|140.4000|12.0000|98,98,98,1
T|RED TEAM|451.0125|106.0000|17.0000|254,171,171,1
T|#|342.4750|140.4000|12.0000|98,98,98,1
T|Name|359.4750|140.4000|12.0000|98,98,98,1
T|Kills|479.5500|140.4000|12.0000|98,98,98,1
T|Deaths|528.5500|140.4000|12.0000|98,98,98,1
T|Score|589.5500|140.4000|12.0000|98,98,98,1
F|51,102,255,0.5|12.4000|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|146.0000|307.0750|23.0000
T|1|29.4000|163.0000|13.0000|221,221,221,1
T|B1|46.4000|163.0000|15.0000|255,255,255,1
T|19|187.4750|163.0000|15.0000|255,255,255,1
T|0|250.4750|163.0000|15.0000|255,255,255,1
T|1|304.4750|163.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|171.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|171.0000|307.0750|23.0000
T|2|29.4000|188.0000|13.0000|221,221,221,1
T|B2|46.4000|188.0000|15.0000|255,255,255,1
T|18|187.4750|188.0000|15.0000|255,255,255,1
T|0|250.4750|188.0000|15.0000|255,255,255,1
T|2|304.4750|188.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|196.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|196.0000|307.0750|23.0000
S|202,121,2,1|2.0000|13.4000|197.0000|305.0750|21.0000
T|3|29.4000|213.0000|13.0000|255,255,255,1
T|B3|46.4000|213.0000|15.0000|255,255,255,1
T|17|187.4750|213.0000|15.0000|255,255,255,1
T|0|250.4750|213.0000|15.0000|255,255,255,1
T|3|304.4750|213.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|221.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|221.0000|307.0750|23.0000
T|4|29.4000|238.0000|13.0000|221,221,221,1
T|B4|46.4000|238.0000|15.0000|255,255,255,1
T|16|187.4750|238.0000|15.0000|255,255,255,1
T|0|250.4750|238.0000|15.0000|255,255,255,1
T|4|304.4750|238.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|246.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|246.0000|307.0750|23.0000
T|5|29.4000|263.0000|13.0000|221,221,221,1
T|B5|46.4000|263.0000|15.0000|255,255,255,1
T|15|187.4750|263.0000|15.0000|255,255,255,1
T|0|250.4750|263.0000|15.0000|255,255,255,1
T|5|304.4750|263.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|271.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|271.0000|307.0750|23.0000
T|6|29.4000|288.0000|13.0000|221,221,221,1
T|B6|46.4000|288.0000|15.0000|255,255,255,1
T|14|187.4750|288.0000|15.0000|255,255,255,1
T|0|250.4750|288.0000|15.0000|255,255,255,1
T|6|304.4750|288.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|296.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|296.0000|307.0750|23.0000
T|7|29.4000|313.0000|13.0000|221,221,221,1
T|B7|46.4000|313.0000|15.0000|255,255,255,1
T|13|187.4750|313.0000|15.0000|255,255,255,1
T|0|250.4750|313.0000|15.0000|255,255,255,1
T|7|304.4750|313.0000|15.0000|255,255,255,1
F|51,102,255,0.5|12.4000|321.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|12.4000|321.0000|307.0750|23.0000
T|8|29.4000|338.0000|13.0000|221,221,221,1
T|B8|46.4000|338.0000|15.0000|255,255,255,1
T|12|187.4750|338.0000|15.0000|255,255,255,1
T|0|250.4750|338.0000|15.0000|255,255,255,1
T|8|304.4750|338.0000|15.0000|255,255,255,1
T|+ 4 players|46.4000|362.0000|13.0000|153,153,153,1
F|255,0,0,0.5|325.4750|146.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|146.0000|307.0750|23.0000
T|1|342.4750|163.0000|13.0000|221,221,221,1
T|R3|359.4750|163.0000|15.0000|255,255,255,1
T|3|507.5500|163.0000|15.0000|255,255,255,1
T|1|563.5500|163.0000|15.0000|255,255,255,1
T|0|617.5500|163.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|171.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|171.0000|307.0750|23.0000
T|2|342.4750|188.0000|13.0000|221,221,221,1
T|R2|359.4750|188.0000|15.0000|255,255,255,1
T|2|507.5500|188.0000|15.0000|255,255,255,1
T|1|563.5500|188.0000|15.0000|255,255,255,1
T|0|617.5500|188.0000|15.0000|255,255,255,1
F|255,0,0,0.5|325.4750|196.0000|307.0750|23.0000
S|0,0,0,0.5|1.0000|325.4750|196.0000|307.0750|23.0000
T|3|342.4750|213.0000|13.0000|221,221,221,1
T|R1|359.4750|213.0000|15.0000|255,255,255,1
T|1|507.5500|213.0000|15.0000|255,255,255,1
T|1|563.5500|213.0000|15.0000|255,255,255,1
T|0|617.5500|213.0000|15.0000|255,255,255,1
T|Spectators|46.4000|387.4000|12.0000|98,98,98,1
F|102,102,102,0.5|12.4000|393.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|393.0000|620.1500|23.0000
T|S1|46.4000|410.0000|16.0000|255,255,255,1
T|Spectator|342.9000|410.0000|15.0000|255,255,255,1
T|0|478.4000|410.0000|15.0000|255,255,255,1
T|0|517.9000|410.0000|15.0000|255,255,255,1
T|0|615.4000|410.0000|15.0000|255,255,255,1
F|102,102,102,0.5|12.4000|418.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|418.0000|620.1500|23.0000
T|S2|46.4000|435.0000|16.0000|255,255,255,1
T|Spectator|342.9000|435.0000|15.0000|255,255,255,1
T|0|478.4000|435.0000|15.0000|255,255,255,1
T|0|517.9000|435.0000|15.0000|255,255,255,1
T|0|615.4000|435.0000|15.0000|255,255,255,1
F|102,102,102,0.5|12.4000|443.0000|620.1500|23.0000
S|0,0,0,0.5|1.0000|12.4000|443.0000|620.1500|23.0000
T|S3|46.4000|460.0000|16.0000|255,255,255,1
T|Spectator|342.9000|460.0000|15.0000|255,255,255,1
T|0|478.4000|460.0000|15.0000|255,255,255,1
T|0|517.9000|460.0000|15.0000|255,255,255,1
T|0|615.4000|460.0000|15.0000|255,255,255,1
";
