//! The ground of Dusk Valley: earth, whose colour a seeded generator paints once at each unit of
//! the map, so that each client draws the same ground.

use arena_sim::map::Map;

/// The colours of the earth, in sRGB: the body, the band of humus under the top, the top, the dark
/// and the light spots, the stones and the roots.
const INKS: [[u8; 3]; 7] = [
  [0x6b, 0x4a, 0x30],
  [0x56, 0x3a, 0x25],
  [0xa8, 0x7a, 0x48],
  [0x46, 0x30, 0x1f],
  [0x8a, 0x64, 0x40],
  [0x8d, 0x85, 0x79],
  [0x33, 0x23, 0x1a],
];

/// An ink of [`INKS`], by its place there.
#[derive(Clone, Copy)]
enum Ink {
  Body,
  Humus,
  Top,
  Dark,
  Light,
  Stone,
  Root,
}

/// The seed of the generator of the spots, the stones and the roots.
const SEED: u64 = 9137;
/// The spots that the generator tries.
const SPOTS: u32 = 20000;
/// The mean gap between two roots of a block, in units.
const ROOTS: f64 = 90.0;
/// The height of the band of the top of a block, and the most height of the band of humus under
/// it.
const TOP: i32 = 3;
const HUMUS: i32 = 4;

/// The colour of each unit of a map of earth, row by row: 0 where no solid part stands, else 1 and
/// the place of its ink in [`INKS`].
pub(crate) struct Earth {
  map: Map,
  inks: Vec<u8>,
}

impl Earth {
  /// Paints the earth of `map`: the body of each solid part, the band of humus and the band of the
  /// top of each block, then the spots, the stones and the roots, each only where the earth under
  /// it is deep. The slope has no band.
  pub(crate) fn new(map: &Map) -> Self {
    let area = usize::try_from(map.width * map.height).unwrap_or(0);
    let mut earth = Self { map: *map, inks: vec![0; area] };
    for block in map.blocks {
      earth.fill(Ink::Body, [block.x, block.y, block.width, block.height]);
    }
    for ramp in map.ramps {
      let (top, bottom) = (ramp.from.y.min(ramp.to.y), ramp.from.y.max(ramp.to.y));
      for x in ramp.from.x..ramp.to.x {
        for y in (top..bottom).filter(|&y| ramp.contains(x.into(), y.into())) {
          earth.fill(Ink::Body, [x, y, 1, 1]);
        }
      }
    }
    for block in map.blocks {
      earth.fill(Ink::Humus, [block.x, block.y + TOP, block.width, HUMUS.min(block.height - TOP)]);
    }
    for block in map.blocks {
      earth.fill(Ink::Top, [block.x, block.y, block.width, TOP]);
    }
    earth.mark(&mut Seed(SEED));
    earth
  }

  /// The map of the earth.
  pub(crate) fn map(&self) -> &Map {
    &self.map
  }

  /// The colour of the earth at the point (x, y), or none where no solid part stands.
  pub(crate) fn at(&self, x: f64, y: f64) -> Option<[u8; 3]> {
    let inside = (0.0..f64::from(self.map.width)).contains(&x)
      && (0.0..f64::from(self.map.height)).contains(&y);
    let ink = inside.then(|| self.inks[self.index(unit(x), unit(y))])?;
    INKS.get(usize::from(ink).checked_sub(1)?).copied()
  }

  /// Places the spots, the stones and the roots, as `seed` draws them.
  fn mark(&mut self, seed: &mut Seed) {
    let world = [self.map.width, self.map.height].map(f64::from);
    for _ in 0..SPOTS {
      let (x, y, kind) = (unit(seed.next() * world[0]), unit(seed.next() * world[1]), seed.next());
      if !self.map.hit(x.into(), y.into()) {
        continue;
      }
      if kind < 0.4 {
        let ink = if seed.next() < 0.6 { Ink::Dark } else { Ink::Light };
        self.dab(ink, [x, y, 6 + unit(seed.next() * 20.0), 2]);
      } else if kind < 0.7 {
        self.dab(Ink::Dark, [x, y, 3, 3]);
      } else {
        let side = 3 + unit(seed.next() * 4.0);
        self.dab(Ink::Stone, [x, y, side, side - 1]);
        self.dab(Ink::Dark, [x, y + side - 1, side, 1]);
      }
    }
    for block in self.map.blocks {
      let mut x = f64::from(block.x + 10) + seed.next() * 60.0;
      while x < f64::from(block.x + block.width - 10) {
        let (mut root, mut depth) = (unit(x), block.y + HUMUS);
        for _ in 0..4 + unit(seed.next() * 9.0) {
          self.dab(Ink::Root, [root, depth, 1, 2]);
          depth += 2;
          root += unit((seed.next() * 2.0 - 1.0 + 0.5).floor());
          if seed.next() < 0.2 {
            let side = if seed.next() < 0.5 { -2 } else { 1 };
            self.dab(Ink::Root, [root + side, depth, 2, 1]);
          }
        }
        x += ROOTS * (0.4 + seed.next() * 1.2);
      }
    }
  }

