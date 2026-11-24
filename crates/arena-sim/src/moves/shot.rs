//! The shots of the weapons, which fly from the hand of a fighter and hurt the fighters that they
//! touch.

use std::f64::consts::PI;

use libm::{atan2, cos, sin};
use serde::{Deserialize, Serialize};

use super::{Burst, Chance, Cue, Fighter, Id, RAD, Spray, round};
use crate::clip::{At, Clip, Effect};
use crate::map::Map;

/// The steps of the knockout that the blow of a bomb gives, and of the hold of the shots of its
/// target.
const KNOCKOUT: u32 = 50;

/// The steps of the hold of the shots of a fighter whose sweep strikes twice.
pub(super) const HOLD: u32 = 30;

/// The steps of the brake on the fall that the blow of a sweep gives.
const BRAKE: u32 = 10;

/// A shot of a weapon in flight, or stuck in a solid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
  /// Its clip, placed on the map.
  pub clip: Clip,
  /// Says whether it met a solid.
  pub landed: bool,
  /// The fighter that threw it.
  pub by: Id,
  /// The damage that it does to a fighter that it touches. A shield that parries it sets it to 0,
  /// or to 12 for a lightning, which then hurts.
  pub(super) damage: u32,
  /// The last point of the map where it looked for a fighter, which is where a hit starts.
  pub(super) hit: [f64; 2],
  /// The fighters that it touched, in their order, for a kind that touches each fighter once and
  /// goes on.
  pub(super) struck: Vec<Id>,
  /// Says whether it touched a fighter, for a kind that touches one fighter alone.
  pub(super) spent: bool,
  pub(super) serial: u64,
  kind: Kind,
  blow: Option<Blow>,
  flight: Flight,
}

/// The shots of the weapons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Kind {
  Arrow,
  Slash,
  SmokeBomb,
  Sweep,
  Spear,
  ShieldBash,
  Fireball,
  Lightning,
  Shockwave,
}

/// The variant of the impact of a hit, which is a label of the clip of [`Effect::Impact`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Impact {
  /// A blade cuts.
  Cut,
  /// A point pierces.
  Pierce,
  /// A shield bashes.
  Burst,
  /// A fire burns.
  Burn,
  /// A lightning sparks.
  Spark,
}

/// Where a weapon throws a shot: from (`x`, `y`) to `rotation`, in degrees from up, with the
/// charge or the strike `attack`, while the hand of the fighter `by` stands at `hand`.
pub(super) struct Launch {
  pub(super) x: f64,
  pub(super) y: f64,
  pub(super) rotation: f64,
  pub(super) attack: u32,
  pub(super) hand: [f64; 2],
  pub(super) serial: u64,
  pub(super) by: Id,
}

/// What a shot does to the fighter that throws it.
pub(super) enum Recoil {
  /// It brakes the fall of the fighter for 10 steps.
  Brake,
  /// It holds the shots of the fighter for the steps of [`HOLD`].
  Hold,
}

/// What a shot does to a fighter that it hurts, past its damage and its push.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Blow {
  /// It brakes the fall of the fighter, also through a shield.
  Brake,
  /// It knocks the fighter out, as [`Fighter::knock_out`] says.
  Knockout,
}

/// What a shot found at a point of the map: the shield of a fighter, or its body.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Touch {
  Shield,
  Body,
}

/// The points at which a swing looks for a fighter, from the hand along its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Reach {
  /// The points of a line, 15 units apart.
  Line(u32),
  /// Two points on each of six rays, 25 degrees apart, as a double strike of the sweep looks.
  Fan,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Flight {
  /// It fades in 5 steps where it struck.
  Flash { left: f64, rot: f64 },
  /// It waves along its way.
  Wave { speed: f64, turns: f64, rot: f64, wave: f64 },
  /// It stays at the hand and fades in 15 steps.
  Ring { left: f64 },
  /// It falls, unless its full charge holds it straight, and slows once it opens.
  Arrow { speed: f64, fall: f64, age: u32, full: bool, rot: f64 },
  /// It moves from the hand, in whole units, and fades in `life` steps.
  Swing { speed: f64, left: f64, life: f64, xx: f64, yy: f64, rot: f64, turns: bool, reach: Reach },
  /// It falls along its way.
  Throw { speed: f64, fall: f64, rot: f64 },
  /// It falls along its way until it meets a solid, and then bursts into smoke, which hurts in
  /// the steps that `left` counts.
  Bomb { speed: f64, fall: f64, popped: bool, left: u32, rot: f64 },
}

