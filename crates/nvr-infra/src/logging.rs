//! Registro a archivo con rotación y sin credenciales (research R7b).

use std::io::Write;
use std::path::PathBuf;

/// Reemplaza el `usuario:contraseña@` de cualquier URL del texto por `***@`.
pub fn redact_urls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(position) = rest.find("://") {
        let (head, tail) = rest.split_at(position + "://".len());
        out.push_str(head);
        let end = tail
            .find(|c: char| c == '/' || c.is_whitespace())
            .unwrap_or(tail.len());
        let authority = &tail[..end];
        match authority.rfind('@') {
            Some(at) => {
                out.push_str("***@");
                out.push_str(&authority[at + 1..]);
            }
            None => out.push_str(authority),
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Archivos de registro: el actual más hasta `keep - 1` rotados (`.1`, `.2`...).
pub struct RotatingFile {
    dir: PathBuf,
    max_bytes: u64,
    keep: usize,
}

impl RotatingFile {
    /// Límite de la app: 1 MB por archivo, 3 archivos.
    pub fn standard(dir: PathBuf) -> Self {
        Self::new(dir, 1_000_000, 3)
    }

    pub fn new(dir: PathBuf, max_bytes: u64, keep: usize) -> Self {
        RotatingFile {
            dir,
            max_bytes,
            keep,
        }
    }

    /// Agrega una línea (sin credenciales en URLs) rotando antes si se pasaría del límite.
    pub fn append(&self, line: &str) -> std::io::Result<()> {
        let line = redact_urls(line);
        std::fs::create_dir_all(&self.dir)?;
        let current = self.path(0);
        let size = std::fs::metadata(&current).map_or(0, |m| m.len());
        if size > 0 && size + line.len() as u64 > self.max_bytes {
            self.rotate()?;
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(current)?;
        file.write_all(line.as_bytes())
    }

    /// `nvr-kuki.log` (0), `nvr-kuki.log.1`, `nvr-kuki.log.2`...
    fn path(&self, index: usize) -> PathBuf {
        match index {
            0 => self.dir.join("nvr-kuki.log"),
            n => self.dir.join(format!("nvr-kuki.log.{n}")),
        }
    }

    /// Cada archivo pasa al siguiente número; el más viejo se descarta.
    fn rotate(&self) -> std::io::Result<()> {
        for index in (1..self.keep).rev() {
            let (from, to) = (self.path(index - 1), self.path(index));
            if from.exists() {
                let _ = std::fs::remove_file(&to);
                std::fs::rename(from, to)?;
            }
        }
        Ok(())
    }
}

/// Registro de la app: cada mensaje del crate `log` va al archivo rotado.
pub struct FileLogger {
    file: RotatingFile,
}

impl FileLogger {
    /// Instala el registro global en `dir` (`%APPDATA%\nvr-kuki\logs`).
    pub fn init(dir: PathBuf) -> Result<(), log::SetLoggerError> {
        log::set_boxed_logger(Box::new(FileLogger {
            file: RotatingFile::standard(dir),
        }))?;
        log::set_max_level(log::LevelFilter::Info);
        Ok(())
    }
}

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let when = nvr_domain::onvif::created_at(secs as i64, 0);
        let _ = self
            .file
            .append(&format!("{when} {} {}\n", record.level(), record.args()));
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_and_password_of_an_rtsp_url_are_replaced_by_stars() {
        let line =
            "abriendo rtsp://admin:clave-Ñ@192.168.1.5:554/stream1 y rtsp://192.168.1.6/s2 listo";

        let shown = redact_urls(line);

        assert_eq!(
            shown,
            "abriendo rtsp://***@192.168.1.5:554/stream1 y rtsp://192.168.1.6/s2 listo"
        );
    }
}
