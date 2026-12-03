//! Almacenamiento de `cameras.json` en el sistema de archivos.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use nvr_domain::onvif::created_at;
use nvr_domain::ports::{ConfigStorage, IoError};

/// Archivo de configuración con escritura atómica y cuarentena.
pub struct FsConfigStorage {
    path: PathBuf,
    now: Box<dyn Fn() -> SystemTime + Send + Sync>,
}

impl FsConfigStorage {
    /// Archivo en la ruta dada (`%APPDATA%\nvr-kuki\cameras.json` en la app).
    pub fn new(path: PathBuf) -> Self {
        Self::with_clock(path, Box::new(SystemTime::now))
    }

    /// Reloj inyectable para el nombre de la copia en cuarentena.
    pub fn with_clock(path: PathBuf, now: Box<dyn Fn() -> SystemTime + Send + Sync>) -> Self {
        FsConfigStorage { path, now }
    }
}

impl ConfigStorage for FsConfigStorage {
    fn read(&self) -> Result<Option<String>, IoError> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(IoError),
        }
    }

    /// Escribe `<archivo>.tmp` y lo renombra sobre el archivo: nunca queda a medias.
    fn write_atomic(&self, content: &str) -> Result<(), IoError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|_| IoError)?;
        }
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".tmp");
        std::fs::write(&tmp, content).map_err(|_| IoError)?;
        std::fs::rename(&tmp, &self.path).map_err(|_| IoError)
    }

    /// Aparta el archivo dañado como `<archivo>.bak-AAAAMMDD-HHMMSS` (UTC).
    fn quarantine_corrupt(&self) -> Result<(), IoError> {
        let secs = (self.now)()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| IoError)?
            .as_secs();
        let stamp = created_at(secs as i64, 0)
            .replace(['-', ':', 'Z'], "")
            .replace('T', "-");
        let mut backup = self.path.clone().into_os_string();
        backup.push(format!(".bak-{stamp}"));
        std::fs::rename(&self.path, backup).map_err(|_| IoError)
    }
}
