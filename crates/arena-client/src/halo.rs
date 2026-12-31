//! The halo of the team of a fighter: a disc of the colour of its team under its figure, which
//! fades from its middle to its edge. The graphics adapter draws its gradient, so a halo costs the
//! processor no pixel, and the quality of the graphics changes nothing of it.

use arena_sim::moves::Team;

use crate::sample::{Matrix, mul};

/// The top left corner of the square of a halo about the feet of its fighter, in units of the map.
const CORNER: [f64; 2] = [-65.5, -117.5];

/// The side of the square of a halo, in units of the map.
const SIDE: f64 = 136.5;

/// The radius of a halo about the middle of its square, in units of the map: past it, the halo is
/// clear.
const RADIUS: f64 = 67.747_84;

/// The halo of a fighter of a team on the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Halo {
  /// The team of the fighter, whose colours the halo shows.
  pub team: Team,
  /// The square of the halo, `[x, y, width, height]`, in pixels.
  pub rect: [f64; 4],
  /// The radius of the halo about the middle of its square, in pixels.
  pub radius: f64,
  /// Its opacity, from 0 to 1: the opacity of its fighter, so one half while it is down.
  pub opacity: f64,
}

impl Halo {
  /// The halo of a fighter of `team` at `opacity` whose feet stand at `feet` in units of the map,
  /// which `matrix` takes to pixels, or none for a fighter with no team.
  pub(crate) fn of(
    team: Option<Team>,
    feet: [f64; 2],
    opacity: f64,
    matrix: Matrix,
  ) -> Option<Self> {
    let team = team?;
    let [x, y] = [0, 1].map(|axis| feet[axis] + CORNER[axis]);
    let placed = mul(matrix, [1.0, 0.0, 0.0, 1.0, x, y]);
    let scale = matrix[0];
    let rect = [placed[4], placed[5], SIDE * scale, SIDE * scale];
    Some(Self { team, rect, radius: RADIUS * scale, opacity })
  }

  /// The colour of the middle of the halo and of its edge, each at its place, from 0 at the
  /// middle to 1 at the edge, with its opacity from 0 to 1.
  pub(crate) fn stops(&self) -> [(f64, [u8; 3], f64); 2] {
    match self.team {
      Team::Blue => [(0.0, [9, 9, 255], 0.352_941_2), (1.0, [0, 26, 247], 0.0)],
      Team::Red => [(0.0, [255, 9, 9], 0.352_941_2), (1.0, [247, 0, 0], 0.0)],
    }
  }
}

#[cfg(test)]
mod tests {
  use arena_sim::moves::Team;

  use super::Halo;

  /// The halo of each team, standing and down, at the feet (1000, 1800) of the map at the scale 1:
  /// the square, the gradient and the opacity of the design of the halo, and no halo for a fighter
  /// with no team.
  #[test]
  fn the_halo_of_each_team_fills_its_square_with_its_gradient_at_the_opacity_of_its_fighter() {
    const UNIT: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let drawn = |team, opacity| {
      let halo = Halo::of(Some(team), [1000.0, 1800.0], opacity, UNIT).expect("a team");
      let [x, y, width, height] = halo.rect;
      let centre = [x + width / 2.0, y + height / 2.0];
      (halo.rect, centre, halo.radius, halo.stops(), halo.opacity)
    };
    let blue = [(0.0, [9, 9, 255], 0.352_941_2), (1.0, [0, 26, 247], 0.0)];
    let red = [(0.0, [255, 9, 9], 0.352_941_2), (1.0, [247, 0, 0], 0.0)];
    let square = [934.5, 1682.5, 136.5, 136.5];
    let centre = [1002.75, 1750.75];
    for (team, stops) in [(Team::Blue, blue), (Team::Red, red)] {
      for opacity in [1.0, 0.5] {
        assert_eq!(drawn(team, opacity), (square, centre, 67.747_84, stops, opacity));
      }
    }
    assert_eq!(Halo::of(None, [1000.0, 1800.0], 1.0, UNIT), None);
  }
}
