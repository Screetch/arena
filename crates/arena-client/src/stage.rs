//! What the window shows: the sign-in screen until the player signs in under a name that he took,
//! then the lobby, and the play while he is in a room, and the sign-in screen again, with the
//! reason, when the connection ends.

use std::mem;

use winit::keyboard::{Key, NamedKey};

use crate::lobby::{Cursor, Hall, Lobby};
use crate::login::{Fault, Login, Sent, placed};
use crate::online::Transport;
use crate::picture::Mark;
use crate::play::{Play, Shown};

/// The width and the height of the stage of the sign-in screen and of the lobby, in units.
pub const STAGE: [f64; 2] = [700.0, 500.0];

/// A part of the sign-in screen or of the lobby that changes apart from the others: the marks that
/// draw it in their order, in the units of its screen. The ground, the first part, lies under each
/// other part, and the ink of the other parts lies apart, but for the caret over its field, so a
/// screen that keeps the picture of each part draws again only the parts that change, and shows
/// the pixels of all the marks in their order. A part that is one text alone keeps its picture
/// when it moves, so that a line of the chat or a name of a player that moves draws nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
  /// The rectangle `[x, y, width, height]` that holds each mark of the part.
  pub rect: [f64; 4],
  /// The marks of the part, in their order.
  pub marks: Vec<Mark>,
}

/// The sign-in screen, the lobby and the play of a window.
pub struct Stage<T> {
  login: Login,
  lobby: Lobby,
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
    let mut stage = Self { login, lobby, play, size, pointer, signing, quick };
    if name.is_some() {
      stage.key(&Key::Named(NamedKey::Enter), true, true);
    }
    stage
  }

  /// What the window shows.
  pub fn showing(&self) -> Showing<'_> {
    if self.signing {
      return Showing::Login(&self.login);
    }
    self.play.lobby().map_or(Showing::Play, |hall| Showing::Lobby(&self.lobby, hall))
  }

  /// The pointer of the system, or none over the play, which shows the pointer of the game.
  pub fn cursor(&self) -> Option<Cursor> {
    match self.showing() {
      Showing::Login(_) => Some(Cursor::Default),
      Showing::Lobby(lobby, _) => Some(lobby.cursor()),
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

  /// Holds or lets go `key`, held with no modifier when `plain`. On the sign-in screen, a key
  /// that ends a name that the server changed ends the connection too. The play lets go each key
  /// that the player lets go, so that no key stays held in it while the lobby shows.
  pub fn key(&mut self, key: &Key, pressed: bool, plain: bool) {
    if self.signing {
      if pressed {
        self.sign(key, plain);
      }
    } else if self.play.lobby().is_none() || !pressed {
      self.play.key(key, pressed);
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
    match (self.signing, self.play.lobby()) {
      (true, _) => self.login.point(self.boxed(at)),
      (false, Some(hall)) => self.lobby.point(hall, staged),
      (false, None) => self.play.point(at),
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
    if pressed {
      self.lobby.press(hall, staged);
    } else if let Some(asked) = self.lobby.release(hall, staged) {
      self.play.ask(asked);
    }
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
    match self.showing() {
      Showing::Login(_) => self.login.tick(),
      Showing::Lobby(..) => self.lobby.tick(),
      Showing::Play => {}
    }
    shown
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
