//! What the window shows: the sign-in screen until the player signs in under a name that he took,
//! then the lobby, or the screen that creates a room, which the lobby opens, and the play while he
//! is in a room, and the sign-in screen again, with the reason, when the connection ends.

use std::mem;

use arena_protocol::Change;
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

use crate::creation::Creation;
use crate::lobby::{Asked, Cursor, Hall, Lobby};
use crate::login::{Fault, Login, Sent, placed};
use crate::menu::{Menu, Options, Picked, Roster};
use crate::notes::Notes;
use crate::online::Transport;
use crate::picture::Mark;
use crate::play::{Play, Shown};

/// The width and the height of the stage of the sign-in screen, of the lobby and of the screen
/// that creates a room, in units.
pub const STAGE: [f64; 2] = [700.0, 500.0];

/// A part of the sign-in screen, of the lobby, of the screen that creates a room or of the menu
/// that changes apart from the others: the marks that draw it in their order, in the units of its
/// screen. The ground, the first parts, which no state changes, lies under each other part, and
/// the ink of the other parts lies apart, but for a part over the back of its own row or list, the
/// caret over its field and the values of an open list over the parts under them, so a screen that
/// keeps the picture of each part draws again only the parts that change, and shows the pixels of
/// all the marks in their order. A part that is one text alone keeps its picture when it moves, so
/// that a line of the chat or a name of a player that moves draws nothing. Each of the first marks
/// of a part that is one plain rectangle or the closed edge of one, as a veil, a panel, the back of
/// a card or its edge, draws on the processor only its corners and one line of pixels across each
/// of its sides and its middle, which the graphics adapter stretches.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
  /// The rectangle `[x, y, width, height]` that holds each mark of the part.
  pub rect: [f64; 4],
  /// The marks of the part, in their order.
  pub marks: Vec<Mark>,
}

/// What a press or a key on the lobby or on the screen that creates a room chooses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
  /// The player asks the server.
  Ask(Asked),
  /// The screen that creates a room shows, and the server hears nothing.
  Create,
  /// The lobby shows again, and the server hears nothing.
  Lobby,
}

/// The sign-in screen, the lobby, the screen that creates a room and the play of a window.
pub struct Stage<T> {
  login: Login,
  lobby: Lobby,
  /// The screen that creates a room, while it shows over the lobby.
  creation: Option<Creation>,
  play: Play<T>,
  /// The menu that Escape opens in a room, while it shows over the play.
  menu: Option<Menu>,
  /// The sound and the graphics that the player chose on the menu.
  options: Options,
  size: [u32; 2],
  pointer: [f64; 2],
  signing: bool,
  /// Says whether the next sign-in enters a room at once.
  quick: bool,
}

/// What the window shows.
pub enum Showing<'a> {
  /// The sign-in screen.
  Login(&'a Login),
  /// The lobby, with what the server said of it.
  Lobby(&'a Lobby, &'a Hall),
  /// The screen that creates a room, with what the server said of the lobby.
  Creation(&'a Creation, &'a Hall),
  /// The play in a room.
  Play,
  /// The menu over the play in a room, with the players of the room and the options of the player.
  Menu(&'a Menu, Roster<'a>, Options),
}

impl<T: Transport> Stage<T> {
  /// The stage of a window of `size` pixels, which connects through `transport`. It opens on the
  /// sign-in screen, and when `name` is given, it signs in at once under it and enters a room.
  pub fn new(size: [u32; 2], transport: T, name: Option<&str>) -> Self {
    let (login, lobby, play) =
      (Login::new(name.unwrap_or_default()), Lobby::default(), Play::new(size, transport));
    let (pointer, signing, quick) = ([0.0; 2], true, name.is_some());
    let (creation, menu, options) = (None, None, Options::default());
    let mut stage =
      Self { login, lobby, creation, play, menu, options, size, pointer, signing, quick };
    if name.is_some() {
      let enter = Key::Named(NamedKey::Enter);
      stage.key(PhysicalKey::Code(KeyCode::Enter), &enter, true, ModifiersState::empty());
    }
    stage
  }

