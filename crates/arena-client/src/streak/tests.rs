use arena_sim::clip::Clip;
use arena_sim::moves::Level;

use super::{Image, characters, stage};
use crate::menu::Quality;
use crate::sprites::Frame;
use crate::sprites::tests::{cases, check, field};

const LEVELS: [Level; 7] = [
  Level::First,
  Level::Awesome,
  Level::Kicking,
  Level::Insane,
  Level::Owning,
  Level::Ripping,
  Level::Devil,
];

/// The frame of the clip, the frame of the clip of the 7 images and whether it shows, as
/// `frame:image:shown`.
fn state(image: &Image) -> String {
  let clip = &image.clip;
  let images = clip.named("msg").map_or(0, Clip::frame);
  format!("{}:{images}:{}", clip.frame(), u8::from(image.shown().is_some()))
}

/// Each case gives the image of a level, the frame of the clip and the scale of the screen, then
/// the expected grid and cells: the image plays from the step of its level, and shows those cells
/// on a screen of 2000 by 2000 pixels.
fn shows(text: &str) {
  for (case, lines) in cases(text, "image ") {
    let words: Vec<&str> = case.split(' ').collect();
    let (level, frame, scale): (usize, u16, f64) =
      (field(&words, 1), field(&words, 2), field(&words, 3));
    let mut image = Image::default();
    image.play(LEVELS[level - 1]);
    for _ in 1..frame {
      image.step();
    }
    assert_eq!(state(&image), format!("{frame}:{level}:1"), "{case}");
    let clip = image.shown().expect("the image shows");
    let screen = Frame { screen: [2000.0, 2000.0], time: 0.0, quality: Quality::High };
    let drawn = characters(clip, [scale, 0.0, 0.0, scale, 0.0, 0.0], screen);
    check(case, drawn.as_ref(), &lines);
  }
}

#[test]
fn each_image_shows_the_characters_of_its_level() {
  shows(include_str!("images.txt"));
}

#[test]
fn an_image_shows_the_characters_of_each_frame_and_scale() {
  shows(include_str!("frames.txt"));
}

/// A level plays the image from the second frame of its clip at the same step, and the clip hides
/// on its first frame after its 59th, where it stops. A level that comes while the clip plays
/// shows its own image from the frame that the clip shows.
#[test]
fn a_level_plays_its_image_until_the_clip_comes_back_to_its_first_frame() {
  let mut image = Image::default();
  let mut played = vec![state(&image)];
  image.step();
  played.push(state(&image));
  image.play(Level::First);
  image.step();
  played.push(state(&image));
  (0..20).for_each(|_| image.step());
  played.push(state(&image));
  image.play(Level::Kicking);
  image.step();
  played.push(state(&image));
  (0..36).for_each(|_| image.step());
  played.push(state(&image));
  image.step();
  played.push(state(&image));
  image.step();
  played.push(state(&image));
  image.play(Level::Devil);
  played.push(state(&image));
  image.step();
  played.push(state(&image));
  let want =
    ["1:1:0", "1:1:0", "2:1:1", "22:1:1", "23:3:1", "59:3:1", "1:3:0", "1:3:0", "1:7:0", "2:7:1"];
  assert_eq!(played, want);
}

/// The stage of the image takes the scale of the message of a kill, in the middle of the view in
/// x and at its top.
#[test]
#[expect(clippy::float_cmp, reason = "these scales and places are exact in binary")]
fn the_stage_stands_in_the_middle_of_the_view_at_its_top() {
  assert_eq!(stage([1400, 800]), [1.6, 0.0, 0.0, 1.6, 140.0, 0.0]);
  assert_eq!(stage([700, 1000]), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
}
