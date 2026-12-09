#[cfg(feature = "desktop")]
pub mod display;
pub mod practice;
#[cfg(feature = "desktop")]
mod render;
mod software;
mod textures;
pub mod ui;
#[cfg(feature = "web")]
mod web;
pub mod world;

pub const TITLE: &str = "JumpyBall 3D";
