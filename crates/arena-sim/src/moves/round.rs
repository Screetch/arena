//! The rounds of a world: each fighter counts the kills, the deaths and the points that the log of
//! the fights and the hits of its shots give to him, each team counts its points, and the death
//! that leaves a team or a fighter last standing, or in a world with limits the kill that brings a
//! fighter to the limit of kills or a team to the limit of score, ends the round, as its mode says.
//! The end of a round starts a pause, and the next round starts at its end. A change of the map
//! ends the round with no winner, and a change of the mode ends none.

use super::modes::PAUSE;
use super::{Chance, Fighter, Id, Level, Line, Mode, Start, State, Team, TeamPoints, World};
use crate::clip::FPS;
use crate::map::Map;
use serde::{Deserialize, Serialize};

/// The tenths of a point that a fighter loses at each death.
const DEATH: i64 = 50;

/// The points that a kill in [`Mode::TeamDeathMatch`] gives to the team of its killer.
pub const PER_KILL: u32 = 10;

/// The tenths of a point that the killer of the last fighter to fall in
/// [`Mode::LastManStanding`] gets: 100 points.
const LAST_KILL: i64 = 1000;

/// The limits of a world that end a round at a kill, as [`World::end_rounds_at`] says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
  /// The kills of one fighter that end a round in [`Mode::DeathMatch`].
  pub kills: u32,
  /// The points of one team that end a round in [`Mode::TeamDeathMatch`].
  pub score: u32,
}

/// What the creator of the room of a world changes, as [`World::change`] says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
  /// The map of the world, which ends the round.
  Map(Map),
  /// The mode of the world, whose rules the round plays from then on, as [`World::play`] says.
  Mode(Mode),
}

impl<C: Chance> World<C> {
  /// Ends a round at the `limits`, from the next kill on. In [`Mode::DeathMatch`], the step where
  /// a kill brings a fighter to the limit of kills, or past it, ends it and logs [`Line::Won`]
  /// last, so after a lower limit the next kill of a fighter that holds more kills ends it. In
  /// [`Mode::TeamDeathMatch`], each kill gives [`PER_KILL`] points to the team of its killer, and
  /// the step where a kill brings a team to the limit of score, or past it, ends it and logs
  /// [`Line::TeamWon`] last. Each limit ends nothing in the other mode, and no other mode ends a
  /// round at a kill. Only a kill counts: a flight out of the top, a fall out of the world and a
  /// take of a pack of death count for nobody. A new limit ends no round, starts none, logs no line
  /// and sets nothing to 0: during a pause, it holds for the next round. A change of the mode or of
  /// the map keeps the limits.
  ///
  /// In [`Mode::TeamDeathMatchNoRespawn`] and [`Mode::LastManStanding`], whatever the limit, a
  /// fighter that dies stays down, then becomes a [`Spectator`] until the next round, as
  /// [`Mode::stays`] says, and the step of
  /// a death after which few enough fighters stand ends the round. In
  /// [`Mode::TeamDeathMatchNoRespawn`], when the red team has no fighter alive, the blue team wins
  /// the round and gets 1 point, else when the blue team has none, the red team does, so the blue
  /// team wins when both fall at once. In [`Mode::LastManStanding`], when at most one fighter
  /// stands, the killer of the fighter that fell at that step and entered the world first, if a
  /// shot killed it, gets [`LAST_KILL`] tenths of a point, and the fighter that stands wins the
  /// round, else that killer, else nobody, with [`Line::Ended`]. The line of the win comes last.
  /// [`Mode::CaptureTheFlag`] ends no round.
  ///
  /// The step that ends a round starts a pause of [`Mode::pause`] seconds of [`FPS`] steps, which
  /// counts that step, and [`State::seconds_left`] gives its seconds left. While it plays, each
  /// fighter takes its aim and no other intent: its keys and its button count as let go, and it
  /// takes no weapon and no role. A key or the button that its player holds through the pause acts
  /// again only once he lets it go and presses it again. A fighter that is down stays down, and a
  /// death still counts for its fighter, but for no mode: it ends no round and gives no point to a
  /// team.
  ///
  /// At the last step of the pause, each fighter rises as after a death, at a spawn of its team,
  /// else at one of the [`SPAWNS`], with its full life and with no death counted, the shots, the
  /// effects, the drops in flight and the takes of packs end, the flags stand at their spots with
  /// no carrier, as [`Flag`] says, and the packs place again at that
  /// step, as the first check of a new world does, so that the round starts at the next step with
  /// its packs, whatever the step of the end is among the syncs. The new round sets to 0 the kills
  /// and the deaths of each fighter and of each [`Spectator`] in [`Mode::DeathMatch`] and
  /// [`Mode::LastManStanding`], and the points of each team in [`Mode::TeamDeathMatch`]. Each
  /// fighter rises then in the role that its intents ask last, and one that asks the role 0 becomes
  /// a spectator in place of its rise, while the fighter of each spectator who asked a role, as one
  /// that stayed down in a mode with no respawn, rises in the role that he asked last, in the order
  /// of the ids among the fighters. It
  /// sets nothing else to 0: the points of each fighter go on in each mode. The stuck shots and
  /// the stains stay: they are marks of the map that no fighter owns, as a fighter that leaves
  /// leaves its stuck shots, so the next round plays on the map as the last one left it.
  ///
  /// [`Flag`]: super::Flag
  /// [`SPAWNS`]: super::SPAWNS
  /// [`Spectator`]: super::Spectator
  pub fn end_rounds_at(&mut self, limits: Limits) {
    self.state.limits = Some(limits);
  }

