"""Genera la mascota de kuki (yorkie de frente, estilo ilustrado) como SVG.

Las formas se describen como la mitad izquierda (de arriba al centro inferior) y se reflejan en x = 256.
Puntos marcados con '!' son puntas (tangente cero, esquina de mechón)."""
import sys

W = 512
C = W / 2

def pts(spec):
    out = []
    for p in spec.split():
        sharp = p.endswith('!')
        x, y = p.rstrip('!').split(',')
        out.append((float(x), float(y), sharp))
    return out

def mirror_loop(half):
    """half: puntos de arriba-centro a abajo-centro por la izquierda -> lazo cerrado completo."""
    right = [(W - x, y, s) for x, y, s in reversed(half[1:-1])]
    return half + right

def mirror(points):
    return [(W - x, y, s) for x, y, s in points]

def smooth(points, closed=True, k=0.5):
    n = len(points)
    def P(i):
        return points[i % n] if closed else points[max(0, min(n - 1, i))]
    def T(i):
        x, y, s = P(i)
        if s or (not closed and i in (0, n - 1)):
            return 0.0, 0.0
        a, b = P(i - 1), P(i + 1)
        return (b[0] - a[0]) * k / 3, (b[1] - a[1]) * k / 3
    d = f"M{P(0)[0]:.1f} {P(0)[1]:.1f}"
    segs = n if closed else n - 1
    for i in range(segs):
        p0, p1 = P(i), P(i + 1)
        t0, t1 = T(i), T(i + 1)
        d += (f" C{p0[0]+t0[0]:.1f} {p0[1]+t0[1]:.1f} {p1[0]-t1[0]:.1f} {p1[1]-t1[1]:.1f}"
              f" {p1[0]:.1f} {p1[1]:.1f}")
    return d + (" Z" if closed else "")

INK = "#1B161F"
PAL = dict(steel="#3A4352", steel_hi="#5B6880", steel_dk="#2A303B",
           tan="#C47A32", tan_hi="#E3A452", tan_lt="#F0C77E", tan_dk="#9A5A24",
           iris="#7A4524", nose="#22252D", nose_hi="#6A7384", white="#FFFFFF")

# --- formas (mitad izquierda) ---
TOP = "256,114 242,114 230,94! 216,120 196,110! 178,136 150,164 131,200 122,240 "
HEAD = pts(TOP + "114,270 102,298! 120,302 108,336! 130,336 122,370! 148,368 146,402! "
           "176,400 182,432! 208,424 220,456! 240,444 256,470!")
EAR = pts("214,132 176,92! 116,34! 108,120 140,200!")              # lazo propio, no se refleja
EAR_IN = pts("198,140 168,104 128,62! 124,118 148,186!")
CAP = pts(TOP +
          "136,270 140,302! 160,288 172,320! 190,300 208,324! 226,304 244,318! 256,306")
MUZZLE = pts("256,306 226,312 206,334 200,364 208,394 228,410 256,416")

def strokes(paths, color, w):
    return "".join(f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{w}" '
                   f'stroke-linecap="round" stroke-linejoin="round"/>' for d in paths)

def both(d_left):
    """Refleja una lista de trazos abiertos dados como 'x,y x,y ...'."""
    out = []
    for spec in d_left:
        p = pts(spec)
        out += [smooth(p, closed=False), smooth(mirror(p), closed=False)]
    return out

def eye(cx, cy, flip, small=False):
    hx = -7
    if small:
        return (f'<ellipse cx="{cx}" cy="{cy}" rx="38" ry="35" fill="{INK}"/>'
                f'<circle cx="{cx}" cy="{cy+1}" r="25" fill="{PAL["iris"]}"/>'
                f'<circle cx="{cx-6}" cy="{cy-8}" r="10" fill="{PAL["white"]}"/>')
    return (f'<ellipse cx="{cx}" cy="{cy}" rx="32" ry="29" fill="{INK}"/>'
            f'<circle cx="{cx}" cy="{cy+1}" r="22" fill="{PAL["iris"]}"/>'
            f'<circle cx="{cx}" cy="{cy+2}" r="12" fill="{INK}"/>'
            f'<circle cx="{cx+hx}" cy="{cy-9}" r="8" fill="{PAL["white"]}"/>'
            f'<circle cx="{cx+10}" cy="{cy+9}" r="3.5" fill="{PAL["white"]}"/>')

