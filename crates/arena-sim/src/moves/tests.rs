//! The scenes of the moves, the fights and the deaths: each file of `scenes/`, of `fights/` or of
//! `deaths/` gives a role, a start, a seed and steps on its first line, then a line for each step
//! that it plays: the point that the fighter aims at in the step, then the state of the world after
//! it. A fight and a death add three targets, which the steps of a fight can arm and aim before
//! they play.
//!
//! A step is a number of steps to play, a key held or let go (`+up`, `-special`), a weapon (`w2`),
//! the button of the shots (`+mouse`, `-mouse`), or drops thrown from a point
//! (`splash:900,1700,90,5`). The steps of a death also change the world, as [`alter`] says. A line
//! of a scene holds the aim, the fighter, the shots in flight, the
//! stuck shots, the effects, the drops and the stains, and a line of a fight the aim, each fighter,
//! the hits of the shots in flight and the effects, and a line of a death the aim and each fighter
//! with its death, parted by `|`, each item parted by `,`. A part `=` is the same as on the line
//! before.

use std::collections::BTreeMap;

use super::shot::{Kind, Launch};
use super::{
  Burst, Change, Drop, Drops, Fighter, Flag, Id, Intents, Key, Limits, Line, Mode, PackKind,
  Placing, SPAWNS, START, Seeded, Shot, Spawn, Spray, Start, State, Team, World,
};
use crate::clip::{Clip, Effect};
use crate::map::{Block, FIRST, Map};

/// The fighter of a scene.
const ME: Id = Id(1);

/// The steps between two copies of the state of a scene, each of which plays the rest of the scene
/// beside it.
const COPIES: u32 = 50;

#[derive(Clone, Debug, PartialEq)]
enum Value {
  Number(f64),
  Word(String),
}

impl Value {
  #[expect(clippy::float_cmp, reason = "a scene records each number exactly")]
  fn matches(&self, expected: &str) -> bool {
    match self {
      Self::Number(number) => expected.parse::<f64>().is_ok_and(|wanted| wanted == *number),
      Self::Word(word) => word == expected,
    }
  }
}

fn number(value: f64) -> Value {
  Value::Number(value)
}

fn flag(value: bool) -> Value {
  Value::Number(f64::from(u8::from(value)))
}

fn clip_row(kind: impl std::fmt::Debug, clip: &Clip) -> Vec<Value> {
  vec![Value::Word(format!("{kind:?}")), number(clip.x), number(clip.y), number(clip.rotation)]
}

fn named<'a>(clip: &'a Clip, name: &str) -> &'a Clip {
  clip.named(name).expect("the figure holds its parts")
}

fn me(world: &World<Seeded>) -> &Fighter {
  &world.fighters()[&ME]
}

/// Adds the player `id` as a spectator who asks `role`, and puts his fighter in the world at once,
/// at [`START`] and with no rise, so that a test places it where it wants.
pub(super) fn fighting(world: &mut World<Seeded>, id: Id, role: u8) {
  let aim = [START[0] + 100.0, START[1] - 60.0];
  let asking = Intents { keys: [false; 5], aim, button: false, slot: 1, role, team: None };
  assert!(world.add(id) && world.intend(id, asking), "the player {id:?} enters once");
  let fighter = world.entering(id);
  world.state.fighters.insert(id, fighter);
}

/// The state of the world as the files give it, part by part.
fn state(world: &World<Seeded>) -> Vec<Vec<Value>> {
  let fighter = me(world);
  let figure = fighter.figure();
  let (body, arm) = (named(figure, "spr"), named(figure, "weapon"));
  let shown = arm.named(&format!("w{}", fighter.weapon)).map_or(0, Clip::frame);
  let mut parts = vec![vec![
    number(fighter.x),
    number(fighter.y),
    number(fighter.speed_x),
    number(fighter.fall),
    number(fighter.drift_x),
    number(fighter.drift_y),
    number(fighter.slope_y),
    flag(fighter.grounded),
    number(f64::from(fighter.wall)),
    flag(fighter.on_ledge),
    number(fighter.slope),
    number(fighter.energy),
    number(f64::from(fighter.stunned)),
    number(f64::from(fighter.hold)),
    number(f64::from(fighter.brake)),
    number(f64::from(fighter.jump_wait)),
    number(f64::from(fighter.charge)),
    number(f64::from(fighter.reload)),
    Value::Word(body.label().unwrap_or("null").to_owned()),
    number(f64::from(body.frame())),
    number(body.scale_x),
    number(figure.rotation),
    number(arm.rotation),
    number(arm.y),
    number(f64::from(fighter.weapon)),
    number(f64::from(shown)),
  ]];
  let shot = |shot: &Shot| {
    let clip = &shot.clip;
    let tail =
      [number(clip.alpha), number(f64::from(clip.frame())), flag(clip.dead), flag(shot.landed)];
    [clip_row(shot.effect(), clip), tail.to_vec()].concat()
  };
  let effect = |spawn: &Spawn| {
    let clip = &spawn.clip;
    let tail = [number(clip.scale_y), number(f64::from(clip.frame())), flag(clip.dead)];
    [clip_row(spawn.effect, clip), tail.to_vec()].concat()
  };
  let drop = |drop: &Drop| {
    let clip = &drop.clip;
    let tail = [
      number(f64::from(clip.frame())),
      number(clip.scale_x),
      number(clip.scale_y),
      flag(drop.over),
    ];
    [clip_row(drop.effect, clip), tail.to_vec()].concat()
  };
  parts.push(joined(world.shots().iter().map(shot)));
  parts.push(joined(world.stuck().iter().map(shot)));
  parts.push(joined(world.effects().iter().map(effect)));
  parts.push(joined(world.drops().live().iter().map(drop)));
  parts.push(joined(world.drops().stamps().iter().map(drop)));
  parts
}

fn joined(rows: impl Iterator<Item = Vec<Value>>) -> Vec<Value> {
  let rows: Vec<Vec<Value>> = rows.collect();
  rows.join(&Value::Word(",".to_owned()))
}

/// Changes `intents` as the step `step` says, or gives the burst that it throws.
fn act(intents: &mut Intents, step: &str) -> Option<Burst> {
  if let Some(slot) = step.strip_prefix('w') {
    intents.slot = slot.parse().expect("a weapon is 1, 2 or 3");
  } else if let Some((spray, at)) = step.split_once(':') {
    let [x, y, rotation, count] = numbers(at);
    let spray = if spray == "splash" { Spray::Splash } else { Spray::Embers };
    return Some(Burst { spray, count: whole(count), at: [x, y], rotation, by: None });
  } else if step.ends_with("mouse") {
    intents.button = step.starts_with('+');
  } else {
    let key = match &step[1..] {
      "up" => Key::Up,
      "down" => Key::Down,
      "left" => Key::Left,
      "right" => Key::Right,
      _ => Key::Special,
    };
    intents.keys[key as usize] = step.starts_with('+');
  }
  None
}