  /// Makes the `change` of the fighter `by`, also to the map or the mode that the world plays
  /// already: the next step logs [`Line::ChangedMap`] or [`Line::ChangedMode`] first. Each fighter
  /// stays where it stands, with its life, its kills, its deaths and its points, and the fighters
  /// split again in teams with the points of each team at 0, as [`World::play`] says.
  ///
  /// A change of the map ends the round with no winner, also during a pause: the new map takes
  /// the place of the old one with no mark, since the stuck shots and the stains of the old map
  /// end, and a pause of [`PAUSE`] seconds starts, in each mode, which counts the next step.
  /// The pause plays and ends as after a win, as [`World::end_rounds_at`] says: the next round
  /// starts at its last step, with what the mode sets to 0.
  ///
  /// A change of the mode ends no round, and a pause that plays goes on. A fighter takes the rule
  /// of a rise of the new mode, as [`Mode::stays`] says, and the spawns of its new team at its next
  /// rise.
  pub fn change(&mut self, by: Id, change: Change) {
    let line = match change {
      Change::Map(map) => {
        self.map = map;
        self.unmark();
        self.play(self.state.mode);
        self.state.pause = PAUSE * FPS;
        Line::ChangedMap(by)
      }
      Change::Mode(mode) => {
        self.play(mode);
        Line::ChangedMode(by)
      }
    };
    self.started.push(Start::Line(line));
  }

  /// Counts each line of the step: a death, and [`DEATH`] tenths of a point less, for the fighter
  /// whose life it put at 0, whose streak goes back to 0, and a kill and 1 more of its streak for
  /// its killer, with the level of that kill, if any, right after its line, as [`Level`] says.
  /// While a round plays, also gives [`PER_KILL`] points to the team of the killer in
  /// [`Mode::TeamDeathMatch`], and ends the round at the first kill that wins it, else at the
  /// death that leaves too few fighters standing. Then counts a step of the pause, whose last step
  /// starts the next round, as [`World::end_rounds_at`] says.
  #[expect(clippy::expect_used, reason = "a fighter stands in the world at the step of its lines")]
  pub(super) fn score(&mut self) {
    let State { fighters, limits, mode, team_points, pause, blooded, .. } = &mut self.state;
    let (playing, mut won, mut first) = (*pause == 0, None, None);
    for start in std::mem::take(&mut self.started) {
      self.started.push(start);
      let Start::Line(line) = &start else { continue };
      if let Some(fallen) = line.fallen() {
        let fighter = fighters.get_mut(&fallen).expect("a fighter stands at the step of its death");
        fighter.streak = 0;
        fighter.deaths += 1;
        fighter.points -= DEATH;
        if first.is_none_or(|(entry, _)| fighter.entry < entry) {
          first = Some((fighter.entry, *line));
        }
      }
      let Line::Killed { by, .. } = line else { continue };
      let killer = fighters.get_mut(by).expect("a fighter that leaves takes its shots in flight");
      killer.kills += 1;
      killer.streak += 1;
      let level = if *blooded { Level::of(killer.streak) } else { Some(Level::First) };
      *blooded = true;
      if let Some(level) = level {
        self.started.push(Start::Streak { by: *by, level });
      }
      if !playing || won.is_some() {
        continue;
      }
      won = match (*mode, killer.team) {
        (Mode::DeathMatch, _) => {
          let wins = limits.is_some_and(|limits| killer.kills >= limits.kills);
          wins.then_some(Line::Won(*by))
        }
        (Mode::TeamDeathMatch, Some(team)) => {
          let points = team_points.of(team);
          *points += PER_KILL;
          let wins = limits.is_some_and(|limits| *points >= limits.score);
          wins.then_some(Line::TeamWon(team))
        }
        _ => None,
      };
    }
    let standing = first.filter(|_| playing);
    if let Some(line) = won.or_else(|| standing.and_then(|(_, line)| self.state.standing(line))) {
      self.started.push(Start::Line(line));
      self.state.pause = self.state.mode.pause() * FPS;
    }
    if self.state.pause != 0 {
      self.state.pause -= 1;
      if self.state.pause == 0 {
        self.restart();
      }
    }
  }

