use super::{Text, picture, texts};
use crate::gpu::Halves;
use crate::veil;

/// A view of the screen, with the name of the killer, if any, and the place of each text that it
/// shows there, in its pixels.
struct View {
  size: [u32; 2],
  killer: Option<&'static str>,
  /// The left edge of each glyph of the title, and their baseline.
  title: ([f64; 15], f64),
  /// The middle of the name and the top of its em box.
  name: [f64; 2],
  /// The left edge of each glyph of the word of the corner, and their baseline.
  corner: ([f64; 7], f64),
  /// The sizes of the fonts of the title, of the name and of the word of the corner.
  sizes: [f64; 3],
  /// The blur of the shadows of the title and of the name.
  blur: f64,
}

/// A wide, a tall, a very wide and an unstretched view.
const VIEWS: [View; 4] = [
  View {
    size: [1400, 800],
    killer: Some("Killer"),
    title: (
      [
        429.760_000_000_000_05,
        462.400_000_000_000_1,
        498.320_000_000_000_05,
        556.560_000_000_000_1,
        605.040_000_000_000_1,
        640.320_000_000_000_2,
        665.6,
        721.680_000_000_000_1,
        756.720_000_000_000_1,
        772.96,
        789.2,
        805.44,
        840.720_000_000_000_1,
        898.400_000_000_000_1,
        935.120_000_000_000_1,
      ],
      108.800_000_000_000_01,
    ),
    name: [702.36, 116.800_000_000_000_01],
    corner: ([674.32, 687.6, 692.88, 698.16, 703.439_999_999_999_9, 716.88, 728.4], 23.44),
    sizes: [59.146_240_000_000_006, 99.2, 19.169_28],
    blur: 8.0,
  },
  View {
    size: [800, 1400],
    killer: None,
    title: (
      [
        206.971_428_571_428_6,
        230.285_714_285_714_3,
        255.942_857_142_857_15,
        297.542_857_142_857_14,
        332.171_428_571_428_6,
        357.371_428_571_428_6,
        375.428_571_428_571_4,
        415.485_714_285_714_27,
        440.514_285_714_285_73,
        452.114_285_714_285_7,
        463.714_285_714_285_67,
        475.314_285_714_285_75,
        500.514_285_714_285_73,
        541.714_285_714_285_7,
        567.942_857_142_857_2,
      ],
      190.399_999_999_999_98,
    ),
    name: [401.685_714_285_714_3, 204.399_999_999_999_98],
    corner: (
      [
        381.657_142_857_142_84,
        391.142_857_142_857_1,
        394.914_285_714_285_7,
        398.685_714_285_714_2,
        402.457_142_857_142_8,
        412.057_142_857_142_8,
        420.285_714_285_714_3,
      ],
      41.019_999_999_999_996,
    ),
    sizes: [42.247_314_285_714_28, 70.857_142_857_142_85, 13.692_342_857_142_856],
    blur: 5.714_285_714_285_713_5,
  },
  View {
    size: [2560, 1080],
    killer: Some("Bob"),
    title: (
      [
        915.176_000_000_000_2,
        959.24,
        1_007.732_000_000_000_1,
        1_086.356_000_000_000_2,
        1151.804,
        1_199.432_000_000_000_2,
        1233.56,
        1309.268,
        1_356.572_000_000_000_1,
        1378.496,
        1400.42,
        1422.344,
        1_469.972_000_000_000_2,
        1_547.840_000_000_000_1,
        1_597.412_000_000_000_3,
      ],
      146.88,
    ),
    name: [1_283.186_000_000_000_1, 157.68],
    corner: (
      [
        1_245.331_999_999_999_9,
        1_263.260_000_000_000_2,
        1270.388,
        1277.516,
        1284.644,
        1302.788,
        1_318.340_000_000_000_1,
      ],
      31.644_000_000_000_002,
    ),
    sizes: [79.847_424, 133.920_000_000_000_02, 25.878_528_000_000_003],
    blur: 10.8,
  },
  View {
    size: [700, 500],
    killer: None,
    title: (
      [
        181.100_000_000_000_02,
        201.500_000_000_000_03,
        223.950_000_000_000_02,
        260.35,
        290.650_000_000_000_03,
        312.700_000_000_000_05,
        328.5,
        363.55,
        385.450_000_000_000_05,
        395.6,
        405.75,
        415.900_000_000_000_03,
        437.950_000_000_000_05,
        474.0,
        496.950_000_000_000_05,
      ],
      68.0,
    ),
    name: [351.475, 73.0],
    corner: ([333.95, 342.25, 345.55, 348.849_999_999_999_97, 352.15, 360.55, 367.75], 14.65),
    sizes: [36.966_4, 62.0, 11.980_8],
    blur: 5.0,
  },
];

