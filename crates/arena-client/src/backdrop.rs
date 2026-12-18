//! The layers that a client draws behind Dusk Valley, the farthest first: a sky at dusk with its
//! sun and its stars, clouds that drift, mountains, hills and a near ground. Each layer shows in
//! characters, at its own parallax, by tiles of [`TILE`] cells, which a client measures once for
//! each scale and keeps.

use std::collections::HashMap;

use libm::{exp, pow};

use crate::cells::{Glyph, Grid, Look, TILE, hash as hash2, single};
use crate::font::Glyphs;
use crate::paint::{Painter, Plan, Tile};
use crate::view::View;

/// The points on each side of a cell at which a layer is measured.
const TAPS: u16 = 2;

/// The most tiles of each layer that a client keeps.
const KEEP: usize = 40;

/// The most tiles that one frame measures, over all the layers.
const BUDGET: usize = 12;

/// The y at which the gradient of the sky ends.
const HORIZON: f64 = 640.0;

/// The x and the y of the centre of the sun, and its radius.
const SUN: [f64; 3] = [1180.0, 455.0, 34.0];

/// The y about which the mountains fade into their foot.
const FOOT: f64 = 672.0;

/// The colours of the sky from its top to the horizon, each at its part of the height.
const SKY: [(f64, u32); 5] =
  [(0.0, 0x0b_10_26), (0.3, 0x1c_25_56), (0.58, 0x5a_44_86), (0.8, 0xc9_6f_7e), (1.0, 0xf5_b2_6c)];

const GLOW: u32 = 0xff_c9_87;
const SUN_CORE: u32 = 0xff_f4_d2;
const SUN_EDGE: u32 = 0xff_d2_7a;
const STAR: u32 = 0xf4_f1_ff;
const CLOUD_LIT: u32 = 0xf6_c3_a8;
const CLOUD_SHADE: u32 = 0x5d_4a_80;
const MOUNT_LIT: u32 = 0x7a_5f_93;
const MOUNT_SHADE: u32 = 0x2f_2d_57;
const SNOW_LIT: u32 = 0xf1_d8_e6;
const SNOW_SHADE: u32 = 0x8f_86_bd;
const HAZE: u32 = 0xc1_7a_8c;
const FOOT_INK: u32 = 0x5b_4a_72;
const HILL_LIT: u32 = 0x4a_54_70;
const HILL_SHADE: u32 = 0x26_30_48;
const HILL_MOSS: u32 = 0x34_46_3f;
const HILL_RIM: u32 = 0xc9_8a_8f;
const HILL_HAZE: u32 = 0x8a_6a_86;
const NEAR_LIT: u32 = 0x26_32_3c;
const NEAR_SHADE: u32 = 0x14_1b_24;
const NEAR_RIM: u32 = 0x7d_5f_6c;
const NEAR_GREEN: u32 = 0x2f_4a_3c;
const NEAR_MOSS: u32 = 0x3f_5a_40;
const NEAR_FIELD: u32 = 0x5a_48_38;
const NEAR_MIST: u32 = 0x3d_3c_5c;

/// A colour, each channel from 0 to 1.
type Rgb = [f64; 3];

/// A layer behind the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Layer {
  Sky,
  Clouds,
  Mountains,
  Hills,
  Near,
}

/// The line of a ridge above one x: its top, its slope, and, for a mountain, the mean top about it,
/// under which its haze thickens, and the depth of its snow.
#[derive(Clone, Copy, Default)]
struct Column {
  top: f64,
  base: f64,
  slope: f64,
  snow: f64,
}

impl Layer {
  /// The layers, the farthest first.
  pub(crate) const ALL: [Self; 5] =
    [Self::Sky, Self::Clouds, Self::Mountains, Self::Hills, Self::Near];

  /// The part of a move of the view that the layer takes, in x and in y.
  fn parallax(self) -> [f64; 2] {
    match self {
      Self::Sky => [0.0, 0.0],
      Self::Clouds => [0.035, 0.0],
      Self::Mountains => [0.12, 0.06],
      Self::Hills => [0.28, 0.12],
      Self::Near => [0.5, 0.2],
    }
  }

  /// The units by which the layer moves to the left at each second.
  fn drift(self) -> f64 {
    if self == Self::Clouds { 5.0 } else { 0.0 }
  }

