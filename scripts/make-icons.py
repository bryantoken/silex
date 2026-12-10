"""Gera a logo e os ícones do Silex.

A geometria vive aqui: um estilhaço de sílex com duas faces (a da direita na
sombra) sobre um squircle azul, no estilo dos ícones do iOS. O script escreve:
  src/lib/logo.ts        caminhos SVG usados pelo componente Logo
  assets/logo.svg        logo em vetor
  assets/icon.png (1024) e static/favicon.png
  src-tauri/icons/*      com --ico: icon.ico (16..256) e os PNGs pequenos.
                         Antes, rode `pnpm tauri icon assets/icon.png` para os
                         demais formatos (icns, Square*, ios, android).

Cada tamanho é desenhado em 8x e reduzido, nítido em 16/24/32 px.

Uso: python scripts/make-icons.py [--ico]
"""
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent

# Degradê do fundo (de cima para baixo) e sombra da face direita
TOP, BOTTOM = (90, 162, 255), (31, 95, 224)
FACE_SHADE = 0.16

# Estilhaço: vértices em 1024x1024 (luz vindo do alto à esquerda), raio dos cantos
# e os vértices onde a aresta divide as duas faces.
SHARD = [(566, 236), (772, 548), (470, 812), (262, 452)]
SHARD_RADIUS = 56
SPLIT = (0, 2)
GLYPH_SCALE = 1.1  # em relação ao desenho acima, para o tamanho padrão do ícone


def squircle(n=5.5, steps=256):
    """Superelipse |x|^n + |y|^n = 1 ocupando o quadro inteiro (cantos contínuos do iOS)."""
    pts = []
    for k in range(steps):
        t = 2 * math.pi * k / steps
        c, s = math.cos(t), math.sin(t)
        x = math.copysign(abs(c) ** (2 / n), c)
        y = math.copysign(abs(s) ** (2 / n), s)
        pts.append((512 + 512 * x, 512 + 512 * y))
    return pts


def arcs(pts, r, steps=12):
    """Um arco por vértice: o polígono com os cantos arredondados."""
    out = []
    n = len(pts)
    for i in range(n):
        p0, p1, p2 = pts[i - 1], pts[i], pts[(i + 1) % n]
        v1 = (p0[0] - p1[0], p0[1] - p1[1])
        v2 = (p2[0] - p1[0], p2[1] - p1[1])
        l1, l2 = math.hypot(*v1), math.hypot(*v2)
        u1, u2 = (v1[0] / l1, v1[1] / l1), (v2[0] / l2, v2[1] / l2)
        ang = math.acos(max(-1.0, min(1.0, u1[0] * u2[0] + u1[1] * u2[1])))
        t = min(r / math.tan(ang / 2), l1 * 0.45, l2 * 0.45)
        rr = t * math.tan(ang / 2)
        a = (p1[0] + u1[0] * t, p1[1] + u1[1] * t)
        b = (p1[0] + u2[0] * t, p1[1] + u2[1] * t)
        bis = (u1[0] + u2[0], u1[1] + u2[1])
        bl = math.hypot(*bis)
        d = rr / math.sin(ang / 2)
        c = (p1[0] + bis[0] / bl * d, p1[1] + bis[1] / bl * d)
        sa = math.atan2(a[1] - c[1], a[0] - c[0])
        da = math.atan2(b[1] - c[1], b[0] - c[0]) - sa
        da = (da + math.pi) % (2 * math.pi) - math.pi
        out.append([(c[0] + rr * math.cos(sa + da * k / steps), c[1] + rr * math.sin(sa + da * k / steps)) for k in range(steps + 1)])
    return out


def glyph(scale):
    """Contorno do estilhaço e a face na sombra, centrados e escalados."""
    xs, ys = [p[0] for p in SHARD], [p[1] for p in SHARD]
    cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    pts = [(512 + (x - cx) * scale, 512 + (y - cy) * scale) for x, y in SHARD]
    a = arcs(pts, SHARD_RADIUS * scale)
    outline = [p for arc in a for p in arc]
    i, j = SPLIT
    half = lambda arc: len(arc) // 2
    face = a[i][half(a[i]):]
    k = (i + 1) % len(a)
    while k != j:
        face += a[k]
        k = (k + 1) % len(a)
    face += a[j][: half(a[j]) + 1]
    return outline, face


