//! Compila libde265 (vendorizado en `third_party/libde265`) como biblioteca estática con `cc`.
//! Sin CMake, sin encoder, sin herramientas, sin hilos de trabajo propios del decodificador.

use std::env;
use std::fs;
use std::path::PathBuf;

const SOURCES: &[&str] = &[
    "alloc_pool",
    "bitstream",
    "cabac",
    "contextmodel",
    "de265",
    "deblock",
    "decctx",
    "dpb",
    "fallback-dct",
    "fallback-motion",
    "fallback",
    "image-io",
    "image",
    "intrapred",
    "md5",
    "motion",
    "nal-parser",
    "nal",
    "pps",
    "quality",
    "refpic",
    "sao",
    "scan",
    "sei",
    "slice",
    "sps",
    "threads",
    "transform",
    "util",
    "visualize",
    "vps",
    "vui",
];
const SSE_SOURCES: &[&str] = &["sse", "sse-dct", "sse-motion"];

/// Versión vendorizada (third_party/libde265/VERSION): 1.0.19 -> 0x01001300 (BCD por componente).
const VERSION: &str = "1.0.19";
const NUMERIC_VERSION: &str = "0x01001300";

fn main() {
    let root =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../third_party/libde265");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let sse = arch == "x86_64";

    // config.h y libde265/de265-version.h mínimos (en el build original los genera CMake).
    let mut config = String::new();
    if os != "windows" {
        config.push_str(
            "#define HAVE_MALLOC_H 1\n#define HAVE_POSIX_MEMALIGN 1\n#define HAVE_ALLOCA_H 1\n",
        );
    }
    if sse {
        config.push_str("#define HAVE_SSE4_1 1\n");
    }
    fs::write(out.join("config.h"), config).unwrap();
    fs::create_dir_all(out.join("libde265")).unwrap();
    fs::write(
        out.join("libde265/de265-version.h"),
        format!(
            "#ifndef LIBDE265_VERSION_H\n#define LIBDE265_VERSION_H\n\
             #define LIBDE265_NUMERIC_VERSION {NUMERIC_VERSION}\n#define LIBDE265_VERSION \"{VERSION}\"\n#endif\n"
        ),
    )
    .unwrap();

    let base = |build: &mut cc::Build| {
        build
            .include(&out)
            .include(&root)
            .include(root.join("libde265"))
            .define("HAVE_CONFIG_H", None)
            .define("LIBDE265_STATIC_BUILD", None)
            .define("DE265_LOG_ERROR", None)
            .warnings(false)
            .extra_warnings(false);
    };

    let mut generic = cc::Build::new();
    base(&mut generic);
    generic.cpp(true).std("c++17");
    for name in SOURCES {
        generic.file(root.join("libde265").join(format!("{name}.cc")));
    }
    generic.compile("de265");

    if sse {
        // libde265 elige las rutas SSE en tiempo de ejecución por cpuid; solo estos archivos llevan -msse4.1.
        let mut simd = cc::Build::new();
        base(&mut simd);
        simd.cpp(true).std("c++17").flag("-msse4.1");
        for name in SSE_SOURCES {
            simd.file(root.join("libde265/x86").join(format!("{name}.cc")));
        }
        simd.compile("de265_sse");
    }

    if os == "windows" {
        // Variable de condición de Win32 que libde265 usa en MinGW (threads.h).
        let mut win = cc::Build::new();
        base(&mut win);
        win.file(root.join("extra/win32cond.c"))
            .compile("de265_win32cond");
    }

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", root.display());
}
