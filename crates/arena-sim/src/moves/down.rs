//! The death of a fighter and its return: a fighter that leaves the world dies, a fighter at 0 life
//! goes down, and a fighter that was down for [`DOWN`] steps rises at a spawn of its team, else at
//! one of the [`SPAWNS`], unless its mode keeps it down until the next round, as [`Mode::stays`]
//! says.
//!
//! [`Mode::stays`]: super::Mode::stays

use super::{Chance, Fighter, Line, ROLES, Start, Team, Turn};

/// The points of the map where a fighter of the blue team rises, at its feet, at the left of the
/// map.
pub(super) const BLUE_SPAWNS: [[f64; 2]; 4] =
  [[200.0, 1799.0], [1000.0, 1799.0], [1140.0, 949.0], [1800.0, 1219.0]];

/// The points of the map where a fighter of the red team rises, at its feet, at the right of the
/// map.
pub(super) const RED_SPAWNS: [[f64; 2]; 4] =
  [[3250.0, 949.0], [3650.0, 1199.0], [3400.0, 1799.0], [4500.0, 1619.0]];

/// The points of the map where a fighter with no team rises, at its feet: the spawns of the blue
/// team, one point in the middle of the map, and the spawns of the red team.
pub const SPAWNS: [[f64; 2]; 9] = {
  let ([b0, b1, b2, b3], [r0, r1, r2, r3]) = (BLUE_SPAWNS, RED_SPAWNS);
  [b0, b1, b2, b3, [2800.0, 1099.0], r0, r1, r2, r3]
};

/// The steps that a fighter stays down.
pub(super) const DOWN: u32 = 100;

/// The protection of a fighter that rises.
const SAFE: u32 = 10;

/// The energy of a fighter that rises.
const RISEN: f64 = 99.0;

impl<C: Chance> Turn<'_, C> {
  /// Kills a fighter that left the world through its bottom or its top, with no killer and with
  /// its line of the log, puts a fighter at 0 life down, and makes a fighter that was down for
  /// [`DOWN`] steps rise. A mode that keeps a fighter down until the next round, and the role 0
  /// that its intents ask, make it a spectator at the end of the step of its [`DOWN`]th step down,
  /// so it never rises here. The pause at the end of a round stops the count of the steps down.
  pub(super) fn cycle(&mut self) {
    let (height, fighter) = (f64::from(self.map.height), &mut *self.fighter);
    if fighter.life != 0 {
      let line = if fighter.y > height + 200.0 {
        Line::FellOffMap(self.id)
      } else if fighter.y < -1000.0 {
        Line::FlewTooNearTheSun(self.id)
      } else {
        return;
      };
      (fighter.life, fighter.last_hit) = (0, None);
      self.started.push(Start::Line(line));
      return;
    }
    if fighter.down_time == 0 {
      fighter.show_weapon(0);
      fighter.down_time = 1;
    }
    if fighter.down_time < DOWN {
      fighter.down_time += u32::from(!self.paused);
      return;
    }
    if fighter.intents.role != 0 {
      fighter.rise(&mut *self.chance);
    }
  }
}

impl Fighter {
  /// Puts the fighter in the team that its player asked last, else in its own, at a spawn of that
  /// team, else at one of the [`SPAWNS`], which `chance` chooses, in the role that its intents ask,
  /// from 1 to 3, else in its own, with its full life, the energy of a rise, the first weapon of
  /// its role, no last hitter and its protection.
  pub(super) fn rise(&mut self, chance: &mut impl Chance) {
    if ROLES.contains(&self.intents.role) {
      self.role = self.intents.role;
    }
    if let Some(team) = self.asked.take() {
      self.team = Some(team);
    }
    let spawns = self.team.map_or(&SPAWNS[..], Team::spawns);
    let [x, y] = spawns[spawn(chance.chance(), spawns.len())];
    (self.x, self.y, self.life, self.energy) = (x, y, self.most(), RISEN);
    (self.down_time, self.safe, self.last_hit, self.slot) = (0, SAFE, None, 1);
    self.show_weapon(1 + (self.role - 1) * 3);
  }
}

/// The place among `count` spawns that a chance from 0 to 1, which it never gives, chooses.
#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  clippy::cast_precision_loss,
  reason = "a chance from 0 to 1, which it never gives, times a count of spawns, which is small, \
            truncates to a place from 0 to the count less 1"
)]
fn spawn(chance: f64, count: usize) -> usize {
  (chance * count as f64) as usize
}
