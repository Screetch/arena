//! The packs that a world places, and their takes, with the values of the rules as plain numbers.

use super::super::tests::{fighter, fighting};
use super::{Pack, PackKind, Placing, Take};
use crate::map::{Block, FIRST, Map};
use crate::moves::{Id, Line, Seeded, Start, World};

const ME: Id = Id(1);

/// A world on `map` that places packs as `placing` says, with the fighter [`ME`] at `feet` with
/// `life`, when it has feet.
fn world(
  map: Map,
  placing: Placing,
  seed: u32,
  fighter_at: Option<([f64; 2], u32)>,
) -> World<Seeded> {
  let mut world = World::new(map, Seeded::new(seed));
  world.place(placing);
  if let Some(([x, y], life)) = fighter_at {
    fighting(&mut world, ME, 1);
    let me = fighter(&mut world.state);
    (me.x, me.y, me.life) = (x, y, life);
  }
  world
}

fn points(world: &World<Seeded>) -> Vec<(u32, PackKind, i32, i32)> {
  world.packs().iter().map(|pack| (pack.id, pack.kind, pack.x, pack.y)).collect()
}

/// The packs that stand at the end of each second, from 1 to `seconds`.
fn seconds(world: &mut World<Seeded>, seconds: usize) -> Vec<Vec<(u32, PackKind, i32, i32)>> {
  (0..seconds)
    .map(|_| {
      for _ in 0..40 {
        world.frame();
      }
      points(world)
    })
    .collect()
}

fn each(kind: PackKind, points: &[(i32, i32)]) -> Vec<(u32, PackKind, i32, i32)> {
  (0..).zip(points).map(|(id, &(x, y))| (id, kind, x, y)).collect()
}

#[test]
fn the_spots_get_a_heal_at_the_first_check_and_none_before() {
  let mut world = world(FIRST, Placing::Spots, 1, None);
  for _ in 0..39 {
    world.frame();
  }
  assert_eq!(points(&world), []);
  let spots = [(700, 1615), (1500, 1335), (2700, 1075), (3300, 925), (4400, 1595)];
  world.frame();
  let mut got = vec![points(&world)];
  got.extend(seconds(&mut world, 2));
  assert_eq!(
    got,
    [each(PackKind::Heal, &spots), each(PackKind::Heal, &spots), each(PackKind::Heal, &spots)]
  );
}

#[test]
fn the_air_gets_ten_packs_of_its_kind_from_the_chance_of_the_world() {
  let heals = [
    (3009, 5),
    (4648, 562),
    (2941, 1441),
    (2185, 977),
    (666, 807),
    (1188, 308),
    (2347, 134),
    (1894, 1534),
    (1372, 381),
    (205, 854),
  ];
  let dooms = [
    (56, 123),
    (4689, 1398),
    (2502, 811),
    (2237, 479),
    (2655, 1459),
    (1237, 311),
    (3667, 1036),
    (946, 735),
    (1407, 1069),
    (1188, 1755),
  ];
  for (kind, seed, expected) in [(PackKind::Heal, 1, heals), (PackKind::Doom, 7, dooms)] {
    let mut world = world(FIRST, Placing::Air(kind), seed, None);
    let expected = each(kind, &expected);
    assert_eq!(seconds(&mut world, 3), [expected.clone(), expected.clone(), expected], "{kind:?}");
  }
}

/// A map 600 wide, with a floor, holds no spot, so its spots are heals in the air.
#[test]
fn a_map_with_no_spot_places_heals_in_the_air() {
  const NARROW: Map = Map {
    width: 600,
    height: 2000,
    blocks: &[Block { x: 0, y: 1800, width: 600, height: 200 }],
    ramps: &[],
    ..FIRST
  };
  let mut world = world(NARROW, Placing::Spots, 1, None);
  let got = seconds(&mut world, 1).remove(0);
  assert_eq!(got.len(), 10);
  assert!(
    got.iter().all(|&(_, kind, x, y)| kind == PackKind::Heal && !NARROW.hit(x.into(), y.into()))
  );
}

/// The takes of the fighter at the spot 700 of the first map with `life`, each with its step and
/// the life after it, over the first 700 steps.
fn takes(life: u32) -> Vec<(u64, Take, u32)> {
  let mut world = world(FIRST, Placing::Spots, 1, Some(([700.0, 1640.0], life)));
  let mut got = Vec::new();
  for step in 1..=700 {
    for start in world.frame() {
      if let Start::Take(take) = start {
        got.push((step, take, world.fighters()[&ME].life));
      }
    }
  }
  got
}