  /// Starts the next round, with what the mode of the world sets to 0, as
  /// [`World::end_rounds_at`] says, and ends the pause.
  pub(super) fn restart(&mut self) {
    self.started.push(Start::Round);
    self.retire(|one| one.intents.role == 0, false);
    for id in self.asked() {
      let fighter = self.entering(id);
      self.state.fighters.insert(id, fighter);
    }
    let State {
      fighters,
      spectators,
      chance,
      shots,
      bursts,
      packs,
      mode,
      team_points,
      pause,
      blooded,
      ..
    } = &mut self.state;
    let tallies = matches!(mode, Mode::DeathMatch | Mode::LastManStanding);
    for fighter in fighters.values_mut() {
      fighter.renew(tallies, &mut *chance);
    }
    for spectator in spectators.values_mut() {
      spectator.benched = None;
      if tallies {
        (spectator.kills, spectator.deaths) = (0, 0);
      }
    }
    if *mode == Mode::TeamDeathMatch {
      *team_points = TeamPoints::default();
    }
    (*pause, *blooded) = (0, false);
    shots.clear();
    bursts.clear();
    packs.again(&self.map, chance);
    self.plant();
    self.calm();
  }

  /// Ends the effects, the drops in flight and the takes of packs that play at the start of a new
  /// round.
  pub(super) fn calm(&mut self) {
    self.effects.clear();
    self.drops.live.clear();
    self.takes.clear();
  }

  /// Ends the stuck shots and the stains, the marks of a map that a change of the map leaves.
  pub(super) fn unmark(&mut self) {
    self.state.stuck.clear();
    self.drops.stamps.clear();
  }
}

impl<C> State<C> {
  /// The line that ends the round in a mode with no respawn after the deaths of a step, if few
  /// enough fighters stand, as [`World::end_rounds_at`] says, with `first` the line of the death of
  /// the fighter that entered the world first among those that fell at that step.
  #[expect(clippy::expect_used, reason = "a fighter that leaves takes its shots in flight")]
  fn standing(&mut self, first: Line) -> Option<Line> {
    let Self { fighters, mode, team_points, .. } = self;
    let alive = |team| fighters.values().any(|one| one.life != 0 && one.team == Some(team));
    match mode {
      Mode::TeamDeathMatchNoRespawn => {
        let team = if !alive(Team::Red) {
          Team::Blue
        } else if !alive(Team::Blue) {
          Team::Red
        } else {
          return None;
        };
        *team_points.of(team) += 1;
        Some(Line::TeamWon(team))
      }
      Mode::LastManStanding => {
        let mut standing = fighters.iter().filter(|(_, one)| one.life != 0).map(|(&id, _)| id);
        let (last, more) = (standing.next(), standing.next());
        if more.is_some() {
          return None;
        }
        let killer = if let Line::Killed { by, .. } = first { Some(by) } else { None };
        if let Some(by) = killer {
          fighters.get_mut(&by).expect("a fighter that leaves takes its shots in flight").points +=
            LAST_KILL;
        }
        Some(last.or(killer).map_or(Line::Ended, Line::Won))
      }
      Mode::DeathMatch | Mode::TeamDeathMatch | Mode::CaptureTheFlag => None,
    }
  }
}

impl Fighter {
  /// Comes back as a new fighter of its role and of its team that rises, in the team that its
  /// player asked last as [`Fighter::rise`] says, with no streak, with its points, and with
  /// its kills and its deaths unless `tallies` sets them to 0. It keeps its intents and the keys
  /// and the button that the pause let go, so a key that it holds plays nothing again, and it takes
  /// the weapon that it asks only once it asks another, as after a death.
  fn renew(&mut self, tallies: bool, chance: &mut impl Chance) {
    let (intents, held, numb) = (self.intents, self.held, self.numb);
    let (team, asked, entry, points) = (self.team, self.asked, self.entry, self.points);
    let (kills, deaths) = if tallies { (0, 0) } else { (self.kills, self.deaths) };
    let dropped = Some(intents.slot);
    *self = Self {
      kills,
      deaths,
      points,
      team,
      intents,
      held,
      numb,
      dropped,
      asked,
      entry,
      ..Self::new(self.role)
    };
    self.rise(chance);
  }
}

#[cfg(test)]
mod tests;
