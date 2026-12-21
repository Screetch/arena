//! The messages between a client and the server of arena, and their codec.
//!
//! The server is the one authority of each game. A client sends the intents of its player, never a
//! fact of the world, and the server sends the state of the world. A player who signs in enters
//! the lobby of the server, where he reads the [`Lobby`] and its chat. From there he creates a
//! room with its [`Settings`], joins one or quick joins one, and the server sends him the state of
//! the world of his room alone until he leaves it, or until its creator kicks him out of it. The
//! creator also changes the map of his room, which ends its round, its mode and its limits. The
//! messages travel as the binary messages of a WebSocket, the same for the native client and for
//! the web client, and this crate holds no socket.
//!
//! The world steps at [`FPS`] steps a second on the server, which sends a state after each
//! [`STATE_EVERY`] steps. Each state is whole and does not depend on an earlier one, so a state
//! that comes late gives way to the next.
//!
//! The codec is binary and compact, and keeps each `f64` bit for bit, so a client rebuilds exactly
//! the state of the server. A decoder gives an [`Error`] on bytes that are not a message, and never
//! panics.
//!
//! [`FPS`]: arena_sim::clip::FPS

use std::collections::BTreeMap;

use arena_sim::map::{MAPS, Map};
pub use arena_sim::moves::Mode;
use arena_sim::moves::{self, Id, Intents, Limits, Seeded, Start, Team};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The version of the protocol. It comes first in a hello and in a welcome, and a side that
/// decodes one of another version gives [`Error::Version`]. The bytes of a message hold no name of
/// a field, so each change of the format of a message, also of a type of `arena-sim` that a state
/// holds, raises it: the test `the_format_of_this_version_keeps_its_bytes` pins it with a digest of
/// the format, and fails when the format changes while it stays.
pub const VERSION: u16 = 29;

/// The most characters of a name.
pub const NAME_MOST: usize = 12;

/// The most characters of the name of a room.
pub const ROOM_NAME_MOST: usize = 50;

/// The limits of players that a room can hold, the least first.
pub const LIMITS: [u8; 7] = [4, 6, 8, 10, 12, 14, 16];

/// The limits of kills that a room can hold, the least first.
pub const KILLS: [u8; 6] = [10, 20, 40, 60, 80, 100];

/// The limits of score of a team that a room can hold, the least first.
pub const SCORES: [u16; 6] = [100, 200, 400, 600, 800, 1000];

/// The most characters of a line of the chat.
pub const LINE_MOST: usize = 200;

/// The most characters of a line of the chat of a room.
pub const ROOM_LINE_MOST: usize = 150;

/// The port on which the server listens.
pub const PORT: u16 = 7800;

/// The steps of the world after which the server sends a state.
pub const STATE_EVERY: u32 = 2;

/// The steps of intents that each message of intents holds, so that one late message loses none.
pub const REPEATS: usize = 3;

/// The variant of [`Client::Hello`] and of [`Server::Welcome`], which each version keeps first.
const GREETING: u32 = 0;

/// The variant of [`Server::State`].
const STATE: u32 = 1;