  /// How the measure of a cell of the layer becomes a character.
  fn look(self) -> Look {
    let (gain, density, fill_shade) = match self {
      Self::Sky => (1.15, 0.75, 0.8),
      Self::Clouds => (1.2, 1.0, 0.75),
      Self::Mountains => (1.25, 1.2, 0.7),
      Self::Hills => (1.3, 1.5, 0.65),
      Self::Near => (1.4, 1.8, 0.6),
    };
    Look { grain: 1.0, gain, density, fill: 1.0, fill_shade, ..Look::PLAIN }
  }

  /// The line of the ridge of the layer above `x`, which only the mountains, the hills and the
  /// near ground have.
  fn column(self, x: f64) -> Column {
    match self {
      Self::Sky | Self::Clouds => Column::default(),
      Self::Mountains => mountain(x),
      Self::Hills => ridge(hill, x),
      Self::Near => ridge(near, x),
    }
  }

  /// The colour and the opacity of the layer at `point`, under the ridge `column`, or none where
  /// the layer shows nothing.
  fn at(self, point: [f64; 2], column: Column) -> Option<[f64; 4]> {
    match self {
      Self::Sky => Some(sky(point)),
      Self::Clouds => cloud(point),
      Self::Mountains => mountain_at(point[1], column),
      Self::Hills => hill_at(point, column),
      Self::Near => near_at(point, column),
    }
  }

  /// The glyph of each cell of the tile at (`column`, `row`) of `grid` that shows a character, row
  /// by row. Each cell keeps the mean of [`TAPS`] by [`TAPS`] points, of the colours weighted by
  /// their opacity and of the opacities.
  pub(crate) fn tile(self, grid: &Grid, column: i32, row: i32) -> Vec<Glyph> {
    let (span, step) = (grid.span(), grid.unit() / f64::from(TAPS));
    let (left, top) = (f64::from(column) * span, f64::from(row) * span);
    let point = |at: u16, from: f64| from + (f64::from(at) + 0.5) * step;
    let ridges: Vec<Column> = (0..TILE * TAPS).map(|at| self.column(point(at, left))).collect();
    let (mut cells, mut any) = (Vec::with_capacity(usize::from(TILE) * usize::from(TILE)), false);
    for y in 0..TILE {
      for x in 0..TILE {
        let mut sum = [0.0_f32; 4];
        for tap in 0..TAPS * TAPS {
          let (across, down) = (x * TAPS + tap % TAPS, y * TAPS + tap / TAPS);
          let ridge = ridges[usize::from(across)];
          let Some(got) = self.at([point(across, left), point(down, top)], ridge) else {
            continue;
          };
          let weighted = [got[0] * got[3], got[1] * got[3], got[2] * got[3], got[3]];
          for (sum, part) in sum.iter_mut().zip(weighted) {
            *sum = single(f64::from(*sum) + part);
          }
          any = true;
        }
        cells.push(sum.map(|sum| sum / f32::from(TAPS * TAPS)));
      }
    }
    if !any {
      return Vec::new();
    }
    let origin = [f64::from(column), f64::from(row)].map(|at| at * f64::from(TILE));
    self.look().glyphs(&cells, TILE, origin, 0.0)
  }

  /// The tiles of `grid` that the layer shows in `view` at `time` seconds, row by row, each with
  /// its column, its row and the pixel of its top left corner.
  pub(crate) fn spots(self, view: &View, grid: &Grid, time: f64) -> Vec<(i32, i32, [i32; 2])> {
    let ([fx, fy], [left, top]) = (self.parallax(), view.corner());
    let (span, shown, scale) = (grid.span(), view.shown(), view.scale());
    let at = [left * fx - time * self.drift(), top * fy];
    let corner = at.map(|at| (-at * scale + 0.5).floor());
    let side = f64::from(TILE) * f64::from(grid.cell());
    let mut spots = Vec::new();
    let mut row = (at[1] / span).floor();
    while row * span < at[1] + shown[1] {
      let mut column = (at[0] / span).floor();
      while column * span < at[0] + shown[0] {
        let origin = [corner[0] + column * side, corner[1] + row * side];
        spots.push((whole(column), whole(row), origin.map(whole)));
        column += 1.0;
      }
      row += 1.0;
    }
    spots
  }
}

/// A tile of a layer that a client keeps, with the count of the last touch of a tile that showed
/// it.
struct Kept {
  tile: Option<Tile>,
  touched: u64,
}

