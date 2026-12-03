//! Adaptadores de nvr-kuki: red, Windows, RTSP y H.264.

pub mod cpu;
#[cfg(windows)]
pub mod dpapi;
pub mod fs;
pub mod h264;
pub mod h265;
pub mod http;
pub mod logging;
pub mod rtsp;
pub mod udp;