/// A message from a client to the server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Client {
  /// The first message of a client.
  Hello(Hello),
  /// The intents of its player, in a room: of his fighter, or, while he is a spectator, the role
  /// that he asks, and at one step the team that he asks, as [`moves::World::intend`] says. The
  /// intents of a player in the lobby, as one whom the creator of his room kicked while his client
  /// still played, change nothing.
  Intents(Steps),
  /// The player in the lobby creates a room with the settings, which [`settled`] checks, and
  /// enters it at once, as a spectator, as each player enters a room.
  Create(Settings),
  /// The player in the lobby enters the room of the id.
  Join(RoomId),
  /// The player in the lobby enters a room with a free place, which the server chooses at random,
  /// else a room that the server creates for him.
  QuickJoin,
  /// The player in a room goes back to the lobby. A player in the lobby, as one whom the creator
  /// of his room kicked while his client still played, gets nothing for it.
  Leave,
  /// The player in the lobby says a line in its chat, which [`spoken`] checks.
  Chat(String),
  /// The creator of a room takes the player of the id out of it, back to the lobby, from which he
  /// can enter it again. The server declines it from another player of the room, for the creator
  /// himself, and for an id that is not in the room. A player in the lobby, as one whom the
  /// creator kicked while his client still played, gets nothing for it.
  Kick(Id),
  /// The creator of a room changes its map, its mode, its limit of kills or its limit of score,
  /// which its settings take and the lobby lists. The world of the room makes a change of the map
  /// or of the mode as [`moves::World::change`] says, also to the map or the mode that it plays
  /// already, and logs it, and takes a new limit as [`moves::World::end_rounds_at`] says, with no
  /// line. The server declines it from another player of the room, for a map out of [`MAPS`], and
  /// for a limit out of [`KILLS`] or of [`SCORES`]. A player in the lobby, as one whom the creator
  /// kicked while his client still played, gets nothing for it.
  Change(Change),
  /// The player in a room says a line in its chat, on its channel, which [`talked`] checks. The
  /// server declines a line on [`Channel::Team`] from a player whose fighter holds no team at the
  /// step where it takes the line. A player in the lobby, as one whom the creator of his room
  /// kicked while his client still played, gets nothing for it.
  Talk(Talk),
}

/// What the creator of a room changes. Each variant is one setting of the room, so a change
/// leaves each other setting as it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
  /// The map of the room.
  Map(MapId),
  /// The mode of the room.
  Mode(Mode),
  /// The limit of kills of the room, one of [`KILLS`].
  Kills(u8),
  /// The limit of score of the room, one of [`SCORES`].
  Score(u16),
}

/// The first message of a client: the version of its protocol and the name that its player asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
  /// The version of the protocol of the client.
  pub version: u16,
  /// The name that the player asks, which [`named`] checks.
  pub name: String,
}

/// The intents of the last [`REPEATS`] steps of a player, the oldest first. The last is the
/// intents of the step `sequence`, and each one before it of the step before. A client numbers its
/// steps from 1, and gives the intents of its first step for each step before it. The server
/// applies each step after the last that it applied, so a late message loses nothing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Steps {
  /// The sequence of the last step.
  pub sequence: u32,
  /// The intents of each step.
  pub intents: [Intents; REPEATS],
}

/// A message from the server to a client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Server {
  /// The answer to a hello.
  Welcome(Welcome),
  /// The state of the world of the room of the player, in a box, since it is much larger than
  /// each other message.
  State(Box<State>),
  /// The rooms and the players of the lobby, which each player in the lobby gets when he enters it
  /// and each time it changes.
  Lobby(Lobby),
  /// Lines of the chat of the lobby, the oldest first: the last lines when the player enters the
  /// lobby, then each new line while he stays there.
  Chat(Vec<Said>),
  /// The player entered the room, which the lobby listed as this when he entered it.
  Entered(Room),
  /// The server refuses a request of the player, who stays where he is.
  Declined(Declined),
  /// The players of the room of the player, in the order in which they entered it, so that the
  /// first is its creator: when he enters the room, then each time a player enters it or leaves it.
  /// The player finds himself by the id that his welcome gave.
  Roster(Vec<Member>),
  /// The creator of the room of the player kicked him, and he stands in the lobby again: the room,
  /// as the lobby lists it after the kick. The lobby and its last lines of the chat come next, as
  /// after a leave.
  Kicked(Room),
  /// A line of the chat of the room of the player, which the server sends at once to the players
  /// of its channel alone, and keeps for no player who enters the room later.
  Heard(Heard),
}

/// The answer of the server to a hello: the version of its protocol, then its answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Welcome {
  /// The version of the protocol of the server.
  pub version: u16,
  /// The fighter of the player, or why the server refuses it.
  pub answer: Answer,
}

/// What the server answers to a hello.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
  /// The player `player` enters the lobby under the name of his hello, which the server never
  /// changes.
  Joined {
    /// The player, who takes this id in each room that he enters, as a spectator, then as a
    /// fighter.
    player: Id,
  },
  /// The server refuses the player.
  Refused(Refusal),
}

