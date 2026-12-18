"""Gera a logo e os ícones do Silex.

A geometria vive aqui: uma pena de tinteiro em duas faces (a esquerda na luz, a
direita na sombra), com a linha do ombro, a fenda e o furo recortados. Tudo
monocromático. O script escreve:
  src/lib/logo.ts        caminhos SVG e cores usados pelo componente Logo
  assets/logo.svg        logo em vetor (ícone com fundo)
  assets/icon.png (1024) e static/favicon.png
  src/lib/assets/logo-pena-tema-escuro.png  pena clara, sem fundo (para o tema escuro)
  src/lib/assets/logo-pena-tema-claro.png   pena escura, sem fundo (para o tema claro)
  src-tauri/icons/*      com --ico: icon.ico (16..256) e os PNGs pequenos.
                         Antes, rode `pnpm tauri icon assets/icon.png` para os
                         demais formatos (icns, Square*, ios, android).

Cada tamanho é desenhado em 8x (4x acima de 256 px) e reduzido, nítido em 16/24/32 px.

Uso: python scripts/make-icons.py [--ico]

Histórico de mudanças
---------------------
2026-12-18  A logo troca o estilhaço azul pela pena de tinteiro monocromática.
            - Geometria nova: a pena é descrita em coordenadas próprias (caixa de
              400 px, ponta embaixo) e levada ao quadro de 1024 por NIB_CENTER e
              NIB_SCALE. Retas e curvas (Q, C) viram polígonos só na hora de
              rasterizar; os SVGs saem com as curvas de verdade.
            - Cores: fundo ardósia em degradê (BG_TOP → BG_BOTTOM) e duas paletas
              da pena, clara (sobre fundo escuro) e escura (sobre fundo claro).
              Cada face tem seu degradê, como no SVG (objectBoundingBox).
            - A fenda e o furo agora são recortes (transparência), não pintura,
              para mostrar o fundo que estiver atrás. Nos tamanhos pequenos eles
              engrossam (small_detail) para não sumirem.
            - Memória: os degradês são calculados só na caixa de cada face, em
              uint8, e o ícone de 1024 é desenhado em 4x (supersample), não 8x.
              Em 8x com arrays do quadro inteiro o processo estourava a memória.
            - Novos PNGs sem fundo da pena, um por tema, para a tela padrão, o
              topo do trilho, os cofres e o Início (Logo com `glyph`).
            - Nome "silex" em curvas (WORDMARK), igual ao do artefato da logo
              (Geist 500, -0.04em), exportado em logo.ts para o topo do app.
            - Saíram squircle azul, SHARD, SPLIT, FACE_SHADE e a função arcs(),
              que só serviam ao estilhaço.
"""
import sys
from pathlib import Path
import math

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent

# Fundo do ícone (de cima para baixo)
BG_TOP, BG_BOTTOM = (0x2A, 0x30, 0x35), (0x16, 0x19, 0x1C)

# Paletas da pena: luz, meio-tom, sombra e a cor da linha do ombro
NIB_LIGHT = {"light": (0xFF, 0xFF, 0xFF), "mid": (0xC9, 0xCE, 0xD3), "shade": (0x7D, 0x85, 0x8C), "line": (0x1E, 0x23, 0x27)}
NIB_DARK = {"light": (0x4A, 0x52, 0x5A), "mid": (0x2B, 0x31, 0x36), "shade": (0x0F, 0x12, 0x14), "line": (0xF3, 0xF4, 0xF5)}
SHOULDER_OPACITY = 0.35

# Pena em coordenadas próprias (caixa de 400, ponta embaixo). Comandos: M, L, Q, C.
NIB_LEFT = [("M", (200, 346)), ("C", (187, 302), (138, 252), (135, 198)), ("L", (145, 90)), ("Q", (172, 82), (200, 80))]
NIB_RIGHT = [("M", (200, 346)), ("C", (213, 302), (262, 252), (265, 198)), ("L", (255, 90)), ("Q", (228, 82), (200, 80))]
SHOULDER = [("M", (135, 198)), ("Q", (200, 172), (265, 198))]
SHOULDER_WIDTH = 3
SLIT = ((200, 346), (200, 214))
SLIT_WIDTH = 5
HOLE = ((200, 208), 11)

