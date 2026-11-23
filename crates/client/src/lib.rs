//! The windowed client as a library: the windowless application ([`app`]), the network ([`net`]) and, behind
//! features, the light window ([`window`], winit + softbuffer) and sound ([`audio`], rodio).
//!
//! The window only presents the software compositor frame and forwards mouse and keyboard; swapping the shell (for
//! Bevy, for example) means implementing another one that consumes the same scene (`retro_game::scene`, the drawing
//! contract).

pub mod app;
pub mod net;
pub mod record;
pub mod script;

#[cfg(feature = "sound")]
pub mod audio;
#[cfg(feature = "window")]
pub mod window;