  /// Fills the rectangle `[x, y, width, height]` with `ink` when its four corners lie on deep
  /// earth, solid there and 4 units above.
  fn dab(&mut self, ink: Ink, [x, y, width, height]: [i32; 4]) {
    let deep =
      |x: i32, y: i32| self.map.hit(x.into(), y.into()) && self.map.hit(x.into(), (y - 4).into());
    let (right, bottom) = (x + width - 1, y + height - 1);
    if deep(x, y) && deep(right, y) && deep(x, bottom) && deep(right, bottom) {
      self.fill(ink, [x, y, width, height]);
    }
  }

  /// Fills the part of the rectangle `[x, y, width, height]` that lies in the map with `ink`.
  fn fill(&mut self, ink: Ink, [x, y, width, height]: [i32; 4]) {
    for row in y.max(0)..(y + height).min(self.map.height) {
      for column in x.max(0)..(x + width).min(self.map.width) {
        let at = self.index(column, row);
        self.inks[at] = ink as u8 + 1;
      }
    }
  }

  fn index(&self, x: i32, y: i32) -> usize {
    usize::try_from(y * self.map.width + x).unwrap_or(0)
  }
}

/// The generator of the earth: a Lehmer generator, whose draws lie from 0 to 1.
struct Seed(u64);

impl Seed {
  fn next(&mut self) -> f64 {
    self.0 = self.0 * 16807 % 2_147_483_647;
    whole(self.0) / 2_147_483_647.0
  }
}

#[expect(clippy::cast_precision_loss, reason = "a state of the generator is under 2^31")]
fn whole(value: u64) -> f64 {
  value as f64
}

#[expect(
  clippy::cast_possible_truncation,
  reason = "each caller gives a value in a map, far under 2^31, which floors to its unit"
)]
fn unit(value: f64) -> i32 {
  value.floor() as i32
}

#[cfg(test)]
mod tests {
  use arena_sim::map::DUSK;

  use super::Earth;

  /// The earth of Dusk Valley holds the band of the top, the band of humus, the body, the dark
  /// and the light spots, the stones and the roots where the seeded generator of the drawing
  /// that the expected values come from paints them, on the blocks and on the slope, which has no
  /// band, and nothing out of the solid parts and out of the world.
  #[test]
  fn the_earth_holds_each_colour_where_its_generator_paints_it() {
    let earth = Earth::new(&DUSK);
    let (top, humus, body) = ([168, 122, 72], [86, 58, 37], [107, 74, 48]);
    let (dark, light, stone, root) = ([70, 48, 31], [138, 100, 64], [141, 133, 121], [51, 35, 26]);
    let cases = [
      ([1000, 1800], Some(top)),
      ([1000, 1803], Some(humus)),
      ([1040, 1804], Some(root)),
      ([1157, 1804], Some(dark)),
      ([1000, 1807], Some(body)),
      ([1327, 1810], Some(light)),
      ([1243, 1818], Some(stone)),
      ([631, 1644], Some(root)),
      ([740, 1653], Some(stone)),
      ([627, 1667], Some(light)),
      ([4022, 1700], Some(body)),
      ([4067, 1700], Some(stone)),
      ([4067, 1702], Some(dark)),
      ([4056, 1716], Some(light)),
      ([3800, 1700], None),
      ([-1, 1900], None),
      ([4800, 1900], None),
    ];
    for ([x, y], colour) in cases {
      assert_eq!(earth.at(f64::from(x) + 0.5, f64::from(y) + 0.5), colour, "({x}, {y})");
    }
  }
}