def svg(small=False):
    head = smooth(mirror_loop(HEAD))
    ear_l, ear_r = smooth(EAR), smooth(mirror(EAR))
    earin_l, earin_r = smooth(EAR_IN), smooth(mirror(EAR_IN))
    cap = smooth(mirror_loop(CAP))
    muzzle = smooth(mirror_loop(MUZZLE))
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {W}">',
         '<title>kuki - mascota</title>']
    # contorno exterior grueso (sticker)
    for d in (ear_l, ear_r, head):
        o.append(f'<path d="{d}" fill="{INK}" stroke="{INK}" stroke-width="30" stroke-linejoin="round"/>')
    # orejas
    for d in (ear_l, ear_r):
        o.append(f'<path d="{d}" fill="{PAL["steel_dk"]}" stroke="{INK}" stroke-width="6" stroke-linejoin="round"/>')
    for d in (earin_l, earin_r):
        o.append(f'<path d="{d}" fill="{PAL["tan_dk"]}"/>')
    small or o.append(strokes(both(["188,146 152,104 132,80", "176,160 146,124 130,104"]), PAL["tan"], 5))
    # cabeza base (fuego), gorro gris acerado
    o.append(f'<path d="{head}" fill="{PAL["tan"]}" stroke="{INK}" stroke-width="6" stroke-linejoin="round"/>')
    o.append(f'<path d="{cap}" fill="{PAL["steel"]}" stroke="{INK}" stroke-width="6" stroke-linejoin="round"/>')
    small or o.append(strokes(both(["250,132 232,168 214,206", "236,130 204,160 184,214",
                           "214,136 178,168 160,232", "190,150 158,190 146,250"]), PAL["steel_hi"], 5))
    # mejillas: mechones claros
    small or o.append(strokes(both(["158,302 142,330 136,346", "168,342 156,368 152,382",
                           "190,392 186,414 188,424"]), PAL["tan_hi"], 5))
    # ojos
    o.append(eye(194, 258, False, True) + eye(318, 258, True, True) if small else eye(198, 260, False) + eye(314, 260, True))
    # hocico
    o.append(f'<path d="{muzzle}" fill="{PAL["tan_hi"]}"/>')
    small or o.append(strokes(both(["238,372 214,388 202,406", "240,386 224,404 216,424"]), PAL["tan"], 4.5))
    small or o.append(strokes(both(["244,430 238,452 232,462"]) + [smooth(pts("256,428 256,468!"), closed=False)],
                     PAL["tan_lt"], 5))
    # nariz
    nose = smooth(pts("256,318 286,320! 294,334 280,352 256,362! 232,352 218,334 226,320!"))
    o.append(f'<path d="{nose}" fill="{PAL["nose"]}" stroke="{INK}" stroke-width="5" stroke-linejoin="round"/>')
    o.append(f'<path d="M238 326 Q256 318 274 326 Q256 332 238 326 Z" fill="{PAL["nose_hi"]}"/>')
    # boca
    o.append(strokes(["M256 362 L256 382", "M256 382 Q246 392 234 388", "M256 382 Q266 392 278 388"], INK, 5))
    o.append('</svg>')
    return "\n".join(o)

if __name__ == "__main__":
    small = "--small" in sys.argv
    args = [a for a in sys.argv[1:] if a != "--small"]
    out = args[0] if args else "kuki-mascota.svg"
    open(out, "w").write(svg(small))
    print("wrote", out)