/// The tiles of the layers that the painter drew at the scale of the last view.
///
/// A layer changes only by its drift, so a tile is measured once for each scale and moves with the
/// view. A frame measures at most [`BUDGET`] tiles, and a tile that it does not measure shows in a
/// later frame. Each layer keeps at most [`KEEP`] tiles, and forgets first the tile that showed
/// least lately.
#[derive(Default)]
pub(crate) struct Behind {
  grid: Option<Grid>,
  kept: [HashMap<(i32, i32), Kept>; 5],
  touches: u64,
}

impl Behind {
  /// Keeps the tiles of each layer that `view` shows at `time` seconds, and gives each one that
  /// shows a character, the farthest layer first, with the pixel of its top left corner.
  pub(crate) fn tiles<G: Glyphs>(
    &mut self,
    painter: &mut Painter<G>,
    view: &View,
    time: f64,
  ) -> Vec<(Layer, (i32, i32), [i32; 2])> {
    let grid = Grid::new(view.scale());
    if self.grid != Some(grid) {
      self.kept = Default::default();
      self.grid = Some(grid);
    }
    let (mut budget, mut shown) = (BUDGET, Vec::new());
    for layer in Layer::ALL {
      let kept = &mut self.kept[layer as usize];
      for (column, row, origin) in layer.spots(view, &grid, time) {
        self.touches += 1;
        let at = (column, row);
        if let Some(held) = kept.get_mut(&at) {
          held.touched = self.touches;
        } else if budget > 0 {
          budget -= 1;
          let glyphs = layer.tile(&grid, column, row);
          let plan =
            Plan { cells: [u32::from(TILE); 2], cell: [grid.cell(); 2], margin: 0, trim: [0; 4] };
          let baked = (!glyphs.is_empty()).then(|| painter.bake(plan, &glyphs));
          kept.insert(at, Kept { tile: baked, touched: self.touches });
          while kept.len() > KEEP {
            let oldest = kept.iter().min_by_key(|(_, held)| held.touched).map(|(&at, _)| at);
            oldest.and_then(|oldest| kept.remove(&oldest));
          }
        } else {
          continue;
        }
        if kept.get(&at).is_some_and(|held| held.tile.is_some()) {
          shown.push((layer, at, origin));
        }
      }
    }
    shown
  }

  /// The texture of the tile `at` of `layer`, when it holds one.
  pub(crate) fn tile(&self, layer: Layer, at: (i32, i32)) -> Option<&Tile> {
    self.kept[layer as usize].get(&at).and_then(|held| held.tile.as_ref())
  }
}

/// The colour of `hex`, a colour of 8 bits by channel in sRGB.
fn rgb(hex: u32) -> Rgb {
  [16, 8, 0].map(|shift| f64::from((hex >> shift) & 0xff) / 255.0)
}

fn opaque(colour: Rgb) -> [f64; 4] {
  [colour[0], colour[1], colour[2], 1.0]
}

fn mix(from: Rgb, to: Rgb, part: f64) -> Rgb {
  [0, 1, 2].map(|at| from[at] + (to[at] - from[at]) * part)
}

fn smooth(part: f64) -> f64 {
  part * part * (3.0 - 2.0 * part)
}

fn clamped(value: f64) -> f64 {
  value.clamp(0.0, 1.0)
}

/// 0 under `from`, 1 over `to`, and a smooth step between them.
fn ramp(from: f64, to: f64, value: f64) -> f64 {
  smooth(clamped((value - from) / (to - from)))
}

/// A noise from 0 to 1 at `x`.
pub(crate) fn hash(x: f64) -> f64 {
  let wave = crate::sine::sin(x * 127.1 + 311.7) * 43758.5453;
  wave - wave.floor()
}

/// A smooth noise along x.
fn noise(x: f64) -> f64 {
  let low = x.floor();
  hash(low) + (hash(low + 1.0) - hash(low)) * smooth(x - low)
}

/// A smooth noise on the plane.
fn noise2(x: f64, y: f64) -> f64 {
  let (left, top) = (x.floor(), y.floor());
  let (across, down) = (smooth(x - left), smooth(y - top));
  let [first, right, under, far] =
    [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(i, j)| hash2(left + i, top + j));
  first
    + (right - first) * across
    + (under - first) * down
    + (first - right - under + far) * across * down
}

