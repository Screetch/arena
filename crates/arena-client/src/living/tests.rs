use arena_sim::map::{Block, DUSK, Map};
use arena_sim::moves::Id;

use super::{Living, Piece};
use crate::menu::Quality;

/// The view of the steps of the scenery: the floor and the ponds of the left half of the map.
const VIEW: [f64; 4] = [0.0, 1100.0, 1600.0, 1000.0];

/// A plan of the feet of the fighters at each step.
type Plan = fn(u32, &mut Vec<[f64; 2]>);

/// A fighter runs right on the floor through the leaves at its left end.
fn run(step: u32, feet: &mut Vec<[f64; 2]>) {
  if step == 0 {
    feet.push([40.0, 1800.0]);
  } else if step <= 60 {
    feet[0][0] += 4.0;
  }
}

/// A fighter falls into the first pond, lands there, and wades through it.
fn pond(step: u32, feet: &mut Vec<[f64; 2]>) {
  if step == 0 {
    feet.push([550.0, 1700.0]);
  } else if step <= 10 {
    feet[0][1] += 10.0;
  } else if step > 12 && step <= 42 {
    feet[0][0] += 1.0;
  }
}

/// A fighter lands in the second pond and runs left out of it, and another runs out of the view.
fn pair(step: u32, feet: &mut Vec<[f64; 2]>) {
  if step == 0 {
    feet.extend([[1450.0, 1720.0], [2000.0, 1800.0]]);
  } else if step <= 8 {
    feet[0][1] += 10.0;
    feet[1][0] += 3.0;
  } else if step <= 30 {
    feet[0][0] -= 2.0;
    feet[1][0] -= 3.0;
  }
}

/// A fighter lands on a leaf and stands.
fn land(step: u32, feet: &mut Vec<[f64; 2]>) {
  if step == 0 {
    feet.push([65.0, 1760.0]);
  } else if step <= 4 {
    feet[0][1] += 10.0;
  }
}

/// Forty fighters land in the second pond at once, one stands out of the view, and one warps and
/// then walks.
fn crowd(step: u32, feet: &mut Vec<[f64; 2]>) {
  if step == 0 {
    feet.extend((0..40).map(|k| [1404.0 + 8.0 * f64::from(k), 1720.0]));
    feet.extend([[3000.0, 1800.0], [300.0, 1800.0]]);
  } else if step <= 8 {
    feet.iter_mut().take(40).for_each(|at| at[1] += 10.0);
  } else if step == 9 {
    feet[41][0] += 100.0;
  } else if step <= 20 {
    feet[41][0] += 2.0;
  }
}

/// A fighter runs left to the wall at the left of the map, and kicks the leaves against it.
fn west(step: u32, feet: &mut Vec<[f64; 2]>) {
  if step == 0 {
    feet.push([130.0, 1800.0]);
  } else if step <= 20 {
    feet[0][0] -= 4.0;
  }
}

fn movers(feet: &[[f64; 2]]) -> Vec<(Id, [f64; 2])> {
  feet.iter().zip(1..).map(|(&at, id)| (Id(id), at)).collect()
}

/// The scenery of `map` after the steps from 0 to `last` of `plan` under [`VIEW`].
fn played(map: &Map, plan: Plan, last: u32) -> Living {
  let (mut living, mut feet) = (Living::new(map), Vec::new());
  for step in 0..=last {
    plan(step, &mut feet);
    living.step(VIEW, movers(&feet));
  }
  living
}

/// The first three drops and ripples of `living`, and each leaf that moved, one line each.
fn state(living: &Living) -> Vec<String> {
  let mut lines = Vec::new();
  for drop in living.drops.iter().take(3) {
    let ([x, y], [across, fall]) = (drop.at, drop.speed);
    lines.push(format!("D {x:.6} {y:.6} {across:.6} {fall:.6}"));
  }
  for ripple in living.ripples.iter().take(3) {
    lines.push(format!("P {:.6} {} {}", ripple.x, ripple.age, ripple.small));
  }
  for (k, leaf) in living.leaves.iter().enumerate().filter(|(_, leaf)| leaf.air || !rests(leaf)) {
    let ([x, y], [across, fall]) = (leaf.at, leaf.speed);
    let (spin, air, character, age) = (leaf.spin, leaf.air, leaf.character, leaf.age);
    lines
      .push(format!("L {k} {x:.6} {y:.6} {across:.6} {fall:.6} {spin:.6} {air} {character} {age}"));
  }
  lines
}

