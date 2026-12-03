#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod frames;
mod icon;
mod notices;
mod screens;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use nvr_domain::ports::{Clock, Rng};
#[cfg(not(windows))]
use nvr_domain::ports::{SecretError, SecretProtector};
use nvr_domain::store::load_store;
use nvr_infra::fs::FsConfigStorage;
use nvr_infra::h264::OpenH264Decoder;
use nvr_infra::http::HttpSoapTransport;
use nvr_infra::logging::FileLogger;
use nvr_infra::rtsp::RetinaVideoSource;
use nvr_infra::udp::{local_lan_interfaces, UdpDiscoveryTransport};

use crate::notices::Notices;
use crate::screens::credentials::{CredentialsScreen, Services};
use crate::screens::grid::{PortsFactory, SessionPorts};
use crate::screens::search::SearchScreen;

fn main() -> eframe::Result<()> {
    let config_dir = config_dir();
    let _ = FileLogger::init(config_dir.join("logs"));
    let storage = FsConfigStorage::new(config_dir.join("cameras.json"));
    let protector = make_protector();
    let loaded = load_store(&storage, &protector);
    for warning in &loaded.warnings {
        log::warn!("al cargar la configuración: {warning:?}");
    }
    let notices = Notices::from_warnings(&loaded.warnings);
    let store = Arc::new(Mutex::new(loaded.store));
    let services = Arc::new(Services {
        soap: Box::new(HttpSoapTransport::new()),
        video: Box::new(RetinaVideoSource::new()),
        clock: Box::new(SystemClock),
        protector: Box::new(protector),
        storage: Box::new(storage),
        rng: Mutex::new(Box::new(SystemRng(clock_seed()))),
    });
    let credentials = CredentialsScreen::new(services, Arc::clone(&store));
    let search = SearchScreen::new(Box::new(|| {
        (
            Box::new(UdpDiscoveryTransport::new(local_lan_interfaces())),
            Box::new(SystemRng(clock_seed())),
        )
    }));
    let video = RetinaVideoSource::new();
    let ports: PortsFactory = Arc::new(move || SessionPorts {
        source: Box::new(video.clone()),
        decoder: Box::new(OpenH264Decoder::new().expect("OpenH264 no está disponible")),
        clock: Box::new(SystemClock),
        rng: Box::new(SystemRng(clock_seed())),
    });
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_icon(Arc::new(icon::window_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "nvr-kuki",
        options,
        Box::new(|_cc| {
            Ok(Box::new(app::App::new(
                search,
                credentials,
                store,
                ports,
                notices,
            )))
        }),
    )
}

fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64 | 1)
}

/// xorshift64: suficiente para MessageID de WS-Discovery.
struct SystemRng(u64);

impl Rng for SystemRng {
    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// `%APPDATA%\nvr-kuki` (en Linux, solo para desarrollo, `~/.local/share/nvr-kuki`).
fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("nvr-kuki")
}

/// Reloj del sistema.
struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn unix_secs(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    }

    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }
}

#[cfg(windows)]
fn make_protector() -> nvr_infra::dpapi::DpapiProtector {
    nvr_infra::dpapi::DpapiProtector::new()
}

/// Sin DPAPI (solo desarrollo en Linux) no se guardan contraseñas: guardar falla a la vista.
#[cfg(not(windows))]
fn make_protector() -> UnavailableProtector {
    UnavailableProtector
}

#[cfg(not(windows))]
struct UnavailableProtector;

#[cfg(not(windows))]
impl SecretProtector for UnavailableProtector {
    fn protect(&self, _plain: &[u8]) -> Result<Vec<u8>, SecretError> {
        Err(SecretError)
    }

    fn unprotect(&self, _blob: &[u8]) -> Result<Vec<u8>, SecretError> {
        Err(SecretError)
    }
}
