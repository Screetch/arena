use super::{Text, picture, texts};
use crate::gpu::Halves;
use crate::veil;

/// The left edge of each glyph of the title, in the units of the stage.
const TITLE: [(&str, f64); 15] = [
  ("Y", 181.100_000_000_000_02),
  ("o", 201.500_000_000_000_03),
  ("u", 223.950_000_000_000_02),
  ("w", 260.35),
  ("e", 290.650_000_000_000_03),
  ("r", 312.700_000_000_000_05),
  ("e", 328.5),
  ("k", 363.55),
  ("i", 385.450_000_000_000_05),
  ("l", 395.6),
  ("l", 405.75),
  ("e", 415.900_000_000_000_03),
  ("d", 437.950_000_000_000_05),
  ("b", 474.0),
  ("y", 496.950_000_000_000_05),
];

/// The left edge of each glyph of the word of the corner, in the units of the stage.
const CORNER: [(&str, f64); 7] = [
  ("K", 333.95),
  ("i", 342.25),
  ("l", 345.55),
  ("l", 348.849_999_999_999_97),
  ("C", 352.15),
  ("a", 360.55),
  ("m", 367.75),
];

/// The texts of a screen whose shadows blur over `blur` pixels, with `name`.
fn expected(name: &str, blur: f64) -> Vec<Text> {
  let glyph = |(text, x): (&str, f64), baseline, size, blur| Text {
    words: text.to_owned(),
    at: [x, baseline],
    size,
    centred: false,
    blur,
  };
  let mut texts: Vec<Text> = TITLE.map(|one| glyph(one, 68.0, 36.9664, blur)).to_vec();
  texts.push(Text { words: name.to_owned(), at: [351.475, 73.0], size: 62.0, centred: true, blur });
  texts.extend(CORNER.map(|one| glyph(one, 14.65, 11.9808, 0.0)));
  texts
}

/// Each text of the screen stands at its place, with its size and its shadow, on two views: the
/// name of the killer, or `suicide` with no killer. The places hold to a billionth of a unit.
#[test]
fn the_screen_writes_each_text_at_its_place_with_its_size_and_its_shadow() {
  let cases = [
    ([1400, 800], Some("Killer"), expected("Killer", 8.0)),
    ([1000, 900], None, expected("suicide", 7.142_857_142_857_143)),
  ];
  for (size, killer, wanted) in cases {
    let got = texts(size, killer);
    assert_eq!(got.len(), wanted.len());
    for (got, wanted) in got.iter().zip(&wanted) {
      let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
      let same = got.words == wanted.words
        && near(got.at[0], wanted.at[0])
        && near(got.at[1], wanted.at[1])
        && near(got.size, wanted.size)
        && got.centred == wanted.centred
        && near(got.blur, wanted.blur);
      assert!(same, "{size:?}: got {got:?}, want {wanted:?}");
    }
  }
}

/// The screen draws the full veil, and over it each text in white at its place stretched to the
/// view: a glyph of the title on its baseline, the name of the killer, or `suicide`, centred under
/// it, both with a black shadow, and the word of the corner with none.
#[test]
fn the_screen_draws_the_full_veil_and_each_text_in_white_over_it() {
  let size = [1400, 800];
  let at = |bytes: &[[u8; 4]], x: u32, y: u32| bytes[(y * size[0] + x) as usize];
  let veil = veil::picture(size).bytes();
  let killed = picture(size, Some("Killer"), &Halves).bytes();
  let alone = picture(size, None, &Halves).bytes();
  assert_eq!(at(&killed, 5, 5), [143, 1, 1, 255]);
  assert_eq!([at(&killed, 362, 109), at(&killed, 517, 117)], [[255; 4]; 2]);
  assert_eq!(at(&alone, 486, 117), [255; 4]);
  assert_ne!(at(&alone, 517, 117), [255; 4]);
  let shade = at(&killed, 519, 117);
  assert!(shade[3] > at(&veil, 519, 117)[3] && shade[0] < 143, "{shade:?}");
  assert_eq!(at(&killed, 668, 23), [255; 4]);
  assert_eq!(at(&killed, 670, 23), at(&veil, 670, 23));
}
