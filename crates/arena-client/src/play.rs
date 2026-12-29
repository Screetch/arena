//! The play of a fighter on the server: the keys, the pointer and the wheel of the window give its
//! intents, each frame plays the steps that the time owes, the camera follows the fighter, and each
//! frame measures the characters of the world that the server shows, and of the interface of the
//! player over it.

use arena_protocol::{Change, Declined};
use arena_sim::clip::{Clip, FPS};
use arena_sim::map::{FIRST, Map, Scenery};
use arena_sim::moves::{Id, Intents, Key as Move, Team};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

use crate::chat::{Chat, Keyed};
use crate::feed::Feed;
use crate::halo::Halo;
use crate::hit;
use crate::hud::{self, Pointer, health};
use crate::living::{Living, Piece};
use crate::lobby::{Asked, Hall};
use crate::menu::{Quality, Roster};
use crate::notes::Notes;
use crate::online::{Scene, Session, Transport};
use crate::sample::mul;
use crate::scores::{self, Scores};
use crate::sprites::{Drawn, Frame, Sprite, effect, figure, flag, pack};
use crate::streak;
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
  /// Its opacity, from 0 to 1: the opacity of its fighter.
  pub opacity: f64,
}

/// The screen of a player whose fighter is down, over the whole view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Down {
  /// The name of the fighter that killed his fighter, as it was at the death, or none when his
  /// fighter killed itself or left the world.
  pub killer: Option<String>,
}

/// The counter of the hits of the shots of the fighter of the player, which shows "HIT!" over that
/// fighter.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
  /// Its clip, at its frame.
  pub clip: Clip,
  /// The matrix from the units of its stage to the pixels of the window.
  pub matrix: [f64; 6],
}

/// What a frame of the play shows over the map, each part over the one before it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
  /// The characters of the world and of the bar of the life of the player, in the order that they
  /// cover each other, each fighter and the bar at the opacity of its fighter, and under the
  /// figure of each fighter of a team the halo of its team, also at the opacity of its fighter.
  /// On Dusk Valley, the scenery that lives on the map lies over the stuck shots and under the
  /// stains.
  pub sprites: Vec<Sprite>,
  /// The name of each fighter that the server named.
  pub names: Vec<Named>,
  /// The opacity of the red veil over the whole view, from 0 to 1, which a hit that wounds the
  /// fighter of the player shows. It covers the names and lies under the log.
  pub veil: f64,
  /// The screen of the death of the fighter of the player, over the veil and under the log.
  pub down: Option<Down>,
  /// The counter of the hits of the shots of the fighter of the player, while it shows: over the
  /// screen of a death and under the log.
  pub hit: Option<Hit>,
  /// The characters of the image of the level of the last kill of the fighter of the player, while
  /// it shows: over the counter of the hits and under the log.
  pub streak: Option<Drawn>,
  /// The log of the fights and the message of the last kill of the player.
  pub feed: Feed,
  /// The chat of the room, over the log of the fights and under the scores.
  pub chat: Chat,
  /// The scores of the room, from the first state that the client got in it: the button, and the
  /// board while the pointer of the window stands over the button, while the player holds Tab, and
  /// during the pause at the end of a round, else the line of the score. They lie over the log and
  /// under the notes.
  pub scores: Option<Scores>,
  /// The notes of the flags and of the end of a round, over the scores and under the pointer of
  /// the game.
  pub notes: Notes,
  /// The pointer of the game, while the pointer of the window stands over the play.
  pub pointer: Option<Drawn>,
  /// The quality of the graphics of the frame, at which the screen draws the counter of the hits.
  pub quality: Quality,
  /// The time of the window in seconds, at which the clouds behind Dusk Valley drift.
  pub time: f64,
}

/// What the player was at a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Was {
  /// He had no state of a room yet.
  Away,
  /// He played a fighter, down or not. A fighter drops each weapon that it asks while it is down,
  /// so the player asks the weapon that it holds once it rises, and a key then takes its weapon
  /// again. Only a weapon that a fighter takes while it stands shows the wheel, so a key pressed
  /// while it was down shows none at its rise.
  Fighting { down: bool },
  /// He was a spectator, whose camera starts at the top left corner of the world.
  Watching,
}