# Nome "silex": Geist Medium (500), espaçamento -0.04em, minúsculas, em curvas
# (não depende da fonte instalada). Tirado do artefato da logo; caixa em unidades
# de 100 = 1em, linha de base em y=0.
WORDMARK = "M28.0 1.2Q16.4 1.2 10.6 -3.9Q4.8 -8.9 4.2 -16.8L15.1 -17.3Q15.8 -12.9 18.7 -10.3Q21.6 -7.7 28.0 -7.7Q33.0 -7.7 35.7 -9.3Q38.3 -10.9 38.3 -14.4Q38.3 -16.4 37.4 -17.7Q36.5 -19.0 33.9 -20.0Q31.3 -20.9 26.2 -21.8Q18.4 -23.3 14.1 -25.4Q9.7 -27.4 7.9 -30.5Q6.1 -33.5 6.1 -37.9Q6.1 -45.1 11.6 -49.8Q17.1 -54.4 27.5 -54.4Q34.8 -54.4 39.5 -52.0Q44.2 -49.5 46.6 -45.5Q49.0 -41.5 49.5 -36.9L38.6 -36.3Q38.3 -40.1 35.8 -42.8Q33.2 -45.5 27.3 -45.5Q22.1 -45.5 19.6 -43.5Q17.1 -41.5 17.1 -38.3Q17.1 -34.8 19.5 -33.1Q21.8 -31.3 28.3 -30.3Q36.4 -29.0 41.0 -27.0Q45.5 -24.9 47.4 -21.9Q49.3 -18.8 49.3 -14.5Q49.3 -7.0 43.4 -2.9Q37.5 1.2 28.0 1.2Z M57.2 0.0V-53.2H67.8V0.0ZM57.0 -60.9V-71.5H68.0V-60.9Z M90.4 0.0Q85.1 0.0 82.0 -2.7Q78.8 -5.4 78.8 -11.3V-71.0H89.4V-12.3Q89.4 -8.7 93.1 -8.7H97.3V0.0Z M124.9 1.2Q117.1 1.2 111.5 -2.2Q105.8 -5.7 102.8 -11.9Q99.7 -18.2 99.7 -26.6Q99.7 -35.0 102.8 -41.2Q105.8 -47.5 111.4 -51.0Q117.0 -54.4 124.6 -54.4Q131.8 -54.4 137.3 -51.1Q142.8 -47.7 145.9 -41.4Q148.9 -35.1 148.9 -26.2V-23.5H110.7Q111.1 -15.7 114.9 -11.8Q118.6 -7.9 125.0 -7.9Q129.7 -7.9 132.8 -10.1Q135.8 -12.2 137.1 -16.0L148.1 -15.3Q146.0 -7.8 139.9 -3.3Q133.7 1.2 124.9 1.2ZM110.7 -31.5H137.7Q137.2 -38.6 133.6 -42.0Q130.0 -45.4 124.6 -45.4Q118.9 -45.4 115.3 -41.9Q111.6 -38.3 110.7 -31.5Z M153.8 0.0 173.1 -27.2 154.6 -53.2H166.4L179.5 -34.1L192.2 -53.2H204.3L186.0 -27.0L205.1 0.0H193.3L179.6 -20.3L165.8 0.0Z"
WORDMARK_VIEWBOX = "4 -72 201.5 73.5"

# Centro da caixa da pena e escala até o quadro de 1024 do ícone
NIB_CENTER = (200, 213)
NIB_SCALE = 2.355  # a pena ocupa ~61% da altura do ícone


def squircle(n=5.0, steps=256):
    """Superelipse |x|^n + |y|^n = 1 ocupando o quadro inteiro (cantos contínuos)."""
    pts = []
    for k in range(steps):
        t = 2 * math.pi * k / steps
        c, s = math.cos(t), math.sin(t)
        x = math.copysign(abs(c) ** (2 / n), c)
        y = math.copysign(abs(s) ** (2 / n), s)
        pts.append((512 + 512 * x, 512 + 512 * y))
    return pts