/// Why the server refuses a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
  /// The client speaks another version of the protocol.
  Version,
  /// The name breaks a rule of the names.
  Name(Misnamed),
  /// A player of the server holds the name, with no regard to the case of its letters.
  Taken,
}

/// The rule of the names that a name breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum Misnamed {
  /// The name holds no character.
  #[error("the name is empty")]
  Empty,
  /// The name holds a character that is not a letter from A to Z, small or capital.
  #[error("the name holds a character that is not a letter from A to Z")]
  Character,
  /// The name holds more than [`NAME_MOST`] characters.
  #[error("the name holds more than {NAME_MOST} characters")]
  Long,
}

/// Checks the rules of a name: 1 to [`NAME_MOST`] characters, each a letter from A to Z, small or
/// capital.
pub fn named(name: &str) -> Result<(), Misnamed> {
  if name.is_empty() {
    Err(Misnamed::Empty)
  } else if !name.chars().all(|character| character.is_ascii_alphabetic()) {
    Err(Misnamed::Character)
  } else if name.len() > NAME_MOST {
    Err(Misnamed::Long)
  } else {
    Ok(())
  }
}

/// Checks the rules of a line of the chat: 1 to [`LINE_MOST`] characters.
pub fn spoken(line: &str) -> Result<(), Declined> {
  if line.is_empty() {
    Err(Declined::EmptyLine)
  } else if line.chars().count() > LINE_MOST {
    Err(Declined::LongLine)
  } else {
    Ok(())
  }
}

/// Checks the rules of a line of the chat of a room: 1 to [`ROOM_LINE_MOST`] characters, with no
/// control character.
pub fn talked(line: &str) -> Result<(), Declined> {
  if line.is_empty() {
    Err(Declined::EmptyLine)
  } else if line.chars().count() > ROOM_LINE_MOST {
    Err(Declined::LongTalk)
  } else if line.chars().any(char::is_control) {
    Err(Declined::TalkControl)
  } else {
    Ok(())
  }
}

/// Checks the settings of a room, and gives them with the white space at the two ends of the name
/// cut, unless it is a control character: a name of 1 to [`ROOM_NAME_MOST`] characters with no
/// control character anywhere, a tab or a new line at an end too, a limit of players of
/// [`LIMITS`], a limit of kills of [`KILLS`], a limit of score of [`SCORES`], and a map of the
/// game.
pub fn settled(mut settings: Settings) -> Result<Settings, Declined> {
  settings.name = settings.name.trim_matches(|c: char| c.is_whitespace() && !c.is_control()).into();
  let name = &settings.name;
  if name.is_empty() {
    Err(Declined::EmptyRoomName)
  } else if name.chars().count() > ROOM_NAME_MOST {
    Err(Declined::LongRoomName)
  } else if name.chars().any(char::is_control) {
    Err(Declined::RoomNameControl)
  } else if !LIMITS.contains(&settings.limit) {
    Err(Declined::Limit)
  } else if !KILLS.contains(&settings.kills) {
    Err(Declined::Kills)
  } else if !SCORES.contains(&settings.score) {
    Err(Declined::Score)
  } else if settings.map.map().is_none() {
    Err(Declined::Map)
  } else {
    Ok(settings)
  }
}

/// The id of a room, which the server gives to each room that it creates, counting up from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RoomId(pub u64);

/// A map of the game, by its index in [`MAPS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapId(pub u8);

impl MapId {
  /// The name and the map of the id, or none when the game holds no map at its index.
  pub fn map(self) -> Option<(&'static str, Map)> {
    MAPS.get(usize::from(self.0)).copied()
  }
}

/// The settings of a room, which its creator gives when he creates it, and of which he changes
/// the map, the mode and the limits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
  /// The name of the room. Two rooms can hold the same name, and their ids tell them apart.
  pub name: String,
  /// The mode of the room.
  pub mode: Mode,
  /// The most players that the room holds, one of [`LIMITS`].
  pub limit: u8,
  /// The kills of one fighter that end a round in [`Mode::DeathMatch`], one of [`KILLS`].
  pub kills: u8,
  /// The points of one team that end a round in [`Mode::TeamDeathMatch`], one of [`SCORES`].
  pub score: u16,
  /// Says whether the world of the room places packs.
  pub packs: bool,
  /// The map of the world of the room.
  pub map: MapId,
}