  /// What the window shows.
  pub fn showing(&self) -> Showing<'_> {
    if self.signing {
      return Showing::Login(&self.login);
    }
    let Some(hall) = self.play.lobby() else {
      return match (&self.menu, self.play.roster()) {
        (Some(menu), Some(roster)) => Showing::Menu(menu, roster, self.options),
        _ => Showing::Play,
      };
    };
    self
      .creation
      .as_ref()
      .map_or(Showing::Lobby(&self.lobby, hall), |creation| Showing::Creation(creation, hall))
  }

  /// The title of the window: the state of the link, or the creation of a room while its screen
  /// shows.
  pub fn title(&self) -> String {
    match self.showing() {
      Showing::Creation(..) => "arena: create a room".to_owned(),
      _ => self.play.title(),
    }
  }

  /// The pointer of the system, or none over the play of a fighter, which shows the pointer of the
  /// game. A spectator has no pointer of the game, so the pointer of the system shows over his
  /// play.
  pub fn cursor(&self) -> Option<Cursor> {
    match self.showing() {
      Showing::Login(_) => Some(Cursor::Default),
      Showing::Lobby(lobby, _) => Some(lobby.cursor()),
      Showing::Creation(creation, _) => Some(creation.cursor()),
      Showing::Menu(menu, ..) => Some(menu.cursor()),
      Showing::Play => self.play.watching().then_some(Cursor::Default),
    }
  }

  /// The play on the server.
  pub fn play(&self) -> &Play<T> {
    &self.play
  }

  /// Fits the stage to a window of `size` pixels.
  pub fn resize(&mut self, size: [u32; 2]) {
    self.size = size;
    self.play.resize(size);
  }

  /// Holds or lets go a key that the window gives at `place` on the keyboard as `key`, with the
  /// modifiers `held`. The play takes it by its place or by its key, and the other screens by its
  /// key, but for Escape, which opens the menu, each key that the player presses while it shows,
  /// and each key that the chat of the room takes. The play lets go each key that the player lets
  /// go, so that no key stays held in it while the lobby, the menu or the field of the chat shows.
  pub fn key(&mut self, place: PhysicalKey, key: &Key, pressed: bool, held: ModifiersState) {
    let plain = plain(held);
    if self.signing {
      if pressed {
        self.sign(key, plain);
      }
    } else if self.play.lobby().is_none() {
      self.room_key(place, key, pressed, held);
    } else if !pressed {
      self.play.key(place, key, pressed);
    } else if let Some(creation) = &mut self.creation {
      let chosen = creation.key(key, plain);
      self.chose(chosen);
    } else if let Some(asked) = self.lobby.key(key, plain) {
      self.play.ask(asked);
    }
  }

  fn sign(&mut self, key: &Key, plain: bool) {
    let sent = self.login.key(key, plain);
    self.sent(sent);
  }

  /// Moves the pointer to the pixel `at` of the window.
  pub fn point(&mut self, at: [f64; 2]) {
    self.pointer = at;
    let staged = self.staged(at);
    match (self.signing, self.play.lobby(), &mut self.creation) {
      (true, ..) => self.login.point(self.boxed(at)),
      (false, Some(_), Some(creation)) => creation.point(staged),
      (false, Some(hall), None) => self.lobby.point(hall, staged),
      (false, None, _) => match (&mut self.menu, self.play.roster()) {
        (Some(menu), Some(roster)) => menu.point(staged, roster),
        _ => self.play.point(at),
      },
    }
  }

  /// Hides the pointer of the game of the play, since the pointer left the window.
  pub fn leave_window(&mut self) {
    self.play.leave_window();
  }

  /// Holds or lets go the button of the pointer. The play lets go its button at each release.
  pub fn button(&mut self, pressed: bool) {
    let (boxed, staged) = (self.boxed(self.pointer), self.staged(self.pointer));
    if self.signing {
      if pressed {
        self.login.press(boxed);
      } else {
        let sent = self.login.release(boxed);
        self.sent(sent);
      }
      return;
    }
    let Some(hall) = self.play.lobby() else { return self.room_button(pressed, staged) };
    let chosen = match (&mut self.creation, pressed) {
      (Some(creation), true) => {
        creation.press(staged);
        None
      }
      (Some(creation), false) => creation.release(staged),
      (None, true) => {
        self.lobby.press(hall, staged);
        None
      }
      (None, false) => self.lobby.release(hall, staged),
    };
    self.chose(chosen);
    if !pressed {
      self.play.button(false);
    }
  }

  /// Lets go each key and the button of the play, and sends these intents at once, as when the
  /// window loses the focus or stops to show.
  pub fn away(&mut self) {
    self.play.away();
  }

  /// Turns the wheel of the pointer, down or up.
  pub fn wheel(&mut self, down: bool) {
    if matches!(self.showing(), Showing::Play) {
      self.play.wheel(down);
    }
  }

  /// Plays the frame at `now` seconds, and gives what the play shows at the quality of the graphics
  /// that the player chose. A play that ends shows the sign-in screen with its reason. A player who
  /// enters a room enters it as a spectator, and the menu opens at once on the cards of the
  /// classes, as Escape opens it. The figures of the lit cards of the menu move at each step that
  /// the frame plays. The menu hides the scores of the room, the line of the score and the notes.
  pub fn frame(&mut self, now: f64) -> Shown {
    let mut shown = self.play.frame(now, self.options.quality);
    if let Some(why) = self.play.ended() {
      self.signing = true;
      self.login.show(Fault::Server(sentence(&why)));
    } else if self.signing && self.play.connected() {
      self.signing = false;
    }
    if self.play.lobby().is_none() {
      self.creation = None;
    }
    if self.play.roster().is_none() {
      self.menu = None;
    }
    if self.play.entered() {
      self.menu = Some(Menu::default());
      self.play.away();
    }
    if let (Some(menu), Some(roster)) = (&mut self.menu, self.play.roster()) {
      menu.tick();
      for _ in 0..self.play.stepped() {
        menu.step(roster.role, now % 1000.0);
      }
    }
    // A refusal that comes once the player cancelled the screen or closed the menu shows nowhere,
    // since he no longer looks at what he asked.
    if let Some(refusal) = self.play.refusal() {
      match (&mut self.creation, &mut self.menu) {
        (Some(creation), _) => creation.refuse(refusal),
        (None, Some(menu)) => menu.refuse(refusal),
        (None, None) => {}
      }
    }
    if self.signing {
      self.login.tick();
    } else if self.play.lobby().is_some() {
      match &mut self.creation {
        Some(creation) => creation.tick(),
        None => self.lobby.tick(),
      }
    }
    if self.menu.is_some() {
      shown.scores = None;
      shown.notes = Notes::default();
    }
    shown
  }

  /// Takes a key in a room: while the menu shows, it takes each key that the player presses, and
  /// Escape closes it, else the chat takes each key that it uses, as [`Play::talk`] says, then
  /// Escape opens the menu and lets go each key and the button of the play.
  fn room_key(&mut self, place: PhysicalKey, key: &Key, pressed: bool, held: ModifiersState) {
    if let Some(menu) = &mut self.menu {
      if !pressed {
        self.play.key(place, key, false);
      } else if let Some(picked) = menu.key(place, key) {
        self.picked(Some(picked));
      }
      return;
    }
    if pressed && self.play.playing() && self.play.talk(key, held) {
      return;
    }
    if pressed && *key == Key::Named(NamedKey::Escape) && self.play.playing() {
      self.menu = Some(Menu::default());
      self.play.away();
      return;
    }
    self.play.key(place, key, pressed);
  }

  /// Holds or lets go the button of the pointer at the unit `staged` of the stage in a room: on
  /// the menu while it shows, else in the play.
  fn room_button(&mut self, pressed: bool, staged: [f64; 2]) {
    let (Some(menu), Some(roster)) = (&mut self.menu, self.play.roster()) else {
      return self.play.button(pressed);
    };
    if pressed {
      menu.press(staged, roster);
    } else {
      let picked = menu.release(staged, roster, &mut self.options);
      self.picked(picked);
    }
  }

  /// Does what the player picked on the menu: a kick, the ask of a team or a change of the mode
  /// goes to the server, and the menu stays, else the menu closes, with the role of the fighter,
  /// the change of the map or of a limit, or the leave for the lobby sent. The play takes the
  /// pointer where it stands.
  fn picked(&mut self, picked: Option<Picked>) {
    match picked {
      Some(Picked::Role(role)) => self.play.choose(role),
      Some(Picked::Continue) => {}
      Some(Picked::Exit) => self.play.back(),
      Some(Picked::Change(change @ Change::Mode(_))) => return self.play.change(change),
      Some(Picked::Change(change)) => self.play.change(change),
      Some(Picked::Kick(kicked)) => return self.play.kick(kicked),
      Some(Picked::Team(team)) => return self.play.choose_team(team),
      None => return,
    }
    self.menu = None;
    self.play.point(self.pointer);
  }

  /// The sound and the graphics that the player chose, which the client keeps for the whole
  /// session.
  pub fn options(&self) -> Options {
    self.options
  }

  /// Does what the player chose. A screen that shows again takes the pointer where it stands.
  fn chose(&mut self, chosen: Option<Choice>) {
    match chosen {
      Some(Choice::Ask(asked)) => return self.play.ask(asked),
      Some(Choice::Create) => self.creation = Some(Creation::default()),
      Some(Choice::Lobby) => self.creation = None,
      None => return,
    }
    self.point(self.pointer);
  }

  fn sent(&mut self, sent: Option<Sent>) {
    match sent {
      Some(Sent::Join(name)) => self.play.join(&name, mem::take(&mut self.quick)),
      None => {}
    }
  }

  /// The point of the box of the sign-in under the pixel `at` of the window.
  fn boxed(&self, at: [f64; 2]) -> [f64; 2] {
    within(placed(self.size), at)
  }

  /// The point of the stage under the pixel `at` of the window.
  fn staged(&self, at: [f64; 2]) -> [f64; 2] {
    within(fit(self.size), at)
  }
}

