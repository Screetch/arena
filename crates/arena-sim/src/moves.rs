//! The moves of the fighters on a map, with their shots, the hits of their shots, their deaths and
//! their rises, their effects and the drops, at [`FPS`] steps a second.
//!
//! The rules probe points of the map, as [`Map::hit`] says, and truncate each number where they
//! truncate it. Each sine, cosine and arc tangent comes from `libm`, and not from the system, so
//! that the same steps give the same state on each machine. A step moves the fighters in the order
//! of their ids, so the order in which a caller adds them changes nothing.
//!
//! [`FPS`]: crate::clip::FPS

mod down;
mod drops;
mod flags;
mod log;
mod modes;
mod packs;
mod round;
mod shot;
mod spectators;
mod step;

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::ops::RangeInclusive;

use libm::{atan2, cos, sin};
use serde::de::{self, Unexpected};
use serde::{Deserialize, Deserializer, Serialize};

pub use down::SPAWNS;
pub use drops::{Burst, Drop, Drops, Spray};
pub use flags::{Flag, Flagged};
pub use log::{Level, Line};
pub use modes::{Mode, Team, TeamPoints};
pub use packs::{Pack, PackKind, Placing, Take, Taking};
use packs::{Packs, SYNC};
pub use round::{Change, Limits, PER_KILL};
use shot::{HOLD, Kind, Launch, Recoil};
pub use shot::{Impact, Shot};
pub use spectators::Spectator;

use crate::clip::{At, Book, Clip, Effect, FIGURE, FPS};
use crate::map::Map;

/// The roles of a fighter.
pub const ROLES: RangeInclusive<u8> = 1..=3;

/// The point of the map where a new fighter stands, at its feet, until the rise that puts it at a
/// spawn.
pub(crate) const START: [f64; 2] = [200.0, 1750.0];

const RAD: f64 = PI / 180.0;
const SIDE: f64 = 20.0;
const REACH: f64 = SIDE + 4.0;
const STUCK: usize = 150;

/// The steps that an impact plays.
const IMPACT: u32 = 30;

/// The reach of a take of a pack or of a flag from the feet of a fighter: to each side, and up.
const NEAR_X: f64 = 40.0;
const NEAR_Y: f64 = 100.0;

/// A source of chance, which the caller gives to a world.
pub trait Chance {
  /// A number from 0, which it can give, to 1, which it never gives.
  fn chance(&mut self) -> f64;
}

/// A source of chance from a seed, which gives the same numbers on each machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seeded(u32);

impl Seeded {
  /// The source of the seed `seed`.
  pub fn new(seed: u32) -> Self {
    Self(seed)
  }
}

impl Chance for Seeded {
  fn chance(&mut self) -> f64 {
    self.0 = self.0.wrapping_add(0x6d2b_79f5);
    let mut t = self.0;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 0x3d));
    f64::from(t ^ (t >> 14)) / 4_294_967_296.0
  }
}

/// The id of a fighter in a world, which the caller gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Id(pub u32);

/// A key that moves a fighter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
  /// Jumps, runs up a wall and climbs a ledge.
  Up,
  /// Crouches and lets go of a ledge.
  Down,
  /// Runs to the left.
  Left,
  /// Runs to the right.
  Right,
  /// The special of the role.
  Special,
}

/// What a fighter asks for each step, until it asks again.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Intents {
  /// The keys that it holds, each at the place of its [`Key`]. The first step that sees
  /// [`Key::Special`] held plays the special of the role.
  pub keys: [bool; 5],
  /// The point of the map that it aims at. A point whose numbers are not finite does not travel.
  #[serde(deserialize_with = "point")]
  pub aim: [f64; 2],
  /// Says whether the button of the shots is held. A weapon that charges charges while it is held
  /// and throws its shot when it is let go. Another strikes, twice when the press comes soon after
  /// the last release.
  pub button: bool,
  /// The key of its weapon, from 1 to 3. A stunned fighter takes it when its stun ends, and a
  /// value out of 1 to 3 changes nothing.
  pub slot: u8,
  /// The role of its next rise, after its death or at the start of the next round: from 1 to 3,
  /// which it takes then with the first weapon of the role, or 0, the spectator, which its player
  /// becomes in place of that rise, as [`Spectator`] says. A value over 3 changes nothing.
  pub role: u8,
  /// The team that its player asks at this step alone, which [`World::intend`] takes in a mode of
  /// teams: the fighter rises in that team at its next rise, as for its role. It is an event of
  /// one step and not a state of each step, since the split of the fighters in teams takes each
  /// ask away, as [`World::play`] says, and an ask that each step held would come back at once.
  pub team: Option<Team>,
}

/// The animation that the moves ask of the body of a fighter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pose {
  /// Stands.
  Idle,
  /// Runs to the side that it faces.
  Run,
  /// Runs back, to the side that it does not face.
  RunBack,
  /// Crouches.
  Sit,
  /// Goes up in the air.
  Jump,
  /// Falls.
  Fall,
  /// Holds a wall.
  Hang,
  /// Holds a ledge.
  Ledge,
  /// Runs up a wall.
  WallRun,
  /// Lies knocked out, while a stun lasts.
  Knockout,
  /// Falls with no life.
  Die,
  /// Lies on the ground with no life.
  Dead,
}

impl Pose {
  /// The label of the pose in the timeline of the body.
  pub fn label(self) -> &'static str {
    match self {
      Self::Idle => "idle",
      Self::Run => "run",
      Self::RunBack => "runB",
      Self::Sit => "sit",
      Self::Jump => "jump",
      Self::Fall => "jumpD",
      Self::Hang => "hang",
      Self::Ledge => "hang2",
      Self::WallRun => "wallrun",
      Self::Knockout => "knockout",
      Self::Die => "die",
      Self::Dead => "die2",
    }
  }
}