impl Kind {
  fn effect(self) -> Effect {
    match self {
      Self::Arrow => Effect::Arrow,
      Self::Slash => Effect::Slash,
      Self::SmokeBomb => Effect::SmokeBomb,
      Self::Sweep => Effect::Sweep,
      Self::Spear => Effect::Spear,
      Self::ShieldBash => Effect::ShieldBash,
      Self::Fireball => Effect::Fireball,
      Self::Lightning => Effect::Lightning,
      Self::Shockwave => Effect::Shockwave,
    }
  }

  fn impact(self) -> Impact {
    match self {
      Self::Slash | Self::Sweep => Impact::Cut,
      Self::Arrow | Self::Spear => Impact::Pierce,
      Self::ShieldBash => Impact::Burst,
      Self::Fireball | Self::Shockwave | Self::SmokeBomb => Impact::Burn,
      Self::Lightning => Impact::Spark,
    }
  }

  /// The kick that a shot of the kind gives to a fighter that it touches.
  fn push(self) -> Option<f64> {
    match self {
      Self::Shockwave => Some(40.0),
      Self::ShieldBash => Some(30.0),
      _ => None,
    }
  }

  /// Says whether a shot of the kind touches each fighter once and goes on, and not only the first
  /// fighter that it touches.
  fn once(self) -> bool {
    matches!(self, Self::Lightning | Self::Shockwave | Self::Sweep | Self::SmokeBomb)
  }

  /// The damage of a shot of the kind with the charge or the strike `attack`.
  fn damage(self, attack: u32) -> u32 {
    let full = attack == 35;
    match self {
      Self::Lightning => 10,
      Self::Fireball => 8 + attack,
      Self::Shockwave => 6,
      Self::Arrow if full => 49,
      Self::Arrow => 12 + attack,
      Self::Slash => 28,
      Self::Sweep if attack == 2 => 40,
      Self::Sweep => 18,
      Self::Spear if full => 60,
      Self::Spear => 15,
      Self::SmokeBomb => 7,
      Self::ShieldBash => 16,
    }
  }

  /// Says whether the clip of a shot of the kind with the charge or the strike `attack` shows its
  /// second frame: a full arrow or spear, a double strike of the sweep, and a single slash.
  fn second(self, attack: u32) -> bool {
    match self {
      Self::Arrow | Self::Spear => attack == 35,
      Self::Sweep => attack == 2,
      Self::Slash => attack != 2,
      _ => false,
    }
  }

  /// The blow of a shot of the kind with the charge or the strike `attack`: a bomb knocks out,
  /// and a single strike of the sweep brakes.
  fn blow(self, attack: u32) -> Option<Blow> {
    match self {
      Self::SmokeBomb => Some(Blow::Knockout),
      Self::Sweep if attack != 2 => Some(Blow::Brake),
      _ => None,
    }
  }

  /// What the shot of `launch` does to its thrower: a full arrow brakes its fall, a double strike
  /// of the sweep holds its shots, and a single strike of the sweep up or down brakes its fall.
  fn recoil(self, launch: &Launch) -> Option<Recoil> {
    let r = launch.rotation;
    match self {
      Self::Arrow if launch.attack == 35 => Some(Recoil::Brake),
      Self::Sweep if launch.attack == 2 => Some(Recoil::Hold),
      Self::Sweep if within(r, 60.0, 115.0) || within(r, -115.0, -60.0) => Some(Recoil::Brake),
      _ => None,
    }
  }
}

impl Impact {
  /// The label of the variant in the clip of [`Effect::Impact`].
  pub fn label(self) -> &'static str {
    match self {
      Self::Cut => "cut",
      Self::Pierce => "pierce",
      Self::Burst => "burst",
      Self::Burn => "burn",
      Self::Spark => "spark",
    }
  }

  /// The drops that a hit of the variant throws.
  fn drops(self) -> (Spray, u32) {
    match self {
      Self::Spark => (Spray::Embers, 1),
      Self::Burn => (Spray::Embers, 5),
      Self::Cut | Self::Pierce | Self::Burst => (Spray::Splash, 5),
    }
  }
}

impl Shot {
  pub(super) fn new(
    kind: Kind,
    launch: &Launch,
    chance: &mut impl Chance,
  ) -> (Self, Option<Recoil>) {
    let mut clip = kind.effect().clip();
    clip.rotation = launch.rotation;
    let flight = flight(kind, launch, &mut clip, chance);
    let (damage, blow) = (kind.damage(launch.attack), kind.blow(launch.attack));
    let (by, serial) = (launch.by, launch.serial);
    let (hit, struck, spent, landed) = ([0.0; 2], Vec::new(), false, false);
    let shot = Self { clip, landed, by, damage, hit, struck, spent, serial, kind, blow, flight };
    (shot, kind.recoil(launch))
  }