/// A player on the server, its intents, and the view that follows the camera on its fighter.
pub struct Play<T> {
  session: Session<T>,
  intents: Intents,
  view: View,
  /// The last pixel of the window under its pointer.
  pixel: [f64; 2],
  /// Says whether the pointer of the window stands over the play.
  over: bool,
  pointer: Pointer,
  camera: [f64; 2],
  owed: f64,
  last: Option<f64>,
  /// What the player was at the last step.
  was: Was,
  /// The steps that the last frame played.
  stepped: u32,
  /// Says whether the player holds Tab, which opens the board of the scores.
  tab: bool,
  /// The scenery that lives on Dusk Valley, from the first step of the player on that map.
  living: Option<Living>,
  /// The chat of the room of the player, which is empty while he is in no room.
  chat: Chat,
}

impl<T: Transport> Play<T> {
  /// A player who asks no role, on a window of `size` pixels, which connects to the server through
  /// `transport` when he joins.
  pub fn new(size: [u32; 2], transport: T) -> Self {
    let intents =
      Intents { keys: [false; 5], aim: [0.0; 2], button: false, slot: 1, role: 0, team: None };
    Self {
      session: Session::new(transport),
      intents,
      view: View::new(&FIRST, size),
      pixel: [0.0; 2],
      over: false,
      pointer: Pointer::new(),
      camera: [0.0, 700.0],
      owed: 0.0,
      last: None,
      was: Was::Away,
      stepped: 0,
      tab: false,
      living: None,
      chat: Chat::default(),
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

  /// Connects to the server, with a hello that asks `name`. The player enters the lobby, and a
  /// room at once when `quick`.
  pub fn join(&mut self, name: &str, quick: bool) {
    self.session.join(name, quick);
  }

  /// What the server said of the lobby, while the player is there.
  pub fn lobby(&self) -> Option<&Hall> {
    self.session.lobby()
  }

  /// Sends what the player asks in the lobby.
  pub fn ask(&mut self, asked: Asked) {
    self.session.ask(asked);
  }

  /// Takes why the server refused the last create of the player, or the last kick or change of
  /// his room, once it did.
  pub fn refusal(&mut self) -> Option<Declined> {
    self.session.refusal()
  }

  /// Asks the server to kick the player `kicked` out of the room of the player, while he is in it.
  pub fn kick(&mut self, kicked: Id) {
    self.session.kick(kicked);
  }

  /// Asks the server to change the map, the mode or a limit of the room of the player, while he is
  /// in it.
  pub fn change(&mut self, change: Change) {
    self.session.change(change);
  }

  /// Says whether the player is in a room.
  pub fn playing(&self) -> bool {
    self.session.playing()
  }

  /// Says whether the player is a spectator: in a room with no fighter.
  pub fn watching(&self) -> bool {
    self.session.watching()
  }

  /// Says once whether the player entered a room since the last call. He enters it as a
  /// spectator, and asks no role and no team, so the view starts at the top left corner of the
  /// world.
  pub fn entered(&mut self) -> bool {
    let entered = self.session.entered();
    if entered {
      (self.intents.role, self.intents.team) = (0, None);
    }
    entered
  }

  /// Asks to take the player in a room back to the lobby.
  pub fn back(&mut self) {
    self.session.back();
  }

  /// The players of the room of the player, its creator first, with the player, the role that he
  /// asked last, the mode, the limits and the map of the room, and in a mode of teams the team of
  /// the next
  /// rise of his fighter: the team that the next step asks, else the one of the world that the
  /// client predicts, while he is in a room.
  pub fn roster(&self) -> Option<Roster<'_>> {
    let role = self.intents.role;
    let rising = self.intents.team.or_else(|| self.session.rising());
    let seat = self.session.roster().zip(self.session.mode()).zip(self.session.limits());
    seat.map(|(((me, players), mode), limits)| Roster {
      me,
      players,
      role,
      team: rising.filter(|_| mode.teams()),
      mode,
      limits,
      map: self.map(),
    })
  }

  /// Says whether a connection to the server is open: it connects, or the player plays.
  pub fn open(&self) -> bool {
    self.session.open()
  }

  /// Why the connection ended, once.
  pub fn ended(&mut self) -> Option<String> {
    self.session.ended()
  }

  /// The name of each fighter that the server named, above its figure.
  fn names(&self) -> Vec<Named> {
    let Some(scene) = self.session.scene() else { return Vec::new() };
    let matrix = self.view.matrix();
    let named =
      scene.fighters.iter().filter_map(|(id, fighter)| Some((scene.names.get(id)?, fighter)));
    named
      .map(|(name, fighter)| {
        let [x, y] = [fighter.x + NAME[0], fighter.y + NAME[1]];
        let at = [matrix[0] * x + matrix[4], matrix[3] * y + matrix[5]];
        let (size, opacity) = (NAME_SIZE * self.view.scale(), fighter.opacity());
        Named { name: name.clone(), at, size, opacity }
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

  /// Holds or lets go a key that the window gives at `place` on the keyboard as `key`. The keys of
  /// a move and of a weapon count by their place, so that each layout has them where a QWERTY
  /// keyboard has them: the places of W, A, S and D move, as the arrows do, 0 of the numpad plays
  /// the special of the role, as Space and Shift do, and 1, 2 and 3 of the row or of the numpad
  /// take a weapon, and + and - zoom, by their character. The fighter heeds each at its next step.
  /// A role comes only from the menu, so C does nothing. Tab opens the board of the scores while
  /// the player holds it. Says whether the key is one of these.
  pub fn key(&mut self, place: PhysicalKey, key: &Key, pressed: bool) -> bool {
    let moved = match place {
      PhysicalKey::Code(KeyCode::KeyW) => Move::Up,
      PhysicalKey::Code(KeyCode::KeyS) => Move::Down,
      PhysicalKey::Code(KeyCode::KeyA) => Move::Left,
      PhysicalKey::Code(KeyCode::KeyD) => Move::Right,
      PhysicalKey::Code(KeyCode::Numpad0) => Move::Special,
      PhysicalKey::Code(KeyCode::Digit1 | KeyCode::Numpad1) => return self.take(1, pressed),
      PhysicalKey::Code(KeyCode::Digit2 | KeyCode::Numpad2) => return self.take(2, pressed),
      PhysicalKey::Code(KeyCode::Digit3 | KeyCode::Numpad3) => return self.take(3, pressed),
      _ => return self.meant(key, pressed),
    };
    self.intents.keys[moved as usize] = pressed;
    true
  }

  fn take(&mut self, slot: u8, pressed: bool) -> bool {
    if pressed {
      self.intents.slot = slot;
    }
    true
  }

  fn meant(&mut self, key: &Key, pressed: bool) -> bool {
    let moved = match key {
      Key::Named(NamedKey::ArrowUp) => Move::Up,
      Key::Named(NamedKey::ArrowDown) => Move::Down,
      Key::Named(NamedKey::ArrowLeft) => Move::Left,
      Key::Named(NamedKey::ArrowRight) => Move::Right,
      Key::Named(NamedKey::Space | NamedKey::Shift) => Move::Special,
      Key::Named(NamedKey::Tab) => {
        self.tab = pressed;
        return true;
      }
      _ => return pressed && self.view.key(key),
    };
    self.intents.keys[moved as usize] = pressed;
    true
  }

  /// Gives `key`, held with `held`, to the chat of the room, and says whether the chat took it, as
  /// [`Chat::key`] says. Enter that opens the field lets go each key and the button, and sends
  /// these intents at once, as [`Play::away`] does, and the line that Enter sends goes to the
  /// server.
  pub fn talk(&mut self, key: &Key, held: ModifiersState) -> bool {
    match self.chat.key(key, held) {
      Keyed::Passed => false,
      Keyed::Opened => {
        self.away();
        true
      }
      Keyed::Taken => true,
      Keyed::Said(talk) => {
        self.session.talk(talk);
        true
      }
    }
  }

  /// Asks `role` for the next rise of the fighter of the player, after its death or at the start
  /// of the next round: from 1 to 3, the fighter rises in that role with its first weapon, and 0,
  /// the spectator, makes the player a spectator in place of that rise. Until then, the fighter
  /// keeps its role and its weapon. A spectator who asks a role from 1 to 3 enters with it as
  /// [`arena_sim::moves::Spectator`] says, and one who asks 0 stays a spectator.
  pub fn choose(&mut self, role: u8) {
    self.intents.role = role;
  }

  /// Asks `team` for the next rise of the fighter of the player, after its death or at the start
  /// of the next round, in a mode of teams, as [`arena_sim::moves::World::intend`] says. The
  /// intents of the next step alone carry the ask, since the split of the fighters in teams takes
  /// each ask away, and the world that the client predicts keeps it from that step.
  pub fn choose_team(&mut self, team: Team) {
    self.intents.team = Some(team);
  }

  /// Moves the pointer to the pixel `at` of the window: at each step, the fighter aims at the point
  /// of the map under it, and the pointer of the game shows there.
  pub fn point(&mut self, at: [f64; 2]) {
    self.pixel = at;
    self.over = true;
  }

  /// Hides the pointer of the game, since the pointer of the window left it.
  pub fn leave_window(&mut self) {
    self.over = false;
  }

  /// Holds or lets go the button of the shots. The pointer of the game shows its first frame at
  /// once when the button that the fighter held is let go. While the field of the chat is open, a
  /// press fires no shot.
  pub fn button(&mut self, pressed: bool) {
    if pressed && self.chat.open() {
      return;
    }
    if !pressed && self.session.me().is_some_and(|fighter| fighter.pressed) {
      self.pointer.release();
    }
    self.intents.button = pressed;
  }

  /// Lets go each key, Tab too, and the button, as when the window loses the focus or stops to
  /// show, and plays a step at once to send these intents, since a window that does not show may
  /// draw no frame. That step is one that the time owes, so the next frame plays one step less. The
  /// pointer keeps its place.
  pub fn away(&mut self) {
    self.intents.keys = [false; 5];
    self.tab = false;
    self.button(false);
    self.owed -= 1.0;
    self.step();
  }

  /// Takes the next weapon of the role for a turn of the wheel down, and the last one for a turn
  /// up. A spectator has no weapon, so the wheel does nothing for him.
  pub fn wheel(&mut self, down: bool) {
    if self.watching() {
      return;
    }
    let slot = self.intents.slot;
    self.intents.slot = if down { slot % 3 + 1 } else { (slot + 1) % 3 + 1 };
  }

  /// Hears what the server sent, plays the steps that the time owes at `now` seconds since the last
  /// frame, at most 5, and gives what the frame shows: the characters of the packs, of the
  /// fighters, of their shots, of their effects, of the flags at their spots, of the drops and of
  /// the bar of the life of the player, in the order that they cover each other, the names of the
  /// fighters, the veil of the hits that wound the fighter, the screen of its death, the counter of
  /// the hits of its shots, the log of the fights, the scores of the room or the line of the score,
  /// the notes, and the pointer of the game, each at `quality`. With no server, it gives the
  /// pointer alone.
  pub fn frame(&mut self, now: f64, quality: Quality) -> Shown {
    self.session.hear();
    if self.playing() {
      self.chat.hear(self.session.talked());
      self.chat.hold(self.session.team());
    } else {
      self.chat = Chat::default();
    }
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
    self.stepped = steps;
    self.last = Some(now);
    self.view.show(self.map());
    self.view.follow(self.camera);
    let frame = Frame { screen: self.view.size().map(f64::from), time: now % 1000.0, quality };
    let pointer = if self.over && !self.watching() {
      self.pointer.drawn(self.pixel, hud::scale(self.view.size()), frame)
    } else {
      None
    };
    let (sprites, names) = (self.sprites(frame, now), self.names());
    let scene = self.session.scene();
    let veil = scene.as_ref().map_or(0.0, |scene| scene.veil);
    let death = scene.as_ref().and_then(|scene| scene.death);
    let down =
      death.map(|death| Down { killer: death.killer.as_ref().map(|(_, name)| name.clone()) });
    let hit = scene.as_ref().and_then(|scene| self.hit(scene));
    let stage = streak::stage(self.view.size());
    let streak = scene.as_ref().and_then(|scene| streak::characters(scene.image?, stage, frame));
    let feed = scene.as_ref().map(|scene| scene.feed.clone()).unwrap_or_default();
    let notes = scene.map(|scene| scene.notes.clone()).unwrap_or_default();
    let open = self.tab || self.over && scores::over(self.pixel, self.view.size());
    let scores = self.session.board().zip(self.session.tally()).map(|(board, tally)| {
      if open || board.pause > 0 { Scores::Open(board) } else { Scores::Shut(tally) }
    });
    let chat = self.chat.clone();
    Shown {
      sprites,
      names,
      veil,
      down,
      hit,
      streak,
      feed,
      chat,
      scores,
      notes,
      pointer,
      quality,
      time: now,
    }
  }

  /// The steps of the world that the last frame played.
  pub fn stepped(&self) -> u32 {
    self.stepped
  }

  /// The counter of the hits of the shots of the fighter of the player in `scene`, while it shows,
  /// on its stage about the feet of the fighter that the view follows: the fighter of the player,
  /// or its killer while it is down and its killer plays.
  fn hit(&self, scene: &Scene<'_>) -> Option<Hit> {
    let mine = scene.fighters.get(&scene.me).map(|mine| [mine.x, mine.y]);
    let feet = self.watched().or(mine);
    scene.hit.zip(feet).map(|(clip, feet)| {
      let [x, y] = hit::corner(feet, self.level());
      Hit { clip: clip.clone(), matrix: mul(self.view.matrix(), [1.0, 0.0, 0.0, 1.0, x, y]) }
    })
  }

  /// Plays one step: the intents and the camera, as [`Play::steer`] says, then the scenery that
  /// lives on the map, as [`Play::grow`] says, and the blink of the caret of the chat.
  fn step(&mut self) {
    self.steer();
    self.grow();
    self.chat.step();
  }

  /// Moves the scenery that lives on the map of the room for one step, with the fighters that the
  /// client shows, under the camera. Dusk Valley alone has such a scenery, which the client places
  /// at its first step on that map, and which waits while another map plays.
  fn grow(&mut self) {
    let map = self.map();
    if map.scenery != Scenery::Dusk {
      return;
    }
    let [width, height] = self.view.shown();
    let view = [self.camera[0], self.camera[1], width, height];
    let movers: Vec<(Id, [f64; 2])> = self.session.scene().map_or_else(Vec::new, |scene| {
      scene.fighters.iter().map(|(&id, fighter)| (id, [fighter.x, fighter.y])).collect()
    });
    let living = match self.living.take() {
      Some(living) if *living.map() == map => living,
      _ => Living::new(&map),
    };
    self.living.insert(living).step(view, movers);
  }

  /// Plays the intents of one step, in which the fighter aims at the point of the map under the
  /// pointer, the
  /// pointer of the game plays the step of the fighter, and the camera moves a quarter of the way
  /// to the fighter, or to its killer while it is down and its killer plays. A spectator has no
  /// fighter to follow: the keys of a move move his camera by [`WATCH`] units at each step, in the
  /// bounds that [`watched`] gives, and his camera starts at the top left corner of the world. His
  /// intents aim at no point, since his view is the client's alone.
  fn steer(&mut self) {
    let scale = self.view.scale();
    self.intents.aim = if self.session.watching() {
      [0.0; 2]
    } else {
      [0, 1].map(|axis| self.camera[axis] + self.pixel[axis] / scale)
    };
    let energy = self.session.me().map(|fighter| fighter.energy);
    self.session.step(self.intents);
    self.intents.team = None;
    if self.session.watching() {
      if self.was != Was::Watching {
        self.camera = [0.0; 2];
      }
      self.was = Was::Watching;
      return self.look();
    }
    let Some(fighter) = self.session.me() else {
      self.was = Was::Away;
      return;
    };
    let asked = if self.was == (Was::Fighting { down: false }) { self.intents.slot } else { 0 };
    self.pointer.choose(fighter.slot, fighter.role, asked);
    if self.was == (Was::Fighting { down: true }) && !fighter.downed() {
      self.intents.slot = fighter.slot;
    }
    self.was = Was::Fighting { down: fighter.downed() };
    let [x, y] = self.watched().unwrap_or([fighter.x, fighter.y]);
    let charging = fighter.pressed && fighter.charge > 0;
    let charge = charging.then(|| u16::try_from(fighter.charge).unwrap_or(u16::MAX));
    self.pointer.step(charge, energy.unwrap_or(fighter.energy));
    let ([width, height], [wide, high]) = (self.view.shown(), self.level());
    let target = framed(x - width / 2.0, width, wide);
    self.camera[0] += (target - self.camera[0]) * 0.25;
    let target = framed(y - height * 0.6, height, high);
    self.camera[1] += (target - self.camera[1]) * 0.25;
  }

  /// Moves the camera of a spectator by [`WATCH`] units for each key of a move that he holds, in
  /// the bounds of [`watched`].
  fn look(&mut self) {
    let keys = self.intents.keys;
    let held = |key: Move| if keys[key as usize] { WATCH } else { 0.0 };
    let moved = [held(Move::Right) - held(Move::Left), held(Move::Down) - held(Move::Up)];
    let (shown, level) = (self.view.shown(), self.level());
    self.camera =
      [0, 1].map(|axis| watched(self.camera[axis] + moved[axis], shown[axis], level[axis], axis));
  }

  /// The width and the height in units of the map of the room of the player, which bounds the
  /// camera, or of the first map while he is in no room.
  fn level(&self) -> [f64; 2] {
    let map = self.map();
    [map.width, map.height].map(f64::from)
  }

  /// The map of the room of the player, which the view shows, or the first map while he is in no
  /// room.
  fn map(&self) -> Map {
    self.session.map().unwrap_or(FIRST)
  }

  /// The feet of the killer of the fighter of the player, while the fighter is down and its killer
  /// plays.
  fn watched(&self) -> Option<[f64; 2]> {
    self.session.scene().and_then(|scene| {
      let (killer, _) = scene.death?.killer.as_ref()?;
      scene.fighters.get(killer).map(|fighter| [fighter.x, fighter.y])
    })
  }

  /// The scenery that lives on the map, `living`, under the camera at `time` seconds and at the
  /// quality of `frame`, with the figure of each fighter of `scene` that a pond reflects.
  fn grown(&self, living: &Living, scene: &Scene<'_>, frame: Frame, time: f64) -> Sprite {
    let [left, top] = self.camera;
    let [width, height] = self.view.shown();
    let fighters: Vec<_> = scene.fighters.values().collect();
    let people: Vec<([f64; 2], f64)> =
      fighters.iter().map(|fighter| ([fighter.x, fighter.y], fighter.opacity())).collect();
    let rect = [left, top, width, height];
    let pieces = living.marks(rect, self.view.scale(), time, frame.quality.detail(), &people);
    let matrix = self.view.matrix();
    let figures = (fighters.iter().enumerate())
      .map(|(at, fighter)| {
        let shown =
          pieces.iter().any(|piece| matches!(piece, Piece::Reflection(one) if one.person == at));
        let feet = mul(matrix, [1.0, 0.0, 0.0, 1.0, fighter.x + FEET[0], fighter.y + FEET[1]]);
        shown.then(|| figure(fighter.figure(), feet, frame)).flatten()
      })
      .collect();
    Sprite::Living { pieces, figures }
  }

  /// The sprites of the scene at `frame`, whose scenery that lives on the map moves with the wind
  /// at `time` seconds.
  fn sprites(&self, frame: Frame, time: f64) -> Vec<Sprite> {
    let Some(scene) = self.session.scene() else { return Vec::new() };
    let matrix = self.view.matrix();
    let [left, top] = self.camera;
    let [width, height] = self.view.shown();
    let near = |x: f64, y: f64| {
      x > left - MARGIN
        && x < left + width + MARGIN
        && y > top - MARGIN
        && y < top + height + MARGIN
    };
    let mut drawn = Vec::new();
    for shot in scene.stuck.iter().filter(|shot| near(shot.clip.x, shot.clip.y)) {
      drawn.extend(effect(shot.effect(), &shot.clip, matrix, frame));
    }
    let mut sprites: Vec<Sprite> = drawn.drain(..).map(Sprite::Cells).collect();
    let living = self.living.as_ref().filter(|living| *living.map() == self.map());
    sprites.extend(living.map(|living| self.grown(living, &scene, frame, time)));
    let stamps = scene.drops.stamps().iter();
    for stamp in stamps.filter(|stamp| near(stamp.clip.x, stamp.clip.y)) {
      drawn.extend(effect(stamp.effect, &stamp.clip, matrix, frame));
    }
    for one in scene.packs.iter().filter(|one| near(one.x.into(), one.y.into())) {
      drawn.extend(pack(one.kind, &one.clip(), matrix, frame));
    }
    for taking in scene.takes.iter().filter(|taking| near(taking.clip.x, taking.clip.y)) {
      drawn.extend(pack(taking.pack.kind, &taking.clip, matrix, frame));
    }
    sprites.extend(drawn.drain(..).map(Sprite::Cells));
    for fighter in scene.fighters.values() {
      let opacity = fighter.opacity();
      let halo = Halo::of(fighter.team, [fighter.x, fighter.y], opacity, matrix);
      sprites.extend(halo.map(Sprite::Halo));
      let feet = mul(matrix, [1.0, 0.0, 0.0, 1.0, fighter.x + FEET[0], fighter.y + FEET[1]]);
      let shown = figure(fighter.figure(), feet, frame);
      sprites.extend(shown.map(|shown| Sprite::Cells(shown.faded(opacity))));
    }
    for shot in &scene.shots {
      drawn.extend(effect(shot.effect(), &shot.clip, matrix, frame));
    }
    for spawn in &scene.effects {
      drawn.extend(effect(spawn.effect, &spawn.clip, matrix, frame));
    }
    for planted in scene.flags.iter().filter(|planted| near(planted.x.into(), planted.y.into())) {
      drawn.extend(flag(&planted.clip(), matrix, frame));
    }
    let live = scene.drops.live().iter();
    for drop in live.filter(|drop| near(drop.clip.x, drop.clip.y)) {
      drawn.extend(effect(drop.effect, &drop.clip, matrix, frame));
    }
    let mine = scene.fighters.get(&scene.me);
    let bar = mine.and_then(|mine| {
      let bar = health(mine.life, mine.most(), [mine.x, mine.y], matrix, frame);
      bar.map(|bar| bar.faded(mine.opacity()))
    });
    drawn.extend(bar);
    sprites.extend(drawn.into_iter().map(Sprite::Cells));
    sprites
  }
}

/// The units that the camera of a spectator moves at each step for a key of a move.
const WATCH: f64 = 20.0;

/// The most units of the view of a spectator over the top of the world.
const OVER: f64 = 150.0;

/// The start of a side of the camera of a spectator of `size` units at `value`, on the `axis` of
/// the map of `level` units, 0 for x and 1 for y: in the map in x and at its bottom, and at most
/// [`OVER`] units over its top, or centred on the map when the map is shorter.
fn watched(value: f64, size: f64, level: f64, axis: usize) -> f64 {
  let least = if axis == 1 { -OVER } else { 0.0 };
  if size >= level { (level - size) / 2.0 } else { value.min(level - size).max(least) }
}

/// The start of a side of the camera of `size` units that shows `value` on a side of the map of
/// `level` units: in the map, or centred on it when the map is shorter.
fn framed(value: f64, size: f64, level: f64) -> f64 {
  if size >= level { (level - size) / 2.0 } else { value.min(level - size).max(0.0) }
}

#[cfg(test)]
mod tests;