/// A fighter: the state of its moves, in units of the map and in steps, its figure, and the last
/// intents that it got. A fighter whose role, weapon, key of weapon or figure lies out of its range
/// does not travel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[expect(
  clippy::struct_excessive_bools,
  reason = "the rules set each flag of a fighter at its own point of a step"
)]
pub struct Fighter {
  /// The x of its feet.
  pub x: f64,
  /// The y of its feet.
  pub y: f64,
  /// The speed in x that a kick gives, which fades.
  pub drift_x: f64,
  /// The speed in y that a kick gives, which fades.
  pub drift_y: f64,
  /// Its speed of run.
  pub speed_x: f64,
  /// The speed in y that a slope gives to a run.
  pub slope_y: f64,
  /// Its speed of fall, up when it is under 0.
  pub fall: f64,
  /// The kick in x of the next step.
  pub kick_x: f64,
  /// The kick in y of the next step.
  pub kick_y: f64,
  /// The move in x of the last step.
  pub step_x: f64,
  /// The move in y of the last step.
  pub step_y: f64,
  /// Says whether its feet stand on a solid.
  pub grounded: bool,
  /// Says whether it holds a ledge.
  pub on_ledge: bool,
  /// The side of the wall that it holds: -1, 1, or 0 for none.
  pub wall: i32,
  /// Says whether a side of its body touches a solid.
  pub touching: bool,
  /// The angle of the ground under it, in degrees, from -30 to 30.
  pub slope: f64,
  /// The steps until it can jump again.
  pub jump_wait: u32,
  /// The steps since its feet left the ground.
  pub air_time: u32,
  /// The steps of a brake on its fall.
  pub brake: u32,
  /// The steps of its stun, which fall by 1 at each step. While a stun lasts, its keys and its
  /// button change nothing: its body keeps its side and shows [`Pose::Knockout`], or
  /// [`Pose::Idle`] on a step where it stands still while a key of a run is held, and only its
  /// arm follows its aim. The first step after the stun takes the keys that are held.
  pub stunned: u32,
  /// The steps until it can shoot again, which fall by 1 at each step. While it is not 0, the
  /// fighter fires no shot, but it still runs, jumps, turns, changes its weapon and uses its
  /// special.
  pub hold: u32,
  /// Its life, from 0 to [`Fighter::most`]. A fighter at 0 life falls with no key, no click, no
  /// shot, no change of weapon or of role, no special and no pack, and no shot touches it.
  pub life: u32,
  /// The steps since it went down, from 2 to 100 while it is down, else 0. The first step at 0
  /// life puts its weapon away and puts it down, the count stops while the pause at the end of a
  /// round plays, and the step after its 100th step down makes it rise, unless its mode keeps it
  /// down until the next round, as [`Mode::stays`] says: then its 100th step down makes it a
  /// [`Spectator`] until the next round. It rises at a spawn of its team,
  /// else at one of the [`SPAWNS`], which the chance of its world chooses, with its full life, 99
  /// of energy, the first weapon of its role, no last hitter and a protection of 10.
  pub down_time: u32,
  /// Its protection: while it is not 0, no shot touches the fighter. It falls by 1 at each fourth
  /// step.
  pub safe: u32,
  /// The fighter whose shot last touched it since it last rose. No shot touches a fighter that is
  /// down, so its last hitter is its killer, or none when it killed itself or left the world.
  pub last_hit: Option<Id>,
  /// Its kills: each line [`Line::Killed`] that names it as the killer, since it entered the world
  /// or since the last new round that set them to 0, as [`World::end_rounds_at`] says.
  pub kills: u32,
  /// Its deaths: each line of the log that names it as [`Line::fallen`], since it entered the
  /// world or since the last new round that set them to 0, as for its kills.
  pub deaths: u32,
  /// Its streak: its kills since its last death, which each new round sets to 0 too.
  pub streak: u32,
  /// Its points since it entered the world, which no new round sets to 0, in tenths of a point,
  /// which fall under 0 too: a tenth of a point for each point of damage of each hit of its shots
  /// on another fighter, a parried hit too, and 5 points less for each death.
  /// [`Fighter::score`] gives its whole points.
  pub points: i64,
  /// Its team in a mode of teams, and none in another mode. It keeps its team until the world
  /// splits its fighters again, as [`World::play`] says, or until its next rise after its player
  /// asked the other team, as [`World::intend`] says. No shot of the fighter strikes a fighter of
  /// its team.
  pub team: Option<Team>,
  /// The steps until it can jump in the air again.
  pub air_jump_wait: u32,
  /// Its energy, from 0 to 100.
  pub energy: f64,
  /// Says whether a thrust of the role 3 pushed it since the last gain of energy.
  pub thrusted: bool,
  /// The pose that its moves ask.
  pub pose: Pose,
  /// The pose that a wall, a ledge or a halt forces over its moves.
  pub forced: Option<Pose>,
  /// Its role, from 1 to 3.
  #[serde(deserialize_with = "role")]
  pub role: u8,
  /// Its weapon, from 1 to 9, or 0 for none while it is down.
  #[serde(deserialize_with = "weapon")]
  pub weapon: u8,
  /// The key of its weapon, from 1 to 3.
  #[serde(deserialize_with = "slot")]
  pub slot: u8,
  /// The charge of a held shot, up to 35.
  pub charge: u32,
  /// Says whether the button of the shots is held.
  pub pressed: bool,
  /// The steps in which a second press strikes twice.
  pub double_wait: u32,
  /// The shot that the next fire throws: 0 for none, 2 for a double strike, else its charge.
  pub shot: u32,
  /// The steps since the last shot.
  pub reload: u32,
  /// The tilt of its body, in degrees.
  pub tilt: f64,
  /// The tilt that its body moves to.
  pub tilt_target: f64,
  /// The x of the point that it aims at.
  pub aim_x: f64,
  /// The y of the point that it aims at.
  pub aim_y: f64,
  #[serde(deserialize_with = "figure")]
  figure: Clip,
  intents: Intents,
  held: [bool; 5],
  /// The keys and the button that the pause at the end of a round let go while its player held
  /// them: each acts again only once its player lets it go and presses it again.
  numb: ([bool; 5], bool),
  thrust: bool,
  /// The key of a weapon that it asked while it was down, which it does not take until it asks
  /// another.
  dropped: Option<u8>,
  /// The team that its player asked last, which it takes at its next rise, unless the world
  /// splits its fighters again before it.
  asked: Option<Team>,
  /// Its rank of entry in its world: a fighter that enters takes a rank over each that stands.
  entry: u64,
}

/// An effect that plays where a fighter started it, until its script removes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
  /// The effect.
  pub effect: Effect,
  /// Its clip, placed on the map.
  pub clip: Clip,
  /// The fighter that started it.
  pub by: Id,
  /// The steps that it still plays, for an effect that a count of steps ends and not its script, as
  /// an impact.
  pub left: Option<u32>,
}

/// An effect that a fighter starts at `at`, turned by `rotation` and scaled in y by `scale_y`. A
/// scale of 0, as a warp of no length gives, stands for 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cue {
  /// The effect.
  pub effect: Effect,
  /// The point of the map where it plays.
  pub at: [f64; 2],
  /// Its rotation, in degrees.
  pub rotation: f64,
  /// Its scale in y.
  pub scale_y: f64,
  /// The fighter that starts it.
  pub by: Id,
  /// The fighter whose life the hit of a shot took, or none when a shield parried all of its
  /// damage or when the effect is no hit.
  pub wounded: Option<Id>,
  /// Says whether it started before the clips of its step played, so that its clip played one
  /// frame in that step.
  pub early: bool,
  /// The variant of an impact, at whose label its clip stops for the 30 steps that it plays.
  pub impact: Option<Impact>,
}