fn numbers<const N: usize>(text: &str) -> [f64; N] {
  let numbers: Vec<f64> = text.split(',').map(|number| number.parse().expect("a number")).collect();
  numbers.try_into().expect("the step gives each of its numbers")
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a count of drops")]
fn whole(count: f64) -> u32 {
  count as u32
}

/// The world of the first line of a record, the intents of its fighter, and the place of the first
/// step in that line.
type Setup = fn(&[&str]) -> (World<Seeded>, Intents, usize);

/// A folder of records: the number of its files, the world that the first line of a file gives,
/// and the state that each later line gives.
struct Records {
  folder: &'static str,
  count: usize,
  setup: Setup,
  state: fn(&World<Seeded>) -> Vec<Vec<Value>>,
}

/// The world of a scene from the first line of its file, and the intents of its fighter.
fn scene(head: &[&str]) -> (World<Seeded>, Intents, usize) {
  let [role, x, y, seed] = numbers::<4>(&head[..4].join(","));
  let mut world = World::new(FIRST, Seeded::new(whole(seed)));
  fighting(&mut world, ME, u8::try_from(whole(role)).expect("a role is 1, 2 or 3"));
  let fighter = world.state.fighters.get_mut(&ME).expect("the fighter of the scene came");
  (fighter.x, fighter.y) = (x, y);
  let intents = fighter.intents;
  (world, intents, 4)
}

/// The parts of a line of a scene, where a part `=` is the part of the line before.
fn parts<'a>(line: &'a str, before: &[Vec<&'a str>]) -> Vec<Vec<&'a str>> {
  let part = |(part, last): (&'a str, &Vec<&'a str>)| {
    if part.trim() == "=" { last.clone() } else { part.split_whitespace().collect() }
  };
  line.split('|').zip(before).map(part).collect()
}

/// What a record made: the step of each hit of a shot of its fighter on another fighter, a parried
/// shot too, once for each hit, each line of the log with the step that made it, and the kills,
/// the deaths and the points of each fighter at its end.
type Played = (Vec<u32>, Vec<(u32, Line)>, Vec<Tally>);

/// The kills, the deaths and the points of a fighter.
type Tally = (u32, u32, i64);

/// Plays a record, and gives what it made. A line of a hit that a step of the record makes by hand
/// counts in the next step, as the rules make it before that step plays.
fn play(name: &str, text: &str, records: &Records) -> Played {
  let (mut logged, mut pending): (Vec<(u32, Line)>, Vec<Line>) = (Vec::new(), Vec::new());
  let mut lines = text.lines();
  let head: Vec<&str> = lines.next().expect("a scene starts with its steps").split(' ').collect();
  let (mut world, mut intents, start) = (records.setup)(&head);
  let mut copies: Vec<World<Seeded>> = Vec::new();
  let mut before: Vec<Vec<&str>> = vec![Vec::new(); 7];
  let (mut frame, mut struck): (u32, Vec<u32>) = (0, Vec::new());
  for step in &head[start..] {
    let Ok(count) = step.parse::<u32>() else {
      if alter(&mut world, step, &mut pending) {
        for copy in &mut copies {
          alter(copy, step, &mut Vec::new());
        }
        continue;
      }
      if let Some(burst) = act(&mut intents, step) {
        for one in std::iter::once(&mut world).chain(&mut copies) {
          one.burst(burst);
        }
      }
      continue;
    };
    for _ in 0..count {
      if frame % COPIES == 0 {
        copies.push(World::from_state(FIRST, world.state().clone()));
      }
      let line = lines.next().expect("the scene gives the state of each step");
      let expected = parts(line, &before);
      intents.aim = numbers(&expected[0].join(","));
      let was: Vec<(Id, u32)> = world.fighters().iter().map(|(&id, it)| (id, it.life)).collect();
      assert!(world.intend(ME, intents));
      let started = world.frame();
      for copy in &mut copies {
        assert!(copy.intend(ME, intents));
        copy.frame();
      }
      frame += 1;
      let made = started.iter().filter_map(|start| match start {
        Start::Line(line) => Some(*line),
        _ => None,
      });
      logged.extend(pending.drain(..).chain(made).map(|line| (frame, line)));
      let mine = |start: &&Start| matches!(start, Start::Effect(cue) if cue.hit() && cue.by == ME);
      struck.extend(std::iter::repeat_n(frame, started.iter().filter(mine).count()));
      wounds(&world, &was, &started, &format!("{name}, step {frame}"));
      let state = (records.state)(&world);
      assert_eq!(state.len() + 1, expected.len(), "{name}, step {frame}: the parts of the line");
      for (at, (got, wanted)) in state.iter().zip(&expected[1..]).enumerate() {
        let same = got.len() == wanted.len()
          && got.iter().zip(wanted).all(|(got, wanted)| got.matches(wanted));
        assert!(same, "{name}, step {frame}, part {at}:\n got {got:?}\nwant {wanted:?}");
      }
      let drifted = copies.iter().position(|copy| copy.state() != world.state());
      assert_eq!(drifted, None, "{name}, step {frame}: a world from a copy of the state drifts");
      before = expected;
    }
  }
  assert_eq!(lines.next(), None, "{name} gives more steps than it plays");
  (struck, logged, tally(&world))
}

/// Plays a step that changes the world as a hand would: `hit:<a>,<b>,<damage>` hurts the fighter
/// `b` with a shot of the fighter `a`, `place:<n>,<x>,<y>` puts the feet of the fighter `n` at
/// `(x, y)`, `life:<n>,<life>` gives it `life`, and `stun:<n>` knocks it out as the blow of a bomb
/// does, where the fighter `n` has the id `n + 1`. A hit that kills adds its line to `logged`. Says
/// whether the step was one of these.
fn alter(world: &mut World<Seeded>, step: &str, logged: &mut Vec<Line>) -> bool {
  let Some((verb, at)) = step.split_once(':') else { return false };
  let id = |n: f64| Id(whole(n) + 1);
  match verb {
    "hit" => {
      let [by, n, damage] = numbers(at);
      if target(world, id(n)).hurt(whole(damage), id(by)) {
        logged.push(Line::Killed { by: id(by), of: id(n) });
      }
    }
    "place" => {
      let [n, x, y] = numbers(at);
      let fighter = target(world, id(n));
      (fighter.x, fighter.y) = (x, y);
    }
    "life" => {
      let [n, life] = numbers(at);
      target(world, id(n)).life = whole(life);
    }
    "stun" => {
      let [n] = numbers(at);
      target(world, id(n)).knock_out();
    }
    _ => return false,
  }
  true
}

/// Asserts that each impact that a step `started` names the fighter whose life it took, as `lives`
/// held each life before the step, and that each parry and each other effect names none.
fn wounds(world: &World<Seeded>, lives: &[(Id, u32)], started: &[Start], at: &str) {
  for start in started {
    let Start::Effect(cue) = start else { continue };
    let before = |id: Id| lives.iter().find(|&&(one, _)| one == id).map(|&(_, life)| life);
    let took = cue.wounded.map(|id| before(id) > Some(world.fighters()[&id].life));
    assert_eq!(took, (cue.effect == Effect::Impact).then_some(true), "{at}: {cue:?}");
  }
}

/// Plays each file of a folder of records, and gives what each made, by its name.
fn each(records: &Records) -> BTreeMap<String, Played> {
  let folder = format!("{}/src/moves/{}", env!("CARGO_MANIFEST_DIR"), records.folder);
  let mut files: Vec<_> = std::fs::read_dir(folder)
    .expect("the records stand")
    .map(|entry| entry.expect("a record").path())
    .collect();
  files.sort();
  assert_eq!(files.len(), records.count);
  files
    .iter()
    .map(|path| {
      let text = std::fs::read_to_string(path).expect("a record reads");
      let name = path.file_stem().expect("a name").to_string_lossy().into_owned();
      let played = play(&name, &text, records);
      (name, played)
    })
    .collect()
}

/// Says whether no record made a line of the log.
fn silent(played: &BTreeMap<String, Played>) -> bool {
  played.values().all(|(_, lines, _)| lines.is_empty())
}

/// Each scene plays with one fighter, and each world that a copy of its state rebuilds every 50
/// steps gives the same state at each later step.
#[test]
fn each_scene_plays_to_the_state_that_it_records_at_each_step() {
  assert!(silent(&each(&Records { folder: "scenes", count: 46, setup: scene, state })));
}

/// The role and the feet of each target of a fight, one of each role, which take the ids from 2.
const TARGETS: [(u8, [f64; 2]); 3] =
  [(1, [900.0, 1749.0]), (2, [2800.0, 1049.0]), (3, [4450.0, 1569.0])];

fn target(world: &mut World<Seeded>, id: Id) -> &mut Fighter {
  world.state.fighters.get_mut(&id).expect("the target stands")
}

/// The world of a fight from the first line of its file: the fighter of a scene, and its targets,
/// each of which aims 100 units ahead of it and 60 over its feet, or where a step
/// `target:<n>,<slot>,<x>,<y>` before the first step aims the target `n`, with the weapon `slot`.
fn arena(head: &[&str]) -> (World<Seeded>, Intents, usize) {
  let (mut world, intents, start) = scene(head);
  for (id, (role, [x, y])) in (2..).map(Id).zip(TARGETS) {
    fighting(&mut world, id, role);
    let target = target(&mut world, id);
    (target.x, target.y) = (x, y);
    target.intents.aim = [x + 100.0, y - 60.0];
  }
  let set: Vec<&str> =
    head[start..].iter().map_while(|step| step.strip_prefix("target:")).collect();
  for one in &set {
    let [n, slot, x, y] = numbers(one);
    let target = target(&mut world, Id(whole(n) + 1));
    target.intents.slot = u8::try_from(whole(slot)).expect("a slot is under 4");
    target.intents.aim = [x, y];
  }
  (world, intents, start + set.len())
}

/// The state of a fight as its files give it, part by part: each fighter, each shot in flight with
/// its hit, and each effect.
fn fight(world: &World<Seeded>) -> Vec<Vec<Value>> {
  let fighter = |fighter: &Fighter| {
    let label = named(fighter.figure(), "spr").label().unwrap_or("null").to_owned();
    let numbers = [fighter.x, fighter.y].into_iter().chain(
      [fighter.life, fighter.most(), fighter.stunned, fighter.hold, fighter.brake]
        .into_iter()
        .chain([u32::from(fighter.weapon)])
        .map(f64::from),
    );
    numbers.map(number).chain([Value::Word(label)]).collect()
  };
  let shot = |shot: &Shot| {
    let [x, y] = shot.hit;
    let mut row = clip_row(shot.effect(), &shot.clip)[..3].to_vec();
    row.extend([number(f64::from(shot.damage)), flag(shot.spent), flag(shot.landed)]);
    row.extend([x, y].map(number));
    row.extend(shot.struck.iter().map(|id| number(f64::from(id.0))));
    row
  };
  let effect = |spawn: &Spawn| {
    let mut row = clip_row(spawn.effect, &spawn.clip);
    row.push(number(f64::from(spawn.clip.frame())));
    row
  };
  vec![
    joined(world.fighters().values().map(fighter)),
    joined(world.shots().iter().map(shot)),
    joined(world.effects().iter().map(effect)),
  ]
}

/// Each fight plays with its fighter and its three targets, with the same hits as the rules give,
/// and each world that a copy of its state rebuilds every 50 steps gives the same state at each
/// later step. The shots of the fighter of each fight of the reference strike a target, parried or
/// not, at the steps of [`STRUCK`], and each hit gives the fighter a tenth of a point for each
/// point of its damage: a parried hit gives none, since the shield takes its damage, and the
/// shockwave of `hit-9`, which rings over its own fighter too, gives only the 6 points of damage
/// of the target 1.
#[test]
fn each_fight_plays_to_the_state_that_it_records_at_each_step() {
  let played = each(&Records { folder: "fights", count: 13, setup: arena, state: fight });
  assert!(silent(&played));
  for (name, steps) in STRUCK {
    assert_eq!(played[name].0, steps, "{name}");
  }
  let points: Vec<(&str, Vec<i64>)> = played
    .iter()
    .map(|(name, (_, _, tally))| (name.as_str(), tally.iter().map(|one| one.2).collect()))
    .collect();
  let only = |points: i64| vec![points, 0, 0, 0];
  let wanted = [
    ("double-sweep", only(58)),
    ("front-parry", only(0)),
    ("hit-1", only(72)),
    ("hit-2", only(56)),
    ("hit-3", only(7)),
    ("hit-4", only(36)),
    ("hit-5", only(60)),
    ("hit-6", only(16)),
    ("hit-7", only(62)),
    ("hit-8", only(30)),
    ("hit-9", only(6)),
    ("parry", only(36)),
    ("two-targets", only(29)),
  ];
  assert_eq!(points, wanted);
}

/// The steps at which a shot of the fighter of each fight of the reference strikes a target, a
/// parried shot too, once for each target that it strikes.
const STRUCK: [(&str, &[u32]); 12] = [
  ("hit-1", &[39, 110]),
  ("hit-2", &[17, 49]),
  ("hit-3", &[95]),
  ("hit-4", &[17, 49]),
  ("hit-5", &[113]),
  ("hit-6", &[49]),
  ("hit-7", &[47, 112]),
  ("hit-8", &[17, 49, 53]),
  ("hit-9", &[17]),
  ("parry", &[17, 49, 53]),
  ("front-parry", &[17, 49]),
  ("two-targets", &[49]),
];

/// The state of a death as its files give it: each fighter, with its place, its pose, its life, its
/// opacity, its time down, its protection, its last hitter, its energy, its weapon and what it
/// sees: `none`, `suicide`, or the id of its killer.
fn death(world: &World<Seeded>) -> Vec<Vec<Value>> {
  let fighter = |fighter: &Fighter| {
    let label = named(fighter.figure(), "spr").label().unwrap_or("null").to_owned();
    let id = |id: Id| number(f64::from(id.0));
    let hitter = fighter.last_hit.map_or_else(|| Value::Word("-".to_owned()), id);
    let screen = match (fighter.downed(), fighter.last_hit) {
      (false, _) => Value::Word("none".to_owned()),
      (true, None) => Value::Word("suicide".to_owned()),
      (true, Some(killer)) => id(killer),
    };
    let counts = [fighter.life].map(f64::from).map(number);
    let down = [fighter.down_time, fighter.safe].map(f64::from).map(number);
    let weapon = [fighter.slot, fighter.weapon].map(f64::from).map(number);
    let mut row = vec![number(fighter.x), number(fighter.y), Value::Word(label)];
    row.extend(counts.into_iter().chain([number(fighter.opacity())]).chain(down));
    row.extend([hitter, number(fighter.energy)].into_iter().chain(weapon).chain([screen]));
    row
  };
  vec![joined(world.fighters().values().map(fighter))]
}

/// Each death plays with its fighter and its three targets, which fall, lie and rise at each step
/// as the rules give, and each world that a copy of its state rebuilds every 50 steps gives the
/// same state at each later step. Only the fighter that kills a target strikes it with its shots,
/// at the steps of the reference. A kill by the fighter, a kill of the fighter, a kill in the air
/// and a fall out of the world each make one line of the log, at their step. A fighter that is down
/// keeps the pose of its death until it rises, while its player holds a key of a run too.
#[test]
fn each_death_plays_to_the_state_that_it_records_at_each_step() {
  let played = each(&Records { folder: "deaths", count: 6, setup: arena, state: death });
  let none =
    ["killed-by-a-target", "killed-in-the-air", "no-life", "out-of-the-world", "runs-while-down"];
  let mut wanted: BTreeMap<&str, Vec<u32>> =
    none.into_iter().map(|name| (name, Vec::new())).collect();
  wanted.insert("a-target-killed", vec![17, 165, 225]);
  let struck: BTreeMap<&str, Vec<u32>> =
    played.iter().map(|(name, (struck, _, _))| (name.as_str(), struck.clone())).collect();
  assert_eq!(struck, wanted);
  let lines: Vec<(&str, &[(u32, Line)])> =
    played.iter().map(|(name, (_, lines, _))| (name.as_str(), lines.as_slice())).collect();
  let killed = |by, of| Line::Killed { by: Id(by), of: Id(of) };
  assert_eq!(
    lines,
    [
      ("a-target-killed", &[(17, killed(1, 2))][..]),
      ("killed-by-a-target", &[(21, killed(2, 1))]),
      ("killed-in-the-air", &[(6, killed(4, 1))]),
      ("no-life", &[]),
      ("out-of-the-world", &[(11, Line::FellOffMap(Id(1)))]),
      ("runs-while-down", &[]),
    ]
  );
}

/// A fighter of the role 3 that holds its special flies up out of the top of the world: the step at
/// which it passes 1000 units over the world kills it, with no killer, and logs its line.
#[test]
fn a_fighter_that_leaves_the_world_through_its_top_flew_too_near_the_sun() {
  let mut world = World::new(FIRST, Seeded::new(1));
  fighting(&mut world, ME, 3);
  let mut keys = [false; 5];
  keys[Key::Special as usize] = true;
  let intents = Intents { keys, aim: [START[0], -2000.0], ..me(&world).intents };
  assert!(world.intend(ME, intents));
  let mut steps = 0;
  let line = loop {
    steps += 1;
    assert!(steps < 1000, "the fighter leaves the world");
    let started = world.frame();
    if let Some(Start::Line(line)) = started.iter().find(|start| matches!(start, Start::Line(_))) {
      break *line;
    }
  };
  let fighter = me(&world);
  assert_eq!(line, Line::FlewTooNearTheSun(ME));
  assert_eq!(
    (line.subject(), line.verb(), line.object()),
    (Some(ME), "flew too near the sun", None)
  );
  assert!(fighter.y < -1000.0 && fighter.life == 0 && fighter.last_hit.is_none(), "{fighter:?}");
}

/// The world of a fight in which the fighter of the role 3 strikes the target 2 with lightnings for
/// 60 steps, with that target at `life`, and what each step started.
fn struck(life: u32) -> (World<Seeded>, Vec<Start>) {
  let (mut world, intents, _) = arena(&["3", "820", "1750", "1"]);
  target(&mut world, Id(2)).life = life;
  let intents = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..intents };
  let mut started = Vec::new();
  for _ in 0..60 {
    assert!(world.intend(ME, intents));
    started.extend(world.frame());
  }
  (world, started)
}

/// A fighter at 0 life takes no hit, no impact and no parry, and the hit that puts its life at 0
/// logs the one line of its kill.
#[test]
fn a_fighter_with_no_life_takes_no_hit() {
  let hits = |started: &[Start]| {
    let hit = |start: &&Start| matches!(start, Start::Effect(cue) if cue.hit());
    started.iter().filter(hit).count()
  };
  let lines = |started: &[Start]| {
    let line = |start: &Start| if let Start::Line(line) = start { Some(*line) } else { None };
    started.iter().filter_map(line).collect::<Vec<_>>()
  };
  let (mut world, started) = struck(100);
  assert_eq!((target(&mut world, Id(2)).life, hits(&started)), (0, 10));
  let line = Line::Killed { by: ME, of: Id(2) };
  assert_eq!(lines(&started), [line]);
  assert_eq!((line.subject(), line.verb(), line.object()), (Some(ME), "killed", Some(Id(2))));
  let (mut world, started) = struck(0);
  assert_eq!((target(&mut world, Id(2)).life, hits(&started)), (0, 0));
  assert_eq!(lines(&started), []);
}

/// The kills, the deaths and the points of each fighter of `world`, in the order of the ids.
fn tally(world: &World<Seeded>) -> Vec<Tally> {
  world.fighters().values().map(|fighter| (fighter.kills, fighter.deaths, fighter.points)).collect()
}

/// The fighter strikes the target 1 with lightnings until its kill: each hit gives the fighter a
/// tenth of a point for each point of its damage, and the kill gives the target one death and 5
/// points less. A target with no life takes no hit and gives nothing.
#[test]
fn the_hits_of_a_shot_give_a_tenth_of_their_damage_and_a_death_takes_5_points() {
  let (world, _) = struck(100);
  assert_eq!(tally(&world), [(1, 0, 100), (0, 1, -50), (0, 0, 0), (0, 0, 0)]);
  let (world, _) = struck(0);
  assert_eq!(tally(&world), [(0, 0, 0); 4]);
}

/// The score of a fighter is its points truncated toward 0, under 0 too.
#[test]
fn the_score_truncates_the_points_toward_0() {
  let mut world = World::new(FIRST, Seeded::new(1));
  fighting(&mut world, ME, 1);
  let fighter = target(&mut world, ME);
  let scores = [-50, -45, -9, 0, 9, 45, 50].map(|points| {
    fighter.points = points;
    fighter.score()
  });
  assert_eq!(scores, [-5, -4, 0, 0, 0, 4, 5]);
}

/// A step of a bout in which the fighter strikes the target 1 with lightnings: a hand puts that
/// target back before the fighter with no protection at each of its rises, and puts the target 3
/// out of the world at the step 1.
fn bout(world: &mut World<Seeded>, firing: Intents, step: u32) -> Vec<Start> {
  if step == 1 {
    target(world, Id(4)).y = 99_999.0;
  }
  let foe = target(world, Id(2));
  if foe.safe != 0 {
    (foe.x, foe.y, foe.safe) = (900.0, 1749.0, 0);
  }
  assert!(world.intend(ME, firing));
  world.frame()
}

/// A bout to the end of its round: the step of the end, each line of the log with the kills, the
/// deaths and the points of each fighter after its step, and what the step of the end started.
struct Round {
  step: u32,
  lines: Vec<(Line, Vec<Tally>)>,
  started: Vec<Start>,
}

/// Plays a bout until the fighter wins the round, while a world from a copy of the state at the
/// step 100 gives the same steps and the same state, and asserts that shots fly at the end.
fn round(world: &mut World<Seeded>, firing: Intents) -> Round {
  let (mut copy, mut lines, mut step) = (None, Vec::new(), 0);
  loop {
    step += 1;
    assert!(step < 2000, "the round ends");
    let flying = !world.shots().is_empty();
    let started = bout(world, firing, step);
    if let Some(copy) = &mut copy {
      assert_eq!(bout(copy, firing, step), started, "step {step}");
      assert_eq!(copy.state(), world.state(), "step {step}");
    } else if step == 100 {
      copy = Some(World::from_state(FIRST, world.state().clone()));
    }
    let counts = tally(world);
    for start in &started {
      if let Start::Line(line) = start {
        lines.push((*line, counts.clone()));
      }
    }
    if started.contains(&Start::Line(Line::Won(ME))) {
      assert!(copy.is_some() && flying);
      return Round { step, lines, started };
    }
  }
}

/// In a world with the limit of 3 kills and packs on its spots, the fighter kills the target 1
/// three times, and the target 3 falls out of the world, which counts for nobody. The third kill
/// ends the round at its step with the line of the end last, and the pause of 20 seconds plays
/// 799 steps more, as the reference gives. At its last step, each fighter rises at one of the
/// [`SPAWNS`] with its full life, no kill and no death and its points, which the reference gives
/// at the same steps, the shots, the effects, the drops in flight and the takes end, the packs of a
/// new world stand at that step, and the stuck shots stay. A world from a copy of the state at the
/// step 100 gives the same steps and the same state to the end of the round.
#[test]
fn a_round_ends_at_the_kill_that_brings_a_fighter_to_the_limit() {
  let (mut world, intents, _) = arena(&["3", "820", "1750", "1"]);
  world.place(Placing::Spots);
  world.end_rounds_at(Limits { kills: 3, score: 30 });
  let firing = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..intents };
  let Round { step, lines, started } = round(&mut world, firing);
  let killed = Line::Killed { by: ME, of: Id(2) };
  let fell = (0, 1, -50);
  let won = vec![(3, 0, 300), (0, 3, -150), (0, 0, 0), fell];
  assert_eq!(
    lines,
    [
      (Line::FellOffMap(Id(4)), vec![(0, 0, 0), (0, 0, 0), (0, 0, 0), fell]),
      (killed, vec![(1, 0, 100), fell, (0, 0, 0), fell]),
      (killed, vec![(2, 0, 200), (0, 2, -100), (0, 0, 0), fell]),
      (killed, won.clone()),
      (Line::Won(ME), won),
    ]
  );
  assert_eq!(started.last(), Some(&Start::Line(Line::Won(ME))));
  let won = Line::Won(ME);
  assert_eq!((won.subject(), won.verb(), won.object()), (Some(ME), "won the round", None));
  let mut end = step;
  let started = loop {
    end += 1;
    let started = bout(&mut world, firing, end);
    if world.state().seconds_left() == 0 {
      break started;
    }
  };
  assert_eq!((end - step, started.last()), (799, Some(&Start::Round)));
  assert_eq!(tally(&world), [(0, 0, 300), (0, 0, -150), (0, 0, 0), (0, 0, -50)]);
  for fighter in world.fighters().values() {
    let risen = (fighter.life, fighter.down_time, fighter.safe, fighter.last_hit);
    assert_eq!(risen, (fighter.most(), 0, 10, None), "{fighter:?}");
    assert!(SPAWNS.contains(&[fighter.x, fighter.y]), "{fighter:?}");
  }
  assert!(world.shots().is_empty() && world.state().bursts.is_empty());
  assert!(world.effects().is_empty() && world.drops().live().is_empty());
  assert!(world.takes().is_empty());
  let mut fresh = World::new(FIRST, Seeded::new(1));
  fresh.place(Placing::Spots);
  for _ in 0..40 {
    fresh.frame();
  }
  let points = |world: &World<Seeded>| -> Vec<_> {
    world.packs().iter().map(|pack| (pack.kind, pack.x, pack.y)).collect()
  };
  assert_eq!(points(&world), points(&fresh));
  assert!(!points(&fresh).is_empty());
  for later in 1..=40 {
    bout(&mut world, firing, end + later);
    assert_eq!(points(&world), points(&fresh), "step {later} after the end");
  }
}