/// Says whether `leaf` lies at its place at rest.
fn rests(leaf: &super::Leaf) -> bool {
  leaf.at.map(f64::to_bits) == leaf.home.map(f64::to_bits)
}

fn line(piece: &Piece) -> String {
  match piece {
    Piece::Letter(letter) => {
      let ([x, y], [red, green, blue]) = (letter.at, letter.colour);
      let baseline = if letter.baseline == super::Baseline::Middle { 'M' } else { 'B' };
      let (character, opacity) = (letter.character, letter.opacity);
      format!("T {character} {x:.6} {y:.6} {red} {green} {blue} {opacity:.6} {baseline}")
    }
    Piece::Fill(fill) => {
      let ([x, y, width, height], [red, green, blue]) = (fill.rect, fill.colour);
      let opacity = fill.opacity;
      format!("R {x:.6} {y:.6} {width:.6} {height:.6} {red} {green} {blue} {opacity:.6}")
    }
    Piece::Reflection(one) => format!("M {} {:.6} {:.6}", one.person, one.opacity, one.sway),
  }
}

/// The count of `pieces`, the sums of their x and of their y, and seven of them, from the first to
/// the last.
fn summary(pieces: &[Piece]) -> (usize, String, String, Vec<(usize, String)>) {
  let (mut across, mut down) = (0.0, 0.0);
  for piece in pieces {
    let [x, y] = match piece {
      Piece::Letter(letter) => letter.at,
      Piece::Fill(fill) => [fill.rect[0], fill.rect[1]],
      Piece::Reflection(one) => one.edge[0],
    };
    (across, down) = (across + x, down + y);
  }
  let count = pieces.len();
  let mut picked: Vec<usize> = (0..7).map(|k| k * (count - 1) / 6).collect();
  picked.dedup();
  let samples = picked.into_iter().map(|at| (at, line(&pieces[at]))).collect();
  (count, format!("{across:.6}"), format!("{down:.6}"), samples)
}

type Summary<'a> = (usize, &'a str, &'a str, [(usize, &'a str); 7]);

fn assert_summary(pieces: &[Piece], (count, across, down, samples): Summary<'_>, case: &str) {
  let samples: Vec<(usize, String)> =
    samples.iter().map(|&(at, text)| (at, text.to_owned())).collect();
  let want = (count, across.to_owned(), down.to_owned(), samples);
  assert_eq!(summary(pieces), want, "{case}");
}

fn quality(level: u8) -> Quality {
  [Quality::Low, Quality::Medium, Quality::High][usize::from(level - 1)]
}

/// What the scenery of Dusk Valley places from its solid parts: its ponds on the floor, a tuft on
/// each top of each column of grass, the bushes over some tufts, and the leaves at rest.
#[test]
fn the_scenery_of_dusk_valley_places_its_ponds_its_grass_its_bushes_and_its_leaves() {
  let living = Living::new(&DUSK);
  let ponds: Vec<String> = (living.ponds.iter())
    .map(|pond| format!("{} {} {:.6}", pond.left, pond.right, pond.seed))
    .collect();
  let want = ["400 700 0.345082", "1400 1740 0.463338", "2620 2920 0.473597", "3240 3620 0.018743"];
  assert_eq!(ponds, want);
  assert_eq!(living.columns.len(), 1600);
  assert_eq!(living.columns.iter().map(Vec::len).sum::<usize>(), 2661);
  let grassy = living.columns.iter().flatten().filter(|tuft| tuft.height > 0 && !tuft.hidden);
  assert_eq!(grassy.count(), 1542);
  let tufts = |column: usize| -> Vec<String> {
    (living.columns[column].iter())
      .map(|tuft| {
        let (y, seed, height, root, tip) = (tuft.y, tuft.seed, tuft.height, tuft.root, tuft.tip);
        format!("{y} {seed:.6} {height} {root} {tip} {} {}", tuft.colour, tuft.hidden)
      })
      .collect()
  };
  assert_eq!(tufts(100), ["1150 0.330493 5 , ' 0 false", "1800 0.364450 3 ' w 0 false"]);
  assert_eq!(tufts(233), ["1640 0.972205 5 ; w 1 false", "1800 0.230093 0 . ' 0 false"]);
  assert_eq!(tufts(700), ["1000 0.054943 1 ; \" 2 false"]);
  assert_eq!(tufts(1300), ["1754 0.593613 1 . \" 2 false"]);
  assert_eq!(tufts(1599), Vec::<String>::new());
  assert_eq!(living.bushes.len(), 146);
  let bushes: Vec<String> = (living.bushes.iter().take(3))
    .map(|bush| format!("{} {:?} {:.6}", bush.column, bush.parts, bush.seed))
    .collect();
  let floor = "[1800, 1800, 1800, 1800, 1800]";
  let want = [
    format!("24 {floor} 0.044666"),
    format!("30 {floor} 0.152075"),
    format!("49 {floor} 0.869764"),
  ];
  assert_eq!(bushes, want);
  assert_eq!(living.leaves.len(), 229);
  let leaves: Vec<String> = (living.leaves.iter().take(3))
    .map(|leaf| format!("{:?} {} {} {:.6}", leaf.at, leaf.character, leaf.colour, leaf.seed))
    .collect();
  assert_eq!(
    leaves,
    ["[59.0, 1800.0] , 2 0.526254", "[65.0, 1800.0] ~ 2 0.042912", "[86.0, 1800.0] ~ 0 0.994590"]
  );
}