/// What a world started, which [`World::start`] starts the same on another world.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Start {
  /// An effect.
  Effect(Cue),
  /// A burst of drops, which a [`Seeded`] of `seed` makes.
  Burst {
    /// The burst.
    burst: Burst,
    /// The seed that the burst drew from the chance of its world.
    seed: u32,
  },
  /// A take of a pack, which plays its clip.
  Take(Take),
  /// A line of the log of the fights, which plays nothing in a world but the end of the stuck shots
  /// and of the stains at a change of the map.
  Line(Line),
  /// A take, a return or a capture of a flag, which plays nothing in a world.
  Flag(Flagged),
  /// The start of a new round, at the end of the pause of the last round, as
  /// [`World::end_rounds_at`] says: the effects, the drops in flight and the takes of packs end.
  Round,
  /// The level of a kill, right after its [`Start::Line`] of [`Line::Killed`], which plays nothing
  /// in a world.
  Streak {
    /// The killer.
    by: Id,
    /// The level of the kill.
    level: Level,
  },
}

/// The state that decides the next steps of a world: its fighters, its shots, its stuck shots, the
/// bursts that its next step throws, its packs, its step, its chance, its limits, its mode, its
/// flags, the points of its teams, the pause at the end of a round, and whether the round had its
/// first kill. The streak of each fighter is part of its fighter. A world on the same map that a
/// caller makes from a copy gives the same steps, and starts the same, as the world that the copy
/// came from, when it gets the same intents. The effects, the drops and the takes of packs
/// that play only show the world, and no step reads them, so they are not part of it: a world
/// starts them again from what each step started, as [`World::start`] says.
///
/// A state travels with serde, each number bit for bit. A state in which a shot in flight or a
/// carried flag has no fighter, or in which a fighter holds more life than its most, does not
/// travel.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct State<C> {
  fighters: BTreeMap<Id, Fighter>,
  spectators: BTreeMap<Id, Spectator>,
  chance: C,
  shots: Vec<Shot>,
  stuck: Vec<Shot>,
  bursts: Vec<Burst>,
  packs: Packs,
  tick: u64,
  serial: u64,
  limits: Option<Limits>,
  mode: Mode,
  flags: Vec<Flag>,
  team_points: TeamPoints,
  /// The steps left of the pause at the end of a round, or 0 while a round plays.
  pause: u32,
  /// Says whether the round had its first kill, which has the level [`Level::First`].
  blooded: bool,
}

/// The fighters on a map, with their shots, their effects, the drops and the packs, which the
/// caller steps.
#[derive(Debug)]
pub struct World<C> {
  map: Map,
  state: State<C>,
  effects: Vec<Spawn>,
  drops: Drops,
  takes: Vec<Taking>,
  started: Vec<Start>,
}

/// One fighter in a step, with the parts of the world that its moves change.
struct Turn<'a, C> {
  id: Id,
  early: bool,
  /// Whether the pause at the end of a round plays.
  paused: bool,
  fighter: &'a mut Fighter,
  map: Map,
  chance: &'a mut C,
  effects: &'a mut Vec<Spawn>,
  shots: &'a mut Vec<Shot>,
  serial: &'a mut u64,
  started: &'a mut Vec<Start>,
}

struct Weapon {
  shot: Option<Kind>,
  delay: u32,
  energy: f64,
  pressure: bool,
  guard: bool,
}

/// The weapons, from 0, none, to 9: their shot, the steps between two shots, the energy of a shot,
/// whether a held button charges the shot, and whether it parries as a shield.
const WEAPONS: [Weapon; 10] = [
  Weapon { shot: None, delay: 10, energy: 0.0, pressure: false, guard: false },
  Weapon { shot: Some(Kind::Arrow), delay: 5, energy: 15.0, pressure: true, guard: false },
  Weapon { shot: Some(Kind::Slash), delay: 15, energy: 20.0, pressure: false, guard: false },
  Weapon { shot: Some(Kind::SmokeBomb), delay: 60, energy: 40.0, pressure: true, guard: false },
  Weapon { shot: Some(Kind::Sweep), delay: 5, energy: 17.0, pressure: false, guard: false },
  Weapon { shot: Some(Kind::Spear), delay: 15, energy: 15.0, pressure: true, guard: false },
  Weapon { shot: Some(Kind::ShieldBash), delay: 27, energy: 20.0, pressure: false, guard: true },
  Weapon { shot: Some(Kind::Fireball), delay: 5, energy: 15.0, pressure: true, guard: false },
  Weapon { shot: Some(Kind::Lightning), delay: 1, energy: 10.0, pressure: false, guard: false },
  Weapon { shot: Some(Kind::Shockwave), delay: 8, energy: 15.0, pressure: false, guard: false },
];

impl Fighter {
  /// A fighter of `role` at [`START`], with the first weapon of its role.
  fn new(role: u8) -> Self {
    let ([x, y], aim) = (START, [START[0] + 100.0, START[1] - 60.0]);
    let mut fighter = Self {
      x,
      y,
      drift_x: 0.0,
      drift_y: 0.0,
      speed_x: 0.0,
      slope_y: 0.0,
      fall: 0.0,
      kick_x: 0.0,
      kick_y: 0.0,
      step_x: 0.0,
      step_y: 0.0,
      grounded: false,
      on_ledge: false,
      wall: 0,
      touching: false,
      slope: 0.0,
      jump_wait: 0,
      air_time: 0,
      brake: 0,
      stunned: 0,
      hold: 0,
      life: 0,
      down_time: 0,
      safe: 0,
      last_hit: None,
      kills: 0,
      streak: 0,
      deaths: 0,
      points: 0,
      team: None,
      air_jump_wait: 0,
      energy: 100.0,
      thrusted: false,
      pose: Pose::Idle,
      forced: None,
      role: 0,
      weapon: 0,
      slot: 1,
      charge: 0,
      pressed: false,
      double_wait: 0,
      shot: 0,
      reload: 0,
      tilt: 0.0,
      tilt_target: 0.0,
      aim_x: aim[0],
      aim_y: aim[1],
      figure: Clip::figure(),
      intents: Intents { keys: [false; 5], aim, button: false, slot: 1, role, team: None },
      held: [false; 5],
      numb: ([false; 5], false),
      thrust: false,
      dropped: None,
      asked: None,
      entry: 0,
    };
    fighter.choose(role);
    fighter
  }

  /// The figure of the fighter, with its body, its weapon and its tilt.
  pub fn figure(&self) -> &Clip {
    &self.figure
  }

