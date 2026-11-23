//! The red veil over the whole view, which shows at each hit that wounds the fighter of the
//! player, as the server decided it, and fades in a quarter of a second.
//!
//! The veil is a stage of 700 by 500 units, stretched to the view in x and in y apart: a rectangle
//! with round corners, filled with a radial gradient of red that is transparent about its centre
//! and opaque at its radius and past it.

use crate::picture::{POINTS, Picture};

/// The width and the height of the stage of the veil, in its units.
pub(crate) const STAGE: [f64; 2] = [700.0, 500.0];

/// The radius of each corner of the stage, in its units.
const CORNER: f64 = 3.0;

/// The colour of the veil.
const RED: [u8; 3] = [143, 1, 1];

/// The centre of the gradient, in the units of the stage.
const CENTRE: [f64; 2] = [350.0, 250.05];

/// The radius of the gradient in x and in y, in the units of the stage.
const RADII: [f64; 2] = [429.342_720_000_000_04, 319.078_400_000_000_04];

/// The part of the radius in which the veil is transparent. From there to the radius, its opacity
/// grows to whole.
const INNER: f64 = 98.0 / 255.0;

/// The opacity of each frame of the veil after a hit, in 256ths: one frame for each step of the
/// world.
const FRAMES: [u8; 9] = [230, 205, 179, 154, 128, 102, 77, 51, 26];

/// The frame of the veil that shows, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Veil {
  shown: Option<usize>,
}

impl Veil {
  /// Plays a step of the world: a hit in the step shows the first frame, else the veil shows the
  /// frame after the last one, and none after the last frame.
  pub(crate) fn step(&mut self, hit: bool) {
    let next = self.shown.map(|at| at + 1).filter(|&at| at < FRAMES.len());
    self.shown = if hit { Some(0) } else { next };
  }

  /// The opacity of the frame that shows, from 0 to 1.
  pub(crate) fn opacity(self) -> f64 {
    self.shown.map_or(0.0, |at| f64::from(FRAMES[at]) / 256.0)
  }
}

/// The veil on a view of `size` pixels at full opacity.
pub(crate) fn picture(size: [u32; 2]) -> Picture {
  let mut picture = Picture::new(size, 1.0, [0.0, 0.0]);
  let scale = [0, 1].map(|axis| f64::from(size[axis]) / STAGE[axis]);
  picture.shade(|pixel| colour(scale, pixel));
  picture
}

/// The colour of the veil on `pixel`, with `scale` pixels for each unit of the stage in x and in
/// y: the gradient at the middle of the pixel, at the part of the pixel that the round corners
/// leave in the stage. Its red, green, blue and opacity are premultiplied, from 0 to 1.
fn colour(scale: [f64; 2], pixel: [u32; 2]) -> [f64; 4] {
  let unit =
    |offset: [f64; 2]| [0, 1].map(|axis| (f64::from(pixel[axis]) + offset[axis]) / scale[axis]);
  let [x, y] = unit([0.5, 0.5]);
  let reach = ((x - CENTRE[0]) / RADII[0]).hypot((y - CENTRE[1]) / RADII[1]);
  let near = |axis: usize| {
    let [low, high] = [unit([0.0; 2])[axis], unit([1.0; 2])[axis]];
    low < CORNER || high > STAGE[axis] - CORNER
  };
  let cover = if near(0) && near(1) {
    let inside: u32 = (0..POINTS * POINTS)
      .map(|point| {
        let offset =
          [point % POINTS, point / POINTS].map(|at| (f64::from(at) + 0.5) / f64::from(POINTS));
        u32::from(rounded(unit(offset)))
      })
      .sum();
    f64::from(inside) / f64::from(POINTS * POINTS)
  } else {
    1.0
  };
  let opacity = ((reach - INNER) / (1.0 - INNER)).clamp(0.0, 1.0) * cover;
  [RED[0], RED[1], RED[2], 255].map(|channel| f64::from(channel) / 255.0 * opacity)
}