impl Settings {
  /// The settings that a player gets when he changes none, under the name `name`: the mode
  /// [`Mode::DeathMatch`], 10 players, 20 kills, 200 points, packs, and the first map.
  pub fn new(name: String) -> Self {
    let mode = Mode::DeathMatch;
    Self { name, mode, limit: 10, kills: 20, score: 200, packs: true, map: MapId(0) }
  }

  /// The limits of the settings, which the world of the room takes.
  pub fn limits(&self) -> Limits {
    Limits { kills: self.kills.into(), score: self.score.into() }
  }
}

/// A room, as the lobby lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
  /// The id of the room.
  pub id: RoomId,
  /// The settings of the room.
  pub settings: Settings,
  /// The name of the creator of the room.
  pub creator: String,
  /// The players in the room.
  pub players: u8,
}

/// A player of a room, as its roster lists him.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
  /// The player, whose fighter takes this id.
  pub id: Id,
  /// The name of the player.
  pub name: String,
}

/// What a player in the lobby sees of the server.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lobby {
  /// Each room, in the order in which the server created them.
  pub rooms: Vec<Room>,
  /// The name of each player in the lobby, in the order in which they entered it.
  pub players: Vec<String>,
}

/// A line of the chat of the lobby.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
  /// The name of the player who said it.
  pub name: String,
  /// The line, which [`spoken`] checks.
  pub line: String,
}

/// The channel of a line of the chat of a room, which says who hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Channel {
  /// Each player of the room, each spectator too.
  All,
  /// Each player of the room whose fighter holds the team of the fighter of the speaker, him
  /// too. A player has a team while his fighter holds one in the world, as in a mode of teams,
  /// and never as a spectator.
  Team,
}

/// A line that a player says in the chat of his room.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Talk {
  /// The players who hear the line.
  pub channel: Channel,
  /// The line, which [`talked`] checks.
  pub line: String,
}

/// A line of the chat of a room, as its players hear it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heard {
  /// The name of the player who said it.
  pub name: String,
  /// The team of his fighter at the step where the server took the line, or none.
  pub team: Option<Team>,
  /// The line and its channel.
  pub talk: Talk,
}

/// Why the server refuses a request of a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum Declined {
  /// The room to join holds its limit of players.
  #[error("the room is full")]
  Full,
  /// No room holds the id to join.
  #[error("the room does not exist")]
  Unknown,
  /// The line of the chat holds no character.
  #[error("the line is empty")]
  EmptyLine,
  /// The line of the chat holds more than [`LINE_MOST`] characters.
  #[error("the line holds more than {LINE_MOST} characters")]
  LongLine,
  /// The line of the chat of a room holds more than [`ROOM_LINE_MOST`] characters.
  #[error("the line holds more than {ROOM_LINE_MOST} characters")]
  LongTalk,
  /// The line of the chat of a room holds a control character.
  #[error("the line holds a control character")]
  TalkControl,
  /// The fighter of the player who says a line on [`Channel::Team`] holds no team.
  #[error("only a fighter of a team says a line to his team")]
  NoTeam,
  /// The name of the room to create holds no character, or only spaces.
  #[error("the name of the room is empty")]
  EmptyRoomName,
  /// The name of the room to create holds more than [`ROOM_NAME_MOST`] characters.
  #[error("the name of the room holds more than {ROOM_NAME_MOST} characters")]
  LongRoomName,
  /// The name of the room to create holds a control character.
  #[error("the name of the room holds a control character")]
  RoomNameControl,
  /// The limit of players of the room to create is not one of [`LIMITS`].
  #[error("the limit of players is not one of {LIMITS:?}")]
  Limit,
  /// The limit of kills of the room to create, or of the change of a room, is not one of
  /// [`KILLS`].
  #[error("the limit of kills is not one of {KILLS:?}")]
  Kills,
  /// The limit of score of the room to create, or of the change of a room, is not one of
  /// [`SCORES`].
  #[error("the limit of score is not one of {SCORES:?}")]
  Score,
  /// The game holds no map of the id of the room to create, or of the change of a room.
  #[error("the game holds no such map")]
  Map,
  /// The player who kicks or changes a setting is not the creator of his room.
  #[error("only the creator of the room kicks a player or changes its settings")]
  NotCreator,
  /// The creator kicks himself.
  #[error("the creator cannot kick himself")]
  Creator,
  /// No player of the room holds the id to kick.
  #[error("the player is not in the room")]
  Absent,
}

