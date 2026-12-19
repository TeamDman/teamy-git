//! Paint the same clipped meshes as the native reader, on demand in
//! physical pixel coordinates. Headless screenshots need no window or graphics device.
#![forbid(unsafe_code)]

mod software_painter;
#[cfg(test)]
mod tests;
mod texture;
mod triangle;

pub use software_painter::SoftwarePainter;