#[test]
fn a_heal_gives_fifty_life_up_to_the_most_and_its_spot_waits_fifteen_checks() {
  let pack = |id| Pack { id, kind: PackKind::Heal, x: 700, y: 1615 };
  let take = |id| Take { pack: pack(id), by: ME };
  assert_eq!(takes(30), [(40, take(0), 80), (680, take(5), 100)]);
  assert_eq!(takes(90), [(40, take(0), 100), (680, take(5), 100)]);
  assert_eq!(takes(100), [(40, take(0), 100), (680, take(5), 100)]);
}

#[test]
fn a_doom_puts_the_life_at_zero_logs_its_line_and_the_air_gets_a_pack_again() {
  let mut world = world(FIRST, Placing::Air(PackKind::Doom), 7, Some(([1188.0, 1800.0], 100)));
  for _ in 0..39 {
    world.frame();
  }
  let pack = Pack { id: 9, kind: PackKind::Doom, x: 1188, y: 1755 };
  let line = Line::Doomed(ME);
  assert_eq!(world.frame(), [Start::Take(Take { pack, by: ME }), Start::Line(line)]);
  assert_eq!((line.subject(), line.verb(), line.object()), (Some(ME), "may R.I.P", None));
  assert_eq!((world.fighters()[&ME].life, world.packs().len()), (0, 9));
  for _ in 0..40 {
    world.frame();
  }
  assert_eq!(world.packs().last().map(|pack| (pack.id, pack.x, pack.y)), Some((10, 915, 287)));
}

/// A take plays the clip of its pack from its frame 2, and ends before its last frame.
#[test]
fn a_take_plays_until_the_last_frame_of_its_pack() {
  let mut world = world(FIRST, Placing::Spots, 1, Some(([700.0, 1640.0], 30)));
  let mut frames = Vec::new();
  for _ in 0..70 {
    world.frame();
    frames.extend(world.takes().iter().map(|taking| (taking.pack.id, taking.clip.frame())));
  }
  assert_eq!(frames, (2..=29).map(|frame| (0, frame)).collect::<Vec<_>>());
  let clip = Pack { id: 0, kind: PackKind::Doom, x: 1, y: 2 }.clip();
  assert_eq!(
    (clip.frame(), clip.frames(), clip.playing(), clip.x, clip.y),
    (1, 31, false, 1.0, 2.0)
  );
}

/// A map where the fighter stands on a ledge at y 1600 from x 720, and a column at x 700 puts the
/// spot of the x 700 at `spot`.
fn ledge(spot: i32) -> Map {
  let blocks = vec![
    Block { x: 690, y: spot + 25, width: 20, height: 2000 - spot - 25 },
    Block { x: 720, y: 1600, width: 280, height: 400 },
  ];
  Map { width: 1000, height: 2000, blocks: blocks.leak(), ramps: &[], ..FIRST }
}

/// A fighter takes a pack that stands less than 40 from its feet in x, and over its feet by less
/// than 100.
#[test]
fn a_fighter_takes_a_pack_only_inside_its_reach() {
  let taken = |map: Map, x: f64| {
    let mut world = world(map, Placing::Spots, 1, Some(([x, 1600.0], 30)));
    for _ in 0..40 {
      world.frame();
    }
    world.packs().is_empty()
  };
  let cases = [
    (1500, 735.0, false),
    (1501, 735.0, true),
    (1599, 735.0, true),
    (1600, 735.0, false),
    (1550, 739.9, true),
    (1550, 740.0, false),
  ];
  for (spot, x, expected) in cases {
    assert_eq!(taken(ledge(spot), x), expected, "spot {spot}, x {x}");
  }
}

#[test]
fn a_world_from_a_copy_of_its_state_places_and_takes_the_same_packs() {
  let mut source = world(FIRST, Placing::Spots, 1, Some(([700.0, 1640.0], 30)));
  for _ in 0..30 {
    source.frame();
  }
  let mut copy = World::from_state(FIRST, source.state().clone());
  for step in 0..700 {
    assert_eq!(copy.frame(), source.frame(), "step {step}");
    assert_eq!(copy.state(), source.state(), "step {step}");
  }
}