def d(points):
    return "M" + " ".join(f"{x:.1f} {y:.1f}" for x, y in points) + "Z"


def hexc(c):
    return "#" + "".join(f"{v:02x}" for v in c)


def render(size, scale=GLYPH_SCALE):
    s = 8
    n = size * s
    k = n / 1024
    tile = [(x * k, y * k) for x, y in squircle()]
    outline, face = (([(x * k, y * k) for x, y in p]) for p in glyph(scale))

    grad = Image.new("RGBA", (n, n))
    gd = ImageDraw.Draw(grad)
    for y in range(n):
        t = y / (n - 1)
        gd.line([(0, y), (n, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(TOP, BOTTOM)) + (255,))
    mask = Image.new("L", (n, n), 0)
    ImageDraw.Draw(mask).polygon(tile, fill=255)
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    img.paste(grad, (0, 0), mask)

    d_ = ImageDraw.Draw(img)
    d_.polygon(outline, fill=(255, 255, 255, 255))
    shade = Image.new("L", (n, n), 0)
    ImageDraw.Draw(shade).polygon(face, fill=round(255 * FACE_SHADE))
    dark = Image.new("RGBA", (n, n), (0, 0, 0, 255))
    img = Image.composite(dark, img, shade)
    # A composição acima escurece só dentro da face; recupera a transparência fora do squircle
    img.putalpha(mask)
    return img.resize((size, size), Image.LANCZOS)


def write_sources():
    outline, face = glyph(GLYPH_SCALE)
    tile = d(squircle(steps=96))
    (ROOT / "src/lib/logo.ts").write_text(
        f"""// Logo do Silex: estilhaço de sílex com duas faces sobre um squircle azul.
// Gerado por scripts/make-icons.py (edite a geometria lá e rode o script).

export const LOGO_TILE = "{tile}";
export const LOGO_SHARD = "{d(outline)}";
export const LOGO_FACE = "{d(face)}";
export const LOGO_TOP = "{hexc(TOP)}";
export const LOGO_BOTTOM = "{hexc(BOTTOM)}";
export const LOGO_FACE_SHADE = {FACE_SHADE};
""",
        encoding="utf-8",
    )
    (ROOT / "assets/logo.svg").write_text(
        f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <!-- Silex. Gerado por scripts/make-icons.py -->
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="{hexc(TOP)}" />
      <stop offset="1" stop-color="{hexc(BOTTOM)}" />
    </linearGradient>
  </defs>
  <path d="{tile}" fill="url(#bg)" />
  <path d="{d(outline)}" fill="#ffffff" />
  <path d="{d(face)}" fill="#000000" fill-opacity="{FACE_SHADE}" />
</svg>
""",
        encoding="utf-8",
    )


def small_scale(z):
    # Nos tamanhos pequenos o estilhaço cresce um pouco para continuar legível
    return GLYPH_SCALE * (1.12 if z <= 32 else 1.06 if z <= 64 else 1.0)


if "--ico" in sys.argv:
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    frames = [render(z, small_scale(z)) for z in sizes]
    frames[-1].save(ROOT / "src-tauri/icons/icon.ico", sizes=[(z, z) for z in sizes], append_images=frames[:-1])
    for z, name in [(32, "32x32.png"), (64, "64x64.png"), (128, "128x128.png"), (256, "128x128@2x.png")]:
        render(z, small_scale(z)).save(ROOT / "src-tauri/icons" / name)
    print("icon.ico e PNGs pequenos regenerados")
else:
    write_sources()
    render(1024).save(ROOT / "assets/icon.png")
    render(64, small_scale(64)).save(ROOT / "static/favicon.png")
    print("src/lib/logo.ts, assets/logo.svg, assets/icon.png e static/favicon.png gerados")