/// Says whether the point `at` of the stage lies in it, past the arcs of its corners.
fn rounded(at: [f64; 2]) -> bool {
  let out = |axis: usize| (CORNER - at[axis]).max(at[axis] - (STAGE[axis] - CORNER)).max(0.0);
  out(0).hypot(out(1)) <= CORNER
}

#[cfg(test)]
mod tests {
  use super::{Veil, picture};

  /// The opacity of each frame after a hit, as 256ths.
  const FADE: [f64; 9] = [
    0.898_437_5,
    0.800_781_25,
    0.699_218_75,
    0.601_562_5,
    0.5,
    0.398_437_5,
    0.300_781_25,
    0.199_218_75,
    0.101_562_5,
  ];

  /// The opacity of a veil at each of `steps` steps, with a hit in each step of `hits`.
  fn played(steps: usize, hits: &[usize]) -> Vec<f64> {
    let mut veil = Veil::default();
    (0..steps)
      .map(|step| {
        veil.step(hits.contains(&step));
        veil.opacity()
      })
      .collect()
  }

  #[test]
  fn a_hit_shows_the_nine_frames_of_the_veil_at_its_step_and_the_eight_after_it() {
    assert_eq!(played(12, &[1]), [&[0.0], &FADE[..], &[0.0, 0.0]].concat());
    let twice = played(24, &[0, 12]);
    assert_eq!(twice, [&FADE[..], &[0.0; 3], &FADE[..], &[0.0; 3]].concat());
  }

  #[test]
  fn a_hit_while_the_veil_shows_starts_it_again_at_its_first_frame() {
    assert_eq!(played(15, &[0, 4]), [&FADE[..4], &FADE[..], &[0.0, 0.0]].concat());
    assert_eq!(played(10, &[0, 0]), [&FADE[..], &[0.0]].concat());
  }

  /// The pixels of the veil on a view of `size`, each at its place: the centre and the inner
  /// ellipse transparent, the gradient from there, the middle of each edge, each corner cut by its
  /// arc, and opaque past the radius.
  #[test]
  fn the_veil_is_clear_in_its_inner_ellipse_and_opaque_past_its_radius_on_any_view() {
    let views = [
      (
        [700, 500],
        [
          ([350, 250], [0; 4]),
          ([515, 250], [0; 4]),
          ([516, 250], [1, 0, 0, 1]),
          ([525, 250], [6, 0, 0, 10]),
          ([0, 250], [100, 1, 1, 178]),
          ([699, 250], [100, 1, 1, 178]),
          ([350, 0], [92, 1, 1, 165]),
          ([350, 499], [92, 1, 1, 165]),
          ([0, 0], [0; 4]),
          ([699, 499], [0; 4]),
          ([1, 0], [80, 1, 1, 143]),
          ([5, 5], [143, 1, 1, 255]),
        ],
      ),
      (
        [1400, 800],
        [
          ([700, 400], [0; 4]),
          ([1030, 400], [0; 4]),
          ([1031, 400], [0, 0, 0, 1]),
          ([1040, 400], [3, 0, 0, 5]),
          ([0, 400], [100, 1, 1, 178]),
          ([1399, 400], [100, 1, 1, 178]),
          ([700, 0], [93, 1, 1, 165]),
          ([700, 799], [92, 1, 1, 165]),
          ([0, 0], [0; 4]),
          ([1398, 798], [54, 0, 0, 96]),
          ([2, 0], [18, 0, 0, 32]),
          ([5, 5], [143, 1, 1, 255]),
        ],
      ),
    ];
    for (size, spots) in views {
      let bytes = picture(size).bytes();
      for ([x, y], expected) in spots {
        assert_eq!(bytes[(y * size[0] + x) as usize], expected, "{size:?} at {x} {y}");
      }
    }
  }
}
