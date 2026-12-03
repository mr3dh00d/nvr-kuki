//! Prototipo de medición (research R6): abre una cámara con los adaptadores reales, decodifica con
//! conversión a RGBA y mide fps y CPU del proceso.
//!
//! Uso: `NVR_PASS=... h265-probe rtsp://IP:554/onvif2 admin [segundos]` (por defecto 60 s).
//! La contraseña solo se lee de la variable de entorno `NVR_PASS` (o `CAM_PASSWORD`) y nunca se imprime.

use std::time::{Duration, Instant};

use nvr_domain::camera::{Codec, Credentials, RtspUri};
use nvr_domain::ports::{FrameDecoder, StreamError, VideoSource};
use nvr_infra::cpu::cpu_percent;
use nvr_infra::h264::OpenH264Decoder;
use nvr_infra::h265::De265Decoder;
use nvr_infra::rtsp::RetinaVideoSource;

const REPORT_EVERY: Duration = Duration::from_secs(5);
const READ_TIMEOUT: Duration = Duration::from_secs(10);

fn main() {
    if let Err(message) = run() {
        eprintln!("Error: {message}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 || args.len() > 3 {
        return Err(
            "uso: h265-probe <rtsp://ip:puerto/ruta> <usuario> [segundos]\n  \
                    la contraseña va en la variable de entorno NVR_PASS (o CAM_PASSWORD)"
                .to_string(),
        );
    }
    let seconds: u64 = match args.get(2) {
        Some(text) => text
            .parse()
            .map_err(|_| format!("segundos no válidos: {text}"))?,
        None => 60,
    };
    let password = std::env::var("NVR_PASS")
        .or_else(|_| std::env::var("CAM_PASSWORD"))
        .map_err(|_| {
            "falta la variable de entorno NVR_PASS (o CAM_PASSWORD) con la contraseña".to_string()
        })?;
    let uri = RtspUri::parse(&args[0]).map_err(|_| "URL RTSP no válida".to_string())?;
    let creds =
        Credentials::new(&args[1], &password).map_err(|_| "usuario no válido".to_string())?;

    println!("Abriendo {} ...", uri.as_str());
    let mut stream = RetinaVideoSource::new()
        .open(&uri, &creds)
        .map_err(|e| format!("no se pudo abrir el stream: {}", describe(&e)))?;
    let codec = stream.codec();
    let codec_name = match codec {
        Codec::H264 => "H.264",
        Codec::H265 => "H.265",
        Codec::Unsupported(_) => return Err("códec no soportado".to_string()),
    };
    let mut decoder: Box<dyn FrameDecoder> = match codec {
        Codec::H265 => {
            Box::new(De265Decoder::new().map_err(|_| "no se pudo crear el decodificador H.265")?)
        }
        _ => {
            Box::new(OpenH264Decoder::new().map_err(|_| "no se pudo crear el decodificador H.264")?)
        }
    };

    let cores = logical_cores();
    let start = Instant::now();
    let cpu_start = process_cpu_secs();
    let (mut window_start, mut window_cpu, mut window_frames) = (start, cpu_start, 0u32);
    let (mut total_frames, mut resolution) = (0u64, (0, 0));
    let mut cpu_samples = Vec::new();
    while start.elapsed() < Duration::from_secs(seconds) {
        let unit = stream
            .next_access_unit(READ_TIMEOUT)
            .map_err(|e| format!("se perdió el stream: {}", describe(&e)))?;
        if let Ok(Some(frame)) = decoder.decode(&unit) {
            resolution = (frame.width, frame.height);
            window_frames += 1;
            total_frames += 1;
        }
        let finished = start.elapsed() >= Duration::from_secs(seconds);
        if window_start.elapsed() >= REPORT_EVERY || (finished && window_frames > 0) {
            let wall = window_start.elapsed().as_secs_f64();
            let cpu_now = process_cpu_secs();
            let cpu = cpu_percent(cpu_now - window_cpu, wall, cores);
            cpu_samples.push(cpu);
            println!(
                "[{:>3} s] códec {codec_name}, {}x{}, {:.1} fps decodificados, CPU del proceso {:.1} %",
                start.elapsed().as_secs(),
                resolution.0,
                resolution.1,
                f64::from(window_frames) / wall,
                cpu
            );
            window_start = Instant::now();
            window_cpu = cpu_now;
            window_frames = 0;
        }
    }

    let wall = start.elapsed().as_secs_f64();
    let cpu_total = cpu_percent(process_cpu_secs() - cpu_start, wall, cores);
    let cpu_max = cpu_samples.iter().cloned().fold(0.0, f64::max);
    println!("\n== Resumen ==");
    println!(
        "Códec: {codec_name}, resolución {}x{}",
        resolution.0, resolution.1
    );
    println!(
        "Cuadros decodificados: {total_frames} en {wall:.1} s ({:.1} fps promedio)",
        total_frames as f64 / wall
    );
    println!(
        "CPU del proceso: {cpu_total:.1} % promedio, {cpu_max:.1} % máximo en una ventana de 5 s"
    );
    println!("Equipo: {}, {cores} núcleos lógicos", cpu_model());
    Ok(())
}

fn describe(error: &StreamError) -> &'static str {
    match error {
        StreamError::Unreachable => "cámara inalcanzable",
        StreamError::NotFound => "la ruta RTSP no existe",
        StreamError::OutsideLan => "destino fuera de la red local",
        StreamError::CredentialsRejected => "usuario o contraseña rechazados",
        StreamError::Timeout => "tiempo agotado",
        StreamError::UnsupportedCodec => "códec no soportado (solo H.264 y H.265)",
        StreamError::Closed => "conexión cerrada",
    }
}