/// The scale of the stage on a window of `window` pixels, in pixels for each unit, and the pixel
/// of its top left corner. The stage fills 95 percent of the window on its shorter side, at its
/// centre.
pub fn fit(window: [u32; 2]) -> (f64, [f64; 2]) {
  let [width, height] = window.map(f64::from);
  let scale = (width / STAGE[0]).min(height / STAGE[1]) * 0.95;
  (scale, [(width - STAGE[0] * scale) / 2.0, (height - STAGE[1] * scale) / 2.0])
}

/// The unit under the pixel `at` of a window on which units of `scale` pixels start at `corner`.
fn within((scale, corner): (f64, [f64; 2]), at: [f64; 2]) -> [f64; 2] {
  [(at[0] - corner[0]) / scale, (at[1] - corner[1]) / scale]
}

/// Says whether `held` holds no Control, no Alt and no Super, so that a key types its character.
pub(crate) fn plain(held: ModifiersState) -> bool {
  !(held.control_key() || held.alt_key() || held.super_key())
}

/// `why` as a sentence: its first letter in capital, and a full stop at its end.
pub(crate) fn sentence(why: &str) -> String {
  let mut characters = why.chars();
  let first = characters.next().map(|first| first.to_uppercase().collect::<String>());
  format!("{}{}.", first.unwrap_or_default(), characters.as_str())
}

#[cfg(test)]
mod tests;