/// A change of the map or of the mode by the fighter, after its kill and while its shots fly and
/// stain the map, and a hand sticks one of them in the map, moves no fighter, keeps the kills, the
/// deaths and the points of each fighter and the shots in flight, and the next step logs the line
/// of the change first. A change of the map ends the stuck shots and the stains, and its line ends
/// the round, while a change of the mode keeps them, and its line ends no round. A world from a
/// copy of the state before the change, which gets the same change, gives the same steps and the
/// same state.
#[test]
fn a_change_of_the_map_ends_the_marks_of_the_old_map_and_moves_no_fighter() {
  let changes = [
    (Change::Map(FIRST), Line::ChangedMap(ME), "changed the map", false),
    (Change::Mode(Mode::DeathMatch), Line::ChangedMode(ME), "changed the mode", true),
  ];
  for (change, line, verb, marked) in changes {
    let (mut world, intents, _) = arena(&["3", "820", "1750", "1"]);
    world.place(Placing::Spots);
    let firing = Intents { slot: 2, button: true, aim: [950.0, 1700.0], ..intents };
    let mut step = 0;
    while world.fighters()[&ME].kills == 0
      || world.shots().is_empty()
      || world.drops().stamps().is_empty()
    {
      step += 1;
      assert!(step < 2000, "the fighter kills");
      bout(&mut world, firing, step);
    }
    world.state.stuck.push(world.shots()[0].clone());
    assert_eq!(tally(&world), [(1, 0, 100), (0, 1, -50), (0, 0, 0), (0, 1, -50)]);
    let (fighters, shots) = (world.fighters().clone(), world.shots().to_vec());
    let mut copy = World::from_state(FIRST, world.state().clone());
    world.change(ME, change);
    copy.change(ME, change);
    assert_eq!((world.fighters(), world.shots()), (&fighters, &shots[..]));
    let marks = (!world.stuck().is_empty(), !world.drops().stamps().is_empty());
    assert_eq!(marks, (marked, marked));
    let started = bout(&mut world, firing, step + 1);
    assert_eq!(bout(&mut copy, firing, step + 1), started);
    assert_eq!(copy.state(), world.state());
    assert_eq!(started.first(), Some(&Start::Line(line)));
    let said = (line.subject(), line.verb(), line.object());
    assert_eq!(said, (Some(ME), verb, None));
  }
}