/// The sum of `octaves` octaves of `wave` from `x`, each twice as fine and half as strong as the
/// one before it, over the sum of their strengths.
fn octaves(mut x: f64, count: u8, wave: impl Fn(f64) -> f64) -> f64 {
  let (mut sum, mut strength, mut total) = (0.0, 0.5, 0.0);
  for _ in 0..count {
    sum += strength * wave(x);
    total += strength;
    x = x * 2.03 + 17.1;
    strength *= 0.5;
  }
  sum / total
}

fn fbm(x: f64, count: u8) -> f64 {
  octaves(x, count, noise)
}

fn ridged(x: f64, count: u8) -> f64 {
  octaves(x, count, |x| 1.0 - (2.0 * noise(x) - 1.0).abs())
}

/// The sum of `count` octaves of the noise of the plane from (x, y), as [`octaves`] says.
fn fbm2(mut x: f64, mut y: f64, count: u8) -> f64 {
  let (mut sum, mut strength, mut total) = (0.0, 0.5, 0.0);
  for _ in 0..count {
    sum += strength * noise2(x, y);
    total += strength;
    x = x * 2.03 + 17.1;
    y = y * 2.03 + 5.3;
    strength *= 0.5;
  }
  sum / total
}

/// The colour of the sky at `u`, from 0 at its top to 1 at the horizon, which the last stop of
/// [`SKY`] holds.
fn gradient(u: f64) -> Rgb {
  let at = SKY[1..].iter().position(|&(to, _)| u <= to).unwrap_or(SKY.len() - 2);
  let [(from, low), (to, high)] = [SKY[at], SKY[at + 1]];
  mix(rgb(low), rgb(high), (u - from) / (to - from))
}

fn sky([x, y]: [f64; 2]) -> [f64; 4] {
  let mut colour = gradient(clamped(y / HORIZON));
  let (dx, dy) = (x - SUN[0], y - SUN[1]);
  let far = (dx * dx + dy * dy).sqrt();
  colour = mix(colour, rgb(GLOW), 0.6 * exp(-far / 170.0));
  if far < SUN[2] {
    return opaque(mix(rgb(SUN_CORE), rgb(SUN_EDGE), far / SUN[2]));
  }
  if y < 360.0 {
    let (gx, gy) = ((x / 11.0).floor(), (y / 11.0).floor());
    if hash2(gx, gy) > 0.972 {
      let sx = (gx + 0.2 + 0.6 * hash2(gy, gx)) * 11.0;
      let sy = (gy + 0.2 + 0.6 * hash2(gx + 3.0, gy + 5.0)) * 11.0;
      if (x - sx).abs() < 2.6 && (y - sy).abs() < 2.6 {
        colour = mix(colour, rgb(STAR), 1.0 - y / 360.0);
      }
    }
  }
  opaque(colour)
}

fn density(x: f64, y: f64) -> f64 {
  let band = ramp(60.0, 170.0, y) * (1.0 - ramp(380.0, 520.0, y));
  fbm2(x / 230.0, y / 60.0, 4) * band
}

fn cloud([x, y]: [f64; 2]) -> Option<[f64; 4]> {
  if !(60.0..=520.0).contains(&y) {
    return None;
  }
  let dense = density(x, y);
  let alpha = ramp(0.42, 0.62, dense) * 0.9;
  if alpha <= 0.0 {
    return None;
  }
  let lit = clamped(0.5 + (dense - density(x, y - 14.0)) * 6.0);
  let colour = mix(rgb(CLOUD_SHADE), rgb(CLOUD_LIT), lit);
  Some([colour[0], colour[1], colour[2], alpha])
}

fn peak(x: f64) -> f64 {
  655.0 - 250.0 * pow(ridged(x / 520.0, 5), 1.6) - 35.0 * fbm(x / 70.0 + 40.0, 3)
}

fn mountain(x: f64) -> Column {
  let top = peak(x);
  let mut base = 0.0;
  for step in -3..=3 {
    base += peak(x + f64::from(step) * 48.0 / 3.0);
  }
  let slope = (peak(x + 24.0) - peak(x - 24.0)) / 48.0;
  let snow = (520.0 - top) * 0.35 + 8.0 * noise(x / 13.0);
  Column { top, base: base / 7.0, slope, snow }
}

