//! The play of a fighter on the server: the keys, the pointer and the wheel of the window give its
//! intents, each frame plays the steps that the time owes, the camera follows the fighter, and each
//! frame measures the characters of the world that the server shows.

use arena_sim::clip::FPS;
use arena_sim::map::FIRST;
use arena_sim::moves::{Intents, Key as Move};
use winit::keyboard::{Key, NamedKey};

use crate::online::{Session, Transport};
use crate::sample::mul;
use crate::sprites::{Drawn, effect, figure, life};
use crate::view::View;

/// The most steps that one frame plays. A frame that owes more forgets the rest.
const STEPS: u32 = 5;

/// The place of the figure about the feet of the fighter, in units of the map.
const FEET: [f64; 2] = [-0.35, -3.95];

/// The units about the camera in which a stuck shot, a stain or a drop shows.
const MARGIN: f64 = 120.0;

/// The middle of the name of a fighter and the top of its em box, about its feet, in units of the
/// map.
const NAME: [f64; 2] = [3.625, -119.25];

/// The size of the font of the name of a fighter, in units of the map.
const NAME_SIZE: f64 = 12.0;

/// The name of a fighter on the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
  /// The name.
  pub name: String,
  /// The pixel of the middle of the text and of the top of its em box.
  pub at: [f64; 2],
  /// The size of its font, in pixels.
  pub size: f64,
}

/// A player on the server, its intents, and the view that follows the camera on its fighter.
pub struct Play<T> {
  session: Session<T>,
  intents: Intents,
  view: View,
  pointer: [f64; 2],
  camera: [f64; 2],
  owed: f64,
  last: Option<f64>,
}

impl<T: Transport> Play<T> {
  /// A player of the role 1 on a window of `size` pixels, which connects to the server through
  /// `transport` when he joins.
  pub fn new(size: [u32; 2], transport: T) -> Self {
    let intents = Intents { keys: [false; 5], aim: [0.0; 2], button: false, slot: 1, role: 1 };
    Self {
      session: Session::new(transport),
      intents,
      view: View::new(&FIRST, size),
      pointer: [0.0; 2],
      camera: [0.0, 700.0],
      owed: 0.0,
      last: None,
    }
  }

  /// The title of the window, which says the state of the connection: connecting, connected, or
  /// refused with the reason of the server.
  pub fn title(&self) -> String {
    self.session.title()
  }

  /// Says whether the player plays on the server.
  pub fn connected(&self) -> bool {
    self.session.connected()
  }

  /// Connects to the server, with a hello that asks `name`.
  pub fn join(&mut self, name: &str) {
    self.session.join(name);
  }

  /// Ends the connection to the server.
  pub fn leave(&mut self) {
    self.session.leave();
  }

  /// Says whether a connection to the server is open: it connects, or the player plays.
  pub fn open(&self) -> bool {
    self.session.open()
  }

  /// The name that the player plays under, once the server gives it.
  pub fn name(&self) -> Option<&str> {
    self.session.name()
  }

  /// Why the connection ended, once.
  pub fn ended(&mut self) -> Option<String> {
    self.session.ended()
  }

  /// The name of each fighter that the server named, above its figure.
  pub fn names(&self) -> Vec<Named> {
    let Some(scene) = self.session.scene() else { return Vec::new() };
    let matrix = self.view.matrix();
    let named =
      scene.fighters.iter().filter_map(|(id, fighter)| Some((scene.names.get(id)?, fighter)));
    named
      .map(|(name, fighter)| {
        let [x, y] = [fighter.x + NAME[0], fighter.y + NAME[1]];
        let at = [matrix[0] * x + matrix[4], matrix[3] * y + matrix[5]];
        Named { name: name.clone(), at, size: NAME_SIZE * self.view.scale() }
      })
      .collect()
  }

  /// The view of the map.
  pub fn view(&self) -> &View {
    &self.view
  }

  /// Fits the view to a window of `size` pixels.
  pub fn resize(&mut self, size: [u32; 2]) {
    self.view.resize(size);
  }

  /// Holds or lets go `key`: the arrows or W A S D move, Space or Shift plays the special of the
  /// role, 1, 2 and 3 take a weapon, C takes the next role, and + and - zoom. The fighter heeds
  /// each at its next step. Says whether the key is one of these.
  pub fn key(&mut self, key: &Key, pressed: bool) -> bool {
    let moved = match key {
      Key::Named(NamedKey::ArrowUp) => Move::Up,
      Key::Named(NamedKey::ArrowDown) => Move::Down,
      Key::Named(NamedKey::ArrowLeft) => Move::Left,
      Key::Named(NamedKey::ArrowRight) => Move::Right,
      Key::Named(NamedKey::Space | NamedKey::Shift) => Move::Special,
      Key::Character(text) => return self.character(&text.to_lowercase(), key, pressed),
      _ => return false,
    };
    self.intents.keys[moved as usize] = pressed;
    true
  }

