//! The scenery that lives on the floor of Dusk Valley, in characters: the grass and the bushes on
//! the top of each solid part, which the wind bends, the leaves that a fighter kicks up when it
//! runs or lands near them, the ponds of the floor with their bank, their water, their reeds,
//! their splashes, their ripples and the reflection of each fighter near them, and the fog with
//! its mist over the floor.
//!
//! These are marks of the client alone. The fighters that the client shows move them, and no rule
//! of the world, no intent and nothing that the server holds reads them.

use std::collections::HashMap;

use arena_sim::map::Map;
use arena_sim::moves::Id;
use libm::{ceil, cos, floor, pow, sin};

use crate::backdrop::hash;
use crate::menu::Detail;

/// The height in units of the map of the characters for which each shape of the scenery was
/// drawn. A view writes a shape with smaller characters, so that it keeps its size.
pub const CELL: f64 = 9.0;
/// The height of a character of the scenery in a near view, in units of the map.
const FINEST: f64 = 2.0;
/// The fewest pixels that a character of the scenery holds on the screen.
const LEAST: f64 = 4.0;
/// The units between two columns of grass.
const STEP: f64 = 3.0;
/// The most characters of a blade of grass.
const GRASS_MOST: f64 = 5.0;
const GRASS_INK: [[u8; 3]; 4] =
  [[0x2f, 0x6b, 0x2a], [0x3f, 0x8a, 0x36], [0x5a, 0xa8, 0x45], [0x93, 0xd6, 0x6e]];
/// The chance that a tuft of grass starts a bush.
const BUSH: f64 = 0.09;
const BUSH_INK: [[u8; 3]; 3] = [[0x22, 0x48, 0x2a], [0x33, 0x6b, 0x33], [0x5a, 0x9a, 0x46]];
const WIND: f64 = 0.55;
const WIND_SPEED: f64 = 1.1;
const GUST: f64 = 0.6;
/// The units that a character of a blade moves for each unit of its bend.
const SWAY: f64 = 2.2;
/// The units between two rows of a shape: the rows of a blade, of a reed and of a bush.
const ROW: f64 = CELL * 0.8;
/// The y of the floor, where the ponds lie.
const FLOOR: i32 = 1800;
/// The start and the width of the part of the floor where each pond lies.
const PONDS: [[i32; 2]; 4] = [[400, 300], [1400, 340], [2620, 300], [3240, 380]];
/// The deepest point of a pond, in units under the floor.
const POND_DEPTH: f64 = 48.0;
/// The units between two rows of the water.
const POND_ROW: f64 = 7.0;
const BANK: [u8; 3] = [0x3b, 0x26, 0x16];
/// The reeds at each end of a pond.
const REEDS: usize = 3;
const DEEP_INK: [u8; 3] = [0x1d, 0x3a, 0x5c];
const DARK_WATER: ([u8; 3], f64) = ([5, 14, 28], 0.96);
/// The steps between two splashes of a fighter that wades.
const SPLASH_EVERY: u32 = 3;
const SPLASH_DROPS: usize = 4;
const SPLASH_LIFT: f64 = 3.4;
const SPLASH_KICK: f64 = 0.35;
const SPLASH_GRAVITY: f64 = 0.32;
/// The steps of a ripple.
const RIPPLE_LIFE: u32 = 32;
/// The most drops in the air.
const SPLASH_MOST: usize = 240;
/// The units between two characters of a row of the water.
const WATER_STEP: f64 = 5.0;
/// The chance that a sparkle shows over a character of the surface of the shape of the water at
/// each quarter of a second. Smaller characters each take a part of it, so the sparkles keep their
/// count.
const SPARKLE: f64 = 0.06;
const WATER_INK: [[u8; 3]; 3] = [[0x2c, 0x5d, 0x8f], [0x4f, 0x8f, 0xd0], [0xa9, 0xd8, 0xff]];
/// The y of the top of the fog.
const FOG_TOP: f64 = 1830.0;
/// The opacity of the lowest band of the fog.
const FOG_DARK: f64 = 0.7;
const FOG_BANDS: u8 = 12;
const FOG: [u8; 3] = [3, 5, 10];
const MIST: f64 = 0.6;
/// The units between two characters of the mist.
const MIST_CELL: f64 = 14.0;
const MIST_INK: [u8; 3] = [130, 150, 185];
const MIST_OPACITY: [f64; 4] = [0.22, 0.32, 0.42, 0.52];
/// The units of the floor for each leaf, on average.
const LEAF_STEP: f64 = 11.0;
const LEAF: f64 = 0.4;
const LEAF_INK: [[u8; 3]; 4] =
  [[0xe0, 0x7a, 0x2c], [0xb9, 0x47, 0x2b], [0xe8, 0xb8, 0x3a], [0x8a, 0x5a, 0x2b]];
/// The reach of a step that kicks a leaf, in x, and under the feet in y.
const LEAF_REACH: [f64; 2] = [22.0, 16.0];
/// The least move in x in one step that kicks a leaf.
const LEAF_TRIGGER: f64 = 1.5;
const LEAF_KICK: f64 = 0.45;
const LEAF_LIFT: f64 = 2.4;
const LEAF_GRAVITY: f64 = 0.22;
const LEAF_DRAG: f64 = 0.96;
const LEAF_FALL: f64 = 2.2;
const LEAF_FLUTTER: f64 = 0.6;
const LEAF_SPIN: f64 = 0.35;
/// The units about the view in which a fighter moves the leaves and the leaves feel it.
const STIR: f64 = 60.0;
/// The units about the view in which a mark shows.
const MARGIN: f64 = 40.0;
/// The opacity of the reflection of a fighter that stands on the floor.
const REFLECT: f64 = 0.5;
/// The most units over the floor at which a fighter shows a reflection.
const REFLECT_REACH: f64 = 160.0;
/// The part of the height of a figure that its reflection keeps.
pub const REFLECT_SQUASH: f64 = 0.85;