fn mountain_at(y: f64, column: Column) -> Option<[f64; 4]> {
  if y < column.top {
    return None;
  }
  let lit = clamped(0.45 + column.slope * 0.9);
  let mut colour = mix(rgb(MOUNT_SHADE), rgb(MOUNT_LIT), lit);
  if column.top < 500.0 && y - column.top < column.snow {
    colour = mix(rgb(SNOW_SHADE), rgb(SNOW_LIT), lit);
  }
  colour = mix(colour, rgb(HAZE), 0.15 + 0.55 * ramp(column.base, FOOT + 10.0, y));
  Some(opaque(mix(colour, rgb(FOOT_INK), ramp(FOOT - 30.0, FOOT + 70.0, y))))
}

/// The top and the slope of the ridge `line` above `x`.
fn ridge(line: fn(f64) -> f64, x: f64) -> Column {
  Column { top: line(x), slope: (line(x + 3.0) - line(x - 3.0)) / 6.0, ..Column::default() }
}

fn hill(x: f64) -> f64 {
  785.0 - 85.0 * fbm(x / 330.0 + 3.0, 4) - 18.0 * fbm(x / 55.0 + 9.0, 2)
}

fn hill_at([x, y]: [f64; 2], column: Column) -> Option<[f64; 4]> {
  if y < column.top {
    return None;
  }
  if y - column.top < 3.5 {
    return Some(opaque(rgb(HILL_RIM)));
  }
  let colour = mix(rgb(HILL_SHADE), rgb(HILL_LIT), clamped(0.45 + column.slope * 1.2));
  let colour = mix(colour, rgb(HILL_MOSS), 0.6 * ramp(0.55, 0.75, noise2(x / 90.0, y / 40.0)));
  Some(opaque(mix(colour, rgb(HILL_HAZE), 0.18)))
}

fn near(x: f64) -> f64 {
  905.0 - 75.0 * fbm(x / 420.0 + 11.0, 4) - 14.0 * fbm(x / 40.0 + 2.0, 2)
}

fn near_at([x, y]: [f64; 2], column: Column) -> Option<[f64; 4]> {
  if y < column.top {
    return None;
  }
  let depth = y - column.top;
  if depth < 3.0 {
    return Some(opaque(rgb(NEAR_RIM)));
  }
  let mut colour = mix(rgb(NEAR_SHADE), rgb(NEAR_LIT), clamped(0.4 + column.slope * 1.2));
  let green = ramp(0.42, 0.62, noise2(x / 140.0, y / 110.0)) * ramp(6.0, 40.0, depth);
  colour = mix(colour, rgb(NEAR_GREEN), 0.75 * green);
  let moss = ramp(0.6, 0.78, noise2(x / 55.0 + 7.0, y / 45.0 + 3.0)) * ramp(10.0, 50.0, depth);
  colour = mix(colour, rgb(NEAR_MOSS), 0.5 * moss);
  let field =
    ramp(0.62, 0.8, noise2(x / 190.0 + 31.0, y / 120.0 + 11.0)) * ramp(60.0, 140.0, depth);
  colour = mix(colour, rgb(NEAR_FIELD), 0.55 * field);
  Some(opaque(mix(colour, rgb(NEAR_MIST), 0.45 * ramp(90.0, 320.0, depth))))
}

#[expect(
  clippy::cast_possible_truncation,
  reason = "a tile and a pixel of a layer are whole numbers, far under 2^31 at each zoom and time"
)]
fn whole(value: f64) -> i32 {
  value as i32
}

#[cfg(test)]
mod tests {
  use arena_sim::map::DUSK;
  use winit::keyboard::Key;

  use super::{Behind, KEEP, Layer};
  use crate::cells::{Grid, RAMP};
  use crate::gpu::Gpu;
  use crate::view::View;

  /// A cell of a layer: the layer, the scale of its grid, its tile, its cell in the tile, and its
  /// character, ink, fill and opacity.
  type Case = (Layer, f64, (i32, i32), (u16, u16), char, [u8; 3], [u8; 3], f64);