def mapper(scale=1.0, center=(512, 512), k=1.0):
    """Leva um ponto da caixa da pena para o quadro final (k = pixels por unidade de 1024)."""
    s = NIB_SCALE * scale
    return lambda p: ((center[0] + (p[0] - NIB_CENTER[0]) * s) * k, (center[1] + (p[1] - NIB_CENTER[1]) * s) * k)


def flatten(cmds, f, steps=24):
    """Polígono de um caminho (curvas amostradas), já no quadro final."""
    pts, cur = [], None
    for c in cmds:
        if c[0] in ("M", "L"):
            cur = c[1]
            pts.append(f(cur))
        elif c[0] == "Q":
            p0, p1, p2 = cur, c[1], c[2]
            for i in range(1, steps + 1):
                t = i / steps
                pts.append(f(tuple((1 - t) ** 2 * a + 2 * (1 - t) * t * b + t * t * d for a, b, d in zip(p0, p1, p2))))
            cur = p2
        elif c[0] == "C":
            p0, p1, p2, p3 = cur, c[1], c[2], c[3]
            for i in range(1, steps + 1):
                t = i / steps
                pts.append(f(tuple((1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t * t * d + t ** 3 * e for a, b, d, e in zip(p0, p1, p2, p3))))
            cur = p3
    return pts


def svg_d(cmds, f, close=True):
    """Caminho SVG com as curvas preservadas, no quadro de 1024."""
    out = []
    for c in cmds:
        pts = " ".join(f"{x:.1f} {y:.1f}" for x, y in (f(p) for p in c[1:]))
        out.append(f"{c[0]}{pts}")
    return " ".join(out) + ("Z" if close else "")


def hexc(c):
    return "#" + "".join(f"{v:02x}" for v in c)


def gradient_fill(n, poly, c0, c1, vec):
    """Degradê linear no espaço da caixa do polígono (como objectBoundingBox no SVG).

    Calcula só dentro da caixa do polígono, em uint8, para caber na memória."""
    xs, ys = [p[0] for p in poly], [p[1] for p in poly]
    x0, y0 = int(math.floor(min(xs))), int(math.floor(min(ys)))
    x1, y1 = int(math.ceil(max(xs))) + 1, int(math.ceil(max(ys))) + 1
    w, h = max(1.0, max(xs) - min(xs)), max(1.0, max(ys) - min(ys))
    u = ((np.arange(x0, x1, dtype=np.float32) - min(xs)) / w)[None, :]
    v = ((np.arange(y0, y1, dtype=np.float32) - min(ys)) / h)[:, None]
    t = np.clip((u * vec[0] + v * vec[1]) / (vec[0] ** 2 + vec[1] ** 2), 0, 1)
    chans = [np.round(a + (b - a) * t).astype(np.uint8) for a, b in zip(c0, c1)]
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    img.paste(Image.merge("RGB", [Image.fromarray(c) for c in chans]).convert("RGBA"), (x0, y0))
    mask = Image.new("L", (n, n), 0)
    ImageDraw.Draw(mask).polygon(poly, fill=255)
    return img, mask


def small_detail(z):
    # Fenda, furo e ombro engrossam nos tamanhos pequenos para continuarem visíveis
    return 2.2 if z <= 32 else 1.4 if z <= 64 else 1.0


def nib_layer(n, f, pal, unit, detail=1.0):
    """A pena sozinha, com fundo transparente, num quadro de n px."""
    layer = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    left, right = flatten(NIB_LEFT, f), flatten(NIB_RIGHT, f)
    # base no meio-tom, para não sobrar fresta entre as faces
    base = Image.new("L", (n, n), 0)
    ImageDraw.Draw(base).polygon(left + right[::-1], fill=255)
    layer.paste(Image.new("RGBA", (n, n), pal["mid"] + (255,)), (0, 0), base)
    for poly, c0, c1, vec in ((left, pal["light"], pal["mid"], (0.6, 1)), (right, pal["mid"], pal["shade"], (0.4, 1))):
        img, mask = gradient_fill(n, poly, c0, c1, vec)
        layer.paste(img, (0, 0), mask)
    # linha do ombro, só por dentro da pena
    line = Image.new("L", (n, n), 0)
    ImageDraw.Draw(line).line(flatten(SHOULDER, f), fill=round(255 * SHOULDER_OPACITY), width=max(1, round(SHOULDER_WIDTH * unit * detail)))
    line = Image.fromarray(np.minimum(np.array(line), np.array(base)))
    layer = Image.composite(Image.new("RGBA", (n, n), pal["line"] + (255,)), layer, line)
    layer.putalpha(base)
    # fenda e furo recortados
    cut = Image.new("L", (n, n), 0)
    cd = ImageDraw.Draw(cut)
    cd.line([f(SLIT[0]), f(SLIT[1])], fill=255, width=max(1, round(SLIT_WIDTH * unit * detail)))
    (hx, hy), r = f(HOLE[0]), HOLE[1] * unit * detail
    cd.ellipse([hx - r, hy - r, hx + r, hy + r], fill=255)
    alpha = np.minimum(np.array(layer.getchannel("A")), 255 - np.array(cut))
    layer.putalpha(Image.fromarray(alpha.astype(np.uint8)))
    return layer


def supersample(size):
    # 8x deixa os pequenos nítidos; nos grandes 4x basta e cabe na memória
    return 8 if size <= 256 else 4


def render(size, scale=1.0, detail=1.0):
    """Ícone com fundo (squircle ardósia) e a pena clara."""
    s = supersample(size)
    n = size * s
    k = n / 1024
    tile = [(x * k, y * k) for x, y in squircle()]
    t = np.linspace(0, 1, n, dtype=np.float32)
    col = [Image.fromarray(np.round(a + (b - a) * t).astype(np.uint8)[:, None]).resize((n, n), Image.NEAREST) for a, b in zip(BG_TOP, BG_BOTTOM)]
    bg = Image.merge("RGB", col).convert("RGBA")
    mask = Image.new("L", (n, n), 0)
    ImageDraw.Draw(mask).polygon(tile, fill=255)
    bg.putalpha(mask)
    f = mapper(scale, k=k)
    img = Image.alpha_composite(bg, nib_layer(n, f, NIB_LIGHT, NIB_SCALE * scale * k, detail))
    return img.resize((size, size), Image.LANCZOS)


def render_glyph(size, pal):
    """Só a pena, sem fundo, ocupando a altura do quadro (com uma margem mínima)."""
    s = supersample(size)
    n = size * s
    span = 346 - 80  # altura da pena na caixa própria
    scale = (n * 0.96) / (span * NIB_SCALE)
    f = mapper(scale / (n / 1024), center=(512, 512), k=n / 1024)
    img = nib_layer(n, f, pal, NIB_SCALE * scale)
    return img.resize((size, size), Image.LANCZOS)


def write_sources():
    f = mapper()
    tile = " ".join(f"{x:.1f} {y:.1f}" for x, y in squircle(steps=96))
    left, right = svg_d(NIB_LEFT, f), svg_d(NIB_RIGHT, f)
    shoulder = svg_d(SHOULDER, f, close=False)
    (sx0, sy0), (sx1, sy1) = f(SLIT[0]), f(SLIT[1])
    (hx, hy), hr = f(HOLE[0]), HOLE[1] * NIB_SCALE
    sw, lw = SLIT_WIDTH * NIB_SCALE, SHOULDER_WIDTH * NIB_SCALE
    slit = f"M{sx0:.1f} {sy0:.1f} L{sx1:.1f} {sy1:.1f}"
    L, D = NIB_LIGHT, NIB_DARK
    (ROOT / "src/lib/logo.ts").write_text(
        f"""// Logo do Silex: pena de tinteiro em duas faces sobre um squircle ardósia.
// Gerado por scripts/make-icons.py (edite a geometria lá e rode o script).

export const LOGO_TILE = "M{tile}Z";
export const LOGO_NIB_LEFT = "{left}";
export const LOGO_NIB_RIGHT = "{right}";
export const LOGO_SHOULDER = "{shoulder}";
export const LOGO_SHOULDER_WIDTH = {lw:.1f};
export const LOGO_SHOULDER_OPACITY = {SHOULDER_OPACITY};
export const LOGO_SLIT = "{slit}";
export const LOGO_SLIT_WIDTH = {sw:.1f};
export const LOGO_HOLE = {{ cx: {hx:.1f}, cy: {hy:.1f}, r: {hr:.1f} }};
export const LOGO_WORDMARK = "{WORDMARK}";
export const LOGO_WORDMARK_VIEWBOX = "{WORDMARK_VIEWBOX}";
export const LOGO_BG_TOP = "{hexc(BG_TOP)}";
export const LOGO_BG_BOTTOM = "{hexc(BG_BOTTOM)}";
export const LOGO_NIB_LIGHT = {{ light: "{hexc(L['light'])}", mid: "{hexc(L['mid'])}", shade: "{hexc(L['shade'])}", line: "{hexc(L['line'])}" }};
export const LOGO_NIB_DARK = {{ light: "{hexc(D['light'])}", mid: "{hexc(D['mid'])}", shade: "{hexc(D['shade'])}", line: "{hexc(D['line'])}" }};
""",
        encoding="utf-8",
    )
    (ROOT / "assets/logo.svg").write_text(
        f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <!-- Silex. Gerado por scripts/make-icons.py -->
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="{hexc(BG_TOP)}" />
      <stop offset="1" stop-color="{hexc(BG_BOTTOM)}" />
    </linearGradient>
    <linearGradient id="nl" x1="0" y1="0" x2="0.6" y2="1">
      <stop offset="0" stop-color="{hexc(L['light'])}" />
      <stop offset="1" stop-color="{hexc(L['mid'])}" />
    </linearGradient>
    <linearGradient id="nr" x1="0" y1="0" x2="0.4" y2="1">
      <stop offset="0" stop-color="{hexc(L['mid'])}" />
      <stop offset="1" stop-color="{hexc(L['shade'])}" />
    </linearGradient>
    <mask id="cut" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024">
      <rect width="1024" height="1024" fill="#fff" />
      <path d="{slit}" stroke="#000" stroke-width="{sw:.1f}" />
      <circle cx="{hx:.1f}" cy="{hy:.1f}" r="{hr:.1f}" fill="#000" />
    </mask>
  </defs>
  <path d="M{tile}Z" fill="url(#bg)" />
  <g mask="url(#cut)">
    <path d="{left}" fill="url(#nl)" />
    <path d="{right}" fill="url(#nr)" />
    <path d="{shoulder}" fill="none" stroke="{hexc(L['line'])}" stroke-opacity="{SHOULDER_OPACITY}" stroke-width="{lw:.1f}" />
  </g>
</svg>
""",
        encoding="utf-8",
    )


def small_scale(z):
    # Nos tamanhos pequenos a pena cresce um pouco para continuar legível
    return 1.18 if z <= 32 else 1.08 if z <= 64 else 1.0


if "--ico" in sys.argv:
    sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    frames = [render(z, small_scale(z), small_detail(z)) for z in sizes]
    frames[-1].save(ROOT / "src-tauri/icons/icon.ico", sizes=[(z, z) for z in sizes], append_images=frames[:-1])
    for z, name in [(32, "32x32.png"), (64, "64x64.png"), (128, "128x128.png"), (256, "128x128@2x.png")]:
        render(z, small_scale(z), small_detail(z)).save(ROOT / "src-tauri/icons" / name)
    print("icon.ico e PNGs pequenos regenerados")
else:
    write_sources()
    render(1024).save(ROOT / "assets/icon.png")
    render(64, small_scale(64), small_detail(64)).save(ROOT / "static/favicon.png")
    (ROOT / "src/lib/assets").mkdir(parents=True, exist_ok=True)
    render_glyph(256, NIB_LIGHT).save(ROOT / "src/lib/assets/logo-pena-tema-escuro.png")
    render_glyph(256, NIB_DARK).save(ROOT / "src/lib/assets/logo-pena-tema-claro.png")
    print("logo.ts, logo.svg, icon.png, favicon.png e os PNGs da pena sem fundo gerados")