const ROOTS: [char; 5] = [',', ';', '\'', ',', '.'];
const TIPS: [char; 6] = ['\'', '"', 'v', 'w', ';', ','];
const BUSH_LOW: [char; 3] = ['%', '&', '#'];
const BUSH_HIGH: [char; 4] = ['*', '"', 'w', 'v'];
const MIST_MARKS: [char; 4] = ['.', ':', '-', '='];
const LEAF_REST: [char; 5] = ['~', ',', '-', 'c', '~'];
const LEAF_TURN: [char; 4] = ['-', '/', '|', '\\'];

/// A mark of the scenery, in units of the map.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
  /// A plain rectangle.
  Fill(Fill),
  /// A character.
  Letter(Letter),
  /// The reflection of a fighter in a pond.
  Reflection(Reflection),
}

/// A plain rectangle of the scenery.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
  /// Its left, its top, its width and its height, in units of the map.
  pub rect: [f64; 4],
  /// Its colour.
  pub colour: [u8; 3],
  /// Its opacity, from 0 to 1.
  pub opacity: f64,
}

/// A character of the scenery, in bold and monospace, as high as the [`cell`] of its view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
  /// The character.
  pub character: char,
  /// The middle of its advance in x, and its baseline in y, in units of the map.
  pub at: [f64; 2],
  /// Its colour.
  pub colour: [u8; 3],
  /// Its opacity, from 0 to 1.
  pub opacity: f64,
  /// The line of its em box at its y.
  pub baseline: Baseline,
}

/// The line of the em box of a character at its y.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Baseline {
  /// The middle of the em box.
  Middle,
  /// The bottom of the em box.
  Bottom,
}

/// The reflection of a fighter in a pond: its figure turned upside down about the floor, squashed
/// to [`REFLECT_SQUASH`] of its height, moved by its sway, and cut to the water of the pond.
#[derive(Clone, Debug, PartialEq)]
pub struct Reflection {
  /// The index of the fighter in the people that the marks were given.
  pub person: usize,
  /// Its opacity, from 0 to 1.
  pub opacity: f64,
  /// The units that it moves to the right.
  pub sway: f64,
  /// The y of the floor, about which the figure turns, in units of the map.
  pub floor: f64,
  /// The points of the edge that cuts it, in units of the map: from the left end of the pond on
  /// the floor, along the bottom of the water each 4 units, to its right end on the floor.
  pub edge: Vec<[f64; 2]>,
}

/// The characters of one colour, each with its place, in the order that they come.
type Ink = Vec<(char, [f64; 2])>;

/// A tuft of grass on a top of a solid part.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tuft {
  y: i32,
  seed: f64,
  /// Its characters, 0 for a tuft with no blade.
  height: usize,
  root: char,
  tip: char,
  colour: usize,
  /// Says whether a bush stands in its place.
  hidden: bool,
}

/// A bush over the tufts of some columns side by side.
#[derive(Clone, Debug, PartialEq)]
struct Bush {
  /// Its first column.
  column: usize,
  /// The y of each of its parts, one for each column from its first.
  parts: Vec<i32>,
  seed: f64,
}

/// A pond of the floor, from its left to its right.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pond {
  left: f64,
  right: f64,
  seed: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Leaf {
  at: [f64; 2],
  /// Where it rests at first, where it goes back when it flies out of the world.
  home: [f64; 2],
  speed: [f64; 2],
  spin: f64,
  turn: f64,
  /// The steps since its last kick.
  age: u32,
  air: bool,
  seed: f64,
  character: char,
  colour: usize,
}

/// What a fighter was at the last step.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Walker {
  at: [f64; 2],
  /// Its move down in its last step.
  fall: f64,
  /// The steps since its last splash.
  wade: u32,
}

