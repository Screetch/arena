//! The sine of a browser: the sine rounded to the nearest number of 64 bits.
//!
//! A hash of the scenery multiplies a sine by tens of thousands and keeps its fraction, so one unit
//! in the last place of the sine changes the hash, and the sine of a system or of `libm` differs
//! there from the sine of a browser for some arguments. This sine reduces its argument and sums its
//! series in pairs of numbers of 64 bits, about 106 bits, and rounds once.

use std::f64::consts::FRAC_2_PI;

/// Pi over 2 in parts of 21 bits each, the largest first, so that the product of a part by a whole
/// number under 2^32 is exact.
const HALF_PI: [f64; 7] = [
  1.570_796_012_878_418,
  3.139_164_164_167_596e-7,
  6.223_369_259_164_557e-14,
  2.912_730_411_467_662_5e-20,
  1.644_624_610_775_752e-26,
  1.082_856_579_769_860_1e-32,
  9.415_205_271_428_978e-40,
];

/// The inverse of the factorial of each number from 0, each as a pair, the larger part first.
const FACTORIAL: [[f64; 2]; 28] = [
  [1.0, 0.0],
  [1.0, 0.0],
  [0.5, 0.0],
  [0.166_666_666_666_666_66, 9.251_858_538_542_97e-18],
  [0.041_666_666_666_666_664, 2.312_964_634_635_742_7e-18],
  [0.008_333_333_333_333_333, 1.156_482_317_317_871_4e-19],
  [0.001_388_888_888_888_889, -5.300_543_954_373_577e-20],
  [0.000_198_412_698_412_698_4, 1.720_955_829_342_070_5e-22],
  [2.480_158_730_158_73e-5, 2.151_194_786_677_588_2e-23],
  [2.755_731_922_398_589_3e-6, -1.858_393_274_046_472e-22],
  [2.755_731_922_398_589e-7, 2.376_771_462_225_029_7e-23],
  [2.505_210_838_544_172e-8, -1.448_814_070_935_912e-24],
  [2.087_675_698_786_81e-9, -1.207_345_059_113_26e-25],
  [1.605_904_383_682_161_3e-10, 1.258_529_458_875_209_8e-26],
  [1.147_074_559_772_972_5e-11, 2.065_551_275_283_074_5e-28],
  [7.647_163_731_819_816e-13, 7.038_728_777_334_53e-30],
  [4.779_477_332_387_385e-14, 4.399_205_485_834_081e-31],
  [2.811_457_254_345_520_6e-15, 1.650_884_273_086_143_3e-31],
  [1.561_920_696_858_622_5e-16, 1.191_067_966_027_375_4e-32],
  [8.220_635_246_624_33e-18, 2.214_189_411_960_426_5e-34],
  [4.110_317_623_312_165e-19, 1.441_297_337_865_952_7e-36],
  [1.957_294_106_339_126_3e-20, -1.364_350_383_008_790_8e-36],
  [8.896_791_392_450_574e-22, -7.911_402_614_872_376e-38],
  [3.868_170_170_630_684e-23, -8.843_177_655_482_344e-40],
  [1.611_737_571_096_118_4e-24, -3.684_657_356_450_976_6e-41],
  [6.446_950_284_384_474e-26, -1.933_040_423_370_346_5e-42],
  [2.479_596_263_224_797_6e-27, -1.295_373_096_476_522_9e-43],
  [9.183_689_863_795_546e-29, 1.430_315_039_678_732_2e-45],
];

/// The arguments under this bound reduce exactly, since each counts fewer than 2^32 quarters of a
/// turn. Above it, `libm` gives the sine.
const REDUCED: f64 = 6.0e9;

/// A number as the sum of two numbers of 64 bits, the larger first, which rounds to the larger.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
  high: f64,
  low: f64,
}