/// In a world with the limit of 1 kill, a flight out of the top and a take of a pack of death log
/// their lines and count for nobody: no fighter has a kill, and no round ends. Each counts one
/// death, and 5 points less, for the fighter that it puts at 0 life.
#[test]
fn a_flight_out_of_the_top_and_a_take_of_a_pack_of_death_count_for_nobody() {
  let mut world = World::new(FIRST, Seeded::new(1));
  world.end_rounds_at(Limits { kills: 1, score: 10 });
  fighting(&mut world, ME, 3);
  fighting(&mut world, Id(2), 1);
  let mut lines = Vec::new();
  let mut play = |world: &mut World<Seeded>| {
    for start in world.frame() {
      if let Start::Line(line) = start {
        lines.push(line);
      }
    }
    assert!(world.fighters().values().all(|fighter| fighter.kills == 0));
    lines.len()
  };
  let mut keys = [false; 5];
  keys[Key::Special as usize] = true;
  let intents = Intents { keys, aim: [START[0], -2000.0], ..me(&world).intents };
  assert!(world.intend(ME, intents));
  let mut steps = 0;
  while play(&mut world) == 0 {
    steps += 1;
    assert!(steps < 1000, "the fighter leaves the world");
  }
  world.place(Placing::Air(PackKind::Doom));
  while world.packs().is_empty() {
    play(&mut world);
  }
  let pack = world.packs()[0];
  let other = target(&mut world, Id(2));
  (other.x, other.y) = (f64::from(pack.x), f64::from(pack.y) + 50.0);
  assert_eq!(play(&mut world), 2);
  assert_eq!(lines, [Line::FlewTooNearTheSun(ME), Line::Doomed(Id(2))]);
  assert_eq!(tally(&world), [(0, 1, -50), (0, 1, -50)]);
}