/// A step of a fighter that kicks the leaves near its feet.
struct Kick {
  at: [f64; 2],
  dx: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drop {
  at: [f64; 2],
  speed: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ripple {
  x: f64,
  age: u32,
  small: bool,
  /// The index of the pond that it rings.
  pond: usize,
}

/// The scenery that lives on the floor of a map, which the client places once for each map and
/// moves at each step of the play.
pub(crate) struct Living {
  map: Map,
  /// The tufts of each column, from the top of the world down.
  columns: Vec<Vec<Tuft>>,
  bushes: Vec<Bush>,
  ponds: Vec<Pond>,
  leaves: Vec<Leaf>,
  /// The count of the draws of the chance of the scenery.
  dice: u32,
  walkers: HashMap<Id, Walker>,
  drops: Vec<Drop>,
  ripples: Vec<Ripple>,
}

impl Living {
  /// The scenery of `map`, placed from its solid parts.
  pub(crate) fn new(map: &Map) -> Self {
    let ponds = ponds(map);
    let mut columns = tufts(map, &ponds);
    let bushes = bushes(&mut columns, &ponds);
    let leaves = leaves(&columns, &ponds);
    let (walkers, drops, ripples) = (HashMap::new(), Vec::new(), Vec::new());
    Self { map: *map, columns, bushes, ponds, leaves, dice: 0, walkers, drops, ripples }
  }

  /// The map of the scenery.
  pub(crate) fn map(&self) -> &Map {
    &self.map
  }

  /// Plays one step with the fighters of `movers`, each with its id and its feet, under a view of
  /// `[left, top, width, height]` units: the drops fall, the ripples age, each fighter near the
  /// view kicks the leaves near it when it runs or lands, and splashes a pond when it lands in it
  /// or wades through it, and the leaves in the air fly and land.
  pub(crate) fn step(&mut self, view: [f64; 4], movers: impl IntoIterator<Item = (Id, [f64; 2])>) {
    self.rain();
    let near = about(view, STIR);
    let mut kicks = Vec::new();
    for (id, at) in movers {
      let was = self.walkers.get(&id).copied();
      let mut now = Walker {
        at,
        fall: was.map_or(0.0, |was| at[1] - was.at[1]),
        wade: was.map_or(0, |was| was.wade + 1),
      };
      if let Some(was) = was.filter(|_| near(at)) {
        kicks.extend(self.walk(&was, &mut now));
      }
      self.walkers.insert(id, now);
    }
    for k in 0..self.leaves.len() {
      let leaf = self.leaves[k];
      if leaf.air {
        self.fly(k);
        continue;
      }
      if !near(leaf.at) {
        continue;
      }
      let kick = kicks.iter().find(|kick| {
        let depth = leaf.at[1] - kick.at[1];
        (leaf.at[0] - kick.at[0]).abs() < LEAF_REACH[0] && depth > -6.0 && depth < LEAF_REACH[1]
      });
      if let Some(kick) = kick {
        self.kick(k, kick.at[0], kick.dx);
      }
    }
  }

  /// The step of a fighter from `was` to `now` near the view: the splash of a pond that it lands in
  /// or wades through, and the kick of the leaves when it runs or lands.
  fn walk(&mut self, was: &Walker, now: &mut Walker) -> Option<Kick> {
    let [dx, dy] = [now.at[0] - was.at[0], now.at[1] - was.at[1]];
    if dx.abs() > 40.0 || dy.abs() > 60.0 {
      return None;
    }
    let landed = was.fall > 5.0 && dy.abs() < 1.0;
    let floor = (now.at[1] - f64::from(FLOOR)).abs() < 6.0;
    if let Some(pond) = self.pond_at(now.at[0]).filter(|_| floor) {
      if landed {
        self.splash(pond, now.at[0], dx, 2 * SPLASH_DROPS);
        now.wade = 0;
      } else if dx.abs() >= 0.8 && now.wade >= SPLASH_EVERY {
        self.splash(pond, now.at[0], dx, SPLASH_DROPS);
        now.wade = 0;
      }
    }
    let dx = if landed && dx.abs() < LEAF_TRIGGER { 0.0 } else { dx };
    (dx.abs() >= LEAF_TRIGGER || landed).then_some(Kick { at: now.at, dx })
  }

  /// The next number of the chance of the scenery, from 0 to 1.
  fn chance(&mut self) -> f64 {
    self.dice += 1;
    hash(f64::from(self.dice) * 0.731 + 17.17)
  }

  /// Kicks the leaf `k` up and away from a step at `x` that moved by `dx` units.
  fn kick(&mut self, k: usize, x: f64, dx: f64) {
    let gap = self.leaves[k].at[0] - x;
    let away = if dx != 0.0 {
      dx.signum()
    } else if gap != 0.0 {
      gap.signum()
    } else {
      1.0
    };
    let across = dx * LEAF_KICK * (0.6 + 0.8 * self.chance()) + away * (0.5 + self.chance());
    let across = across + gap * 0.04;
    let lift = -(LEAF_LIFT * (0.6 + 0.8 * self.chance()) + dx.abs() * 0.08);
    let turn = (self.chance() - 0.5) * 0.6 + away * 0.2;
    let leaf = &mut self.leaves[k];
    (leaf.air, leaf.age, leaf.speed, leaf.turn) = (true, 0, [across, lift], turn);
  }

  /// Moves the leaf `k` in the air for one step: it falls, flutters, spins, and lands on the top
  /// of a solid part, or goes back home once it leaves the world or flies too long.
  #[expect(clippy::approx_constant, reason = "a leaf flutters with 6.28, which is not two pi")]
  fn fly(&mut self, k: usize) {
    let map = self.map;
    let leaf = &mut self.leaves[k];
    leaf.age += 1;
    leaf.speed[1] = (leaf.speed[1] + LEAF_GRAVITY).min(LEAF_FALL);
    leaf.speed[0] *= LEAF_DRAG;
    let flutter = if leaf.speed[1] > 0.0 {
      sin(f64::from(leaf.age) * 0.25 + leaf.seed * 6.28) * LEAF_FLUTTER
    } else {
      0.0
    };
    let [x, y] = leaf.at;
    let mut next = [x + leaf.speed[0] + flutter, y + leaf.speed[1]];
    if map.hit(next[0], y - 1.0) {
      leaf.speed[0] *= -0.3;
      next[0] = x;
    }
    let way = if leaf.speed[0] < 0.0 { -1.0 } else { 1.0 };
    leaf.spin += (next[0] - x).abs() * LEAF_SPIN * way + leaf.turn;
    if leaf.speed[1] < 0.0 && map.hit(next[0], next[1] - 1.0) {
      leaf.speed[1] = 0.0;
      next[1] = y;
    }
    if leaf.speed[1] > 0.0 && map.hit(next[0], next[1]) {
      for _ in 0..40 {
        if !map.hit(next[0], next[1] - 1.0) {
          break;
        }
        next[1] -= 1.0;
      }
      (leaf.at, leaf.speed, leaf.air) = ([next[0], floor(next[1])], [0.0; 2], false);
      let rest = pick(&LEAF_REST, self.chance());
      self.leaves[k].character = rest;
      return;
    }
    leaf.at = next;
    let [wide, high] = [map.width, map.height].map(f64::from);
    if next[0] < 0.0 || next[0] > wide || next[1] > high || leaf.age > 600 {
      (leaf.at, leaf.speed, leaf.air) = (leaf.home, [0.0; 2], false);
    }
  }

  /// The index of the pond whose water lies under `x`.
  fn pond_at(&self, x: f64) -> Option<usize> {
    self.ponds.iter().position(|pond| x > pond.left + 2.0 && x < pond.right - 2.0)
  }

  /// Splashes the water at `x`, under a fighter that moved by `dx` units: a ripple, and `count`
  /// drops while the air holds fewer than [`SPLASH_MOST`].
  fn splash(&mut self, pond: usize, x: f64, dx: f64, count: usize) {
    self.ripples.push(Ripple { x, age: 0, small: false, pond });
    for k in 0..count {
      if self.drops.len() >= SPLASH_MOST {
        break;
      }
      let side = if k % 2 == 1 { 1.0 } else { -1.0 };
      let from = x + (self.chance() - 0.5) * 6.0;
      let across = dx * SPLASH_KICK + side * (0.4 + self.chance() * 1.4);
      let lift = -SPLASH_LIFT * (0.5 + 0.7 * self.chance());
      self.drops.push(Drop { at: [from, f64::from(FLOOR) - 1.0], speed: [across, lift] });
    }
  }

  /// Moves each drop for one step, the last first: a drop that falls back to the floor ends, and
  /// over a pond it rings a small ripple at times. Then each ripple ages, and ends after
  /// [`RIPPLE_LIFE`] steps.
  fn rain(&mut self) {
    for k in (0..self.drops.len()).rev() {
      let drop = &mut self.drops[k];
      drop.speed[1] += SPLASH_GRAVITY;
      drop.at = [drop.at[0] + drop.speed[0], drop.at[1] + drop.speed[1]];
      drop.speed[0] *= 0.98;
      if drop.speed[1] > 0.0 && drop.at[1] >= f64::from(FLOOR) {
        let x = drop.at[0];
        self.drops.remove(k);
        if let Some(pond) = self.pond_at(x).filter(|_| self.chance() < 0.35) {
          self.ripples.push(Ripple { x, age: 8, small: true, pond });
        }
      }
    }
    self.ripples.retain_mut(|ripple| {
      ripple.age += 1;
      ripple.age <= RIPPLE_LIFE
    });
  }

  /// The marks of the scenery under a view of `[left, top, width, height]` units at `scale` pixels
  /// for each unit, each character the [`cell`] of that scale high, at `time` seconds and at
  /// `detail`, in the order that they cover each other: the fog and its mist, the
  /// bank and the dark water of each pond, the characters of the water, its splashes and its
  /// ripples, the reeds and the grass, the bushes, and the leaves. The reflections of `people`,
  /// each with its feet and its opacity, lie over the dark water and under its characters.
  pub(crate) fn marks(
    &self,
    view: [f64; 4],
    scale: f64,
    time: f64,
    detail: Detail,
    people: &[([f64; 2], f64)],
  ) -> Vec<Piece> {
    let near = [view[0] - MARGIN, view[0] + view[2] + MARGIN, view[1] - MARGIN];
    let near = [near[0], near[1], near[2], view[1] + view[3] + MARGIN];
    let fine = Fine::new(scale);
    let mut pieces = self.fog(view, time, detail.mist, fine);
    let mut inks = Inks::default();
    self.water(&mut pieces, &mut inks, time, near, fine);
    pieces.extend(self.reflections(time, near, people));
    self.splashes(&mut inks.water, near);
    let Inks { deep, water, mut grass, mut leaf } = inks;
    flush(&mut pieces, deep, [(DEEP_INK, 1.0)], Baseline::Middle);
    flush(&mut pieces, water, WATER_INK.map(|ink| (ink, 1.0)), Baseline::Middle);
    self.grass(&mut grass, time, near, detail.grass, fine);
    flush(&mut pieces, grass, GRASS_INK.map(|ink| (ink, 1.0)), Baseline::Bottom);
    let mut bush: [Ink; 3] = Default::default();
    self.foliage(&mut bush, time, near, fine);
    flush(&mut pieces, bush, BUSH_INK.map(|ink| (ink, 1.0)), Baseline::Bottom);
    self.litter(&mut leaf, time, near, fine);
    flush(&mut pieces, leaf, LEAF_INK.map(|ink| (ink, 1.0)), Baseline::Bottom);
    pieces
  }
}

/// The characters of each colour of the water, of the reeds and the grass, and of the leaves, which
/// the marks give in the order of their colours, as a canvas fills each colour at once.
#[derive(Default)]
struct Inks {
  deep: [Ink; 1],
  water: [Ink; 3],
  grass: [Ink; 4],
  leaf: [Ink; 4],
}

/// The height of a character of the scenery in a view of `scale` pixels for each unit, in units of
/// the map: [`FINEST`], or more so that it holds [`LEAST`] pixels, and at most the [`CELL`] of the
/// shapes.
pub fn cell(scale: f64) -> f64 {
  (LEAST / scale).clamp(FINEST, CELL)
}

/// The characters with which a view writes the shapes of the scenery.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fine {
  /// The height of a character, in units of the map.
  size: f64,
  /// The part of the [`CELL`] of the shapes that a character holds, at most 1.
  part: f64,
  /// The characters side by side, and one over the other, that write one character of a bush.
  across: usize,
  down: usize,
}

impl Fine {
  fn new(scale: f64) -> Self {
    let size = cell(scale);
    let count = |value: f64| index(value.round()).max(1);
    Self { size, part: size / CELL, across: count(STEP / (size * 0.75)), down: count(ROW / size) }
  }

