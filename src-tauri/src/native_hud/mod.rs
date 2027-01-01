//! Native Rust HUD. On Windows the overlay is a layered Win32 window drawn by
//! our own rasterizer and Hex's dot-scope simulation, so the status WebView is
//! never created and idle CPU stays at zero. Other platforms keep the WebView
//! overlay and use the no-op stubs here.

#[cfg(target_os = "windows")]
mod canvas;
#[cfg(target_os = "windows")]
mod draw;
#[cfg(target_os = "windows")]
pub mod hex_scope;
#[cfg(target_os = "windows")]
mod imp;
#[cfg(target_os = "windows")]
mod win;

#[cfg(target_os = "windows")]
pub use imp::*;

#[cfg(not(target_os = "windows"))]
mod stub;
#[cfg(not(target_os = "windows"))]
pub use stub::*;
