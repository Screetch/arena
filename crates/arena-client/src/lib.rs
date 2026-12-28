//! The client of arena.
//!
//! It draws the world only as characters: each cell of the screen measures the part of the map,
//! of the fighter and of its effects under it, and shows one character of [`cells::RAMP`], with
//! its colour and its opacity.

mod backdrop;
pub mod cells;
pub mod chat;
pub mod creation;
mod down;
mod earth;
pub mod feed;
pub mod font;
#[cfg(test)]
mod gpu;
pub mod halo;
mod hit;
mod hud;
pub mod living;
pub mod lobby;
pub mod login;
pub mod menu;
pub mod notes;
pub mod online;
pub mod paint;
pub mod picture;
pub mod play;
mod sample;
pub mod scores;
pub mod screen;
mod shapes;
mod sine;
pub mod sprites;
pub mod stage;
mod streak;
mod veil;
pub mod view;