  /// The rows of characters of a shape of `rows` rows of the [`CELL`] of the shapes.
  fn rows(self, rows: usize) -> usize {
    index((whole(rows) / self.part).round())
  }

  /// The characters of one character of a bush, at the whole number `value` of `list` and at
  /// `[x, y]`, into `ink`: a block of [`Fine::across`] by [`Fine::down`] characters over the
  /// bottom of its first row, each the next of `list` after the one at its left, and two after the
  /// one under it.
  fn block(self, ink: &mut Ink, list: &[char], value: f64, [x, y]: [f64; 2]) {
    for row in 0..self.down {
      for at in 0..self.across {
        let place =
          [x + self.beside(at, self.size * 0.75), y - whole(row) * ROW / whole(self.down)];
        ink.push((cycle(list, value + whole(row * 2 + at)), place));
      }
    }
  }

  /// The offset of the character `at` of the characters [`Fine::across`] from their middle, for
  /// characters `apart` units apart.
  fn beside(self, at: usize, apart: f64) -> f64 {
    (whole(at) - whole(self.across - 1) / 2.0) * apart
  }
}

impl Living {
  /// The bands of the fog over the floor under a view of `[left, top, width, height]` units, and
  /// its mist at `time` seconds in the characters of `fine` when `mist` says so.
  fn fog(
    &self,
    [left, top, width, height]: [f64; 4],
    time: f64,
    mist: bool,
    fine: Fine,
  ) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let [wide, high] = [self.map.width, self.map.height].map(f64::from);
    if top + height < FOG_TOP || top > high {
      return pieces;
    }
    let span = [left.max(0.0), (left + width).min(wide)];
    let band = (high - FOG_TOP) / f64::from(FOG_BANDS);
    for b in 0..FOG_BANDS {
      let dark = FOG_DARK * pow(f64::from(b + 1) / f64::from(FOG_BANDS), 1.6);
      let rect = [span[0], FOG_TOP + f64::from(b) * band, span[1] - span[0], band + 0.5];
      let opacity = (dark * 1000.0).round() / 1000.0;
      pieces.push(Piece::Fill(Fill { rect, colour: FOG, opacity }));
    }
    if mist {
      let ink = mists(span, [top, top + height], high, time, MIST_CELL * fine.part);
      flush(&mut pieces, ink, MIST_OPACITY.map(|opacity| (MIST_INK, opacity)), Baseline::Middle);
    }
    pieces
  }