  /// The effect of the shot.
  pub fn effect(&self) -> Effect {
    self.kind.effect()
  }

  /// Says whether the shot sticks in the solid that it meets.
  pub(super) fn sticks(&self) -> bool {
    matches!(self.flight, Flight::Arrow { .. } | Flight::Throw { .. })
  }

  /// Moves the shot one step, with the hand of the fighter at `hand`.
  pub(super) fn update(&mut self, hand: [f64; 2], map: &Map) {
    let Self { clip, flight, landed, .. } = self;
    match flight {
      Flight::Flash { left, .. } => fade(clip, left, 5.0),
      Flight::Ring { left } => {
        [clip.x, clip.y] = hand;
        fade(clip, left, 15.0);
      }
      Flight::Wave { speed, turns, rot, wave } => {
        *turns += 1.0;
        let turn = *rot + -cos(*turns / 3.0) * *wave;
        go(clip, cos(turn) * *speed, sin(turn) * *speed);
        clip.dead |= clip.x > 5000.0 || clip.x < -10.0 || clip.y > 5000.0;
      }
      Flight::Arrow { speed, fall, age, full, rot } => {
        *age += 1;
        let dx = cos(*rot) * *speed;
        if !*full {
          *fall += 1.0;
        }
        go(clip, dx, sin(*rot) * *speed + *fall);
        if *age > 6 && *full && clip.frame() == 2 {
          clip.play_from(At::Frame(3));
        }
        if clip.frame() > 2 {
          *speed *= 0.8;
        }
        clip.dead |= outside(clip) || clip.frame() == 27;
      }
      Flight::Swing { speed, left, life, xx, yy, rot, turns, .. } => {
        *xx = (*xx + cos(*rot) * *speed).trunc();
        *yy = (*yy + sin(*rot) * *speed).trunc();
        if *turns {
          clip.rotation = 180.0 + atan2(-cos(*rot), sin(*rot)) * 180.0 / PI;
        }
        (clip.x, clip.y) = (hand[0] + *xx, hand[1] + *yy);
        fade(clip, left, *life);
      }
      Flight::Throw { speed, fall, rot } => {
        *fall += 1.0;
        go(clip, cos(*rot) * *speed, sin(*rot) * *speed + *fall);
        clip.dead |= clip.x > 5000.0 || clip.x < -10.0 || clip.y > 5000.0;
      }
      Flight::Bomb { speed, fall, popped, left, rot } => {
        if *popped {
          *left = left.saturating_sub(1);
        } else {
          *fall += 1.0;
          go(clip, cos(*rot) * *speed, sin(*rot) * *speed + *fall);
        }
        clip.dead |= outside(clip) || clip.frame() == 16;
        if !*popped && map.hit(clip.x, clip.y) {
          *popped = true;
          clip.rotation = 0.0;
          clip.set_playing(true);
        }
        return;
      }
    }
    *landed |= matches!(flight, Flight::Wave { .. } | Flight::Arrow { .. } | Flight::Throw { .. })
      && map.hit(clip.x, clip.y);
  }

  /// Says whether the shot touches `target`, the fighter `id`, as its kind looks for a fighter,
  /// with the hand of its thrower at `hand`. A shield that parries it takes its damage, and a
  /// shot that touches a fighter touches no other, or this one no more, as its kind says.
  pub(super) fn hits(&mut self, id: Id, target: &Fighter, hand: [f64; 2]) -> bool {
    let once = self.kind.once();
    if once && self.struck.contains(&id) {
      return false;
    }
    let touch = match self.flight {
      Flight::Flash { rot, .. } => self.along(target, hand, rot, 10),
      Flight::Swing { rot, reach: Reach::Line(count), .. } => self.along(target, hand, rot, count),
      Flight::Swing { rot, reach: Reach::Fan, .. } => self.fan(target, hand, rot),
      Flight::Wave { speed, rot, .. } => self.behind(target, speed, rot, 5.0),
      Flight::Arrow { speed, rot, .. } | Flight::Throw { speed, rot, .. } => {
        self.behind(target, speed, rot, 10.0)
      }
      Flight::Ring { .. } => self.around(target, 100.0),
      Flight::Bomb { popped: true, left: 1.., .. } => self.around(target, 140.0),
      Flight::Bomb { .. } => None,
    };
    let Some(touch) = touch else { return false };
    if touch == Touch::Shield {
      self.damage = if self.kind == Kind::Lightning { 12 } else { 0 };
    }
    if once {
      self.struck.push(id);
    } else {
      self.spent = true;
    }
    true
  }

