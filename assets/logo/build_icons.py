"""Genera los íconos de la app a partir de los SVG de la mascota (requiere rsvg-convert).

  crates/nvr-app/assets/kuki.ico         16/24/32 px desde la versión chica, 48/64/128/256 desde la completa (PNG dentro del ICO)
  crates/nvr-app/assets/kuki-window.png  64 px de la versión chica: ícono de la ventana (egui la escala a 16/32)
  assets/logo/kuki-mascota-512.png  para el README y redes

Uso: python3 assets/logo/build_icons.py
"""
import pathlib, struct, subprocess, tempfile

HERE = pathlib.Path(__file__).resolve().parent
ICON = HERE.parent.parent / "crates" / "nvr-app" / "assets"
FULL, SMALL = HERE / "kuki-mascota.svg", HERE / "kuki-mascota-chica.svg"

def render(svg, size, out):
    subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), str(svg), "-o", str(out)], check=True)
    return pathlib.Path(out).read_bytes()

def ico(entries):
    """entries: [(size, png_bytes)] -> bytes de un .ico con imágenes PNG."""
    head = struct.pack("<HHH", 0, 1, len(entries))
    offset, dirs, data = 6 + 16 * len(entries), b"", b""
    for size, png in entries:
        dim = 0 if size >= 256 else size
        dirs += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset + len(data))
        data += png
    return head + dirs + data

def main():
    ICON.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        entries = [(s, render(SMALL if s <= 32 else FULL, s, f"{tmp}/{s}.png")) for s in (16, 24, 32, 48, 64, 128, 256)]
    (ICON / "kuki.ico").write_bytes(ico(entries))
    render(SMALL, 64, ICON / "kuki-window.png")
    render(FULL, 512, HERE / "kuki-mascota-512.png")
    print("listo:", ICON / "kuki.ico", ICON / "kuki-window.png", HERE / "kuki-mascota-512.png")

if __name__ == "__main__":
    main()