  /// The bank and the dark water of each pond near the view `[left, right, top, bottom]`, into
  /// `pieces`, and the characters of `fine` of its water and of its reeds at `time` seconds into
  /// `inks`.
  fn water(&self, pieces: &mut Vec<Piece>, inks: &mut Inks, time: f64, near: [f64; 4], fine: Fine) {
    let floor = f64::from(FLOOR);
    if floor + POND_DEPTH + 8.0 < near[2] || floor - 40.0 > near[3] {
      return;
    }
    for pond in &self.ponds {
      if pond.right + 8.0 < near[0] || pond.left - 8.0 > near[1] {
        continue;
      }
      let mut x = pond.left - 6.0;
      while x < pond.right + 6.0 {
        let rect = [x, floor - 1.0, 2.0, pond.depth(x + 1.0) + 4.0];
        pieces.push(Piece::Fill(Fill { rect, colour: BANK, opacity: 1.0 }));
        x += 2.0;
      }
      let mut x = pond.left;
      while x < pond.right {
        let (rect, (colour, opacity)) =
          ([x, floor - 1.0, 2.0, pond.depth(x + 1.0) + 1.0], DARK_WATER);
        pieces.push(Piece::Fill(Fill { rect, colour, opacity }));
        x += 2.0;
      }
      pond.rows(inks, time, fine);
      pond.reeds(inks, time, fine);
    }
  }

  /// The reflections of `people`, each with its feet and its opacity, in the ponds near the view
  /// `[left, right, top, bottom]` at `time` seconds: a fighter at most [`REFLECT_REACH`] units over
  /// the floor and at most 8 under it, near a pond, shows its reflection there, fainter as it
  /// rises.
  fn reflections(&self, time: f64, near: [f64; 4], people: &[([f64; 2], f64)]) -> Vec<Piece> {
    let floor = f64::from(FLOOR);
    let mut pieces = Vec::new();
    for (person, &([x, y], alpha)) in people.iter().enumerate() {
      let high = floor - y;
      if !(-8.0..=REFLECT_REACH).contains(&high) {
        continue;
      }
      let Some(pond) = self.ponds.iter().find(|pond| x > pond.left - 30.0 && x < pond.right + 30.0)
      else {
        continue;
      };
      if pond.right < near[0] || pond.left > near[1] {
        continue;
      }
      let mut edge = vec![[pond.left, floor]];
      let mut at = pond.left;
      while at <= pond.right {
        edge.push([at, floor + (pond.depth(at) - 2.0).max(0.0)]);
        at += 4.0;
      }
      edge.push([pond.right, floor]);
      let opacity = REFLECT * (1.0 - high.max(0.0) / REFLECT_REACH) * alpha;
      let sway = sin(time * 2.3 + x * 0.05) * 1.5;
      pieces.push(Piece::Reflection(Reflection { person, opacity, sway, floor, edge }));
    }
    pieces
  }

  /// The characters of the drops and of the ripples near the view `[left, right, top, bottom]`.
  fn splashes(&self, water: &mut [Ink; 3], [left, right, top, bottom]: [f64; 4]) {
    let floor = f64::from(FLOOR);
    if floor + 10.0 < top || floor - 80.0 > bottom {
      return;
    }
    for drop in self.drops.iter().filter(|drop| drop.at[0] >= left && drop.at[0] <= right) {
      let fall = drop.speed[1];
      let character = if fall < -1.0 {
        '\''
      } else if fall < 1.0 {
        'o'
      } else {
        '.'
      };
      water[if fall < 0.0 { 2 } else { 1 }].push((character, drop.at));
    }
    for ripple in &self.ripples {
      let pond = &self.ponds[ripple.pond];
      if ripple.x < left - 30.0 || ripple.x > right + 30.0 {
        continue;
      }
      let age = f64::from(ripple.age);
      let life = age / f64::from(RIPPLE_LIFE);
      let width = if ripple.small { 2.0 + age * 0.35 } else { 4.0 + age * 0.7 };
      let colour = if life < 0.35 { 2 } else { usize::from(life < 0.7) };
      for (character, x) in [('(', ripple.x - width), (')', ripple.x + width)] {
        if x > pond.left + 4.0 && x < pond.right - 4.0 {
          water[colour].push((character, [x, floor + 2.0]));
        }
      }
      if !ripple.small && ripple.age < 6 {
        water[2].push(('o', [ripple.x, floor + 2.0]));
      }
    }
  }

  /// The characters of `fine` of the blades of grass near the view `[left, right, top, bottom]` at
  /// `time` seconds, in one column of `every`.
  fn grass(
    &self,
    ink: &mut [Ink; 4],
    time: f64,
    [left, right, top, bottom]: [f64; 4],
    every: usize,
    fine: Fine,
  ) {
    let (first, last) = (index(floor(left / STEP).max(0.0)), ceil(right / STEP));
    let shown = (first..self.columns.len()).take_while(|&i| whole(i) <= last);
    for i in shown.filter(|i| i % every == 0) {
      let x = column_x(i);
      for tuft in &self.columns[i] {
        let y = f64::from(tuft.y);
        if tuft.height == 0 || tuft.hidden || y < top || y > bottom {
          continue;
        }
        let gust = gust(x, time);
        let lean = lean(x, time, tuft.seed, gust);
        let rows = fine.rows(tuft.height);
        for row in 0..rows {
          let (at, tip) = (whole(row), row == rows - 1);
          let bend = lean * (at + 1.0) / whole(rows);
          let character = if tip {
            bent(bend, 0.55).unwrap_or(tuft.tip)
          } else if row == 0 {
            tuft.root
          } else {
            bent(bend, 0.3).unwrap_or('|')
          };
          let colour = (tuft.colour + usize::from(tip && gust > 0.35)).min(3);
          let place = [x + bend * at * SWAY * fine.part, y + 2.0 - at * fine.size * 0.8];
          ink[colour].push((character, place));
        }
      }
    }
  }