  fn character(&mut self, text: &str, key: &Key, pressed: bool) -> bool {
    let moved = match text {
      "w" => Move::Up,
      "s" => Move::Down,
      "a" => Move::Left,
      "d" => Move::Right,
      "1" | "2" | "3" => {
        if pressed {
          self.intents.slot = text.parse().unwrap_or(1);
        }
        return true;
      }
      "c" => {
        if pressed {
          self.intents.role = self.intents.role % 3 + 1;
          self.intents.slot = 1;
        }
        return true;
      }
      _ => return pressed && self.view.key(key),
    };
    self.intents.keys[moved as usize] = pressed;
    true
  }

  /// Moves the pointer to the pixel `at` of the window: at each step, the fighter aims at the point
  /// of the map under it.
  pub fn point(&mut self, at: [f64; 2]) {
    self.pointer = at;
  }

  /// Holds or lets go the button of the shots.
  pub fn button(&mut self, pressed: bool) {
    self.intents.button = pressed;
  }

  /// Takes the next weapon of the role for a turn of the wheel down, and the last one for a turn
  /// up.
  pub fn wheel(&mut self, down: bool) {
    let slot = self.intents.slot;
    self.intents.slot = if down { slot % 3 + 1 } else { (slot + 1) % 3 + 1 };
  }

  /// Hears what the server sent, plays the steps that the time owes at `now` seconds since the last
  /// frame, at most 5, and gives the characters of the fighters, of their life, of their shots, of
  /// their effects and of the drops, in the order that they cover each other. With no server, it
  /// gives none.
  pub fn frame(&mut self, now: f64) -> Vec<Drawn> {
    self.session.hear(self.intents.role);
    if let Some(last) = self.last {
      self.owed += (now - last) * f64::from(FPS);
    }
    let mut steps = 0;
    while self.owed >= 1.0 && steps < STEPS {
      self.owed -= 1.0;
      self.step();
      steps += 1;
    }
    if self.owed > f64::from(STEPS) {
      self.owed = 0.0;
    }
    self.last = Some(now);
    self.view.follow(self.camera);
    self.sprites(now % 1000.0)
  }

  /// Plays one step, in which the fighter aims at the point of the map under the pointer, and then
  /// moves the camera a quarter of the way to the fighter.
  fn step(&mut self) {
    let scale = self.view.scale();
    self.intents.aim = [0, 1].map(|axis| self.camera[axis] + self.pointer[axis] / scale);
    self.session.step(self.intents);
    let Some(fighter) = self.session.me() else { return };
    let [width, height] = self.view.shown();
    let target = framed(fighter.x - width / 2.0, width, f64::from(FIRST.width));
    self.camera[0] += (target - self.camera[0]) * 0.25;
    let target = framed(fighter.y - height * 0.6, height, f64::from(FIRST.height));
    self.camera[1] += (target - self.camera[1]) * 0.25;
  }

  fn sprites(&self, time: f64) -> Vec<Drawn> {
    let Some(scene) = self.session.scene() else { return Vec::new() };
    let matrix = self.view.matrix();
    let screen = self.view.size().map(f64::from);
    let [left, top] = self.camera;
    let [width, height] = self.view.shown();
    let near = |x: f64, y: f64| {
      x > left - MARGIN
        && x < left + width + MARGIN
        && y > top - MARGIN
        && y < top + height + MARGIN
    };
    let mut drawn = Vec::new();
    for shot in scene.state.stuck().iter().filter(|shot| near(shot.clip.x, shot.clip.y)) {
      drawn.extend(effect(shot.effect(), &shot.clip, matrix, screen, time));
    }
    let stamps = scene.show.drops().stamps().iter();
    for stamp in stamps.filter(|stamp| near(stamp.clip.x, stamp.clip.y)) {
      drawn.extend(effect(stamp.effect, &stamp.clip, matrix, screen, time));
    }
    for fighter in scene.fighters.values() {
      let feet = mul(matrix, [1.0, 0.0, 0.0, 1.0, fighter.x + FEET[0], fighter.y + FEET[1]]);
      drawn.extend(figure(fighter.figure(), feet, screen, time));
    }
    for fighter in scene.fighters.values() {
      let feet = [fighter.x, fighter.y];
      drawn.extend(life(fighter.life, fighter.most(), feet, matrix, screen));
    }
    for shot in scene.state.shots() {
      drawn.extend(effect(shot.effect(), &shot.clip, matrix, screen, time));
    }
    for spawn in scene.show.effects() {
      drawn.extend(effect(spawn.effect, &spawn.clip, matrix, screen, time));
    }
    let live = scene.show.drops().live().iter();
    for drop in live.filter(|drop| near(drop.clip.x, drop.clip.y)) {
      drawn.extend(effect(drop.effect, &drop.clip, matrix, screen, time));
    }
    drawn
  }
}

/// The start of a side of the camera of `size` units that shows `value` on a side of the map of
/// `level` units: in the map, or centred on it when the map is shorter.
fn framed(value: f64, size: f64, level: f64) -> f64 {
  if size >= level { (level - size) / 2.0 } else { value.min(level - size).max(0.0) }
}

#[cfg(test)]
mod tests;
