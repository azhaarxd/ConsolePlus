//! Operating-system specifics.
//!
//! Code elsewhere says what Console+ does; code here decides how on a particular system.
//! Only Linux exists today (systemd, Hyprland, Flatpak). A Windows port adds a sibling
//! module that provides the same items, so new system code belongs here, not in the
//! feature modules that call it.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