  /// The last intents that the fighter got, which it keeps until it gets new ones.
  pub fn intents(&self) -> Intents {
    self.intents
  }

  /// The most life of the fighter, which its role gives: 150 in the role 2, else 100.
  pub fn most(&self) -> u32 {
    if self.role == 2 { 150 } else { 100 }
  }

  /// Says whether the fighter is down, from its first step at 0 life to its rise.
  pub fn downed(&self) -> bool {
    self.down_time != 0
  }

  /// The opacity of the fighter: 0.5 while it is down, else 1.
  pub fn opacity(&self) -> f64 {
    if self.downed() { 0.5 } else { 1.0 }
  }

  /// Its score: its [`Fighter::points`] truncated toward 0, so -45 tenths give -4.
  pub fn score(&self) -> i64 {
    self.points / 10
  }

  /// Takes `damage` from a shot of `by`, which becomes its last hitter, even with no damage. Says
  /// whether the shot killed it: it put its life at 0 from more than 0.
  fn hurt(&mut self, damage: u32, by: Id) -> bool {
    let was = self.life;
    self.life = self.life.saturating_sub(damage);
    self.last_hit = Some(by);
    was != 0 && self.life == 0
  }

  /// Says whether the fighter reaches `(x, y)` to take a pack or a flag there: the point lies
  /// strictly less than [`NEAR_X`] to each side of its feet, and strictly over its feet by less
  /// than [`NEAR_Y`].
  fn reaches(&self, x: f64, y: f64) -> bool {
    self.x - NEAR_X < x && x < self.x + NEAR_X && self.y - NEAR_Y < y && y < self.y
  }

  /// Says whether `(x, y)` lies near enough for a shot to look for the fighter there.
  fn near(&self, x: f64, y: f64) -> bool {
    (self.x - x).abs() < 150.0 && (self.y - 50.0 - y).abs() < 150.0
  }

  /// Says whether `(x, y)` lies in one of the five boxes of 30 by 20 units along the body.
  fn touches(&self, x: f64, y: f64) -> bool {
    let t = (self.figure.rotation + 90.0) * RAD;
    (1..6).any(|part| {
      let along = 10.0 - f64::from(part) * 20.0;
      let (left, top) = (self.x + (along * cos(t) - 15.0), self.y + along * sin(t));
      left < x && left + 30.0 > x && top < y && top + 20.0 > y
    })
  }

  /// Says whether the shield in the hand, the weapon 6, covers `(x, y)`: a quadrilateral in front
  /// of the shoulder, along the arm.
  fn parries(&self, x: f64, y: f64) -> bool {
    if !weapon_of(self.weapon).guard {
      return false;
    }
    let (tilt, aim) = (self.figure.rotation, arm(&self.figure).rotation);
    let (base, side) = (tilt + aim - 90.0, (tilt + aim) * RAD);
    let [sx, sy] = self.hand();
    let corner = |degrees: f64, length: f64, out: f64| {
      let angle = (base + degrees) * RAD;
      let across = sx + length * cos(angle) + out * cos(side);
      [across.trunc(), (sy + length * sin(angle) + out * sin(side)).trunc()]
    };
    let corners = [
      corner(20.0, 5.0, -30.0),
      corner(-20.0, 5.0, 30.0),
      corner(50.0, 45.0, 0.0),
      corner(-50.0, 45.0, 0.0),
    ];
    inside([x.trunc(), y.trunc()], &corners)
  }

  /// Says whether the feet, in whole units, lie nearer than `radius` to `(x, y)`.
  fn within(&self, x: f64, y: f64, radius: f64) -> bool {
    let (dx, dy) = (self.x.trunc() - x, self.y.trunc() - y);
    (dx * dx + dy * dy).sqrt() < radius
  }

  fn hand(&self) -> [f64; 2] {
    let t = (self.figure.rotation + 90.0) * RAD;
    let reach = if sitting(&self.figure) { 40.0 } else { 60.0 };
    [self.x - reach * cos(t), self.y - reach * sin(t)]
  }

  /// Takes `role`, the full life of that role and its first weapon.
  fn choose(&mut self, role: u8) {
    self.role = role;
    self.life = self.most();
    self.thrust = false;
    self.slot = 1;
    self.show_weapon(1 + (role - 1) * 3);
    self.change_weapon(1);
  }

  /// Takes the weapon of `slot` of the role, unless the fighter is stunned.
  fn change_weapon(&mut self, slot: u8) {
    if self.stunned != 0 {
      return;
    }
    self.slot = slot;
    self.show_weapon(slot + (self.role - 1) * 3);
  }

  fn show_weapon(&mut self, weapon: u8) {
    self.weapon = weapon;
    self.figure.wear(u16::from(self.role) + 1, weapon);
  }

  fn press(&mut self) {
    if self.life == 0 {
      return;
    }
    self.pressed = true;
    self.charge = 1;
    if !weapon_of(self.weapon).pressure {
      self.shot = if self.double_wait > 0 { 2 } else { 1 };
    }
  }

  fn release(&mut self) {
    if !self.pressed {
      return;
    }
    self.pressed = false;
    let pressure = weapon_of(self.weapon).pressure;
    if pressure && self.charge > 0 {
      self.shot = self.charge;
    }
    if !pressure && self.double_wait == 0 {
      self.double_wait = 10;
    }
    self.charge = 0;
  }

  fn charge(&mut self) {
    let pressure = weapon_of(self.weapon).pressure;
    self.double_wait = self.double_wait.saturating_sub(1);
    if self.pressed && pressure && self.charge > 0 {
      if self.charge < 35 {
        self.charge += 1;
      }
      let shown = shown(&mut self.figure, self.weapon);
      if shown.frame() < 36 {
        shown.stop_at(At::Frame(whole(self.charge)));
      }
    }
    if self.pressed && !pressure && self.shot == 0 && self.double_wait == 0 {
      self.shot = 1;
    }
  }

  fn gain(&mut self) {
    self.air_jump_wait = self.air_jump_wait.saturating_sub(1);
    self.energy = (self.energy + 4.0).min(100.0);
    self.thrusted = false;
  }
}

impl Cue {
  /// Says whether the cue is the hit of a shot on a fighter: its impact, or the spark of the
  /// shield that parried it.
  pub fn hit(&self) -> bool {
    matches!(self.effect, Effect::Impact | Effect::Parry)
  }

