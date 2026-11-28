//! What the window shows: the sign-in screen until the player signs in under a name that he took,
//! then the lobby, or the screen that creates a room, which the lobby opens, and the play while he
//! is in a room, and the sign-in screen again, with the reason, when the connection ends.

use std::mem;

use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

use crate::creation::Creation;
use crate::lobby::{Asked, Cursor, Hall, Lobby};
use crate::login::{Fault, Login, Sent, placed};
use crate::online::Transport;
use crate::picture::Mark;
use crate::play::{Play, Shown};

/// The width and the height of the stage of the sign-in screen, of the lobby and of the screen
/// that creates a room, in units.
pub const STAGE: [f64; 2] = [700.0, 500.0];

/// A part of the sign-in screen, of the lobby or of the screen that creates a room that changes
/// apart from the others: the marks that draw it in their order, in the units of its screen. The
/// ground, the first part, lies under each other part, and the ink of the other parts lies apart,
/// but for a part over the back of its own row or list, the caret over its field and the values of
/// an open list over the parts under them, so a screen that keeps the picture of each part draws
/// again only the parts that change, and shows the pixels of all the marks in their order. A part
/// that is one text alone keeps its picture when it moves, so that a line of the chat or a name
/// of a player that moves draws nothing.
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
}

impl<T: Transport> Stage<T> {
  /// The stage of a window of `size` pixels, which connects through `transport`. It opens on the
  /// sign-in screen, and when `name` is given, it signs in at once under it and enters a room.
  pub fn new(size: [u32; 2], transport: T, name: Option<&str>) -> Self {
    let (login, lobby, play) =
      (Login::new(name.unwrap_or_default()), Lobby::default(), Play::new(size, transport));
    let (pointer, signing, quick) = ([0.0; 2], true, name.is_some());
    let creation = None;
    let mut stage = Self { login, lobby, creation, play, size, pointer, signing, quick };
    if name.is_some() {
      stage.key(PhysicalKey::Code(KeyCode::Enter), &Key::Named(NamedKey::Enter), true, true);
    }
    stage
  }

  /// What the window shows.
  pub fn showing(&self) -> Showing<'_> {
    if self.signing {
      return Showing::Login(&self.login);
    }
    let Some(hall) = self.play.lobby() else { return Showing::Play };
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

  /// The pointer of the system, or none over the play, which shows the pointer of the game.
  pub fn cursor(&self) -> Option<Cursor> {
    match self.showing() {
      Showing::Login(_) => Some(Cursor::Default),
      Showing::Lobby(lobby, _) => Some(lobby.cursor()),
      Showing::Creation(creation, _) => Some(creation.cursor()),
      Showing::Play => None,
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

  /// Holds or lets go a key that the window gives at `place` on the keyboard as `key`, held with
  /// no modifier when `plain`. The play takes it by its place or by its key, and the other screens
  /// by its key. On the sign-in screen, a key that ends a name that the server changed ends the
  /// connection too. The play lets go each key that the player lets go, so that no key stays held
  /// in it while the lobby shows.
  pub fn key(&mut self, place: PhysicalKey, key: &Key, pressed: bool, plain: bool) {
    if self.signing {
      if pressed {
        self.sign(key, plain);
      }
    } else if self.play.lobby().is_none() || !pressed {
      self.play.key(place, key, pressed);
    } else if let Some(creation) = &mut self.creation {
      let chosen = creation.key(key, plain);
      self.chose(chosen);
    } else if let Some(asked) = self.lobby.key(key, plain) {
      self.play.ask(asked);
    }
  }

  fn sign(&mut self, key: &Key, plain: bool) {
    let taken = taken(&self.login);
    let sent = self.login.key(key, plain);
    if taken && !self::taken(&self.login) && sent != Some(Sent::Accept) {
      self.play.leave();
    }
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
      (false, None, _) => self.play.point(at),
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
    let Some(hall) = self.play.lobby() else { return self.play.button(pressed) };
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

  /// Plays the frame at `now` seconds, and gives what the play shows. A play that ends shows the
  /// sign-in screen with its reason, and a name that the server changed shows there as a fault.
  pub fn frame(&mut self, now: f64) -> Shown {
    let shown = self.play.frame(now);
    if let Some(why) = self.play.ended() {
      self.signing = true;
      self.login.show(Fault::Server(sentence(&why)));
    } else if let Some(given) = self.play.name()
      && self.signing
      && !taken(&self.login)
    {
      if given == self.login.name() {
        self.signing = false;
      } else {
        let (asked, given) = (self.login.name().to_owned(), given.to_owned());
        self.login.show(Fault::Taken { asked, given });
      }
    }
    if self.play.lobby().is_none() {
      self.creation = None;
    }
    // A refusal that comes once the player cancelled the screen shows nowhere, since he no longer
    // asks for that room.
    if let Some(refusal) = self.play.refusal()
      && let Some(creation) = &mut self.creation
    {
      creation.refuse(refusal);
    }
    if self.signing {
      self.login.tick();
    } else if self.play.lobby().is_some() {
      match &mut self.creation {
        Some(creation) => creation.tick(),
        None => self.lobby.tick(),
      }
    }
    shown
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
      Some(Sent::Accept) => self.signing = false,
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

fn taken(login: &Login) -> bool {
  matches!(login.fault(), Some(Fault::Taken { .. }))
}

/// `why` as a sentence: its first letter in capital, and a full stop at its end.
pub(crate) fn sentence(why: &str) -> String {
  let mut characters = why.chars();
  let first = characters.next().map(|first| first.to_uppercase().collect::<String>());
  format!("{}{}.", first.unwrap_or_default(), characters.as_str())
}

#[cfg(test)]
mod tests;