/// The sine of `x`, rounded to the nearest number, as a browser gives it, for each `x` under
/// [`REDUCED`].
pub(crate) fn sin(x: f64) -> f64 {
  if x.is_nan() || x.abs() >= REDUCED {
    return libm::sin(x);
  }
  let turns = (x * FRAC_2_PI).round();
  let rest = HALF_PI[1..]
    .iter()
    .fold(Pair::of(x - turns * HALF_PI[0]), |rest, part| rest.plus(&Pair::of(-(turns * part))));
  let square = rest.times(&rest);
  let value = match quarter(turns) {
    0 => rest.times(&series(&square, 1)),
    1 => series(&square, 0),
    2 => rest.times(&series(&square, 1)).negative(),
    _ => series(&square, 0).negative(),
  };
  value.high + value.low
}

/// The sum of the series of `(-1)^n square^n / (2n + first)!`, which gives the sine over the angle
/// for `first` 1 and the cosine for `first` 0, for an angle under a quarter of pi.
fn series(square: &Pair, first: usize) -> Pair {
  (0..FACTORIAL.len() / 2).rev().fold(Pair::of(0.0), |sum, n| {
    let [high, low] = FACTORIAL[2 * n + first];
    let term = if n % 2 == 1 { Pair { high: -high, low: -low } } else { Pair { high, low } };
    sum.times(square).plus(&term)
  })
}

impl Pair {
  fn of(value: f64) -> Self {
    Self { high: value, low: 0.0 }
  }

  fn plus(&self, other: &Self) -> Self {
    let high = self.high + other.high;
    let back = high - self.high;
    let error = (self.high - (high - back)) + (other.high - back);
    Self::sum(high, error + self.low + other.low)
  }

  fn times(&self, other: &Self) -> Self {
    let high = self.high * other.high;
    let error = self.high.mul_add(other.high, -high);
    Self::sum(high, error + (self.high * other.low + self.low * other.high))
  }

  fn negative(&self) -> Self {
    Self { high: -self.high, low: -self.low }
  }

  /// The pair of `high` and `low`, where `high` is the larger.
  fn sum(high: f64, low: f64) -> Self {
    let sum = high + low;
    Self { high: sum, low: low - (sum - high) }
  }
}

/// The quarter of a turn, from 0 to 3, of a count of `turns` quarters.
#[expect(
  clippy::cast_possible_truncation,
  reason = "the count is a whole number under 2^32 in size, and the remainder lies from 0 to 3"
)]
fn quarter(turns: f64) -> u8 {
  (turns as i64).rem_euclid(4) as u8
}

#[cfg(test)]
mod tests {
  use super::sin;

  /// The sine of a browser in each quarter of a turn, at an argument where the sine of `libm`
  /// differs from it by one unit in its last place, and at a large argument.
  #[test]
  fn the_sine_is_the_sine_of_a_browser_rounded_to_the_nearest_number() {
    let cases = [
      (0.5, 0.479_425_538_604_203),
      (2.0, 0.909_297_426_825_681_7),
      (3.5, -0.350_783_227_689_619_84),
      (5.0, -0.958_924_274_663_138_5),
      (6_024.590_8, -0.832_668_745_053_721_9),
      (-6_024.590_8, 0.832_668_745_053_721_9),
      (59_447.898_3, 0.443_485_576_933_926_54),
      (1_234_567.875, -0.481_140_778_264_311_6),
    ];
    for (x, want) in cases {
      assert_eq!(sin(x).to_bits(), f64::to_bits(want), "{x}");
    }
    assert_ne!(libm::sin(59_447.898_3).to_bits(), f64::to_bits(0.443_485_576_933_926_54));
  }

  /// Out of the arguments that it reduces exactly, the sine is the sine of `libm`.
  #[test]
  fn a_huge_argument_takes_the_sine_of_libm() {
    assert_eq!(sin(1e10).to_bits(), libm::sin(1e10).to_bits());
    assert!(sin(f64::NAN).is_nan());
  }
}