  fn spawn(&self) -> Spawn {
    let mut clip = self.effect.clip();
    let scale_y = if self.scale_y == 0.0 { 1.0 } else { self.scale_y };
    (clip.x, clip.y, clip.rotation, clip.scale_y) =
      (self.at[0], self.at[1], self.rotation + 0.0, scale_y);
    clip.play_from(At::Frame(1));
    let left = self.impact.map(|impact| {
      clip.stop_at(At::Label(impact.label()));
      IMPACT
    });
    Spawn { effect: self.effect, clip, by: self.by, left }
  }
}

impl<C> State<C> {
  /// The step of the state: the steps that its world played.
  pub fn step(&self) -> u64 {
    self.tick
  }

  /// The mode whose rules the state plays.
  pub fn mode(&self) -> Mode {
    self.mode
  }

  /// The limits that end a round at a kill, as [`World::end_rounds_at`] says, or none in a world
  /// that ends no round at a kill.
  pub fn limits(&self) -> Option<Limits> {
    self.limits
  }

  /// The points of each team, as [`World::end_rounds_at`] says.
  pub fn team_points(&self) -> TeamPoints {
    self.team_points
  }

  /// The whole seconds left of the pause at the end of a round, rounded up, or 0 while a round
  /// plays, as [`World::end_rounds_at`] says.
  pub fn seconds_left(&self) -> u32 {
    self.pause.div_ceil(FPS)
  }
}

impl<C: Chance> World<C> {
  /// A world on `map` with no fighter, in the mode [`Mode::DeathMatch`], which places no pack until
  /// [`World::place`]. `chance` gives the chance of the shots, the seeds of the bursts of drops and
  /// the points of the packs in the air.
  pub fn new(map: Map, chance: C) -> Self {
    let state = State {
      fighters: BTreeMap::new(),
      spectators: BTreeMap::new(),
      chance,
      shots: Vec::new(),
      stuck: Vec::new(),
      bursts: Vec::new(),
      packs: Packs::default(),
      tick: 0,
      serial: 0,
      limits: None,
      mode: Mode::DeathMatch,
      flags: Vec::new(),
      team_points: TeamPoints::default(),
      pause: 0,
      blooded: false,
    };
    Self::from_state(map, state)
  }

  /// The world on `map` of `state`, which a world on the same map gave, with no effect, no drop
  /// and no take that plays: [`World::start`] starts them.
  pub fn from_state(map: Map, state: State<C>) -> Self {
    let (effects, drops, takes, started) = (Vec::new(), Drops::default(), Vec::new(), Vec::new());
    Self { map, state, effects, drops, takes, started }
  }

  /// The map of the world, which [`World::change`] changes.
  pub fn map(&self) -> Map {
    self.map
  }

  /// Places packs as `placing` says from now on. The world syncs its packs each 4 steps and checks
  /// them each 10 syncs, once a second: a spot that no pack holds gets a heal, and then waits 15
  /// checks after each take, and the air gets up to 10 packs at each check while fewer than 10
  /// stand.
  pub fn place(&mut self, placing: Placing) {
    self.state.packs.place(placing, &self.map);
  }

  /// The packs that stand, the oldest first.
  pub fn packs(&self) -> &[Pack] {
    self.state.packs.standing()
  }

  /// The packs that a fighter took and whose clips still play, the oldest first.
  pub fn takes(&self) -> &[Taking] {
    &self.takes
  }

  /// The whole state of the world, which a caller can copy and give to [`World::from_state`].
  pub fn state(&self) -> &State<C> {
    &self.state
  }

  /// The fighters, in the order of their ids.
  pub fn fighters(&self) -> &BTreeMap<Id, Fighter> {
    &self.state.fighters
  }

  /// The effects that play, the oldest first.
  pub fn effects(&self) -> &[Spawn] {
    &self.effects
  }

  /// The shots in flight, the oldest first. A shot that ended stays one step more.
  pub fn shots(&self) -> &[Shot] {
    &self.state.shots
  }

  /// The shots stuck in a solid, the oldest first: at most 150.
  pub fn stuck(&self) -> &[Shot] {
    &self.state.stuck
  }

  /// The drops in flight and their stains.
  pub fn drops(&self) -> &Drops {
    &self.drops
  }

  /// Adds the player `id` as a [`Spectator`], whose intents then ask the role of his fighter, as
  /// [`World::frame`] says. Says whether he came: an id that a fighter or a spectator holds adds
  /// nothing.
  pub fn add(&mut self, id: Id) -> bool {
    let State { fighters, spectators, .. } = &self.state;
    if fighters.contains_key(&id) || spectators.contains_key(&id) {
      return false;
    }
    let entries =
      fighters.values().map(|one| one.entry).chain(spectators.values().map(|one| one.entry));
    let entry = entries.map(|entry| entry + 1).max().unwrap_or(0);
    self.state.spectators.insert(id, Spectator::new(entry));
    true
  }

  /// Removes the fighter or the spectator `id`, and the shots in flight of a fighter, which follow
  /// its hand. The flag that the fighter carries goes back to its spot, and the next step lists
  /// its return first. Says whether he stood.
  pub fn remove(&mut self, id: Id) -> bool {
    self.state.shots.retain(|shot| shot.by != id);
    flags::back(&mut self.state.flags, id, &mut self.started);
    let spectator = self.state.spectators.remove(&id).is_some();
    self.state.fighters.remove(&id).is_some() || spectator
  }

  /// Gives the fighter or the spectator `id` the intents of the next steps. Says whether he
  /// stands.
  ///
  /// In a mode of teams, the team that the intents ask is the team of the next rise of the
  /// fighter, after its death or at the start of the next round, and the team in which the
  /// fighter of the spectator enters. Until then, the fighter keeps its team, its spawns and the
  /// flag that it carries. An ask of the team that the fighter holds ends the ask before it. The
  /// split of the fighters, as [`World::play`] says, takes each ask away. In another mode, an ask
  /// changes nothing.
  pub fn intend(&mut self, id: Id, intents: Intents) -> bool {
    let asked = intents.team.filter(|_| self.state.mode.teams());
    if let Some(spectator) = self.state.spectators.get_mut(&id) {
      spectator.intend(intents, asked);
      return true;
    }
    let Some(fighter) = self.state.fighters.get_mut(&id) else { return false };
    fighter.intents = intents;
    if let Some(team) = asked {
      fighter.asked = (fighter.team != Some(team)).then_some(team);
    }
    true
  }

  /// Asks the next step to throw the drops of `burst`, after the drops that fly, from a seed that
  /// it draws from the chance of the world.
  pub fn burst(&mut self, burst: Burst) {
    self.state.bursts.push(burst);
  }

