//! The packs on the map: a heal or a doom, which the world places at its checks and which a
//! fighter takes when it passes over one.

use serde::{Deserialize, Serialize};

use super::{Chance, Fighter, Id};
use crate::clip::{At, Book, Clip};
use crate::map::Map;

/// The steps between two syncs of the packs.
pub(super) const SYNC: u64 = 4;

/// The syncs between two checks of the packs: a second.
const EVERY: u64 = 10;

/// The life that a heal gives.
const HEAL: u32 = 50;

/// The checks that a spot waits after a take before its next heal.
const RESPAWN: u32 = 15;

/// The packs that stand at most when the world places them at random points of the air.
const MOST: usize = 10;

/// The packs that a check places at most at random points of the air.
const TRIES: usize = 10;

/// The reach of a take from the feet of a fighter: to each side, and up.
const NEAR_X: f64 = 40.0;
const NEAR_Y: f64 = 100.0;

/// The height of a spot over its ground.
const LIFT: i32 = 25;

/// The x of each spot of a map.
const SPOTS: [i32; 5] = [700, 1500, 2700, 3300, 4400];

/// What a pack does to the fighter that takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackKind {
  /// Gives 50 life, never more than the most of the fighter.
  Heal,
  /// Puts the life of the fighter at 0.
  Doom,
}

/// A pack that stands at a point of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
  /// The id of the pack: the world counts its packs from 0, in the order that it places them.
  pub id: u32,
  /// What the pack does.
  pub kind: PackKind,
  /// The x of its point.
  pub x: i32,
  /// The y of its point.
  pub y: i32,
}

/// Where a world places its packs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placing {
  /// A heal on each spot: 25 over the first solid point from the top of the map at each x of 700,
  /// 1500, 2700, 3300 and 4400. A map with no such point places heals as [`Placing::Air`] does.
  Spots,
  /// Packs of one kind at random points of the air that no solid holds.
  Air(PackKind),
}

/// A fighter took a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Take {
  /// The pack, as it stood.
  pub pack: Pack,
  /// The fighter that took it.
  pub by: Id,
}

/// A pack that a fighter took, whose clip plays its take until its last frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Taking {
  /// The pack, as it stood.
  pub pack: Pack,
  /// Its clip at its point, which plays from its frame 2.
  pub clip: Clip,
}

/// The packs of a world: where it places them, its spots, the packs that stand, its syncs and the
/// packs that it placed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Packs {
  placing: Option<Placing>,
  spots: Vec<Spot>,
  standing: Vec<Pack>,
  syncs: u64,
  count: u32,
}

/// A spot of a map, and the checks that it still waits before its next heal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Spot {
  x: i32,
  y: i32,
  wait: u32,
}

impl PackKind {
  /// The sprite of the pack in the book of the packs.
  fn id(self) -> u16 {
    match self {
      Self::Heal => 262,
      Self::Doom => 259,
    }
  }
}

impl Pack {
  /// The clip of the pack at its point, on its first frame, where it waits.
  pub fn clip(&self) -> Clip {
    let mut clip = Clip::new(Book::Pickups, self.kind.id());
    (clip.x, clip.y) = (self.x.into(), self.y.into());
    clip
  }

  fn near(&self, fighter: &Fighter) -> bool {
    let (x, y) = (f64::from(self.x), f64::from(self.y));
    fighter.x - NEAR_X < x && x < fighter.x + NEAR_X && fighter.y - NEAR_Y < y && y < fighter.y
  }
}

impl Take {
  /// The take as it plays: the clip of the pack, from its frame 2.
  pub(super) fn taking(&self) -> Taking {
    let mut clip = self.pack.clip();
    clip.play_from(At::Frame(2));
    Taking { pack: self.pack, clip }
  }
}

impl Packs {
  /// The packs that stand, the oldest first.
  pub(super) fn standing(&self) -> &[Pack] {
    &self.standing
  }

  /// Places the packs of the next checks as `placing` says, on the spots of `map`.
  pub(super) fn place(&mut self, placing: Placing, map: &Map) {
    let ground = |x: i32| (0..map.height).find(|&y| map.hit(x.into(), y.into()));
    self.spots = match placing {
      Placing::Spots => {
        SPOTS.iter().filter_map(|&x| ground(x).map(|y| Spot { x, y: y - LIFT, wait: 0 })).collect()
      }
      Placing::Air(_) => Vec::new(),
    };
    self.placing = Some(placing);
  }

  /// Counts a sync, and checks the packs at each tenth: a heal on each spot that no pack holds
  /// and that waits no more, or packs at random points of the air from `chance`.
  pub(super) fn sync(&mut self, map: &Map, chance: &mut impl Chance) {
    self.syncs += 1;
    if self.syncs.is_multiple_of(EVERY) {
      self.check(map, chance);
    }
  }

  /// Checks the packs: a heal on each spot that no pack holds and that waits no more, or packs at
  /// random points of the air from `chance`.
  fn check(&mut self, map: &Map, chance: &mut impl Chance) {
    let Some(placing) = self.placing else { return };
    let Self { spots, standing, count, .. } = self;
    for spot in spots.iter_mut() {
      if standing.iter().any(|pack| (pack.x, pack.y) == (spot.x, spot.y)) {
        continue;
      }
      if spot.wait == 0 {
        spot.wait = RESPAWN;
        add(standing, count, PackKind::Heal, [spot.x, spot.y]);
      } else {
        spot.wait -= 1;
      }
    }
    if !spots.is_empty() {
      return;
    }
    let kind = match placing {
      Placing::Air(kind) => kind,
      Placing::Spots => PackKind::Heal,
    };
    for _ in 0..TRIES {
      if standing.len() >= MOST {
        break;
      }
      let point = loop {
        let width = chance.chance() * f64::from(map.width);
        let height = chance.chance() * f64::from(map.height);
        if !map.hit(width, height) {
          break [whole(width), whole(height)];
        }
      };
      add(standing, count, kind, point);
    }
  }

  /// Places the packs again for a new round on `map`, at once: the packs of the old round end,
  /// each spot of `map` waits for no check, the packs of a first check stand, and the next check
  /// comes after the syncs of a second, as in a new world.
  pub(super) fn again(&mut self, map: &Map, chance: &mut impl Chance) {
    self.standing.clear();
    if let Some(placing) = self.placing {
      self.place(placing, map);
    }
    self.syncs = 0;
    self.check(map, chance);
  }

  /// The fighter `id` takes each pack near its feet, the oldest first, unless it has no life:
  /// a heal gives it life, and a doom puts its life at 0, after which it takes no more.
  pub(super) fn take(&mut self, id: Id, fighter: &mut Fighter) -> Vec<Take> {
    let mut taken = Vec::new();
    let mut at = 0;
    while fighter.life > 0 && at < self.standing.len() {
      let pack = self.standing[at];
      if !pack.near(fighter) {
        at += 1;
        continue;
      }
      fighter.life = match pack.kind {
        PackKind::Heal => (fighter.life + HEAL).min(fighter.most()),
        PackKind::Doom => 0,
      };
      self.standing.remove(at);
      taken.push(Take { pack, by: id });
    }
    taken
  }
}

fn add(standing: &mut Vec<Pack>, count: &mut u32, kind: PackKind, [x, y]: [i32; 2]) {
  standing.push(Pack { id: *count, kind, x, y });
  *count += 1;
}

/// The whole part of a point of the map, which lies from 0 to its size.
#[expect(
  clippy::cast_possible_truncation,
  reason = "a point of the map lies in the range of an i32"
)]
fn whole(value: f64) -> i32 {
  value as i32
}

#[cfg(test)]
mod tests;
