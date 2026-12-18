<script lang="ts">
  // Nome "silex" como na logo: Geist 500, espaçamento -0.04em, minúsculas, em curvas
  // (não depende da fonte instalada). Pinta com a cor de texto do tema.
  // Fonte: scripts/make-icons.py → src/lib/logo.ts (LOGO_WORDMARK)
  import { LOGO_WORDMARK, LOGO_WORDMARK_VIEWBOX } from "../logo";
  let { height = 16 }: { height?: number } = $props();
</script>

<svg class="sx-wordmark" {height} viewBox={LOGO_WORDMARK_VIEWBOX} role="img" aria-label="Silex">
  <path d={LOGO_WORDMARK} fill="currentColor" />
</svg>

<style>
  .sx-wordmark {
    display: block;
    width: auto;
    flex-shrink: 0;
    color: var(--sx-text-strong, currentColor);
  }
</style>
