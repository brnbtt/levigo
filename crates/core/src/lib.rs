//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agent;
pub mod badge;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod looks;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod sensors;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;
pub mod widgets;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The name of the original. The folder with the settings has it, and so do the copies that find each other by that folder, so the
/// original and this version take turns with the same settings.
pub const APP: &str = "Smooth";
/// What this version calls itself.
pub const NAME: &str = "levigo";