  /// Starts what a step of another world started, as it stands at the end of that step, and lists
  /// nothing. A new round ends the effects, the drops in flight and the takes of packs that play,
  /// and a change of the map ends the stuck shots and the stains. A caller gives each start that
  /// the step listed, in its order, after the same step of this world.
  pub fn start(&mut self, start: &Start) {
    match start {
      Start::Effect(cue) => {
        let mut spawn = cue.spawn();
        if cue.early {
          spawn.clip.advance();
        }
        self.effects.push(spawn);
      }
      Start::Burst { burst, seed } => self.drops.burst(burst, *seed),
      Start::Take(take) => self.takes.push(take.taking()),
      Start::Line(Line::ChangedMap(_)) => self.unmark(),
      Start::Line(_) | Start::Flag(_) | Start::Streak { .. } => {}
      Start::Round => self.calm(),
    }
  }

  /// Plays one step: the entry of each spectator who asked a role, as [`Spectator`] says, the
  /// intents of each fighter, the clips, the shots and their hits, the moves of
  /// each fighter in the order of the ids, then its death, its fall or its rise, as
  /// [`Fighter::down_time`] and [`Mode::stays`] say, then each fourth step a fall of each
  /// protection, and a gain of energy and a shot for each fighter, the drops,
  /// the bursts that a caller or a hit asked, a sync of the packs each fourth step, the takes of
  /// the packs by each fighter in the order of the ids, the flags, as [`Flag`] says, and last the
  /// kills of the step, which can
  /// end the round, the count of the pause at the end of a round, whose last step starts the next
  /// round, as [`World::end_rounds_at`] says, and last the fighters that become spectators in a
  /// mode with no respawn or by the role 0. Gives what the step started: the
  /// effects, the bursts of drops, the takes, the lines of the log and what the step did to the
  /// flags, each at the point of the step that made it, and the start of a new round.
  #[expect(
    clippy::redundant_closure_for_method_calls,
    reason = "each turn borrows the world for a lifetime of its own, which a path to the method \
              cannot name"
  )]
  pub fn frame(&mut self) -> Vec<Start> {
    self.state.tick += 1;
    let tick = self.state.tick;
    self.seat();
    self.each(true, |turn| turn.heed());
    let state = &mut self.state;
    for fighter in state.fighters.values_mut() {
      fighter.figure.advance();
    }
    for spawn in &mut self.effects {
      spawn.clip.advance();
      if let Some(left) = &mut spawn.left {
        *left -= 1;
        spawn.clip.dead |= *left == 0;
      }
    }
    self.effects.retain(|spawn| !spawn.clip.dead);
    for shot in &mut state.shots {
      shot.clip.advance();
      if let Some(twin) = state.stuck.iter_mut().find(|twin| twin.serial == shot.serial) {
        twin.clip.advance();
      }
    }
    for fighter in state.fighters.values_mut() {
      fighter.reload += 1;
      fighter.hold = fighter.hold.saturating_sub(1);
    }
    self.fly();
    self.each(false, |turn| turn.act());
    self.each(false, |turn| turn.cycle());
    if tick.is_multiple_of(4) {
      for fighter in self.state.fighters.values_mut() {
        fighter.safe = fighter.safe.saturating_sub(1);
      }
      self.each(false, |turn| turn.sync());
    }
    self.drops.tick(&self.map);
    for burst in std::mem::take(&mut self.state.bursts) {
      let seed = seed_of(self.state.chance.chance());
      self.drops.burst(&burst, seed);
      self.started.push(Start::Burst { burst, seed });
    }
    self.pick(tick);
    self.carry();
    self.score();
    self.bench();
    std::mem::take(&mut self.started)
  }

  /// Syncs the packs at each fourth step, plays the takes, and lets each fighter take the packs
  /// near its feet, in the order of the ids.
  fn pick(&mut self, tick: u64) {
    let State { fighters, chance, packs, .. } = &mut self.state;
    if tick.is_multiple_of(SYNC) {
      packs.sync(&self.map, chance);
    }
    for taking in &mut self.takes {
      taking.clip.advance();
    }
    self.takes.retain(|taking| !taking.clip.dead && taking.clip.frame() < taking.clip.frames());
    for (&id, fighter) in fighters.iter_mut() {
      for take in packs.take(id, fighter) {
        self.takes.push(take.taking());
        self.started.push(Start::Take(take));
        if take.pack.kind == PackKind::Doom {
          self.started.push(Start::Line(Line::Doomed(id)));
        }
      }
    }
  }

  fn each(&mut self, early: bool, mut act: impl FnMut(&mut Turn<'_, C>)) {
    let State { fighters, chance, shots, serial, pause, .. } = &mut self.state;
    let paused = *pause != 0;
    for (&id, fighter) in fighters.iter_mut() {
      act(&mut Turn {
        id,
        early,
        paused,
        fighter,
        map: self.map,
        chance: &mut *chance,
        effects: &mut self.effects,
        shots: &mut *shots,
        serial: &mut *serial,
        started: &mut self.started,
      });
    }
  }

  /// Moves each shot, the newest first, and hurts each fighter but its thrower that it touches, in
  /// the order of the ids, unless the fighter has no life left, a protection, or the team of the
  /// thrower: the shot passes through a fighter of its team as through the air. Each hit gives its
  /// thrower a tenth of a point for each point of its damage, as [`Fighter::points`] says.
  #[expect(clippy::expect_used, reason = "a fighter that leaves takes its shots in flight")]
  fn fly(&mut self) {
    let State { fighters, shots, stuck, bursts, .. } = &mut self.state;
    let mut at = shots.len();
    while at > 0 {
      at -= 1;
      if shots[at].clip.dead {
        shots.remove(at);
        continue;
      }
      let shot = &mut shots[at];
      if !shot.landed {
        let fighter =
          fighters.get(&shot.by).expect("a fighter that leaves takes its shots in flight");
        let (hand, team) = (fighter.hand(), fighter.team);
        shot.update(hand, &self.map);
        if shot.spent {
          continue;
        }
        let mut gained = 0;
        for (&id, target) in &mut *fighters {
          let (x, y) = (shot.clip.x, shot.clip.y);
          let spared = team.is_some() && target.team == team;
          let shielded = target.life == 0 || target.safe != 0;
          if id == shot.by
            || spared
            || shielded
            || !target.near(x, y)
            || !shot.hits(id, target, hand)
          {
            continue;
          }
          let (cue, burst) = shot.hurt(id, target);
          let killed = target.hurt(shot.damage, shot.by);
          gained += i64::from(shot.damage);
          self.effects.push(cue.spawn());
          self.started.push(Start::Effect(cue));
          if killed {
            self.started.push(Start::Line(Line::Killed { by: shot.by, of: id }));
          }
          bursts.extend(burst);
        }
        fighters
          .get_mut(&shot.by)
          .expect("a fighter that leaves takes its shots in flight")
          .points += gained;
      } else if shot.sticks() {
        shot.clip.dead = true;
        shot.clip.stop_at(At::Label("dead"));
        stuck.push(shot.clone());
        if stuck.len() > STUCK {
          stuck.remove(0);
        }
      } else {
        shot.clip.set_playing(true);
        shot.clip.dead |= !shot.clip.has_labels() || shot.clip.label() == Some("dead");
      }
    }
  }
}