/// The state of the world for one client: the part that differs for each client, then the part
/// that is the same for each, which [`Shared::encode`] encodes once for all.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
  /// The sequence of the last step of intents of this client that the server applied.
  pub applied: u32,
  /// The part of the state that is the same for each client.
  pub shared: Shared,
}

/// What each client needs to show the same world as the server. A fighter that is no longer in a
/// state left the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shared {
  /// The map of the room at the step of `world`, which a change of the map changes at its step.
  pub map: MapId,
  /// The state of the world after its last step, with its fighters and its shots.
  pub world: moves::State<Seeded>,
  /// What each step since the last state started, the oldest first, and last what the step of
  /// `world` started. A client plays them as [`World::start`] says, since the effects, the drops,
  /// the lines of the log of the fights and the takes, the returns and the captures of the flags
  /// travel only as these starts.
  ///
  /// [`World::start`]: arena_sim::moves::World::start
  pub starts: Vec<Vec<Start>>,
  /// The name of each player of the room: of each fighter and of each spectator of `world`.
  pub names: BTreeMap<Id, String>,
}

/// The bytes of a [`Shared`], which give the message of each client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encoded(Vec<u8>);

/// What a decoder found in bytes that are not a message.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
  /// The bytes hold no message.
  #[error("the bytes hold no message: {0}")]
  Bytes(#[from] postcard::Error),
  /// Bytes follow the message.
  #[error("{0} bytes follow the message")]
  Trailing(usize),
  /// A hello or a welcome holds another version of the protocol, and the side that decoded it
  /// reads nothing more.
  #[error("the other side speaks the version {0} of the protocol")]
  Version(u16),
}

impl Client {
  /// The bytes of the message.
  pub fn encode(&self) -> Vec<u8> {
    bytes(self)
  }

  /// The message of `bytes`.
  pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
    decode(bytes)
  }
}

impl Server {
  /// The bytes of the message.
  pub fn encode(&self) -> Vec<u8> {
    bytes(self)
  }

  /// The message of `bytes`.
  pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
    decode(bytes)
  }
}

impl Shared {
  /// The bytes of the shared part, which the server encodes once for each state that it sends.
  pub fn encode(&self) -> Encoded {
    Encoded(bytes(self))
  }
}

impl Encoded {
  /// The bytes of the message [`Server::State`] of this shared part, for a client of which the
  /// server applied the steps of intents up to `applied`.
  pub fn state(&self, applied: u32) -> Vec<u8> {
    let mut message = bytes(&(STATE, applied));
    message.extend_from_slice(&self.0);
    message
  }
}

#[expect(
  clippy::expect_used,
  reason = "a message of this crate gives the length of each of its sequences, so it encodes"
)]
fn bytes(value: &impl Serialize) -> Vec<u8> {
  postcard::to_allocvec(value).expect("a message gives the length of each of its sequences")
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Error> {
  if let Ok((GREETING, rest)) = postcard::take_from_bytes::<u32>(bytes)
    && let Ok((version, _)) = postcard::take_from_bytes::<u16>(rest)
    && version != VERSION
  {
    return Err(Error::Version(version));
  }
  match postcard::take_from_bytes(bytes)? {
    (message, []) => Ok(message),
    (_, rest) => Err(Error::Trailing(rest.len())),
  }
}

#[cfg(test)]
mod tests;