  /// The characters of `fine` of the bushes near the view `[left, right, top, bottom]` at `time`
  /// seconds.
  fn foliage(&self, ink: &mut [Ink; 3], time: f64, near: [f64; 4], fine: Fine) {
    let [left, right, top, bottom] = near;
    for bush in &self.bushes {
      let count = bush.parts.len();
      let (first, y) = (column_x(bush.column), f64::from(bush.parts[0]));
      if column_x(bush.column + count - 1) < left || first > right || y < top || y > bottom {
        continue;
      }
      let gust = gust(first, time);
      let lean = lean(first, time, bush.seed, gust);
      let rustle = floor(lean * 2.0 + 0.5);
      for (j, &part) in bush.parts.iter().enumerate() {
        let (x, base, at) = (column_x(bush.column + j), f64::from(part) + 2.0, whole(j));
        let low = floor(hash(bush.seed * 7.0 + at) * 3.0) + rustle + 9.0;
        fine.block(&mut ink[0], &BUSH_LOW, low, [x + lean * 0.6, base]);
        if j < count - 1 {
          let high = floor(hash(bush.seed * 11.0 + at) * 4.0) + rustle + 12.0;
          let colour = if gust > 0.35 && hash(at + bush.seed) > 0.5 { 2 } else { 1 };
          let place = [x + STEP / 2.0 + lean * SWAY, base - ROW];
          fine.block(&mut ink[colour], &BUSH_HIGH, high, place);
        }
        if count >= 5 && j > 0 && j < count - 2 && hash(bush.seed * 5.0 + at) > 0.35 {
          let place = [x + STEP / 2.0 + lean * SWAY * 1.6, base - ROW * 2.0];
          fine.block(&mut ink[2], &BUSH_HIGH, at + rustle + 12.0, place);
        }
      }
    }
  }

  /// The characters of the leaves near the view `[left, right, top, bottom]` at `time` seconds: a
  /// leaf at rest sways in the gusts, and a leaf in the air turns with its spin. A leaf is
  /// [`Fine::across`] characters of `fine` side by side, which turn with it in the air.
  fn litter(&self, ink: &mut [Ink; 4], time: f64, near: [f64; 4], fine: Fine) {
    let [left, right, top, bottom] = near;
    for leaf in &self.leaves {
      let [x, y] = leaf.at;
      if x < left || x > right || y < top || y > bottom {
        continue;
      }
      let (character, x, turn) = if leaf.air {
        (LEAF_TURN[quarter(leaf.spin)], x, [cos(leaf.spin), sin(leaf.spin)])
      } else {
        (leaf.character, x + gust(x, time) * 1.5, [1.0, 0.0])
      };
      for at in 0..fine.across {
        let [dx, dy] = turn.map(|part| fine.beside(at, fine.size * 0.6 * part));
        ink[leaf.colour].push((character, [x + dx, y + 2.0 + dy]));
      }
    }
  }
}

impl Pond {
  /// The depth of the water at `x`, in units under the floor.
  fn depth(&self, x: f64) -> f64 {
    let u = (x - f64::midpoint(self.left, self.right)) / ((self.right - self.left) / 2.0);
    if u <= -1.0 || u >= 1.0 {
      return 0.0;
    }
    POND_DEPTH * pow(1.0 - u * u, 0.55) * (0.88 + 0.12 * sin(x * 0.045 + self.seed * 9.0))
  }

  /// The characters of `fine` of the rows of the water at `time` seconds: the waves of the
  /// surface, with the glint that crosses it and its sparkles over it, and the slower waves of the
  /// rows under it. A row of the shape of the water is written in rows of smaller characters,
  /// which keep its waves.
  fn rows(&self, inks: &mut Inks, time: f64, fine: Fine) {
    let floor = f64::from(FLOOR);
    let glint = self.left + ((time * 0.12 + self.seed) % 1.0) * (self.right - self.left);
    let (mut line, mut y) = (0_usize, floor + 2.0);
    while y < floor + POND_DEPTH {
      let row = index(whole(line) * fine.size / CELL);
      let sparkle = if line == 0 { SPARKLE * fine.part } else { 0.0 };
      let mut x = self.left + 3.0;
      while x < self.right - 2.0 {
        if y <= floor + self.depth(x) - 3.0 {
          if row == 0 {
            self.surface(inks, [x, y], time, [glint, sparkle]);
          } else {
            let at = whole(row);
            let wave = sin(time * (1.3 - at * 0.12) + x * 0.07 - at * 0.9 + self.seed * 5.0)
              + 0.5 * sin(time * 0.8 - x * 0.031 + at * 1.7);
            let character = if wave > 0.8 {
              '~'
            } else if wave > 0.0 {
              '-'
            } else {
              '.'
            };
            let ink = if row == 1 {
              &mut inks.water[usize::from(wave > 0.8 || (x - glint).abs() < 8.0)]
            } else {
              &mut inks.deep[0]
            };
            if wave >= -0.5 {
              ink.push((character, [x, y]));
            }
          }
        }
        x += WATER_STEP * fine.part;
      }
      line += 1;
      y = floor + 2.0 + whole(line) * POND_ROW * fine.size / CELL;
    }
  }

