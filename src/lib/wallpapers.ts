// Wallpapers do Início. Os embutidos ficam em static/wallpapers (2560 px, JPEG
// leve) com miniaturas em static/wallpapers/thumbs; créditos em CREDITS.txt.
// Na configuração: "" = sem wallpaper, "builtin:<id>" = embutido, ou o caminho
// da cópia reduzida que import_wallpaper grava na pasta do app.
import { convertFileSrc } from "@tauri-apps/api/core";

export const WALLPAPERS: { id: string; name: string }[] = [
  { id: "formas", name: "Formas" },
  { id: "cubos", name: "Cubos" },
  { id: "galaxia", name: "Galáxia" },
  { id: "cometa", name: "Cometa" },
  { id: "lago", name: "Lago" },
  { id: "picos", name: "Picos" },
  { id: "arvore", name: "Árvore" },
  { id: "trilha", name: "Trilha" },
  { id: "cogumelo", name: "Cogumelo" },
  { id: "entardecer", name: "Entardecer" },
  { id: "ondas", name: "Ondas" },
  { id: "barcos", name: "Barcos" },
  { id: "aloha", name: "Aloha" },
  { id: "escultura", name: "Escultura" },
  { id: "tunel", name: "Túnel" },
];

export const builtinThumb = (id: string) => `/wallpapers/thumbs/${id}.jpg`;

/** URL da imagem para o CSS; null = sem wallpaper. */
export function wallpaperUrl(v: string | undefined | null): string | null {
  if (!v) return null;
  if (v.startsWith("builtin:")) {
    const id = v.slice(8);
    return WALLPAPERS.some((w) => w.id === id) ? `/wallpapers/${id}.jpg` : null;
  }
  return convertFileSrc(v);
}
