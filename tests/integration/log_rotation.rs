//! Integración: el registro rota al superar el límite y conserva como máximo 3 archivos.

use std::fs;

use nvr_infra::logging::RotatingFile;

const MAX_BYTES: u64 = 1_000;
const KEEP: usize = 3;
const LINE_COUNT: usize = 100;

#[test]
fn log_rotates_past_the_limit_and_keeps_at_most_three_files() {
    let dir = std::env::temp_dir().join(format!("nvr-kuki-logs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let log = RotatingFile::new(dir.clone(), MAX_BYTES, KEEP);

    for n in 0..LINE_COUNT {
        log.append(&format!("linea {n:03} {}\n", "x".repeat(90)))
            .unwrap();
    }

    let mut files: Vec<(String, u64)> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap())
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                e.metadata().unwrap().len(),
            )
        })
        .collect();
    files.sort();
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["nvr-kuki.log", "nvr-kuki.log.1", "nvr-kuki.log.2"]);
    assert!(
        files.iter().all(|(_, size)| *size <= MAX_BYTES),
        "{files:?}"
    );
    let newest = fs::read_to_string(dir.join("nvr-kuki.log")).unwrap();
    assert!(newest.contains(&format!("linea {:03}", LINE_COUNT - 1)));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn appended_lines_never_contain_url_credentials() {
    let dir = std::env::temp_dir().join(format!("nvr-kuki-logs-redact-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let log = RotatingFile::standard(dir.clone());

    log.append("abriendo rtsp://admin:clave-Secreta@192.168.1.5:554/s1\n")
        .unwrap();

    let text = fs::read_to_string(dir.join("nvr-kuki.log")).unwrap();
    assert_eq!(text, "abriendo rtsp://***@192.168.1.5:554/s1\n");
    let _ = fs::remove_dir_all(&dir);
}