  /// The character of the surface at `[x, y]` at `time` seconds, under the glint at `glint`, with
  /// a sparkle over it at the chance `sparkle`.
  fn surface(&self, inks: &mut Inks, [x, y]: [f64; 2], time: f64, [glint, sparkle]: [f64; 2]) {
    let wave = sin(time * 1.7 + x * 0.11) + 0.7 * sin(time * 2.9 - x * 0.043 + self.seed * 6.0);
    let edge = x < self.left + 8.0 || x > self.right - 8.0;
    let (character, colour) = if edge {
      ('-', 0)
    } else if wave > 1.0 || (x - glint).abs() < 6.0 {
      ('=', 2)
    } else if wave > -0.4 {
      ('~', usize::from(wave > 0.0))
    } else {
      ('-', 0)
    };
    inks.water[colour].push((character, [x, y]));
    if !edge && hash(x * 3.1 + floor(time * 4.0) * 7.7 + self.seed) > 1.0 - sparkle {
      inks.water[2].push(('.', [x, f64::from(FLOOR) - 4.0]));
    }
  }

  /// The characters of `fine` of the reeds at each end of the pond at `time` seconds, their stems
  /// with the grass and their heads with the leaves.
  fn reeds(&self, inks: &mut Inks, time: f64, fine: Fine) {
    let floor = f64::from(FLOOR);
    for k in 0..2 * REEDS {
      let x = if k < REEDS {
        self.left + 2.0 - whole(k) * 5.0
      } else {
        self.right - 2.0 + whole(k - REEDS) * 5.0
      };
      let seed = hash(self.seed * 31.0 + whole(k) * 2.7);
      let height = fine.rows(2 + index(seed * 2.0));
      let lean = lean(x, time, seed, gust(x, time));
      let sway = SWAY * fine.part;
      for row in 0..height {
        let at = whole(row);
        let bend = lean * (at + 1.0) / whole(height);
        let stem = bent(bend, 0.4).unwrap_or('|');
        let place = [x + bend * at * sway, floor + 1.0 - at * fine.size * 0.8];
        inks.grass[usize::from(row > 0)].push((stem, place));
      }
      let tall = whole(height);
      let head = [x + lean * tall * sway, floor + 1.0 - tall * fine.size * 0.8];
      for at in 0..fine.across {
        inks.leaf[3].push(('0', [head[0] + fine.beside(at, fine.size * 0.6), head[1]]));
      }
    }
  }
}

/// The ponds of `map`: in each part of the floor of [`PONDS`], the first run of top of the floor,
/// when it holds 24 units at least.
fn ponds(map: &Map) -> Vec<Pond> {
  let mut ponds = Vec::new();
  for [start, width] in PONDS {
    let mut run: Option<[i32; 2]> = None;
    for x in start..start + width {
      if top(map, f64::from(x), f64::from(FLOOR)) {
        run = Some([run.map_or(x, |[left, _]| left), x + 1]);
      } else if run.is_some() {
        break;
      }
    }
    if let Some([left, right]) = run.filter(|[left, right]| right - left >= 24) {
      let [left, right] = [left, right].map(f64::from);
      ponds.push(Pond { left, right, seed: hash(f64::from(start)) });
    }
  }
  ponds
}

/// Says whether a solid part holds `(x, y)` and not the point over it.
fn top(map: &Map, x: f64, y: f64) -> bool {
  map.hit(x, y) && !map.hit(x, y - 1.0)
}

/// The tufts of each column of `map`, one on each top of a solid part under the first 8 units, with
/// no blade over a pond of `ponds`.
fn tufts(map: &Map, ponds: &[Pond]) -> Vec<Vec<Tuft>> {
  let mut columns = Vec::new();
  while column_x(columns.len()) < f64::from(map.width) {
    let (i, x) = (columns.len(), column_x(columns.len()));
    columns.push(starts(map, x).into_iter().map(|y| tuft(ponds, i, x, y)).collect());
  }
  columns
}

/// The y of each top of a solid part of `map` at `x`, from the top of the world down. A top is the
/// top of a block or of the slope, so the column tests only these.
fn starts(map: &Map, x: f64) -> Vec<i32> {
  let over = |left: i32, right: i32| (f64::from(left)..f64::from(right)).contains(&x);
  let blocks = (map.blocks.iter()).filter(|block| over(block.x, block.x + block.width));
  let ramps = (map.ramps.iter()).filter(|ramp| over(ramp.from.x, ramp.to.x));
  let slopes = ramps.flat_map(|ramp| ramp.from.y.min(ramp.to.y)..=ramp.from.y.max(ramp.to.y));
  let mut tops: Vec<i32> = (blocks.map(|block| block.y).chain(slopes))
    .filter(|&y| y > 8 && y < map.height && top(map, x, f64::from(y)))
    .collect();
  tops.sort_unstable();
  tops.dedup();
  tops
}

/// The tuft of the column `i` at `x` on the top at `y`.
fn tuft(ponds: &[Pond], i: usize, x: f64, y: i32) -> Tuft {
  let seed = hash(whole(i) * 13.7 + f64::from(y) * 0.31);
  let height = if wet(ponds, x, y) { 0 } else { 1 + index(hash(seed * 91.0 + 3.0) * GRASS_MOST) };
  let (root, tip) = (pick(&ROOTS, hash(seed + 1.3)), pick(&TIPS, hash(seed + 4.1)));
  Tuft { y, seed, height, root, tip, colour: index(hash(seed + 2.9) * 3.0), hidden: false }
}

/// The bushes over the tufts of `columns`, whose tufts they hide: a tuft that is dry and that its
/// chance picks starts a bush over the tufts of the next columns at about its height, 3 to 6 of
/// them, and a run of fewer than 3 makes no bush.
fn bushes(columns: &mut [Vec<Tuft>], ponds: &[Pond]) -> Vec<Bush> {
  let mut bushes = Vec::new();
  for i in 0..columns.len() {
    for at in 0..columns[i].len() {
      let first = columns[i][at];
      if first.hidden || wet(ponds, column_x(i), first.y) || hash(first.seed * 57.0 + 0.7) >= BUSH {
        continue;
      }
      let want = 3 + index(hash(first.seed * 23.0) * 4.0);
      let (mut parts, mut y) = (vec![(i, at)], first.y);
      for (k, column) in columns.iter().enumerate().skip(i + 1).take(want - 1) {
        let Some(next) = column.iter().position(|tuft| (tuft.y - y).abs() <= 6) else { break };
        if column[next].hidden || wet(ponds, column_x(k), column[next].y) {
          break;
        }
        parts.push((k, next));
        y = column[next].y;
      }
      if parts.len() < 3 {
        continue;
      }
      for &(column, at) in &parts {
        columns[column][at].hidden = true;
      }
      let parts = parts.iter().map(|&(column, at)| columns[column][at].y).collect();
      bushes.push(Bush { column: i, parts, seed: first.seed });
    }
  }
  bushes
}

