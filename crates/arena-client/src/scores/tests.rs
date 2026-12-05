use std::collections::BTreeMap;

use arena_protocol::{Member, Settings};
use arena_sim::map::FIRST;
use arena_sim::moves::{Change, Id, Intents, Mode, Seeded, Team, TeamPoints, World};

use super::{Board, board_at, button, button_at, over};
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
    let asking =
      Intents { keys: [false; 5], aim: [0.0; 2], button: false, slot: 1, role: player.role };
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
  Board::new(&settings, world.state(), (Id(me), &roster), (&fighters, &spectators, &names))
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

/// The back of a row of a player of `team` whose top lies at `top`, blue or red at half its
/// opacity, or orange when it is the row of the player, with its edge and the band of the ink of
/// the team at its left.
fn side(top: f64, me: bool, team: Team) -> Part {
  let (back, ink) = match team {
    Team::Blue => ([40, 80, 190], [0x55, 0x88, 0xff]),
    Team::Red => ([170, 40, 40], [0xff, 0x55, 0x55]),
  };
  let mut part =
    round([12.4, top, 620.15, 23.0], 2.0, (if me { MINE } else { back }, 0.5), (BLACK, 0.5, 1.0));
  part.marks.push(Mark::Fill { rect: [13.4, top + 1.0, 4.0, 21.0], colour: ink });
  part
}

/// In a mode of teams, the board draws the marks of the reference: the points of the red team at
/// the right edge of the scores and those of the blue team 80 units to their left, in the ink of
/// each team, then the rows of the blue team, then of the red team, then of the players with no
/// team, each group the most kills first, each row of a team in its colour with the band of its
/// ink, and the row of the player orange with the band of his team.
#[test]
fn a_mode_of_teams_shows_the_points_of_each_team_and_the_rows_of_blue_then_red_then_no_team() {
  let players = [
    Player { team: Some(Team::Red), ..player("Ann", 3, 0, 0) },
    Player { team: Some(Team::Blue), ..player("Bob", 1, 0, 0) },
    Player { role: 0, ..player("Cid", 4, 0, 0) },
    Player { team: Some(Team::Blue), ..player("Dan", 2, 0, 0) },
  ];
  let one = board(&players, 4, 0, "Quiet Harbor");
  assert_eq!(one.teams, Some(TeamPoints { blue: 0, red: 0 }));
  let parts = shown(&Board { teams: Some(TeamPoints { blue: 10, red: 0 }), ..one });
  let wanted = [
    text("Team DeathMatch \u{b7} Grey map", 18.0, 70.0, 13.0, SOFT),
    text("Time", 291.474_999_999_999_97, 46.0, 12.0, TIME),
    text("0:00", 325.474_999_999_999_97, 46.0, 16.0, SOFT),
    text("Quiet Harbor", 538.4, 46.0, 13.0, SOFT),
    text("Red 0", 587.4, 70.0, 14.0, [0xff, 0x55, 0x55]),
    text("Blue 10", 493.4, 70.0, 14.0, [0x55, 0x88, 0xff]),
  ];
  assert_eq!(parts[2..8], wanted);
  let rows: Vec<&Part> = parts.iter().skip(14).step_by(7).collect();
  let mut cid = row(175.0, false, [("", 0.0); 6], (WHITE, WHITE));
  let wanted = [
    side(100.0, true, Team::Blue),
    side(125.0, false, Team::Blue),
    side(150.0, false, Team::Red),
    cid.swap_remove(0),
  ];
  assert_eq!(rows, wanted.iter().collect::<Vec<_>>());
  let shown_names: Vec<&Part> = parts.iter().skip(16).step_by(7).collect();
  let tops = ["Dan", "Bob", "Ann", "Cid"].into_iter().zip([100.0, 125.0, 150.0, 175.0]);
  let wanted: Vec<Part> =
    tops.map(|(name, top)| text(name, 46.4, top + 17.0, 16.0, WHITE)).collect();
  assert_eq!(shown_names, wanted.iter().collect::<Vec<_>>());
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
