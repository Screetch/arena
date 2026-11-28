use arena_sim::clip::Book;

use super::{Counter, Mark, corner, marks, picture};
use crate::gpu::Halves;
use crate::menu::Quality;
use crate::sample::{invert, mul};
use crate::shapes::{Fill, shapes};

/// `value` to 4 places, a half up, as the reference rounds a matrix.
fn fourth(value: f64) -> f64 {
  (value * 1e4 + 0.5).floor() / 1e4
}

fn numbers(values: &[f64]) -> String {
  values.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
}

/// The red, green and blue of `colour`, from 0 to 1, in whole 255ths.
fn bytes(colour: &[f64]) -> String {
  numbers(&colour.iter().map(|channel| (channel * 255.0).round()).collect::<Vec<_>>())
}

/// What `counter` shows at the scale `scale`, in the lines of `frames.txt`: its frame, whether it
/// shows, its timer, then each fill of its streak, with the matrix of its gradient, and each letter
/// of its word, with its matrix.
fn shown(counter: &Counter, scale: f64) -> Vec<String> {
  let clip = &counter.clip;
  let showing = u8::from(counter.shown().is_some());
  let mut lines = vec![format!("frame {} {scale} {showing} {}", clip.frame(), counter.timer)];
  for mark in marks(clip, [scale, 0.0, 0.0, scale, 0.0, 0.0]) {
    match mark {
      Mark::Shape { clip, matrix, alpha } => {
        for path in &shapes(Book::Hud).shapes[&clip.id()].paths {
          if let Some(Fill::Gradient(gradient)) = &path.fill {
            let space = mul(matrix, invert(gradient.inverse).expect("a gradient spreads"));
            let stops: Vec<String> = (gradient.stops.iter())
              .map(|stop| {
                format!("{} {} {}", stop[0].min(1.0), bytes(&stop[1..4]), stop[4] * alpha)
              })
              .collect();
            let points: usize = path.subs.iter().map(|sub| sub.points.len() / 2).sum();
            let space = numbers(&space.map(fourth));
            lines.push(format!(
              "fill {points} evenodd {space} {} {}",
              stops.len(),
              stops.join(" ")
            ));
          }
        }
      }
      Mark::Word { word, matrix, alpha, glow } => {
        let fill = format!("{} {}", bytes(&word.colour[..3]), word.colour[3] * alpha);
        let colour = numbers(&glow.colour.map(f64::from));
        let shadow = format!("{colour} {} {}", glow.opacity, glow.blur);
        for (letter, x) in &word.letters {
          let (base, size, matrix) = (word.baseline, word.size, numbers(&matrix.map(fourth)));
          lines.push(format!("text {letter} {x} {base} {fill} {size} {shadow} {matrix}"));
        }
      }
    }
  }
  lines
}

/// The counter at each of its 25 frames after a hit, at two scales, gives the frame, whether it
/// shows and the timer of the reference, and each fill and letter of its drawing: the matrix and
/// the stops of each gradient, and the place, the colour, the font and the glow of each letter.
#[test]
fn each_frame_of_the_counter_draws_its_streak_and_its_word_as_the_reference_does() {
  let text = include_str!("frames.txt");
  let mut blocks = Vec::new();
  for line in text.lines() {
    if line.starts_with("frame ") {
      blocks.push(Vec::new());
    }
    blocks.last_mut().expect("a frame starts the file").push(line.to_owned());
  }
  let mut played = Vec::new();
  for scale in [1.0, 2.4] {
    for frame in 1..=25 {
      let mut counter = Counter::default();
      counter.play();
      for _ in 1..frame {
        counter.step();
      }
      played.push(shown(&counter, scale));
    }
  }
  assert_eq!(played.len(), blocks.len());
  for (got, want) in played.iter().zip(&blocks) {
    assert_eq!(got, want, "{}", want[0]);
  }
}

/// Each line gives the steps with a hit, then after each step the frame of the clip, whether it
/// shows and its timer: one hit, a hit while it shows, and a hit at each of two steps in a row.
#[test]
fn a_hit_shows_the_counter_from_its_first_frame_and_it_hides_at_the_30th_step() {
  for line in include_str!("life.txt").lines() {
    let words: Vec<&str> = line.split(' ').collect();
    let hits: Vec<usize> = words[1].split(',').map(|step| step.parse().expect("a step")).collect();
    let mut counter = Counter::default();
    let played: Vec<String> = (1..words.len() - 1)
      .map(|step| {
        if hits.contains(&step) {
          counter.play();
        }
        counter.step();
        let showing = u8::from(counter.shown().is_some());
        format!("{}:{showing}:{}", counter.clip.frame(), counter.timer)
      })
      .collect();
    assert_eq!(played, words[2..], "{}", words[0]);
  }
}

#[test]
fn the_stage_stands_about_the_feet_in_the_world_in_x_and_over_its_bottom_in_y() {
  let size = [4000.0, 2000.0];
  let corners = [[1000.0, 1000.0], [100.0, 100.0], [3900.0, 1900.0]].map(|feet| corner(feet, size));
  assert_eq!(corners, [[650.0, 750.0], [0.0, -150.0], [3300.0, 1500.0]]);
}

/// The pixels of the counter at the scale 1 after `steps` steps from a hit, with each letter one
/// pixel, and the pixel of their top left corner.
fn pixels(steps: usize) -> (Vec<[u8; 4]>, [i32; 2]) {
  let mut counter = Counter::default();
  counter.play();
  for _ in 0..steps {
    counter.step();
  }
  let detail = Quality::High.detail();
  let (drawn, corner) =
    picture(&counter.clip, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], &Halves::default(), detail);
  assert_eq!(drawn.size(), [105, 53]);
  (drawn.bytes(), corner)
}

/// At the second frame, the middle of the streak shows white at the opacity of the streak. At the
/// twelfth, once the streak is gone, the letter H shows white at the opacity of the word over its
/// glow, and the glow of #FFFF99 beside it at the square of that opacity, as the shadow of a
/// canvas.
#[test]
fn the_picture_shows_the_streak_and_each_letter_over_its_yellow_glow() {
  let at = |pixels: &[[u8; 4]], x: usize, y: usize| pixels[y * 105 + x];
  let near = |got: [u8; 4], want: [u8; 4]| got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1);
  let (streak, corner) = pixels(1);
  assert_eq!((at(&streak, 49, 27), at(&streak, 0, 0), corner), ([229; 4], [0; 4], [310, 79]));
  let (word, _) = pixels(11);
  assert!(near(at(&word, 25, 34), [143, 143, 141, 143]), "{:?}", at(&word, 25, 34));
  assert!(near(at(&word, 26, 34), [7, 7, 4, 7]), "{:?}", at(&word, 26, 34));
}