/// A fighter that asks another role keeps its role and its weapon while it stands. Once it goes
/// down with the button held, it throws no shot and takes no weapon, and it rises in the role that
/// it asked last, with the full life of that role and its first weapon. A role over 3 changes
/// nothing at the next rise.
#[test]
fn a_fighter_keeps_its_role_until_it_rises_in_the_role_that_it_asked_last() {
  let mut world = World::new(FIRST, Seeded::new(1));
  fighting(&mut world, ME, 3);
  let intents = Intents { button: true, slot: 2, ..me(&world).intents };
  assert!(world.intend(ME, intents));
  for _ in 0..8 {
    world.frame();
  }
  assert!(world.intend(ME, Intents { role: 1, ..intents }));
  for _ in 0..20 {
    world.frame();
  }
  let fighter = me(&world);
  assert!(!world.shots().is_empty());
  assert_eq!((fighter.role, fighter.life, fighter.slot, fighter.weapon), (3, 100, 2, 8));
  self::fighter(&mut world.state).life = 0;
  assert!(world.intend(ME, Intents { role: 2, slot: 3, ..intents }));
  for _ in 0..99 {
    world.frame();
  }
  let fighter = me(&world);
  assert!(world.shots().is_empty());
  assert_eq!((fighter.role, fighter.life, fighter.weapon, fighter.down_time), (3, 0, 0, 100));
  world.frame();
  let fighter = me(&world);
  assert_eq!((fighter.role, fighter.life, fighter.weapon, fighter.down_time), (2, 150, 4, 0));
  world.frame();
  let fighter = me(&world);
  assert_eq!((fighter.role, fighter.life, fighter.slot, fighter.weapon), (2, 150, 1, 4));
  self::fighter(&mut world.state).life = 0;
  assert!(world.intend(ME, Intents { role: 4, ..intents }));
  for _ in 0..100 {
    world.frame();
  }
  let fighter = me(&world);
  assert_eq!((fighter.role, fighter.life, fighter.down_time), (2, 150, 0));
}

