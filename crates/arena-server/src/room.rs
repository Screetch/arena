//! A room of the server: one game of the shared simulation on the map and in the mode of its
//! settings, with its packs when its settings ask for them, its rounds to the limits of its
//! settings, the fighter of each of its players, the queue of the intents of each player, and the
//! states to send.

use std::collections::VecDeque;
use std::mem;

use arena_protocol::{
  self as protocol, Change, Channel, Declined, Heard, Member, RoomId, STATE_EVERY, Server,
  Settings, Shared, Steps, Talk, settled, talked,
};
use arena_sim::moves::{self, Id, Intents, Placing, Seeded, Start, Team, World};

use crate::hall::Do;

/// The seed of the chance of the world of each room.
const SEED: u32 = 1;

/// The steps of intents of a player that wait at most. Past them the server drops the oldest, so a
/// client never plays more than one step of intents at each step of the world.
const WAITING: usize = 4;

/// A room, whose world no other room shares.
pub(crate) struct Room {
  settings: Settings,
  /// The name of the map of the settings.
  map: &'static str,
  world: World<Seeded>,
  /// The players of the room, in the order in which they entered it: the first is its creator.
  players: Vec<Player>,
  /// What each step since the last state started.
  starts: Vec<Vec<Start>>,
}

/// A player of a room, who plays the fighter of his id, or watches as the spectator of his id.
struct Player {
  id: Id,
  name: String,
  queue: Queue,
}

/// The steps of intents of a player that wait, the oldest first, with their sequences.
#[derive(Default)]
struct Queue {
  /// The sequence of the last step of intents that the world applied.
  applied: u32,
  waiting: VecDeque<(u32, Intents)>,
}

impl Room {
  /// The room of `settings`, which [`settled`] checked, with no player. Its world plays the mode of
  /// the settings, places its packs as `placing` says when the settings ask for packs, and else no
  /// pack, and ends a round at the limits of the settings.
  ///
  /// [`settled`]: arena_protocol::settled
  #[expect(clippy::expect_used, reason = "settled checks that the game holds the map")]
  pub(crate) fn new(settings: Settings, placing: Placing) -> Self {
    let (map, world) = settings.map.map().expect("a map of the game");
    let mut world = World::new(world, Seeded::new(SEED));
    world.play(settings.mode);
    if settings.packs {
      world.place(placing);
    }
    world.end_rounds_at(settings.limits());
    Self { settings, map, world, players: Vec::new(), starts: Vec::new() }
  }

  pub(crate) fn name(&self) -> &str {
    &self.settings.name
  }

  /// The name of the room with its settings, as the server prints them.
  pub(crate) fn told(&self) -> String {
    let Settings { name, mode, limit, kills, score, packs, .. } = &self.settings;
    let (mode, map, packs) = (mode.name(), self.map, if *packs { "on" } else { "off" });
    format!(
      "{name} with the mode {mode}, the map {map}, {limit} players, {kills} kills, {score} points \
       and the packs {packs}"
    )
  }

  /// Says whether the room holds its limit of players.
  pub(crate) fn full(&self) -> bool {
    self.players.len() >= usize::from(self.settings.limit)
  }

  pub(crate) fn is_empty(&self) -> bool {
    self.players.is_empty()
  }

  /// Adds the player `id` under `name`, as a spectator of the world, whose intents ask the role of
  /// his fighter. No player of the world holds the id, since the hall checks it.
  pub(crate) fn enter(&mut self, id: Id, name: &str) {
    self.world.add(id);
    self.players.push(Player { id, name: name.to_owned(), queue: Queue::default() });
  }

  /// Takes the player `id` and his fighter out of the room. When he is its creator, the player who
  /// entered first after him becomes its creator.
  pub(crate) fn leave(&mut self, id: Id) {
    self.world.remove(id);
    self.players.retain(|player| player.id != id);
  }

  /// Takes the player `kicked` and his fighter out of the room, as a leave does, when the player
  /// `by` is its creator and `kicked` another of its players, and else gives why not and changes
  /// nothing.
  pub(crate) fn kick(&mut self, by: Id, kicked: Id) -> Result<(), Declined> {
    self.ruled(by)?;
    if kicked == by {
      Err(Declined::Creator)
    } else if !self.players.iter().any(|player| player.id == kicked) {
      Err(Declined::Absent)
    } else {
      self.leave(kicked);
      Ok(())
    }
  }

  /// Takes the setting of `change` in the settings, when the player `by` is the creator of the
  /// room and the setting keeps the rules of [`settled`], and else gives why not and changes
  /// nothing. The world makes a change of the map or of the mode as the change of `by`, and takes
  /// a new limit from its next kill on. Gives the new setting, as the server prints it.
  ///
  /// [`settled`]: arena_protocol::settled
  #[expect(clippy::expect_used, reason = "settled checks that the game holds the map")]
  pub(crate) fn change(&mut self, by: Id, change: Change) -> Result<String, Declined> {
    self.ruled(by)?;
    let mut changed = self.settings.clone();
    match change {
      Change::Map(id) => changed.map = id,
      Change::Mode(mode) => changed.mode = mode,
      Change::Kills(kills) => changed.kills = kills,
      Change::Score(score) => changed.score = score,
    }
    self.settings = settled(changed)?;
    Ok(match change {
      Change::Map(id) => {
        let (name, map) = id.map().expect("a map of the game");
        self.map = name;
        self.world.change(by, moves::Change::Map(map));
        format!("the map {name}")
      }
      Change::Mode(mode) => {
        self.world.change(by, moves::Change::Mode(mode));
        format!("the mode {}", mode.name())
      }
      Change::Kills(kills) => {
        self.world.end_rounds_at(self.settings.limits());
        format!("the limit of {kills} kills")
      }
      Change::Score(score) => {
        self.world.end_rounds_at(self.settings.limits());
        format!("the limit of {score} points")
      }
    })
  }

