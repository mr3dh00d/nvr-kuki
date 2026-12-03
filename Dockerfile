FROM rust:1.77.2-bookworm

RUN apt-get update && apt-get install -y --no-install-recommends \
        mingw-w64 g++-mingw-w64-x86-64 nasm cmake pkg-config make \
        binutils-mingw-w64-x86-64 ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    # Hilos POSIX: libstdc++ estatico (openh264) y std de Rust lo necesitan
    && update-alternatives --set x86_64-w64-mingw32-gcc /usr/bin/x86_64-w64-mingw32-gcc-posix \
    && update-alternatives --set x86_64-w64-mingw32-g++ /usr/bin/x86_64-w64-mingw32-g++-posix

# Fuerza libstdc++ estatico (sin libstdc++-6.dll junto al exe): se quita el import lib dinamico
RUN rm -f /usr/lib/gcc/x86_64-w64-mingw32/*/libstdc++.dll.a \
    && rm -f /usr/x86_64-w64-mingw32/lib/libwinpthread.dll.a /usr/x86_64-w64-mingw32/lib/libpthread.dll.a

RUN rustup toolchain list >/dev/null \
    && rustup target add x86_64-pc-windows-gnu \
    && rustup component add rustfmt clippy

# CARGO_HOME y CARGO_TARGET_DIR en volumenes con permisos abiertos (el contenedor corre como el usuario del host)
ENV CARGO_HOME=/cargo \
    CARGO_TARGET_DIR=/target \
    CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc \
    CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++ \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
RUN mkdir -p /cargo /target && chmod 777 /cargo /target

# cargo-mutants 24.11.2 declara MSRV 1.74 (<= 1.77.2). Se instala en /usr/local/bin y no en /cargo/bin,
# porque /cargo es un volumen con nombre que taparia el binario de la imagen.
RUN cargo install cargo-mutants --locked --version 24.11.2 --root /usr/local
ENV PATH=/cargo/bin:$PATH
WORKDIR /workspace