  /// Hurts `target`, the fighter `id`, which the shot touched: its damage, its blow and its push.
  /// Gives the effect that the hit starts, an impact or the spark of a parry, and the drops that
  /// an impact throws.
  pub(super) fn hurt(&mut self, id: Id, target: &mut Fighter) -> (Cue, Option<Burst>) {
    let (rotation, at, by) = (self.clip.rotation, self.hit, self.by);
    let impact = self.kind.impact();
    let mut cue = Cue {
      effect: Effect::Impact,
      at,
      rotation,
      scale_y: 1.0,
      by,
      wounded: None,
      early: false,
      impact: None,
    };
    if self.damage == 0 {
      (cue.effect, cue.rotation) = (Effect::Parry, 180.0 + rotation);
    } else {
      (cue.impact, cue.wounded) = (Some(impact), Some(id));
      if self.blow == Some(Blow::Knockout) {
        target.knock_out();
      }
    }
    target.hurt(self.damage, by);
    if self.blow == Some(Blow::Brake) {
      target.brake = BRAKE;
    }
    if let Some(push) = self.kind.push() {
      let angle = if rotation == 0.0 {
        let [x, y] = target.hand();
        atan2(y - self.clip.y, x - self.clip.x)
      } else {
        (rotation - 90.0) * RAD
      };
      (target.kick_x, target.kick_y) = ((cos(angle) * push).trunc(), (sin(angle) * push).trunc());
    }
    self.landed |= matches!(self.flight, Flight::Wave { .. });
    let burst = cue.impact.map(|impact| {
      let (spray, count) = impact.drops();
      Burst { spray, count, at, rotation, by: Some(by) }
    });
    (cue, burst)
  }

  /// Looks for `target` at `count` points 15 units apart along `rot`, from 10 units off the hand.
  fn along(&mut self, target: &Fighter, hand: [f64; 2], rot: f64, count: u32) -> Option<Touch> {
    (0..count).find_map(|step| {
      let reach = f64::from(10 + 15 * step);
      self.probe(target, hand[0] + reach * cos(rot), hand[1] + reach * sin(rot))
    })
  }

  /// Looks for `target` at two points on each of six rays about `rot`, from the hand.
  fn fan(&mut self, target: &Fighter, hand: [f64; 2], rot: f64) -> Option<Touch> {
    (-3..3).find_map(|ray| {
      let turn = rot + f64::from(ray) * 25.0 * RAD;
      (2..4).find_map(|step| {
        let reach = f64::from(10 + 20 * step);
        self.probe(target, hand[0] + reach * cos(turn), hand[1] + reach * sin(turn))
      })
    })
  }

  /// Looks for `target` on the way behind the shot, at points `step` units apart, as many as its
  /// speed covers, the farthest first.
  fn behind(&mut self, target: &Fighter, speed: f64, rot: f64, step: f64) -> Option<Touch> {
    let mut back = round(1.0 + speed / 10.0);
    while back > 0.0 {
      let reach = back * -step;
      let (x, y) = (self.clip.x + reach * cos(rot), self.clip.y + reach * sin(rot));
      if let Some(touch) = self.probe(target, x, y) {
        return Some(touch);
      }
      back -= 1.0;
    }
    None
  }

  /// Looks for `target` in the sphere of `radius` about the shot, and strikes at its hand.
  fn around(&mut self, target: &Fighter, radius: f64) -> Option<Touch> {
    if !target.within(self.clip.x, self.clip.y, radius) {
      return None;
    }
    self.hit = target.hand();
    Some(Touch::Body)
  }

  fn probe(&mut self, target: &Fighter, x: f64, y: f64) -> Option<Touch> {
    self.hit = [x, y];
    if target.parries(x, y) {
      Some(Touch::Shield)
    } else {
      target.touches(x, y).then_some(Touch::Body)
    }
  }
}

