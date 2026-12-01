//! The interface of the player over the world, drawn only as characters, as the figure is: the bar
//! of the life of his fighter, and the pointer of the game, which holds the ring of the aim, the
//! waves of the charge, the gauge of the energy and the wheel of the weapons.

use arena_sim::clip::{At, Book, Clip};

use crate::cells::Look;
use crate::sample::{Matrix, mul};
use crate::sprites::{Drawn, Frame, drawn};

/// The clip of the bar of life in the book of the interface.
const HEALTH: u16 = 118;

/// The clip of the pointer in the book of the interface.
const POINTER: u16 = 593;

/// The look of the bar of life.
pub(crate) const HEALTH_LOOK: Look = Look { cell: 1.5, density: 1.6, opacity: 1.5, ..Look::PLAIN };

/// The look of the pointer.
const POINTER_LOOK: Look = Look { cell: 2.0, density: 1.6, opacity: 1.5, ..Look::PLAIN };

/// The place of the bar of life about the feet of its fighter, in units of the map.
const HEALTH_AT: [f64; 2] = [-0.75, -101.6];

/// The box of the bar of life about its place: `[left, top, right, bottom]`.
const HEALTH_BOX: [f64; 4] = [-36.0, -6.0, 38.0, 6.0];

/// The box of the pointer about its point, in units of the interface.
const POINTER_BOX: [f64; 4] = [-62.0, -62.0, 62.0, 62.0];

/// The steps that the wheel of the weapons shows after its player takes a weapon.
const WHEEL_TIME: u32 = 20;

/// The part of the angle that is left that the wheel turns at each step.
const WHEEL_EASE: f64 = 0.35;

/// The bar of the life of a fighter, `life` of `most`, over its feet at `feet` on the map, whose
/// units `matrix` takes to the pixels of `frame`: the child bar of its clip stretches to the part
/// of the life that the fighter holds.
#[expect(clippy::expect_used, reason = "the clip of the bar of life holds its bar")]
pub(crate) fn health(
  life: u32,
  most: u32,
  feet: [f64; 2],
  matrix: Matrix,
  frame: Frame,
) -> Option<Drawn> {
  let mut clip = Clip::new(Book::Hud, HEALTH);
  clip.named_mut("bar").expect("the bar of life holds its bar").scale_x =
    f64::from(life) / f64::from(most);
  let at = [1.0, 0.0, 0.0, 1.0, feet[0] + HEALTH_AT[0], feet[1] + HEALTH_AT[1]];
  drawn(&clip, mul(matrix, at), false, HEALTH_BOX, HEALTH_LOOK, frame)
}

/// The pixels of a window of `window` pixels for each unit of the interface: 0.6 of the scale that
/// fits 700 by 500 units in the window, and at least 1.
pub(crate) fn scale(window: [u32; 2]) -> f64 {
  let [width, height] = window.map(f64::from);
  ((width / 700.0).min(height / 500.0) * 0.6).max(1.0)
}

/// The pointer of the game, which a step of the world plays.
///
/// Its clip stands at its first frame, or at the frame of the charge while the button charges a
/// shot. Its gauge stands at the frame of the energy. After each weapon that its player takes in
/// the role that the fighter plays, its wheel shows for [`WHEEL_TIME`] steps and turns toward the
/// button of the weapon. A change of the role, as a rise in a new role, shows no wheel.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pointer {
  clip: Clip,
  /// The key of the weapon and the role that the wheel showed last, or `(0, 0)` before the first.
  chosen: (u8, u8),
  /// The steps that the wheel still shows.
  left: u32,
  /// The angle in degrees toward which the wheel turns.
  target: f64,
}

impl Pointer {
  /// The pointer at its first frame, with its wheel hidden.
  pub(crate) fn new() -> Self {
    let mut clip = Clip::new(Book::Hud, POINTER);
    clip.stop_at(At::Frame(1));
    wheel(&mut clip).visible = false;
    Self { clip, chosen: (0, 0), left: 0, target: 0.0 }
  }