impl View {
  /// The texts that the screen shows on the view, in the order that they cover each other.
  fn texts(&self) -> Vec<Text> {
    let glyph = |(letter, x): (char, f64), baseline, size, blur| Text {
      words: letter.to_string(),
      at: [x, baseline],
      size,
      centred: false,
      blur,
    };
    let [title, name, corner] = self.sizes;
    let mut texts: Vec<Text> = "Youwerekilledby"
      .chars()
      .zip(self.title.0)
      .map(|one| glyph(one, self.title.1, title, self.blur))
      .collect();
    let words = self.killer.unwrap_or("suicide").to_owned();
    texts.push(Text { words, at: self.name, size: name, centred: true, blur: self.blur });
    let corners = "KillCam".chars().zip(self.corner.0);
    texts.extend(corners.map(|one| glyph(one, self.corner.1, corner, 0.0)));
    texts
  }
}

/// Each text of the screen stands at its place in the pixels of the view, with its size and its
/// shadow, on views of each ratio, with the name of the killer or `suicide`: each text takes the
/// least stretch of the stage in x and in y, the middle of the stage stands at the middle of the
/// view, and the line of each text at its stretched place. The places hold to a billionth of a
/// pixel.
#[test]
fn each_text_of_the_screen_keeps_its_shape_at_its_place_on_each_view() {
  for view in &VIEWS {
    let (got, wanted) = (texts(view.size, view.killer), view.texts());
    assert_eq!(got.len(), wanted.len());
    for (got, wanted) in got.iter().zip(&wanted) {
      let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
      let same = got.words == wanted.words
        && near(got.at[0], wanted.at[0])
        && near(got.at[1], wanted.at[1])
        && near(got.size, wanted.size)
        && got.centred == wanted.centred
        && near(got.blur, wanted.blur);
      assert!(same, "{:?}: got {got:?}, want {wanted:?}", view.size);
    }
  }
}

/// The screen draws the full veil, and over it each text in white at its place on the view: a
/// glyph of the title on its baseline, the name of the killer, or `suicide`, centred under it,
/// both with a black shadow, and the word of the corner with none.
#[test]
fn the_screen_draws_the_full_veil_and_each_text_in_white_over_it() {
  let size = [1400, 800];
  let at = |bytes: &[[u8; 4]], x: u32, y: u32| bytes[(y * size[0] + x) as usize];
  let veil = veil::picture(size).bytes();
  let killed = picture(size, Some("Killer"), &Halves::default()).bytes();
  let alone = picture(size, None, &Halves::default()).bytes();
  assert_eq!(at(&killed, 5, 5), [143, 1, 1, 255]);
  assert_eq!([at(&killed, 430, 109), at(&killed, 554, 117)], [[255; 4]; 2]);
  assert_eq!(at(&alone, 529, 117), [255; 4]);
  assert_ne!(at(&alone, 554, 117), [255; 4]);
  let shade = at(&killed, 556, 117);
  assert!(shade[3] > at(&veil, 556, 117)[3] && shade[0] < 143, "{shade:?}");
  assert_eq!(at(&killed, 674, 23), [255; 4]);
  assert_eq!(at(&killed, 676, 23), at(&veil, 676, 23));
}