  /// The cells of the test of each cell of each layer.
  const CASES: [Case; 30] = {
    use Layer::{Clouds, Hills, Mountains, Near, Sky};
    [
      (Sky, 1.0, (0, 0), (0, 0), '.', [13, 19, 45], [11, 15, 36], 1.0),
      (Sky, 1.0, (0, 0), (47, 35), '-', [70, 62, 127], [56, 49, 102], 1.0),
      (Sky, 1.0, (0, 0), (47, 47), ':', [112, 82, 154], [90, 66, 123], 1.0),
      (Sky, 1.0, (3, 1), (0, 0), '+', [188, 142, 154], [150, 114, 123], 1.0),
      (Sky, 1.0, (3, 1), (47, 23), '+', [255, 168, 137], [204, 135, 109], 1.0),
      (Sky, 1.0, (3, 1), (47, 35), '*', [255, 206, 126], [204, 165, 101], 1.0),
      (Sky, 1.8, (0, 0), (47, 23), '.', [32, 42, 96], [26, 34, 77], 1.0),
      (Sky, 1.8, (0, 0), (47, 47), ':', [104, 79, 154], [83, 63, 123], 1.0),
      (
        Clouds,
        1.0,
        (2, 1),
        (4, 0),
        '.',
        [255, 212, 194],
        [191, 159, 146],
        0.074_607_381_597_161_29,
      ),
      (Clouds, 1.0, (2, 1), (21, 1), '+', [255, 202, 191], [191, 152, 143], 1.0),
      (
        Clouds,
        1.0,
        (2, 1),
        (37, 2),
        '+',
        [255, 234, 202],
        [191, 176, 151],
        0.681_045_368_313_789_4,
      ),
      (Clouds, 1.0, (2, 1), (12, 6), '.', [112, 89, 154], [84, 67, 115], 0.067_042_574_286_460_88),
      (Clouds, 1.8, (-1, 0), (1, 22), '+', [191, 152, 174], [143, 114, 131], 1.0),
      (Clouds, 1.8, (-1, 0), (23, 44), '*', [255, 234, 202], [191, 175, 151], 1.0),
      (Mountains, 1.0, (1, 1), (46, 13), '.', [188, 165, 227], [132, 116, 159], 0.375),
      (Mountains, 1.0, (1, 1), (42, 27), '*', [145, 102, 141], [102, 72, 99], 1.0),
      (Mountains, 1.0, (1, 1), (47, 47), '=', [114, 93, 143], [80, 65, 100], 1.0),
      (Mountains, 0.6, (0, 1), (41, 12), ':', [108, 85, 136], [75, 60, 95], 0.375),
      (Mountains, 0.6, (0, 1), (44, 31), '+', [201, 136, 173], [141, 95, 121], 1.0),
      (Hills, 1.0, (0, 2), (0, 0), '=', [85, 92, 107], [55, 60, 70], 1.0),
      (Hills, 1.0, (0, 2), (47, 11), '*', [100, 104, 139], [65, 67, 90], 1.0),
      (Hills, 1.0, (0, 2), (47, 47), '*', [93, 101, 116], [61, 66, 75], 1.0),
      (Hills, 1.8, (-1, 1), (34, 43), '-', [255, 179, 186], [166, 117, 121], 0.375),
      (Hills, 1.8, (-1, 1), (4, 47), '+', [89, 92, 126], [58, 60, 82], 1.0),
      (Near, 1.0, (0, 2), (0, 10), '=', [109, 95, 111], [65, 57, 66], 1.0),
      (Near, 1.0, (0, 2), (31, 20), ':', [32, 43, 56], [19, 26, 33], 1.0),
      (Near, 1.0, (0, 2), (41, 38), '=', [66, 90, 92], [40, 54, 55], 1.0),
      (Near, 0.6, (3, 2), (41, 6), '=', [175, 133, 151], [105, 80, 91], 0.75),
      (Near, 0.6, (3, 2), (36, 17), '=', [72, 93, 80], [43, 56, 48], 1.0),
      (Near, 0.6, (3, 2), (47, 47), '+', [66, 78, 98], [40, 47, 59], 1.0),
    ]
  };

  /// Each cell of each layer, at several places and scales, as the drawing that the expected values
  /// come from shows it: the dusk, the glow of the sun and the sun of the sky, the lit and the
  /// shaded edges of the clouds, the snow, the haze and the foot of the mountains, the rim and the
  /// moss of the hills, and the rim, the green and the mist of the near ground.
  #[test]
  fn each_cell_of_each_layer_shows_the_character_colours_and_opacity_of_its_measure() {
    for (layer, scale, (column, row), cell, character, ink, fill, opacity) in CASES {
      let glyphs = layer.tile(&Grid::new(scale), column, row);
      let found = glyphs.iter().find(|glyph| (glyph.column, glyph.row) == cell);
      let got = found.expect("the cell shows a glyph");
      assert_eq!(
        (RAMP[usize::from(got.level)], got.ink, got.fill, got.opacity),
        (character, ink, fill, opacity),
        "the cell {cell:?} of the tile ({column}, {row}) of {layer:?} at the scale {scale}"
      );
    }
  }

