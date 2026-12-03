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

fn fresh_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("nvr-kuki-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn size_of(dir: &std::path::Path, file: &str) -> Option<u64> {
    fs::metadata(dir.join(file)).ok().map(|m| m.len())
}

#[test]
fn a_line_that_fills_the_file_exactly_does_not_rotate_but_one_byte_more_does() {
    let dir = fresh_dir("logs-edge");
    let log = RotatingFile::new(dir.clone(), 100, KEEP);

    log.append(&"a".repeat(50)).unwrap();
    log.append(&"b".repeat(50)).unwrap();

    assert_eq!(size_of(&dir, "nvr-kuki.log"), Some(100), "100 bytes caben");
    assert_eq!(size_of(&dir, "nvr-kuki.log.1"), None, "no rota en el borde");

    log.append("c").unwrap();

    assert_eq!(
        size_of(&dir, "nvr-kuki.log.1"),
        Some(100),
        "101 bytes rotan"
    );
    assert_eq!(size_of(&dir, "nvr-kuki.log"), Some(1));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn small_lines_that_fit_never_rotate_and_an_empty_file_is_not_rotated_for_a_long_line() {
    let dir = fresh_dir("logs-small");
    let log = RotatingFile::new(dir.clone(), 100, KEEP);
    for _ in 0..5 {
        log.append("0123456789").unwrap();
    }
    assert_eq!(size_of(&dir, "nvr-kuki.log"), Some(50));
    assert_eq!(size_of(&dir, "nvr-kuki.log.1"), None);

    let empty_dir = fresh_dir("logs-empty");
    fs::create_dir_all(&empty_dir).unwrap();
    fs::write(empty_dir.join("nvr-kuki.log"), "").unwrap();
    let log = RotatingFile::new(empty_dir.clone(), 100, KEEP);

    log.append(&"z".repeat(150)).unwrap();

    assert_eq!(size_of(&empty_dir, "nvr-kuki.log"), Some(150));
    assert_eq!(
        size_of(&empty_dir, "nvr-kuki.log.1"),
        None,
        "vacio: no se rota"
    );
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&empty_dir);
}
