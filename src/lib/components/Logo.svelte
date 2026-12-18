<script lang="ts">
  // Logo do Silex: pena de tinteiro em duas faces.
  // - Padrão: o ícone do app (squircle ardósia com a pena clara), em SVG, igual nos dois temas.
  // - `glyph`: só a pena, em PNG sem fundo (topo do trilho, tela padrão, cofres, Início).
  //   Pena clara no tema escuro e pena escura no tema claro, pelo data-theme do <html>.
  // - `name`: acrescenta o nome "silex" ao lado (Geist 500, -0.04em, em curvas),
  //   na cor de texto do tema.
  // Fonte: scripts/make-icons.py → src/lib/logo.ts e src/lib/assets/logo-pena-*.png
  //
  // Histórico
  // 2026-12-18  Estilhaço azul → pena de tinteiro monocromática. O modo glyph passa
  //             a usar os PNGs sem fundo, trocados por tema; novo `name` para o nome.
  import {
    LOGO_TILE,
    LOGO_NIB_LEFT,
    LOGO_NIB_RIGHT,
    LOGO_SHOULDER,
    LOGO_SHOULDER_WIDTH,
    LOGO_SHOULDER_OPACITY,
    LOGO_SLIT,
    LOGO_SLIT_WIDTH,
    LOGO_HOLE,
    LOGO_WORDMARK,
    LOGO_WORDMARK_VIEWBOX,
    LOGO_BG_TOP,
    LOGO_BG_BOTTOM,
    LOGO_NIB_LIGHT,
  } from "../logo";
  import penaTemaEscuro from "../assets/logo-pena-tema-escuro.png";
  import penaTemaClaro from "../assets/logo-pena-tema-claro.png";

  let { size = 28, glyph = false, name = false }: { size?: number; glyph?: boolean; name?: boolean } = $props();
  const id = `sx-logo-${Math.random().toString(36).slice(2, 8)}`;
  // O nome acompanha a altura da pena: a pena ocupa ~96% do quadro no glyph e ~61% no ícone
  const nameHeight = $derived(Math.round(size * (glyph ? 0.5 : 0.34)));
</script>

<span class="sx-logo" class:is-glyph={glyph} class:has-name={name} role="img" aria-label="Silex">
  {#if glyph}
    <img class="sx-logo-pena on-dark" src={penaTemaEscuro} width={size} height={size} alt="" draggable="false" />
    <img class="sx-logo-pena on-light" src={penaTemaClaro} width={size} height={size} alt="" draggable="false" />
  {:else}
    <svg width={size} height={size} viewBox="0 0 1024 1024" aria-hidden="true">
      <defs>
        <linearGradient id="{id}-bg" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stop-color={LOGO_BG_TOP} />
          <stop offset="1" stop-color={LOGO_BG_BOTTOM} />
        </linearGradient>
        <linearGradient id="{id}-l" x1="0" y1="0" x2="0.6" y2="1">
          <stop offset="0" stop-color={LOGO_NIB_LIGHT.light} />
          <stop offset="1" stop-color={LOGO_NIB_LIGHT.mid} />
        </linearGradient>
        <linearGradient id="{id}-r" x1="0" y1="0" x2="0.4" y2="1">
          <stop offset="0" stop-color={LOGO_NIB_LIGHT.mid} />
          <stop offset="1" stop-color={LOGO_NIB_LIGHT.shade} />
        </linearGradient>
        <mask id="{id}-cut" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024">
          <rect width="1024" height="1024" fill="#fff" />
          <path d={LOGO_SLIT} stroke="#000" stroke-width={LOGO_SLIT_WIDTH} />
          <circle cx={LOGO_HOLE.cx} cy={LOGO_HOLE.cy} r={LOGO_HOLE.r} fill="#000" />
        </mask>
      </defs>
      <path d={LOGO_TILE} fill="url(#{id}-bg)" />
      <g mask="url(#{id}-cut)">
        <path d={LOGO_NIB_LEFT} fill="url(#{id}-l)" />
        <path d={LOGO_NIB_RIGHT} fill="url(#{id}-r)" />
        <path d={LOGO_SHOULDER} fill="none" stroke={LOGO_NIB_LIGHT.line} stroke-opacity={LOGO_SHOULDER_OPACITY} stroke-width={LOGO_SHOULDER_WIDTH} />
      </g>
    </svg>
  {/if}
  {#if name}
    <svg class="sx-logo-name" height={nameHeight} viewBox={LOGO_WORDMARK_VIEWBOX} aria-hidden="true">
      <path d={LOGO_WORDMARK} fill="currentColor" />
    </svg>
  {/if}
</span>

<style>
  .sx-logo {
    display: inline-flex;
    align-items: center;
    gap: 0.18em;
    flex-shrink: 0;
    line-height: 0;
  }
  .sx-logo.has-name {
    gap: 6px;
  }
  .sx-logo-pena {
    display: block;
    user-select: none;
    -webkit-user-drag: none;
  }
  /* Tema escuro é o padrão; no claro troca para a pena escura */
  .on-light {
    display: none;
  }
  :global(:root[data-theme="light"]) .on-light {
    display: block;
  }
  :global(:root[data-theme="light"]) .on-dark {
    display: none;
  }
  .sx-logo-name {
    display: block;
    width: auto;
    color: var(--sx-text-strong, currentColor);
  }
</style>