impl<C: Chance> Turn<'_, C> {
  /// Takes the intents of the fighter: its weapon, its aim, its keys and its button. Its role waits
  /// for its next rise. A fighter that is down, or that the pause at the end of a round holds,
  /// takes no weapon, and drops the weapon that it asks then. The pause lets go each of its keys
  /// and its button, and a key or the button that its player holds through the pause acts again
  /// only once he lets it go and presses it again, so a held key starts nothing at the first step
  /// after it.
  fn heed(&mut self) {
    let (intents, fighter) = (self.fighter.intents, &mut *self.fighter);
    let stands = fighter.life != 0 && !self.paused;
    if !stands {
      fighter.dropped = Some(intents.slot);
    } else if fighter.dropped != Some(intents.slot) {
      fighter.dropped = None;
      if (1..=3).contains(&intents.slot) && intents.slot != fighter.slot {
        fighter.change_weapon(intents.slot);
      }
    }
    [self.fighter.aim_x, self.fighter.aim_y] = intents.aim;
    if self.paused {
      self.fighter.numb = ([true; 5], true);
    }
    let (numb, numb_button) = &mut self.fighter.numb;
    *numb_button &= intents.button;
    let button = intents.button && !*numb_button;
    let keys = std::array::from_fn(|at| {
      numb[at] &= intents.keys[at];
      intents.keys[at] && !numb[at]
    });
    let special = Key::Special as usize;
    let held = std::mem::replace(&mut self.fighter.held, keys)[special];
    if keys[special] && !held {
      self.special();
    }
    if !keys[special] {
      self.fighter.thrust = false;
    }
    if button && !self.fighter.pressed {
      self.fighter.press();
    }
    if !button {
      self.fighter.release();
    }
  }

  /// The charge and the moves.
  fn act(&mut self) {
    self.fighter.charge();
    self.step();
  }

  /// The gain of energy and the shot of each fourth step.
  fn sync(&mut self) {
    self.fighter.gain();
    self.fire();
  }

  fn spawn(&mut self, effect: Effect, at: [f64; 2], rotation: f64, scale_y: f64) {
    let cue = Cue {
      effect,
      at,
      rotation,
      scale_y,
      by: self.id,
      wounded: None,
      early: self.early,
      impact: None,
    };
    self.effects.push(cue.spawn());
    self.started.push(Start::Effect(cue));
  }

  fn special(&mut self) {
    let fighter = &mut *self.fighter;
    if fighter.stunned != 0 || fighter.life == 0 {
      return;
    }
    match fighter.role {
      2 => {
        if fighter.energy > 45.0 && !fighter.grounded && fighter.air_jump_wait == 0 {
          fighter.energy -= 45.0;
          fighter.fall = -23.0;
          fighter.jump_wait = 5;
          fighter.air_jump_wait = 10;
          let at = [fighter.x, fighter.y];
          self.spawn(Effect::AirJump, at, 0.0, 1.0);
        }
      }
      3 => fighter.thrust |= fighter.energy > 6.0,
      _ if fighter.energy > 60.0 => self.warp(),
      _ => {}
    }
  }

  /// Moves the fighter along its aim to the last free point before a solid, at most 390 units
  /// away, with a trail and a thrust at each end.
  fn warp(&mut self) {
    let figure = &self.fighter.figure;
    let t = (figure.rotation + arm(figure).rotation + 90.0) * RAD;
    let [from_x, from_y] = self.fighter.hand();
    let map = self.map;
    let mut far = 1;
    while far < 40 {
      let (x, y) =
        (from_x + -10.0 * f64::from(far) * cos(t), from_y + -10.0 * f64::from(far) * sin(t));
      if map.hit(x, y) || map.hit(x, y - 40.0) || map.hit(x, y + 40.0) {
        break;
      }
      far += 1;
    }
    self.fighter.energy -= 60.0;
    self.fighter.brake = 20;
    let (x, y) = if far > 6 {
      (from_x + -10.0 * f64::from(far - 3) * cos(t), from_y + -10.0 * f64::from(far - 3) * sin(t))
    } else {
      (from_x, from_y)
    };
    let (last_x, last_y) = (self.fighter.x, self.fighter.y);
    let rotation = (atan2(-(last_x - x), last_y - 60.0 - y) * 180.0 / PI).trunc();
    let (dx, dy) = (last_x - x, last_y - 60.0 - y);
    let size = (dx * dx + dy * dy).sqrt();
    self.spawn(Effect::WarpTrail, [x, y], rotation, size / 100.0);
    self.spawn(Effect::Thrust, [last_x, last_y - 60.0], rotation + 180.0, 1.0);
    self.spawn(Effect::Thrust, [x, y], rotation, 1.0);
    self.fighter.x = x;
    self.fighter.y = y + 60.0;
  }

  fn fire(&mut self) {
    if self.fighter.shot != 0 {
      self.shoot(self.fighter.shot);
      self.fighter.shot = 0;
    }
  }

  fn shoot(&mut self, attack: u32) {
    let fighter = &mut *self.fighter;
    let weapon = weapon_of(fighter.weapon);
    let Some(kind) = weapon.shot else { return };
    if fighter.stunned != 0 || fighter.life == 0 {
      return;
    }
    let asked = if weapon.pressure { 0.0 } else { 1.0 };
    let tired = fighter.energy < weapon.energy + asked / 2.0;
    if weapon.delay >= fighter.reload || fighter.hold != 0 || tired {
      if weapon.pressure {
        shown(&mut fighter.figure, fighter.weapon).stop_at(At::Frame(1));
      }
      return;
    }
    fighter.reload = 0;
    fighter.energy = (fighter.energy - (weapon.energy + f64::from(attack) / 2.0)).trunc().max(0.0);
    let shown = shown(&mut fighter.figure, fighter.weapon);
    let second = !weapon.pressure && attack == 2 && shown.has_label("fire2");
    shown.play_from(At::Label(if second { "fire2" } else { "fire" }));
    let t = (fighter.figure.rotation + 90.0) * RAD;
    let reach = if sitting(&fighter.figure) { -40.0 } else { -60.0 };
    let (x, y) = (fighter.x + (reach * cos(t)).trunc(), fighter.y + (reach * sin(t)).trunc());
    *self.serial += 1;
    let rotation = fighter.figure.rotation + arm(&fighter.figure).rotation;
    let (hand, serial, by) = (fighter.hand(), *self.serial, self.id);
    let launch = Launch { x, y, rotation, attack, hand, serial, by };
    let (shot, recoil) = Shot::new(kind, &launch, &mut *self.chance);
    match recoil {
      Some(Recoil::Brake) => self.fighter.brake = 10,
      Some(Recoil::Hold) => self.fighter.hold = HOLD,
      None => {}
    }
    self.shots.push(shot);
  }
}