/// A shockwave rings 100 units about the hand of its fighter: it wounds the fighter whose feet
/// stand within that ring, and spares a fighter that stands near the shot but out of the ring.
#[test]
fn a_shockwave_wounds_a_fighter_in_its_ring_and_spares_one_beyond_it() {
  let mut world = World::new(FIRST, Seeded::new(1));
  let (inside, beyond) = (Id(2), Id(3));
  for (id, role, x) in [(ME, 3, 200.0), (inside, 1, 260.0), (beyond, 1, 330.0)] {
    fighting(&mut world, id, role);
    let one = target(&mut world, id);
    (one.x, one.y) = (x, 1800.0);
  }
  let firing = Intents { button: true, slot: 3, ..me(&world).intents };
  assert!(world.intend(ME, firing));
  for _ in 0..20 {
    world.frame();
  }
  let lives = [inside, beyond].map(|id| world.fighters()[&id].life);
  assert_eq!((me(&world).weapon, lives), (9, [94, 100]));
}

/// The intents of the fighter `id` at `step` of a brawl: it runs, jumps, plays its special,
/// shoots, takes each weapon, asks from the step 160 the next role, which it takes at its next
/// rise, and asks a weapon and a role out of their range on the way.
fn brawl(id: u32, step: u32) -> Intents {
  let mut keys = [false; 5];
  keys[Key::Right as usize] = step % 60 < 25;
  keys[Key::Left as usize] = step % 60 >= 40;
  keys[Key::Up as usize] = step % 40 == 10 + id;
  keys[Key::Special as usize] = (12 + id..16 + id).contains(&(step % 50));
  let slot = if step % 100 == 99 { 0 } else { (step / 70 + id) % 3 + 1 };
  let role = match step {
    0..150 => id % 3 + 1,
    150..160 => 4,
    _ => (id + 1) % 3 + 1,
  };
  Intents {
    keys,
    aim: [600.0 + f64::from(id) * 100.0, 1500.0],
    button: step % 20 < 3 + id,
    slot: u8::try_from(slot).expect("a slot is under 4"),
    role: u8::try_from(role).expect("a role is under 4"),
    team: None,
  }
}