#[cfg(windows)]
fn filetime_secs(t: &windows_sys::Win32::Foundation::FILETIME) -> f64 {
    let ticks = (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    ticks as f64 / 10_000_000.0
}

/// Tiempo de CPU (usuario + núcleo) consumido por este proceso, en segundos.
#[cfg(windows)]
fn process_cpu_secs() -> f64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: punteros a variables locales válidas; el seudo-handle del proceso no se cierra.
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    if ok == 0 {
        return 0.0;
    }
    filetime_secs(&kernel) + filetime_secs(&user)
}

#[cfg(windows)]
fn logical_cores() -> u32 {
    use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
    // SAFETY: SYSTEM_INFO es una estructura de enteros; GetSystemInfo la rellena entera.
    let mut info: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { GetSystemInfo(&mut info) };
    info.dwNumberOfProcessors.max(1)
}

#[cfg(windows)]
fn cpu_model() -> String {
    use windows_sys::Win32::System::Registry::{RegGetValueA, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let subkey = b"HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0\0";
    let value = b"ProcessorNameString\0";
    let mut buffer = [0u8; 256];
    let mut size = buffer.len() as u32;
    // SAFETY: cadenas terminadas en NUL y un búfer con su tamaño real en `size`.
    let status = unsafe {
        RegGetValueA(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return "CPU desconocida".to_string();
    }
    let len = buffer[..size as usize]
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(size as usize);
    String::from_utf8_lossy(&buffer[..len]).trim().to_string()
}

#[cfg(not(windows))]
fn process_cpu_secs() -> f64 {
    // /proc/self/stat: tras el nombre entre paréntesis, utime y stime son los campos 14 y 15 (ticks de 100 Hz).
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
        return 0.0;
    };
    let Some(rest) = stat.rsplit_once(')').map(|(_, rest)| rest) else {
        return 0.0;
    };
    let fields: Vec<&str> = rest.split_whitespace().collect();
    let ticks = |i: usize| {
        fields
            .get(i)
            .and_then(|f| f.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    (ticks(11) + ticks(12)) / 100.0
}

#[cfg(not(windows))]
fn logical_cores() -> u32 {
    std::thread::available_parallelism().map_or(1, |n| n.get() as u32)
}

#[cfg(not(windows))]
fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|info| {
            info.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split_once(':'))
                .map(|(_, name)| name.trim().to_string())
        })
        .unwrap_or_else(|| "CPU desconocida".to_string())
}