/// The leaves at rest on the dry tufts of `columns` that their chance picks.
fn leaves(columns: &[Vec<Tuft>], ponds: &[Pond]) -> Vec<Leaf> {
  let chance = LEAF * STEP / LEAF_STEP;
  let mut leaves = Vec::new();
  for (i, column) in columns.iter().enumerate() {
    let x = column_x(i);
    for tuft in column {
      if wet(ponds, x, tuft.y) || hash(tuft.seed * 41.0 + 5.3) >= chance {
        continue;
      }
      let (seed, at) = (hash(tuft.seed * 17.0 + 9.1), [x, f64::from(tuft.y)]);
      leaves.push(Leaf {
        at,
        home: at,
        speed: [0.0; 2],
        spin: 0.0,
        turn: 0.0,
        age: 0,
        air: false,
        seed,
        character: pick(&LEAF_REST, hash(seed * 3.0 + 1.0)),
        colour: index(hash(seed * 5.0 + 2.0) * 4.0),
      });
    }
  }
  leaves
}

/// Says whether `(x, y)` lies on the floor at a pond of `ponds` or near its ends.
fn wet(ponds: &[Pond], x: f64, y: i32) -> bool {
  y == FLOOR && ponds.iter().any(|pond| x > pond.left - 4.0 && x < pond.right + 4.0)
}

/// The x of the column `i` of grass, a whole unit.
fn column_x(i: usize) -> f64 {
  floor((whole(i) + 0.5) * STEP + 0.5)
}

/// The strength of the gust at `x` at `time` seconds, from 0 to 1: a narrow wave that crosses the
/// map.
fn gust(x: f64, time: f64) -> f64 {
  pow(sin(time * WIND_SPEED * 0.33 - x * 0.0021).max(0.0), 8.0)
}

/// The lean of a blade of `seed` at `x` at `time` seconds in a gust of `gust`, to the right.
#[expect(clippy::approx_constant, reason = "a blade sways with 6.28, which is not two pi")]
fn lean(x: f64, time: f64, seed: f64, gust: f64) -> f64 {
  let wind = time * WIND_SPEED;
  let waves = 0.35 + 0.45 * sin(wind - x * 0.006) + 0.2 * sin(wind * 2.3 - x * 0.017 + seed * 6.28);
  WIND * waves + GUST * gust
}

/// The slash of a part of a blade that bends by `bend` to the right past `limit`. The wind leans a
/// blade at least 0.165 to the left, under each limit, so no blade bends back.
fn bent(bend: f64, limit: f64) -> Option<char> {
  (bend > limit).then_some('/')
}

/// The characters of the mist, `apart` units apart, between the x of `span`, in the rows near the
/// view from `[top, bottom]`, over a world `high` units high, at `time` seconds, by their strength.
fn mists(span: [f64; 2], [top, bottom]: [f64; 2], high: f64, time: f64, apart: f64) -> [Ink; 4] {
  let mut ink: [Ink; 4] = Default::default();
  let mut y = FOG_TOP + apart / 2.0;
  while y < high {
    if y >= top - apart && y <= bottom + apart {
      let depth = (y - FOG_TOP) / (high - FOG_TOP);
      let mut x = floor(span[0] / apart) * apart + apart / 2.0;
      while x < span[1] {
        let mut strength = 0.5
          + 0.3 * sin(x * 0.011 + time * 0.35 + y * 0.04)
          + 0.2 * sin(x * 0.037 - time * 0.55 - y * 0.02);
        strength *= (0.75 + 0.25 * hash(x * 0.13 + y * 1.7)) * MIST * (0.5 + depth);
        if strength >= 0.35 {
          let k = index((strength - 0.35) * 5.0).min(3);
          ink[k].push((MIST_MARKS[k], [x, y]));
        }
        x += apart;
      }
    }
    y += apart;
  }
  ink
}

/// Says whether a point lies in the view `[left, top, width, height]` or `margin` units about it.
fn about([left, top, width, height]: [f64; 4], margin: f64) -> impl Fn([f64; 2]) -> bool {
  move |[x, y]| {
    x >= left - margin
      && x <= left + width + margin
      && y >= top - margin
      && y <= top + height + margin
  }
}

/// Gives the characters of `ink` to `pieces`, the first colour first, each in its colour of
/// `styles` at its opacity.
fn flush<const N: usize>(
  pieces: &mut Vec<Piece>,
  ink: [Ink; N],
  styles: [([u8; 3], f64); N],
  baseline: Baseline,
) {
  for (marks, (colour, opacity)) in ink.into_iter().zip(styles) {
    pieces.extend(
      marks
        .into_iter()
        .map(|(character, at)| Piece::Letter(Letter { character, at, colour, opacity, baseline })),
    );
  }
}

/// The item of `list` at the part `part` of its length, from 0 to 1.
fn pick(list: &[char], part: f64) -> char {
  list[index(part * whole(list.len()))]
}

/// The item of `list` at the whole number `value`, around the list.
fn cycle(list: &[char], value: f64) -> char {
  list[index(value) % list.len()]
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "each caller gives a number from 0, far under the largest usize, whose floor it takes"
)]
fn index(value: f64) -> usize {
  value as usize
}

/// The quarter of a turn, from 0 to 3, in which a leaf of `spin` turns lies.
#[expect(
  clippy::cast_possible_truncation,
  reason = "the spin of a leaf is a few thousand quarters of a turn at most"
)]
fn quarter(spin: f64) -> usize {
  (floor(spin / 0.785) as i64).rem_euclid(4) as usize
}

#[expect(clippy::cast_precision_loss, reason = "a count of the scenery is far under 2^52")]
fn whole(value: usize) -> f64 {
  value as f64
}

#[cfg(test)]
mod tests;