  /// Follows `slot`, the key of the weapon of the fighter from 1 to 3, and `role`, its role from 1
  /// to 3: the button of the key at its frame 2, each other at its frame 1, and on each button the
  /// icon of its weapon of the role. The wheel shows only when the fighter takes `asked`, the key
  /// that its player asked, in the role of the last call. Each other change hides it, as a new role
  /// or the first weapon of a rise.
  #[expect(clippy::expect_used, reason = "the wheel holds a button with its icon for each key")]
  pub(crate) fn choose(&mut self, slot: u8, role: u8, asked: u8) {
    if self.chosen == (slot, role) {
      return;
    }
    let taken = self.chosen.1 == role && slot == asked;
    self.chosen = (slot, role);
    let wheel = wheel(&mut self.clip);
    wheel.visible = taken;
    for key in 1..=3 {
      let button = wheel.named_mut(&format!("w{key}")).expect("the wheel holds each button");
      button.stop_at(At::Frame(if key == slot { 2 } else { 1 }));
      let icon = button.named_mut("icon").expect("each button holds its icon");
      icon.stop_at(At::Frame(u16::from(role.saturating_sub(1)) * 3 + 1 + u16::from(key)));
    }
    self.target = f64::from(slot.saturating_sub(1)) * 120.0;
    self.left = if taken { WHEEL_TIME } else { 0 };
  }

  /// Plays a step of the world: the clip advances, then stands at the frame `charge` while the
  /// button holds a charge, the gauge stands at the frame of `energy`, from 0 to 100, and a wheel
  /// that shows turns.
  #[expect(clippy::expect_used, reason = "the pointer holds its gauge at each frame")]
  pub(crate) fn step(&mut self, charge: Option<u16>, energy: f64) {
    self.clip.advance();
    if let Some(charge) = charge {
      self.clip.stop_at(At::Frame(charge));
    }
    let gauge = self.clip.named_mut("energy").expect("the pointer holds its gauge");
    gauge.stop_at(At::Frame(gauge_frame(energy)));
    if self.left > 0 {
      let wheel = wheel(&mut self.clip);
      let left = ((self.target - wheel.rotation) % 360.0 + 540.0) % 360.0 - 180.0;
      wheel.rotation += left * WHEEL_EASE;
      self.left -= 1;
      wheel.visible = self.left > 0;
    }
  }

  /// Shows the first frame again, when the button that charged is let go.
  pub(crate) fn release(&mut self) {
    self.clip.stop_at(At::Frame(1));
  }

  /// The characters of the pointer at the pixel `at` of `frame`, at `scale` pixels for each unit
  /// of the interface.
  pub(crate) fn drawn(&self, at: [f64; 2], scale: f64, frame: Frame) -> Option<Drawn> {
    let matrix = [scale, 0.0, 0.0, scale, at[0], at[1]];
    drawn(&self.clip, matrix, true, POINTER_BOX, POINTER_LOOK, frame)
  }
}

#[expect(clippy::expect_used, reason = "the pointer holds its wheel at each frame")]
fn wheel(pointer: &mut Clip) -> &mut Clip {
  pointer.named_mut("wheel").expect("the pointer holds its wheel")
}

/// The frame of the gauge for `energy`: 1 at 0, up to 21 at 100.
#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "an energy from 0 to 100 gives a whole number from 0 to 20"
)]
fn gauge_frame(energy: f64) -> u16 {
  (energy / 100.0 * 20.0) as u16 + 1
}

#[cfg(test)]
mod tests {
  use crate::menu::Quality;
  use crate::sprites::Frame;
  use arena_sim::clip::Clip;

  use super::{Pointer, health, scale};
  use crate::sprites::tests::{cases, check, field, number};

  const FRAME: Frame = Frame { screen: [2000.0, 2000.0], time: 0.0, quality: Quality::High };

  fn matrix(k: f64) -> [f64; 6] {
    [k, 0.0, 0.0, k, 1000.0, 1000.0]
  }

  /// The frames of each button of the wheel and of its icon.
  fn buttons(pointer: &Pointer) -> Vec<[u16; 2]> {
    let wheel = pointer.clip.named("wheel").expect("the pointer holds its wheel");
    (1..=3)
      .map(|key| {
        let button = wheel.named(&format!("w{key}")).expect("the wheel holds each button");
        let icon = button.named("icon").expect("each button holds its icon");
        [button.frame(), icon.frame()]
      })
      .collect()
  }