fn weapon_of(weapon: u8) -> &'static Weapon {
  &WEAPONS[usize::from(weapon)]
}

/// Says whether `point` lies inside the quadrilateral of `corners`, whose sides all turn the same
/// way about it.
fn inside(point: [f64; 2], corners: &[[f64; 2]; 4]) -> bool {
  let turn = |at: usize| {
    let ([x1, y1], [x2, y2], [x3, y3]) = (corners[at], corners[(at + 1) % 4], point);
    let cross = (x2 - x1) * (y3 - y1) - (x3 - x1) * (y2 - y1);
    cross.partial_cmp(&0.0)
  };
  (1..4).all(|at| turn(at) == turn(0))
}

fn approach(now: f64, target: f64, part: f64) -> f64 {
  now + (target - now) * part
}

/// Rounds to the nearest whole number, and a half up.
fn round(value: f64) -> f64 {
  let floor = value.floor();
  if value - floor >= 0.5 { floor + 1.0 } else { floor }
}

#[expect(clippy::cast_possible_truncation, reason = "a charge is at most 35")]
fn whole(charge: u32) -> u16 {
  charge as u16
}

#[expect(
  clippy::cast_possible_truncation,
  clippy::cast_sign_loss,
  reason = "a chance from 0 to 1, which it never gives, times 2^32 is a whole u32 once truncated"
)]
fn seed_of(chance: f64) -> u32 {
  (chance * 4_294_967_296.0) as u32
}

#[expect(clippy::expect_used, reason = "the figure holds its body")]
fn body(figure: &Clip) -> &Clip {
  figure.named("spr").expect("the figure holds its body")
}

#[expect(clippy::expect_used, reason = "the figure holds its body")]
fn body_mut(figure: &mut Clip) -> &mut Clip {
  figure.named_mut("spr").expect("the figure holds its body")
}

#[expect(clippy::expect_used, reason = "the figure holds its weapon")]
fn arm(figure: &Clip) -> &Clip {
  figure.named("weapon").expect("the figure holds its weapon")
}

#[expect(clippy::expect_used, reason = "the figure holds its weapon")]
fn arm_mut(figure: &mut Clip) -> &mut Clip {
  figure.named_mut("weapon").expect("the figure holds its weapon")
}

/// The clip of the weapon `weapon`, from 1 to 9, in the hand of the figure.
#[expect(clippy::expect_used, reason = "the figure holds each weapon")]
fn shown(figure: &mut Clip, weapon: u8) -> &mut Clip {
  arm_mut(figure).named_mut(&format!("w{weapon}")).expect("the figure holds each weapon")
}

fn sitting(figure: &Clip) -> bool {
  body(figure).label() == Some("sit")
}

/// Reads a role, which lies from 1 to 3.
fn role<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u8, D::Error> {
  u8::deserialize(deserializer).and_then(|value| ranged(value, ROLES))
}

/// Reads a weapon, which lies from 0 to 9.
fn weapon<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u8, D::Error> {
  u8::deserialize(deserializer).and_then(|value| ranged(value, 0..=9))
}

/// Reads the key of a weapon, which lies from 1 to 3.
fn slot<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u8, D::Error> {
  u8::deserialize(deserializer).and_then(|value| ranged(value, 1..=3))
}

fn ranged<E: de::Error>(value: u8, range: RangeInclusive<u8>) -> Result<u8, E> {
  if range.contains(&value) {
    return Ok(value);
  }
  Err(E::invalid_value(Unexpected::Unsigned(value.into()), &"a number in its range"))
}

/// Reads the figure of a fighter, which only the clip of the figure can be.
fn figure<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Clip, D::Error> {
  Clip::deserialize(deserializer).and_then(|clip| {
    if (clip.book(), clip.id()) == (Book::Figure, FIGURE) {
      return Ok(clip);
    }
    Err(de::Error::custom(format!("the clip {} of {:?} is no figure", clip.id(), clip.book())))
  })
}

/// Reads a point of the map, whose numbers are finite.
fn point<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[f64; 2], D::Error> {
  <[f64; 2]>::deserialize(deserializer).and_then(|point| {
    if point.iter().all(|number| number.is_finite()) {
      return Ok(point);
    }
    Err(de::Error::custom(format!("{point:?} is no point of a map")))
  })
}

/// The fields of a [`State`] as they travel, before the state checks that each shot in flight
/// has its fighter.
#[derive(Deserialize)]
struct Held<C> {
  fighters: BTreeMap<Id, Fighter>,
  spectators: BTreeMap<Id, Spectator>,
  chance: C,
  shots: Vec<Shot>,
  stuck: Vec<Shot>,
  bursts: Vec<Burst>,
  packs: Packs,
  tick: u64,
  serial: u64,
  limits: Option<Limits>,
  mode: Mode,
  flags: Vec<Flag>,
  team_points: TeamPoints,
  pause: u32,
  blooded: bool,
}

impl<'de, C: Deserialize<'de>> Deserialize<'de> for State<C> {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    Held::deserialize(deserializer).and_then(|held| {
      let Held {
        fighters,
        spectators,
        chance,
        shots,
        stuck,
        bursts,
        packs,
        tick,
        serial,
        limits,
        mode,
        flags,
        team_points,
        pause,
        blooded,
      } = held;
      if let Some(shot) = shots.iter().find(|shot| !fighters.contains_key(&shot.by)) {
        return Err(de::Error::custom(format!("a shot in flight has no fighter {:?}", shot.by)));
      }
      if let Some(id) =
        flags.iter().filter_map(|flag| flag.carrier).find(|id| !fighters.contains_key(id))
      {
        return Err(de::Error::custom(format!("a carried flag has no fighter {id:?}")));
      }
      if let Some((id, _)) = fighters.iter().find(|(_, fighter)| fighter.life > fighter.most()) {
        return Err(de::Error::custom(format!("the fighter {id:?} holds more than its most life")));
      }
      Ok(Self {
        fighters,
        spectators,
        chance,
        shots,
        stuck,
        bursts,
        packs,
        tick,
        serial,
        limits,
        mode,
        flags,
        team_points,
        pause,
        blooded,
      })
    })
  }
}

#[cfg(test)]
mod tests;