  /// Gives why not when the player `by` is not the creator of the room.
  fn ruled(&self, by: Id) -> Result<(), Declined> {
    if self.players.first().map(|creator| creator.id) == Some(by) {
      Ok(())
    } else {
      Err(Declined::NotCreator)
    }
  }

  /// Sends the line of `talk` of the player `by` to each player of its channel, with his name and
  /// the team of his fighter at this step, unless [`talked`] declines the line, or its channel is
  /// [`Channel::Team`] and his fighter holds no team, and else gives why not and sends nothing.
  ///
  /// [`talked`]: arena_protocol::talked
  #[expect(clippy::expect_used, reason = "the hall gives the line of a player to his room alone")]
  pub(crate) fn talk(&self, by: Id, talk: Talk, done: &mut Vec<Do>) -> Result<(), Declined> {
    talked(&talk.line)?;
    let team = self.team(by);
    let hears = match talk.channel {
      Channel::All => None,
      Channel::Team => Some(team.ok_or(Declined::NoTeam)?),
    };
    let speaker = self.players.iter().find(|player| player.id == by);
    let name = speaker.expect("a player of the room").name.clone();
    let bytes = Server::Heard(Heard { name, team, talk }).encode();
    let to = self.players.iter().filter(|player| hears.is_none() || self.team(player.id) == hears);
    done.extend(to.map(|player| Do::Send(player.id, bytes.clone())));
    Ok(())
  }

  /// The team of the fighter of the player `id` at this step, or none while he has no fighter or
  /// his fighter holds no team.
  fn team(&self, id: Id) -> Option<Team> {
    self.world.fighters().get(&id).and_then(|fighter| fighter.team)
  }

  /// Sends each player of the room its players, in the order in which they entered it.
  pub(crate) fn roster(&self, done: &mut Vec<Do>) {
    let members =
      self.players.iter().map(|player| Member { id: player.id, name: player.name.clone() });
    let bytes = Server::Roster(members.collect()).encode();
    done.extend(self.players.iter().map(|player| Do::Send(player.id, bytes.clone())));
  }

  /// Queues the steps of intents of the player `id`, who plays in the room.
  #[expect(
    clippy::expect_used,
    reason = "the hall gives the intents of a player to his room alone"
  )]
  pub(crate) fn take(&mut self, id: Id, steps: &Steps) {
    let player = self.players.iter_mut().find(|player| player.id == id);
    player.expect("a player of the room").queue.take(steps);
  }

  /// Plays `steps` steps of the world, and sends its state to each player of the room after each
  /// [`STATE_EVERY`] steps of the world.
  pub(crate) fn tick(&mut self, steps: u32, done: &mut Vec<Do>) {
    for _ in 0..steps {
      self.play();
      if self.world.state().step().is_multiple_of(u64::from(STATE_EVERY)) {
        self.send(done);
      }
    }
  }

  /// The room `id`, as the lobby lists it.
  #[expect(
    clippy::expect_used,
    reason = "the hall ends a room with its last player, and a room holds at most its limit"
  )]
  pub(crate) fn listed(&self, id: RoomId) -> protocol::Room {
    let creator = self.players.first().expect("a room holds a player");
    protocol::Room {
      id,
      settings: self.settings.clone(),
      creator: creator.name.clone(),
      players: u8::try_from(self.players.len()).expect("a room holds at most its limit"),
    }
  }

  /// Plays one step of the world, with the next step of intents of each player that has one.
  fn play(&mut self) {
    for player in &mut self.players {
      if let Some((sequence, intents)) = player.queue.waiting.pop_front() {
        player.queue.applied = sequence;
        self.world.intend(player.id, intents);
      }
    }
    self.starts.push(self.world.frame());
  }

  /// Encodes the shared part of the state once, and gives the state of each player.
  fn send(&mut self, done: &mut Vec<Do>) {
    let starts = mem::take(&mut self.starts);
    let names = self.players.iter().map(|player| (player.id, player.name.clone())).collect();
    let shared =
      Shared { map: self.settings.map, world: self.world.state().clone(), starts, names };
    let encoded = shared.encode();
    for player in &self.players {
      done.push(Do::Send(player.id, encoded.state(player.queue.applied)));
    }
  }
}

impl Queue {
  /// Takes each step of `steps` after the last that waits or that the world applied, and drops the
  /// oldest steps past [`WAITING`]. The oldest step that waits then takes the last team that the
  /// dropped steps asked, unless it asks one itself, since an ask of a team comes at one step
  /// alone.
  fn take(&mut self, steps: &Steps) {
    let last = self.waiting.back().map_or(self.applied, |&(sequence, _)| sequence);
    let fresh: Vec<(u32, Intents)> = (0..=steps.sequence)
      .rev()
      .zip(steps.intents.iter().rev().copied())
      .take_while(|&(sequence, _)| sequence > last)
      .collect();
    self.waiting.extend(fresh.into_iter().rev());
    let over = self.waiting.len().saturating_sub(WAITING);
    let dropped = self.waiting.drain(..over).rev().find_map(|(_, intents)| intents.team);
    if let Some((_, oldest)) = self.waiting.front_mut() {
      oldest.team = oldest.team.or(dropped);
    }
  }
}

#[cfg(test)]
mod tests;