  #[test]
  fn a_tile_of_a_layer_shows_one_glyph_for_each_cell_that_the_layer_covers() {
    use Layer::{Clouds, Hills, Mountains, Near, Sky};
    let tiles = [
      (Sky, 1.0, (0, 0), 2304),
      (Clouds, 1.0, (2, 1), 220),
      (Clouds, 1.8, (-1, 0), 673),
      (Clouds, 1.0, (0, 2), 0),
      (Mountains, 1.0, (1, 1), 1286),
      (Mountains, 0.6, (0, 1), 1542),
      (Mountains, 1.0, (0, 0), 0),
      (Hills, 1.8, (-1, 1), 172),
      (Near, 1.0, (0, 2), 1750),
      (Near, 0.6, (3, 2), 1935),
    ];
    for (layer, scale, (column, row), count) in tiles {
      let got = layer.tile(&Grid::new(scale), column, row).len();
      assert_eq!(got, count, "{layer:?} {scale} {column} {row}");
    }
  }

  /// A view of 1600 by 1000 units at the scale 1.8, from (1000, 600), at 12.5 seconds: each layer
  /// shows the tiles that hold a character at the pixels of the drawing that the expected values
  /// come from, as its parallax and the drift of the clouds place them.
  #[test]
  fn each_layer_places_its_tiles_at_its_parallax_and_its_drift() {
    let mut view = View::new(&DUSK, [2880, 1800]);
    view.follow([1000.0, 600.0]);
    let grid = Grid::new(view.scale());
    let placed = |xs: &[i32], ys: &[i32]| -> Vec<[i32; 2]> {
      ys.iter().flat_map(|&y| xs.iter().map(move |&x| [x, y])).collect()
    };
    let wanted = [
      (Layer::Sky, placed(&[0, 672, 1344, 2016, 2688], &[0, 672, 1344])),
      (Layer::Clouds, placed(&[-622, 50, 722, 1394, 2066, 2738], &[0, 672])),
      (Layer::Mountains, placed(&[-216, 456, 1128, 1800, 2472], &[607, 1279])),
      (Layer::Hills, placed(&[-504, 168, 840, 1512, 2184, 2856], &[542, 1214])),
      (Layer::Near, placed(&[-228, 444, 1116, 1788, 2460], &[1128])),
    ];
    for (layer, origins) in wanted {
      let spots = layer.spots(&view, &grid, 12.5).into_iter();
      let shown = spots.filter(|&(column, row, _)| !layer.tile(&grid, column, row).is_empty());
      assert_eq!(shown.map(|(_, _, origin)| origin).collect::<Vec<_>>(), origins, "{layer:?}");
    }
  }

  /// A frame measures at most 12 tiles of the layers, the farthest layer first, so the layers fill
  /// in over a few frames, and each layer keeps at most [`KEEP`] tiles, the ones that showed last,
  /// while the clouds drift past many tiles. A new scale measures each tile again.
  #[test]
  fn a_frame_measures_at_most_12_tiles_and_each_layer_keeps_its_last_40() {
    let gpu = Gpu::held();
    let mut painter = gpu.painter();
    let mut behind = Behind::default();
    let view = View::new(&DUSK, [320, 200]);
    let held =
      |behind: &Behind| behind.kept.iter().map(std::collections::HashMap::len).sum::<usize>();
    let first = behind.tiles(&mut painter, &view, 0.0);
    assert_eq!(held(&behind), 12);
    assert!(first.iter().all(|&(layer, at, _)| behind.tile(layer, at).is_some()));
    assert_eq!(first.iter().filter(|(layer, ..)| *layer == Layer::Sky).count(), 4);
    let mut seen = 12;
    for second in 1..60_u32 {
      behind.tiles(&mut painter, &view, 200.0 * f64::from(second));
      let now = held(&behind);
      assert!(now <= seen + 12 && behind.kept.iter().all(|kept| kept.len() <= KEEP));
      seen = now;
    }
    assert_eq!(behind.kept[Layer::Clouds as usize].len(), KEEP);
    let mut zoomed = view;
    zoomed.key(&Key::Character("+".into()));
    behind.tiles(&mut painter, &zoomed, 0.0);
    assert_eq!(held(&behind), 12);
  }
}