/// The views, the times, the qualities and the summaries of the marks of the reference there.
const MARKS: [([f64; 4], f64, u8, Summary<'static>); 7] = [
  (
    [0.0, 1100.0, 1600.0, 1000.0],
    12.5,
    3,
    (
      3372,
      "3086400.699273",
      "5780239.400000",
      [
        (0, "R 0.000000 1830.000000 1600.000000 14.666667 3 5 10 0.013000"),
        (561, "R 444.000000 1799.000000 2.000000 26.553514 5 14 28 0.960000"),
        (1123, "T - 613.000000 1830.000000 29 58 92 1.000000 M"),
        (1685, "T | 800.292258 1794.800000 47 107 42 1.000000 B"),
        (2247, "T | 1034.475013 1494.800000 63 138 54 1.000000 B"),
        (2809, "T \" 1308.146343 1794.800000 90 168 69 1.000000 B"),
        (3371, "T ~ 1449.467388 1362.000000 138 90 43 1.000000 B"),
      ],
    ),
  ),
  (
    [300.0, 1100.0, 1600.0, 1000.0],
    12.5,
    1,
    (
      2477,
      "2728739.638839",
      "4143994.000000",
      [
        (0, "R 300.000000 1830.000000 1600.000000 14.666667 3 5 10 0.013000"),
        (412, "R 1582.000000 1799.000000 2.000000 46.143135 59 38 22 1.000000"),
        (825, "T - 1498.000000 1823.000000 29 58 92 1.000000 M"),
        (1238, "T \" 953.481600 1780.400000 47 107 42 1.000000 B"),
        (1650, "T v 1928.645528 1794.800000 63 138 54 1.000000 B"),
        (2063, "T % 1526.234145 1362.000000 34 72 42 1.000000 B"),
        (2476, "T ~ 1934.002920 1802.000000 138 90 43 1.000000 B"),
      ],
    ),
  ),
  (
    [2400.0, 900.0, 1600.0, 1000.0],
    3.25,
    2,
    (
      3406,
      "10855116.354134",
      "5332456.600000",
      [
        (0, "R 2400.000000 1830.000000 1600.000000 14.666667 3 5 10 0.013000"),
        (567, "R 3346.000000 1799.000000 2.000000 38.530918 5 14 28 0.960000"),
        (1135, "T = 2708.000000 1802.000000 169 216 255 1.000000 M"),
        (1702, "T , 2627.000000 1102.000000 63 138 54 1.000000 B"),
        (2270, "T ' 2441.000000 1802.000000 90 168 69 1.000000 B"),
        (2837, "T v 2822.480745 1080.400000 147 214 110 1.000000 B"),
        (3405, "T ~ 3998.000000 1713.000000 138 90 43 1.000000 B"),
      ],
    ),
  ),
  (
    [3000.0, 1300.0, 1200.0, 800.0],
    101.7,
    3,
    (
      2099,
      "7422854.363013",
      "3697250.400000",
      [
        (0, "R 3000.000000 1830.000000 1200.000000 14.666667 3 5 10 0.013000"),
        (349, "R 3366.000000 1799.000000 2.000000 47.807777 59 38 22 1.000000"),
        (699, "T - 3468.000000 1816.000000 29 58 92 1.000000 M"),
        (1049, "T ; 3732.164157 1794.800000 47 107 42 1.000000 B"),
        (1398, "T ' 3713.621439 1773.200000 63 138 54 1.000000 B"),
        (1748, "T | 3989.126111 1709.800000 90 168 69 1.000000 B"),
        (2098, "T , 4130.000000 1654.000000 138 90 43 1.000000 B"),
      ],
    ),
  ),
  (
    [1200.0, 800.0, 1600.0, 1000.0],
    777.25,
    3,
    (
      3192,
      "6362989.310019",
      "5012073.000000",
      [
        (0, "R 1394.000000 1799.000000 2.000000 4.000000 59 38 22 1.000000"),
        (531, "R 2678.000000 1799.000000 2.000000 30.466027 5 14 28 0.960000"),
        (1063, "T = 1428.000000 1802.000000 169 216 255 1.000000 M"),
        (1595, "T v 1286.154624 944.800000 63 138 54 1.000000 B"),
        (2127, "T v 1376.134192 1340.400000 90 168 69 1.000000 B"),
        (2659, "T # 1835.589237 1802.000000 34 72 42 1.000000 B"),
        (3191, "T , 2804.000000 1102.000000 138 90 43 1.000000 B"),
      ],
    ),
  ),
  (
    [0.0, 0.0, 1600.0, 1000.0],
    40.0,
    3,
    (
      409,
      "467819.467656",
      "386322.400000",
      [
        (0, "T , 902.000000 952.000000 47 107 42 1.000000 B"),
        (68, "T ; 1288.493780 930.400000 47 107 42 1.000000 B"),
        (136, "T ' 1031.000000 952.000000 63 138 54 1.000000 B"),
        (204, "T ; 927.366325 937.600000 90 168 69 1.000000 B"),
        (272, "T | 1201.883174 944.800000 90 168 69 1.000000 B"),
        (340, "T & 1250.029330 952.000000 34 72 42 1.000000 B"),
        (408, "T - 1319.000000 952.000000 232 184 58 1.000000 B"),
      ],
    ),
  ),
  (
    [-300.0, 1300.0, 1600.0, 1000.0],
    0.0,
    1,
    (
      1429,
      "1000700.759008",
      "2498537.400000",
      [
        (0, "R 0.000000 1830.000000 1300.000000 14.666667 3 5 10 0.013000"),
        (238, "R 540.000000 1799.000000 2.000000 47.373441 5 14 28 0.960000"),
        (476, "T . 608.000000 1809.000000 44 93 143 1.000000 M"),
        (714, "T \" 1280.257177 1787.600000 47 107 42 1.000000 B"),
        (952, "T ; 392.000000 1802.000000 90 168 69 1.000000 B"),
        (1190, "T % 986.241697 1502.000000 34 72 42 1.000000 B"),
        (1428, "T ~ 1319.000000 1802.000000 138 90 43 1.000000 B"),
      ],
    ),
  ),
];

/// The marks of the scenery at several views, times and qualities: the fog, the mist only at High,
/// the ponds, the grass of one column in two at Low, the bushes and the leaves, as the reference
/// draws them.
#[test]
fn the_marks_of_the_scenery_follow_the_view_the_time_and_the_quality() {
  let living = Living::new(&DUSK);
  for (view, time, level, want) in MARKS {
    let pieces = living.marks(view, time, quality(level).detail(), &[]);
    assert_summary(&pieces, want, &format!("{view:?} at {time} s, quality {level}"));
  }
}

/// The marks of the scenery after the steps of fighters under [`VIEW`], at 5 seconds and at High.
fn marked(living: &Living) -> Vec<Piece> {
  living.marks(VIEW, 5.0, Quality::High.detail(), &[])
}

/// A fighter that runs kicks up the leaves near its feet, which fly, turn and land again.
#[test]
fn a_fighter_that_runs_kicks_up_the_leaves_near_its_feet() {
  let living = played(&DUSK, run, 20);
  assert_eq!(
    state(&living),
    [
      "L 0 106.805878 1780.748289 1.604012 0.966752 23.921358 true , 19",
      "L 1 98.458956 1791.105952 1.308250 1.511892 17.116739 true ~ 19",
      "L 2 115.636192 1777.585524 1.763812 -0.404190 16.438615 true ~ 13",
      "L 3 129.140236 1785.187877 2.411107 -1.456018 7.251350 true , 7",
      "L 4 139.373714 1796.102403 4.101411 -1.838798 3.023317 true c 2",
    ]
  );
  assert_summary(
    &marked(&living),
    (
      3363,
      "3105871.864888",
      "5765826.130045",
      [
        (0, "R 0.000000 1830.000000 1600.000000 14.666667 3 5 10 0.013000"),
        (560, "R 442.000000 1799.000000 2.000000 26.190482 5 14 28 0.960000"),
        (1120, "T . 603.000000 1830.000000 29 58 92 1.000000 M"),
        (1681, "T , 902.000000 1802.000000 47 107 42 1.000000 B"),
        (2241, "T v 1031.000000 1502.000000 63 138 54 1.000000 B"),
        (2801, "T w 1151.000000 1802.000000 90 168 69 1.000000 B"),
        (3362, "T ~ 1448.000000 1362.000000 138 90 43 1.000000 B"),
      ],
    ),
    "run",
  );
}

/// A fighter that lands on leaves kicks them up on each side, and the leaf under its feet to the
/// right.
#[test]
fn a_fighter_that_lands_kicks_up_the_leaves_on_each_side() {
  assert_eq!(
    state(&played(&DUSK, land, 10)),
    [
      "L 0 54.543207 1788.833760 -0.820109 -1.793248 -1.667956 true , 5",
      "L 1 67.398769 1791.559461 0.441405 -1.248108 2.262228 true ~ 5",
      "L 2 94.182555 1788.579048 1.505698 -1.844190 5.196951 true ~ 5",
    ]
  );
}

/// The leaves that a fighter kicks against a wall bounce off it and land at its foot.
#[test]
fn the_leaves_that_fly_against_a_wall_land_at_its_foot() {
  assert_eq!(
    state(&played(&DUSK, west, 12)),
    [
      "L 1 61.804528 1797.223982 -3.195472 -2.776018 -1.439520 true ~ 1",
      "L 2 69.948477 1785.034857 -2.409840 -1.944190 -5.218365 true ~ 6",
      "L 3 79.405396 1779.174273 -2.249033 -0.793248 -10.945885 true , 11",
      "L 4 115.359511 1785.170814 -1.149744 -0.248108 -6.744321 true c 11",
    ]
  );
  assert_eq!(
    state(&played(&DUSK, west, 40)),
    [
      "L 0 58.440754 1800.000000 0.000000 0.000000 -7.270569 false - 20",
      "L 1 44.734900 1800.000000 0.000000 0.000000 -15.473797 false , 27",
      "L 2 45.385696 1800.000000 0.000000 0.000000 -12.172844 false c 30",
      "L 3 52.811918 1800.000000 0.000000 0.000000 -20.664301 false - 30",
      "L 4 107.026516 1800.000000 0.000000 0.000000 -11.161956 false c 24",
    ]
  );
}

/// A fighter that lands in a pond splashes it with 8 drops and a ripple, and one that wades
/// through it splashes it every 3 steps, with 4 drops: the drops fall back, ring small ripples
/// at times, and the ripples age.
#[test]
fn a_fighter_splashes_a_pond_when_it_lands_in_it_and_while_it_wades() {
  let living = played(&DUSK, pond, 20);
  assert_eq!((living.drops.len(), living.ripples.len()), (20, 4));
  assert_eq!(
    state(&living),
    [
      "D 544.906565 1781.887203 -0.643763 -0.621422",
      "D 558.180562 1797.214198 0.641585 1.081578",
      "D 539.054377 1795.243772 -1.081572 0.862641",
      "P 550.000000 9 false",
      "P 552.000000 6 false",
      "P 555.000000 3 false",
    ]
  );
  assert_summary(
    &marked(&living),
    (
      3393,
      "3122367.085031",
      "5819696.459420",
      [
        (0, "R 0.000000 1830.000000 1600.000000 14.666667 3 5 10 0.013000"),
        (565, "R 452.000000 1799.000000 2.000000 28.093384 5 14 28 0.960000"),
        (1130, "T . 523.000000 1837.000000 29 58 92 1.000000 M"),
        (1696, "T | 866.519279 1787.600000 47 107 42 1.000000 B"),
        (2261, "T ' 1007.222705 1794.800000 63 138 54 1.000000 B"),
        (2826, "T ; 1151.000000 1502.000000 90 168 69 1.000000 B"),
        (3392, "T ~ 1448.000000 1362.000000 138 90 43 1.000000 B"),
      ],
    ),
    "pond",
  );
}

/// A fighter that lands in a pond and runs out of it splashes it and kicks the leaves of its bank,
/// and a fighter out of the view moves nothing.
#[test]
fn a_fighter_out_of_the_view_moves_nothing() {
  let living = played(&DUSK, pair, 30);
  assert_eq!((living.drops.len(), living.ripples.len()), (28, 10));
  assert_eq!(
    state(&living),
    [
      "D 1423.875944 1799.390140 -0.963151 3.218578",
      "D 1461.814372 1790.021274 0.521315 2.772442",
      "D 1461.487627 1790.879133 0.556289 2.813292",
      "P 1448.000000 21 false",
      "P 1442.000000 18 false",
      "P 1436.000000 15 false",
      "L 74 1385.000000 1800.000000 -2.595081 -2.371532 0.000000 true , 0",
    ]
  );
  assert_summary(
    &marked(&living),
    (
      3412,
      "3175562.603928",
      "5853869.009699",
      [
        (0, "R 0.000000 1830.000000 1600.000000 14.666667 3 5 10 0.013000"),
        (568, "R 458.000000 1799.000000 2.000000 29.430256 5 14 28 0.960000"),
        (1137, "T ~ 558.000000 1837.000000 29 58 92 1.000000 M"),
        (1705, "T , 833.000000 1642.000000 47 107 42 1.000000 B"),
        (2274, "T ; 998.000000 1802.000000 63 138 54 1.000000 B"),
        (2842, "T v 1141.388216 1773.200000 90 168 69 1.000000 B"),
        (3411, "T ~ 1448.000000 1362.000000 138 90 43 1.000000 B"),
      ],
    ),
    "pair",
  );
}

/// Forty fighters that land in a pond at once throw at most 240 drops, a fighter that warps kicks
/// nothing at its warp, and a fighter far out of the view moves nothing.
#[test]
fn the_air_holds_at_most_240_drops() {
  let living = played(&DUSK, crowd, 12);
  assert_eq!((living.drops.len(), living.ripples.len()), (240, 34));
  assert_eq!(
    state(&living),
    [
      "D 1403.054621 1790.415734 -0.726724 -2.541422",
      "D 1408.046539 1795.524733 0.724266 -0.838422",
      "D 1400.023430 1794.867924 -1.220953 -1.057359",
      "P 1404.000000 3 false",
      "P 1412.000000 3 false",
      "P 1420.000000 3 false",
      "L 13 388.187219 1796.389210 1.071291 -1.695395 1.065035 true c 2",
      "L 74 1379.225420 1792.108721 -1.846840 -2.410426 -3.485414 true , 3",
    ]
  );
  assert_summary(
    &marked(&living),
    (
      3699,
      "3615076.578464",
      "6369010.664362",
      [
        (0, "R 0.000000 1830.000000 1600.000000 14.666667 3 5 10 0.013000"),
        (616, "R 554.000000 1799.000000 2.000000 44.321684 5 14 28 0.960000"),
        (1232, "T - 1588.000000 1830.000000 29 58 92 1.000000 M"),
        (1849, "T / 307.571218 1130.400000 47 107 42 1.000000 B"),
        (2465, "T | 755.420848 1634.800000 63 138 54 1.000000 B"),
        (3081, "T | 1060.781925 1787.600000 90 168 69 1.000000 B"),
        (3698, "T ~ 1448.000000 1362.000000 138 90 43 1.000000 B"),
      ],
    ),
    "crowd",
  );
}

/// A floor, and a slab 14 units over its left part.
const SLAB: Map = Map {
  blocks: &[
    Block { x: 0, y: 1800, width: 4800, height: 200 },
    Block { x: 0, y: 1780, width: 400, height: 6 },
  ],
  ramps: &[],
  ..DUSK
};

/// A fighter runs right under the slab of [`SLAB`].
fn under(step: u32, feet: &mut Vec<[f64; 2]>) {
  if step == 0 {
    feet.push([20.0, 1800.0]);
  } else if step <= 45 {
    feet[0][0] += 4.0;
  }
}

/// A leaf that rises into a solid part stops rising under it.
#[test]
fn a_leaf_that_rises_into_a_solid_part_stops_under_it() {
  let (mut living, mut feet, mut flew) = (Living::new(&SLAB), Vec::new(), false);
  for step in 0..=120 {
    under(step, &mut feet);
    living.step(VIEW, movers(&feet));
    let low = living.leaves.iter().filter(|leaf| leaf.home[1] > 1790.0 && leaf.home[0] < 250.0);
    for leaf in low {
      flew |= leaf.air;
      assert!(leaf.at[1] >= 1786.0, "{leaf:?}");
    }
  }
  assert!(flew);
}

/// A floor that ends at a ledge over the void.
const LEDGE: Map =
  Map { blocks: &[Block { x: 0, y: 1800, width: 300, height: 200 }], ramps: &[], ..DUSK };

/// A fighter runs right to the ledge of [`LEDGE`].
fn ledge(step: u32, feet: &mut Vec<[f64; 2]>) {
  if step == 0 {
    feet.push([150.0, 1800.0]);
  } else if step <= 37 {
    feet[0][0] += 4.0;
  }
}

/// A leaf that falls out of the world goes back to its place at rest, and a floor with no pond
/// holds none.
#[test]
fn a_leaf_that_falls_out_of_the_world_goes_back_to_its_place() {
  let (mut living, mut feet, mut fell) = (Living::new(&LEDGE), Vec::new(), Vec::new());
  assert!(living.ponds.is_empty());
  for step in 0..=300 {
    ledge(step, &mut feet);
    living.step(VIEW, movers(&feet));
    fell.extend((0..living.leaves.len()).filter(|&k| living.leaves[k].at[1] > 1900.0));
  }
  assert!(!fell.is_empty());
  for k in fell {
    let leaf = living.leaves[k];
    assert!(!leaf.air && rests(&leaf), "{leaf:?}");
  }
}

/// A floor with a gap after the first part of the first pond, and a stone 5 units over the floor
/// of that pond, 3 units wide.
const STONE: Map = Map {
  blocks: &[
    Block { x: 0, y: 1800, width: 600, height: 200 },
    Block { x: 610, y: 1800, width: 4190, height: 200 },
    Block { x: 439, y: 1795, width: 3, height: 2 },
  ],
  ramps: &[],
  ..DUSK
};

/// A pond ends at the first gap of the floor in its part, and a bush whose next column is the
/// floor of a pond makes no bush.
#[test]
fn a_pond_ends_at_a_gap_and_a_bush_stops_at_its_water() {
  let living = Living::new(&STONE);
  let ponds: Vec<[f64; 2]> = living.ponds.iter().map(|pond| [pond.left, pond.right]).collect();
  assert_eq!(ponds.len(), 4);
  assert_eq!(ponds[0].map(f64::to_bits), [400.0, 600.0].map(f64::to_bits));
  let stone: Vec<(i32, usize, bool)> =
    living.columns[146].iter().map(|tuft| (tuft.y, tuft.height, tuft.hidden)).collect();
  assert_eq!(stone, [(1795, 3, false), (1800, 0, false)]);
  let next: Vec<(i32, usize)> =
    living.columns[147].iter().map(|tuft| (tuft.y, tuft.height)).collect();
  assert_eq!(next, [(1800, 0)]);
  assert!(living.bushes.iter().all(|bush| bush.column != 146));
}

/// A ripple of a pond out of the view shows no character.
#[test]
fn a_ripple_out_of_the_view_shows_nothing() {
  let living = played(&DUSK, pond, 20);
  let marks = living.marks([1000.0, 1700.0, 200.0, 200.0], 5.0, Quality::High.detail(), &[]);
  let rings = marks.iter().filter(
    |piece| matches!(piece, Piece::Letter(letter) if ['(', ')', 'o'].contains(&letter.character)),
  );
  assert_eq!(rings.count(), 0);
  assert!(!living.ripples.is_empty());
}

/// The reflection of each fighter near a pond, as a line: its fighter, its opacity, its sway, the
/// count of the points of its edge, and five of them.
fn reflected(pieces: &[Piece]) -> Vec<String> {
  let point = |[x, y]: [f64; 2]| format!("{x:.6},{y:.6}");
  (pieces.iter())
    .filter_map(|piece| match piece {
      Piece::Reflection(one) => Some(one),
      _ => None,
    })
    .map(|one| {
      let (edge, count) = (&one.edge, one.edge.len());
      let picked = [0, 1, count / 2, count - 2, count - 1].map(|at| point(edge[at]));
      assert_eq!(one.floor.to_bits(), 1800.0_f64.to_bits());
      format!("{} {:.6} {:.6} {count} {}", one.person, one.opacity, one.sway, picked.join(" "))
    })
    .collect()
}

/// A fighter near a pond shows its reflection there, fainter as it rises, up to 160 units over the
/// floor and down to 8 units under it, and a pond out of the view or far from a fighter shows none.
#[test]
fn a_fighter_near_a_pond_shows_its_reflection_in_its_water() {
  let living = Living::new(&DUSK);
  let near = living.marks(
    VIEW,
    12.5,
    Quality::High.detail(),
    &[
      ([550.0, 1800.0], 1.0),
      ([500.0, 1700.0], 0.5),
      ([380.0, 1650.0], 1.0),
      ([690.0, 1808.0], 1.0),
      ([690.0, 1809.0], 1.0),
      ([900.0, 1800.0], 1.0),
      ([1450.0, 1760.0], 1.0),
      ([1600.0, 1641.0], 1.0),
      ([1600.0, 1640.0], 1.0),
      ([3000.0, 1800.0], 1.0),
    ],
  );
  assert_eq!(
    reflected(&near),
    [
      "0 0.500000 -0.441371 78 400.000000,1800.000000 400.000000,1800.000000 552.000000,1842.094543 700.000000,1800.000000 700.000000,1800.000000",
      "1 0.093750 -0.504365 78 400.000000,1800.000000 400.000000,1800.000000 552.000000,1842.094543 700.000000,1800.000000 700.000000,1800.000000",
      "2 0.031250 -0.878996 78 400.000000,1800.000000 400.000000,1800.000000 552.000000,1842.094543 700.000000,1800.000000 700.000000,1800.000000",
      "3 0.500000 0.609102 78 400.000000,1800.000000 400.000000,1800.000000 552.000000,1842.094543 700.000000,1800.000000 700.000000,1800.000000",
      "6 0.375000 0.987988 88 1400.000000,1800.000000 1400.000000,1800.000000 1572.000000,1837.535450 1740.000000,1800.000000 1740.000000,1800.000000",
      "7 0.003125 1.401157 88 1400.000000,1800.000000 1400.000000,1800.000000 1572.000000,1837.535450 1740.000000,1800.000000 1740.000000,1800.000000",
      "8 0.000000 1.401157 88 1400.000000,1800.000000 1400.000000,1800.000000 1572.000000,1837.535450 1740.000000,1800.000000 1740.000000,1800.000000",
    ]
  );
  let view = [2400.0, 1100.0, 1600.0, 1000.0];
  let far = living.marks(
    view,
    3.25,
    Quality::Low.detail(),
    &[([2700.0, 1790.0], 0.8), ([3300.0, 1800.0], 1.0)],
  );
  assert_eq!(
    reflected(&far),
    [
      "0 0.375000 -1.339070 78 2620.000000,1800.000000 2620.000000,1800.000000 2772.000000,1839.108146 2920.000000,1800.000000 2920.000000,1800.000000",
      "1 0.500000 0.461295 98 3240.000000,1800.000000 3240.000000,1800.000000 3432.000000,1836.657842 3620.000000,1800.000000 3620.000000,1800.000000",
    ]
  );
  let away = living.marks(
    [2000.0, 1100.0, 1600.0, 1000.0],
    3.25,
    Quality::High.detail(),
    &[([1700.0, 1800.0], 1.0)],
  );
  assert_eq!(reflected(&away), Vec::<String>::new());
  let first =
    near.iter().find(|piece| matches!(piece, Piece::Reflection(_))).expect("a reflection");
  let want = (
    1,
    "400.000000".to_owned(),
    "1800.000000".to_owned(),
    vec![(0, "M 0 0.500000 -0.441371".to_owned())],
  );
  assert_eq!(summary(std::slice::from_ref(first)), want);
}