/// Plays the step `step` of a brawl: the fighters 3, 1 and 2 come at the step 0, the fighter 3
/// leaves at the step 100, the fighter 4 comes at the step 110, and the fighter 2 throws embers
/// each 45 steps.
fn brawl_step(world: &mut World<Seeded>, step: u32) -> Vec<Start> {
  match step {
    0 => {
      for (id, role) in [(3, 1), (1, 2), (2, 3)] {
        fighting(world, Id(id), role);
      }
    }
    100 => assert!(world.remove(Id(3))),
    110 => fighting(world, Id(4), 2),
    _ => {}
  }
  if step % 45 == 30 {
    let at = [700.0, 1600.0];
    world.burst(Burst { spray: Spray::Embers, count: 4, at, rotation: 0.0, by: Some(Id(2)) });
  }
  let ids: Vec<Id> = world.fighters().keys().copied().collect();
  for id in ids {
    assert!(world.intend(id, brawl(id.0, step)));
  }
  world.frame()
}

#[test]
fn two_worlds_that_get_the_same_intents_stay_equal() {
  let (mut one, mut two) = (World::new(FIRST, Seeded::new(5)), World::new(FIRST, Seeded::new(5)));
  for step in 0..300 {
    if step == 165 {
      for fighter in one.state.fighters.values_mut().chain(two.state.fighters.values_mut()) {
        fighter.life = 0;
      }
    }
    assert_eq!(brawl_step(&mut one, step), brawl_step(&mut two, step), "step {step}");
    assert_eq!(one.state(), two.state(), "step {step}");
  }
  let ids: Vec<Id> = one.fighters().keys().copied().collect();
  assert_eq!(ids, [Id(1), Id(2), Id(4)]);
  let roles: Vec<u8> = one.fighters().values().map(|fighter| fighter.role).collect();
  assert_eq!(roles, [3, 1, 3]);
}

/// Two fighters that add in either order and shoot in the same steps throw their shots in the
/// order of their ids, and the two worlds stay equal but for the ranks of entry of the fighters,
/// which only a split of the teams reads.
#[test]
fn the_order_of_the_ids_rules_each_step_and_not_the_order_of_adding() {
  let duel = |ids: [Id; 2]| {
    let mut world = World::new(FIRST, Seeded::new(3));
    let intents = Intents {
      keys: [false; 5],
      aim: [900.0, 1700.0],
      button: true,
      slot: 2,
      role: 3,
      team: None,
    };
    for id in ids {
      fighting(&mut world, id, 3);
      assert!(world.intend(id, intents));
    }
    for _ in 0..8 {
      world.frame();
    }
    let entries: Vec<u64> = world.state.fighters.values().map(|fighter| fighter.entry).collect();
    for fighter in world.state.fighters.values_mut() {
      fighter.entry = 0;
    }
    (world, entries)
  };
  let ((first, entries), (second, swapped)) = (duel([Id(1), Id(2)]), duel([Id(2), Id(1)]));
  assert_eq!((entries, swapped), (vec![0, 1], vec![1, 0]));
  assert_eq!(first.state(), second.state());
  let by: Vec<Id> = first.shots().iter().map(|shot| shot.by).collect();
  assert_eq!(by, [Id(1), Id(2), Id(1), Id(2)]);
}

/// A world with no fighter that starts what each step of another world lists, after the same step,
/// holds the same effects, the same drops and the same takes of packs: the line of the log of a
/// fighter that falls out of the world plays nothing there, the line of a change of the map ends
/// the stains, and the new round at the end of its pause ends the effects, the drops in flight
/// and the takes.
#[test]
fn a_world_that_starts_what_a_step_lists_holds_the_same_effects_drops_and_takes() {
  let (mut source, mut shown) =
    (World::new(FIRST, Seeded::new(5)), World::new(FIRST, Seeded::new(9)));
  source.place(Placing::Spots);
  let (mut kinds, mut changed) = ([0; 6], false);
  for step in 0..1100 {
    if step == 200 {
      fighter(&mut source.state).y = 99_999.0;
    }
    if !changed && !source.effects().is_empty() && !source.drops().stamps().is_empty() {
      source.change(ME, Change::Map(FIRST));
      changed = true;
    }
    let started = brawl_step(&mut source, step);
    shown.frame();
    for start in &started {
      shown.start(start);
      kinds[match start {
        Start::Effect(cue) if cue.early => 0,
        Start::Effect(_) => 1,
        Start::Burst { .. } => 2,
        Start::Take(_) => 3,
        Start::Line(_) | Start::Flag(_) | Start::Streak { .. } => 4,
        Start::Round => 5,
      }] += 1;
    }
    assert_eq!(shown.effects(), source.effects(), "step {step}");
    assert_eq!(shown.takes(), source.takes(), "step {step}");
    assert_eq!(shown.drops(), source.drops(), "step {step}");
  }
  assert!(kinds.iter().all(|&count| count > 0), "{kinds:?}");
}

