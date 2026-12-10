<script lang="ts">
  // Logo do Silex: estilhaço de sílex sobre um squircle azul, igual ao ícone do app,
  // nos dois temas. `glyph` desenha só o estilhaço na cor do texto (sem o fundo).
  // Fonte: scripts/make-icons.py → src/lib/logo.ts
  import { LOGO_TILE, LOGO_SHARD, LOGO_FACE, LOGO_TOP, LOGO_BOTTOM, LOGO_FACE_SHADE } from "../logo";
  let { size = 28, glyph = false }: { size?: number; glyph?: boolean } = $props();
  const gid = `sx-logo-${Math.random().toString(36).slice(2, 8)}`;
</script>

<svg class="sx-logo" class:is-glyph={glyph} width={size} height={size} viewBox="0 0 1024 1024" role="img" aria-label="Silex">
  {#if glyph}
    <path d={LOGO_SHARD} fill="currentColor" />
    <path d={LOGO_FACE} fill="currentColor" fill-opacity="0.55" />
  {:else}
    <defs>
      <linearGradient id={gid} x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color={LOGO_TOP} />
        <stop offset="1" stop-color={LOGO_BOTTOM} />
      </linearGradient>
    </defs>
    <path d={LOGO_TILE} fill="url(#{gid})" />
    <path d={LOGO_SHARD} fill="#fff" />
    <path d={LOGO_FACE} fill="#000" fill-opacity={LOGO_FACE_SHADE} />
  {/if}
</svg>