  #[test]
  fn the_bar_of_life_shows_the_characters_of_each_life_of_each_role() {
    for (case, lines) in cases(include_str!("hud/health.txt"), "health ") {
      let words: Vec<&str> = case.split(' ').collect();
      let (life, most, k) = (field(&words, 1), field(&words, 2), number(words[3]));
      let drawn = health(life, most, [0.75, 101.6], matrix(k), FRAME);
      check(case, drawn.as_ref(), &lines);
    }
  }

  /// Each case takes a key in its role, which shows the wheel, unless its key is 0, then plays 8
  /// steps that hold its charge, unless it is 0, at its energy.
  #[test]
  fn the_pointer_shows_the_characters_of_its_charge_its_energy_and_its_wheel() {
    for (case, lines) in cases(include_str!("hud/pointer.txt"), "pointer ") {
      let words: Vec<&str> = case.split(' ').collect();
      let (charge, slot, role): (u16, u8, u8) =
        (field(&words, 1), field(&words, 3), field(&words, 4));
      let mut pointer = Pointer::new();
      if slot > 0 {
        pointer.choose(0, role, 0);
        pointer.choose(slot, role, slot);
      }
      for _ in 0..8 {
        pointer.step((charge > 0).then_some(charge), number(words[2]));
      }
      let wheel = pointer.clip.named("wheel").expect("the pointer holds its wheel");
      let gauge = pointer.clip.named("energy").map(Clip::frame);
      let state = (pointer.clip.frame(), gauge, wheel.visible, wheel.rotation);
      let want = (field(&words, 6), Some(field(&words, 7)), words[8] == "1", number(words[9]));
      assert_eq!(state, want, "{case}");
      let icons: Vec<u16> = words[10..].iter().map(|word| word.parse().expect("a frame")).collect();
      assert_eq!(buttons(&pointer).concat(), icons, "{case}");
      check(case, pointer.drawn([1000.0, 1000.0], number(words[5]), FRAME).as_ref(), &lines);
    }
  }

  /// Each line gives the key and the role of the fighter, from a fighter of the role 1 with no
  /// weapon, where the player asks the key, then after each step whether the wheel shows, its angle
  /// and the frames of each button and of its icon. The wheel shows for 20 steps after each key
  /// taken in the same role, and turns toward its weapon, while a new role hides it at once.
  #[test]
  fn the_wheel_shows_for_20_steps_after_each_weapon_taken_and_not_for_a_new_role() {
    let mut pointer = Pointer::new();
    pointer.choose(0, 1, 0);
    for line in include_str!("hud/wheel.txt").lines() {
      let words: Vec<&str> = line.split(' ').collect();
      pointer.choose(field(&words, 0), field(&words, 1), field(&words, 0));
      pointer.step(None, 100.0);
      let wheel = pointer.clip.named("wheel").expect("the pointer holds its wheel");
      let frames: Vec<[u16; 2]> = words[4..]
        .iter()
        .map(|pair| {
          let (button, icon) = pair.split_once(':').expect("a button and its icon");
          [button, icon].map(|frame| frame.parse().expect("a frame"))
        })
        .collect();
      assert_eq!(
        (wheel.visible, wheel.rotation, buttons(&pointer)),
        (words[2] == "1", number(words[3]), frames),
        "{line}"
      );
    }
  }

  #[test]
  fn a_release_shows_the_first_frame_again() {
    let mut pointer = Pointer::new();
    pointer.step(Some(12), 100.0);
    assert_eq!(pointer.clip.frame(), 12);
    pointer.release();
    pointer.step(None, 100.0);
    assert_eq!(pointer.clip.frame(), 1);
  }

  #[test]
  #[expect(clippy::float_cmp, reason = "each scale is the double that the reference gives")]
  fn the_interface_takes_three_fifths_of_the_scale_of_its_stage_and_at_least_one_pixel() {
    let scales = [[700, 500], [1280, 800], [2560, 1600], [1600, 1000], [3000, 900]].map(scale);
    assert_eq!(scales, [1.0, 1.0, 1.92, 1.2, 1.08]);
  }
}
