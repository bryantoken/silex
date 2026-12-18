// Aplica a configuração visual do cofre: modo, cor de destaque, tema e editor.
import type { VaultConfig } from "./components/Settings.svelte";

/** Tema embutido Minimalist; vazio = tema padrão do Silex. */
export const THEME_MINIMAL = "@minimal";

const systemDark = typeof window !== "undefined" ? window.matchMedia("(prefers-color-scheme: dark)") : null;
let scheme: VaultConfig["color_scheme"] = "dark";

function applyScheme() {
  const dark = scheme === "dark" || (scheme === "system" && systemDark?.matches !== false);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  try {
    localStorage.setItem("silex.scheme", scheme);
  } catch {}
}
systemDark?.addEventListener("change", () => scheme === "system" && applyScheme());

/** #rgb ou #rrggbb válido, normalizado para #rrggbb minúsculo; null se inválido. */
export function normalizeHex(v: string): string | null {
  const m = v.trim().replace(/^#?/, "#").toLowerCase();
  if (/^#[0-9a-f]{6}$/.test(m)) return m;
  if (/^#[0-9a-f]{3}$/.test(m)) return "#" + [...m.slice(1)].map((c) => c + c).join("");
  return null;
}

/** Converte um matiz (configuração antiga) na cor equivalente: hsl(h 100% 60%). */
export function hueToHex(h: number): string {
  const l = 0.6;
  const a = 1 * Math.min(l, 1 - l);
  const f = (n: number) => {
    const k = (n + h / 30) % 12;
    const c = l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1));
    return Math.round(c * 255)
      .toString(16)
      .padStart(2, "0");
  };
  return `#${f(0)}${f(8)}${f(4)}`;
}

/** Cor de destaque efetiva: a escolhida, ou a do matiz antigo. */
export function accentOf(cfg: VaultConfig): string {
  return normalizeHex(cfg.accent ?? "") ?? hueToHex(cfg.accent_hue ?? 214);
}

/** Texto sobre a cor de destaque: escuro em cores claras, branco nas demais. */
function onAccent(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.45 ? "#111114" : "#ffffff";
}

export function applyAppearance(cfg: VaultConfig) {
  const root = document.documentElement;
  scheme = cfg.color_scheme ?? "dark";
  applyScheme();
  const accent = accentOf(cfg);
  root.style.setProperty("--sx-accent", accent);
  root.style.setProperty("--sx-on-accent", onAccent(accent));
  root.style.setProperty("--sx-editor-size", `${cfg.font_size}px`);
  root.style.setProperty("--sx-line-width", cfg.readable_line_width ? `${cfg.line_width}px` : "100%");

  root.dataset.style = cfg.theme === THEME_MINIMAL ? "minimal" : "";
  try {
    localStorage.setItem("silex.style", root.dataset.style);
    localStorage.setItem("silex.accent", accent);
  } catch {}
}