/// The flight of a shot of `kind` from `launch`, which places its clip.
fn flight(kind: Kind, launch: &Launch, clip: &mut Clip, chance: &mut impl Chance) -> Flight {
  let rot = (launch.rotation - 90.0) * RAD;
  let ahead = |reach: f64| (launch.x + cos(rot) * reach, launch.y + sin(rot) * reach);
  let (attack, full, strong) = (f64::from(launch.attack), launch.attack == 35, launch.attack == 2);
  if kind.second(launch.attack) {
    clip.stop_at(At::Frame(2));
  }
  match kind {
    Kind::Lightning => {
      (clip.x, clip.y) = ahead(30.0);
      let frame = round(1.0 + chance.chance() * 5.0);
      clip.stop_at(At::Frame(frame_of(frame.min(f64::from(clip.frames())))));
      Flight::Flash { left: 5.0, rot }
    }
    Kind::Fireball => {
      (clip.x, clip.y) = ahead(40.0);
      fireball(clip, attack, rot)
    }
    Kind::Shockwave => {
      [clip.x, clip.y] = launch.hand;
      clip.rotation = 0.0;
      Flight::Ring { left: 15.0 }
    }
    Kind::Arrow => {
      (clip.x, clip.y) = ahead(20.0);
      Flight::Arrow { speed: 15.0 + attack, fall: 0.0, age: 0, full, rot }
    }
    Kind::Slash => {
      (clip.x, clip.y) = ahead(10.0);
      let (left, life, xx, yy, reach) = (13.0, 13.0, 0.0, 0.0, Reach::Line(3));
      Flight::Swing { speed: 4.0, left, life, xx, yy, rot, turns: true, reach }
    }
    Kind::Sweep => {
      (clip.x, clip.y) = (launch.x, launch.y);
      let (speed, reach) = if strong { (1.0, Reach::Fan) } else { (3.0, Reach::Line(7)) };
      let (left, life, xx, yy) = (15.0, 15.0, 0.0, 0.0);
      Flight::Swing { speed, left, life, xx, yy, rot, turns: false, reach }
    }
    Kind::Spear => {
      (clip.x, clip.y) = ahead(20.0);
      Flight::Throw { speed: 10.0 + attack * 0.6, fall: 0.0, rot }
    }
    Kind::SmokeBomb => {
      clip.x = launch.x + (cos(rot) * 30.0).trunc();
      clip.y = launch.y + (sin(rot) * 30.0).trunc();
      Flight::Bomb { speed: 10.0, fall: 0.0, popped: false, left: 5, rot }
    }
    Kind::ShieldBash => {
      (clip.x, clip.y) = (launch.x, launch.y);
      let (xx, yy) = ((cos(rot) * 10.0).trunc(), (sin(rot) * 10.0).trunc());
      let (left, life, reach) = (14.0, 14.0, Reach::Line(3));
      Flight::Swing { speed: 3.0, left, life, xx, yy, rot, turns: true, reach }
    }
  }
}

/// The flight of a fireball, whose charge `attack` gives its flame, its speed and its wave.
#[expect(clippy::expect_used, reason = "the clip of a fireball holds its flame")]
fn fireball(clip: &mut Clip, attack: f64, rot: f64) -> Flight {
  let flame = clip.named_mut("spr").expect("the clip of a fireball holds its flame");
  flame.stop_at(At::Frame(frame_of(attack.max(1.0))));
  let speed = if attack > 15.0 { 15.0 + (attack - 15.0) } else { 15.0 };
  Flight::Wave { speed, turns: 0.0, rot, wave: 1.0 - attack / 35.0 }
}

/// Says whether `value` lies between `low` and `high`, which it does not hold.
fn within(value: f64, low: f64, high: f64) -> bool {
  value > low && value < high
}

/// Moves `clip` by (`dx`, `dy`) and turns it along its way.
fn go(clip: &mut Clip, dx: f64, dy: f64) {
  clip.rotation = 180.0 + atan2(-dx, dy) * 180.0 / PI;
  clip.x += dx;
  clip.y += dy;
}

/// Fades `clip` over `life` steps, and ends it after the last.
fn fade(clip: &mut Clip, left: &mut f64, life: f64) {
  clip.alpha = *left / life;
  *left -= 1.0;
  clip.dead |= *left < 0.0;
}

fn outside(clip: &Clip) -> bool {
  clip.x > 5000.0 || clip.x < -10.0 || clip.y > 5000.0 || clip.y < -1000.0
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "each caller gives a whole number from 1 to the frames of a timeline"
)]
fn frame_of(value: f64) -> u16 {
  value as u16
}

impl Fighter {
  /// Knocks the fighter out, as the blow of a bomb does: it stuns the fighter and holds its shots,
  /// each for the steps of [`KNOCKOUT`].
  pub(super) fn knock_out(&mut self) {
    (self.stunned, self.hold) = (KNOCKOUT, KNOCKOUT);
  }
}