pub(super) fn fighter(state: &mut State<Seeded>) -> &mut Fighter {
  state.fighters.get_mut(&ME).expect("the fighter 1 stands")
}

/// A state travels whole, and a state with a fighter, a shot or a carried flag out of its range
/// does not.
#[test]
fn a_state_travels_whole_and_not_with_a_fighter_a_shot_or_a_flag_out_of_its_range() {
  let decoded = |state: &State<Seeded>| {
    postcard::from_bytes::<State<Seeded>>(&postcard::to_allocvec(state).expect("a state encodes"))
  };
  let mut world = World::new(FIRST, Seeded::new(5));
  world.place(Placing::Spots);
  for step in 0..60 {
    brawl_step(&mut world, step);
  }
  let state = world.state().clone();
  assert!(!state.shots.is_empty() && !world.packs().is_empty());
  assert_eq!(decoded(&state), Ok(state.clone()));
  let broken: [fn(&mut State<Seeded>); 9] = [
    |state| fighter(state).life = 151,
    |state| fighter(state).role = 4,
    |state| fighter(state).weapon = 10,
    |state| fighter(state).slot = 4,
    |state| fighter(state).figure = Effect::Arrow.clip(),
    |state| fighter(state).intents.aim = [f64::NAN, 0.0],
    |state| fighter(state).intents.aim = [0.0, f64::INFINITY],
    |state| {
      let by = state.shots[0].by;
      state.fighters.remove(&by);
    },
    |state| state.flags = vec![Flag { team: Team::Blue, x: 330, y: 1773, carrier: Some(Id(99)) }],
  ];
  for (at, broke) in broken.iter().enumerate() {
    let mut state = state.clone();
    broke(&mut state);
    assert_eq!(decoded(&state), Err(postcard::Error::SerdeDeCustom), "case {at}");
  }
}

/// A player enters once, and a removal ends his fighter and its shots in flight.
#[test]
fn a_world_adds_a_player_once_and_removes_his_fighter_with_its_shots_in_flight() {
  let mut world = World::new(FIRST, Seeded::new(1));
  fighting(&mut world, ME, 2);
  assert!(!world.add(ME));
  let intents = Intents { button: true, ..me(&world).intents };
  assert!(world.intend(ME, intents));
  for _ in 0..8 {
    world.frame();
  }
  let by: Vec<Id> = world.shots().iter().map(|shot| shot.by).collect();
  assert_eq!(by, [ME]);
  assert!(world.remove(ME) && !world.remove(ME) && !world.intend(ME, intents));
  assert!(world.shots().is_empty() && world.fighters().is_empty());
}

/// A stunned fighter keeps its weapon, and takes the weapon that it asks once its stun ends.
#[test]
fn a_stunned_fighter_takes_the_weapon_that_it_asks_once_its_stun_ends() {
  let mut world = World::new(FIRST, Seeded::new(1));
  fighting(&mut world, ME, 2);
  world.state.fighters.get_mut(&ME).expect("the fighter came").stunned = 3;
  let intents = Intents { slot: 2, ..me(&world).intents };
  assert!(world.intend(ME, intents));
  let mut weapons = Vec::new();
  for _ in 0..5 {
    world.frame();
    weapons.push(me(&world).weapon);
  }
  assert_eq!(weapons, [4, 4, 4, 5, 5]);
}

/// The stuck shots keep the last 150, and a shot that lands joins them at the end.
#[test]
fn the_stuck_shots_keep_the_last_150() {
  let mut world = World::new(FIRST, Seeded::new(1));
  fighting(&mut world, ME, 1);
  let launch = |serial| Launch {
    x: 400.0,
    y: 1700.0,
    rotation: 90.0,
    attack: 1,
    hand: [0.0; 2],
    serial,
    by: ME,
  };
  let arrow = |serial| Shot::new(Kind::Arrow, &launch(serial), &mut Seeded::new(1)).0;
  world.state.stuck = (1..=150).map(arrow).collect();
  let mut landed = arrow(151);
  landed.landed = true;
  world.state.shots.push(landed);
  world.frame();
  let serials: Vec<u64> = world.stuck().iter().map(|shot| shot.serial).collect();
  assert_eq!(serials, (2..=151).collect::<Vec<_>>());
  assert!(world.stuck()[149].clip.dead);
  assert_eq!(world.stuck()[149].clip.label(), Some("dead"));
}

/// The drops in flight keep the last 600 and the stains the last 800, and a drop that ends far out
/// of the map leaves no stain.
#[test]
fn the_drops_keep_the_last_600_and_the_stains_the_last_800() {
  let splash =
    |count, x| Burst { spray: Spray::Splash, count, at: [x, 1700.0], rotation: 0.0, by: None };
  let embers = Burst { spray: Spray::Embers, ..splash(600, 900.0) };
  let mut drops = Drops::default();
  drops.burst(&embers, 7);
  let second = drops.live()[1].clip.scale_x;
  drops.burst(&Burst { count: 1, ..embers }, 8);
  assert_eq!((drops.live().len(), drops.live()[0].clip.scale_x), (600, second));
  let end = |drops: &mut Drops| {
    for drop in &mut drops.live {
      drop.over = true;
    }
    drops.tick(&FIRST);
  };
  end(&mut drops);
  let second = drops.stamps()[1].clip.scale_x;
  drops.burst(&splash(201, 900.0), 9);
  end(&mut drops);
  assert_eq!((drops.stamps().len(), drops.stamps()[0].clip.scale_x), (800, second));
  assert!(drops.live().is_empty() && drops.stamps().iter().all(|stamp| !stamp.clip.playing()));
  drops.burst(&splash(1, 4921.0), 10);
  end(&mut drops);
  assert_eq!((drops.live().len(), drops.stamps().len()), (0, 800));
}

/// A ceiling that holds the head pushes the fighter down a unit at a time, at most 20, and the
/// ceiling on both sides of the head pushes it to neither side.
#[test]
fn a_ceiling_pushes_the_fighter_down_and_to_neither_side() {
  const SQUEEZE: Map = Map {
    width: 400,
    height: 400,
    blocks: &[
      Block { x: 0, y: 300, width: 400, height: 100 },
      Block { x: 0, y: 0, width: 400, height: 240 },
    ],
    ramps: &[],
    ..FIRST
  };
  let mut world = World::new(SQUEEZE, Seeded::new(1));
  fighting(&mut world, ME, 1);
  let fighter = world.state.fighters.get_mut(&ME).expect("the fighter came");
  (fighter.x, fighter.y) = (200.0, 290.0);
  world.frame();
  let fighter = me(&world);
  assert_eq!((fighter.x, fighter.y, fighter.touching, fighter.wall), (200.0, 311.0, true, 0));
}
