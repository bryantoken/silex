<script lang="ts">
  // Galeria: todas as imagens do cofre, agrupadas por pasta, em grade.
  // Clique abre a visualização em tela (← → navegam, Esc fecha); Enter ou o botão abre em aba.
  // Desempenho: as miniaturas (≤360 px, geradas e guardadas pelo Rust) só são pedidas quando o
  // quadro chega perto da tela, no máximo 4 de cada vez; a grade cresce aos poucos ao rolar.
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  import Icon from "../components/Icon.svelte";

  type Item = { path: string; rel: string; name: string };
  let {
    items,
    onopen,
    onmenu,
  }: { items: Item[]; onopen: (path: string, newTab: boolean) => void; onmenu: (e: MouseEvent, path: string) => void } = $props();

  let query = $state("");
  let folder = $state<string | null>(null);
  let viewing = $state<number | null>(null);

  const dirOf = (rel: string) => (rel.includes("/") ? rel.slice(0, rel.lastIndexOf("/")) : "");
  const label = (dir: string) => dir || "Raiz do cofre";

  let folders = $derived([...new Set(items.map((i) => dirOf(i.rel)))].sort((a, b) => a.localeCompare(b, "pt")));
  let shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return items
      .filter((i) => (folder === null || dirOf(i.rel) === folder) && (!q || i.rel.toLowerCase().includes(q)))
      .sort((a, b) => a.rel.localeCompare(b.rel, "pt", { numeric: true }));
  });
  let groups = $derived.by(() => {
    const out = new Map<string, { item: Item; index: number }[]>();
    shown.slice(0, limit).forEach((item, index) => {
      const d = dirOf(item.rel);
      if (!out.has(d)) out.set(d, []);
      out.get(d)!.push({ item, index });
    });
    return [...out];
  });

  let current = $derived(viewing !== null ? shown[viewing] : null);

  // ---------- Miniaturas ----------
  const PAGE = 120;
  let limit = $state(PAGE);
  $effect(() => {
    void query;
    void folder;
    limit = PAGE;
  });
  let thumbs = $state<Record<string, string>>({});
  const queue: string[] = [];
  const asked = new Set<string>();
  let running = 0;
  function pump() {
    while (running < 4 && queue.length) {
      const p = queue.shift()!;
      running++;
      invoke<string>("thumbnail", { path: p })
        .catch(() => p)
        .then((t) => (thumbs[p] = convertFileSrc(t)))
        .finally(() => {
          running--;
          pump();
        });
    }
  }
  /** Pede a miniatura quando o quadro está a ~1 tela de distância */
  function thumb(el: HTMLElement, path: string) {
    const io = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting) || asked.has(path)) return;
        asked.add(path);
        queue.push(path);
        pump();
        io.disconnect();
      },
      { rootMargin: "600px 0px" },
    );
    io.observe(el);
    return { destroy: () => io.disconnect() };
  }
  /** Sentinela no fim da grade: mostra mais quadros ao chegar perto */
  function more(el: HTMLElement) {
    const io = new IntersectionObserver((e) => e[0].isIntersecting && (limit += PAGE), { rootMargin: "800px 0px" });
    io.observe(el);
    return { destroy: () => io.disconnect() };
  }

  function step(d: number) {
    if (viewing === null || !shown.length) return;
    viewing = (viewing + d + shown.length) % shown.length;
  }

  function onkey(e: KeyboardEvent) {
    if (viewing === null) return;
    if (e.key === "Escape") viewing = null;
    else if (e.key === "ArrowRight") step(1);
    else if (e.key === "ArrowLeft") step(-1);
    else if (e.key === "Enter" && current) {
      onopen(current.path, true);
      viewing = null;
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onkeydowncapture={onkey} />

<div class="sx-library">
  <header class="sx-library-head">
    <div>
      <h1>Galeria</h1>
      <p>{items.length} {items.length === 1 ? "imagem" : "imagens"} em {folders.length} {folders.length === 1 ? "pasta" : "pastas"}</p>
    </div>
    <label class="sx-library-search">
      <Icon name="search" size={15} />
      <input placeholder="Buscar imagens" bind:value={query} spellcheck="false" />
    </label>
  </header>

  {#if folders.length > 1}
    <div class="sx-library-chips" role="tablist">
      <button class:is-on={folder === null} onclick={() => (folder = null)}>Todas</button>
      {#each folders as f}
        <button class:is-on={folder === f} title={label(f)} onclick={() => (folder = folder === f ? null : f)}>{label(f).split("/").pop()}</button>
      {/each}
    </div>
  {/if}

  {#if !items.length}
    <div class="sx-library-empty">
      <Icon name="photos" size={32} stroke={1.4} />
      <strong>Nenhuma imagem no cofre</strong>
      <span>Cole ou arraste imagens numa nota e elas aparecem aqui.</span>
    </div>
  {:else if !shown.length}
    <div class="sx-library-empty"><strong>Nada encontrado</strong><span>Tente outro termo.</span></div>
  {:else}
    {#each groups as [dir, list] (dir)}
      <section class="sx-gallery-group">
        <h2>{label(dir)} <span>{list.length}</span></h2>
        <div class="sx-gallery-grid">
          {#each list as { item, index } (item.path)}
            <button
              use:thumb={item.path}
              class="sx-gallery-tile"
              title={item.name}
              onclick={() => (viewing = index)}
              ondblclick={() => onopen(item.path, true)}
              oncontextmenu={(e) => onmenu(e, item.path)}
            >
              {#if thumbs[item.path]}<img src={thumbs[item.path]} alt={item.name} decoding="async" draggable="false" />{/if}
            </button>
          {/each}
        </div>
      </section>
    {/each}
    {#if limit < shown.length}<div class="sx-library-more" use:more></div>{/if}
  {/if}
</div>

{#if current}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="sx-lightbox" onclick={() => (viewing = null)}>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <img src={convertFileSrc(current.path)} alt={current.name} onclick={(e) => e.stopPropagation()} />
    <div class="sx-lightbox-bar" onclick={(e) => e.stopPropagation()}>
      <button class="icon-btn" title="Anterior (←)" onclick={() => step(-1)}><Icon name="back" /></button>
      <span title={current.rel}>{current.name}<small>{(viewing ?? 0) + 1} de {shown.length}</small></span>
      <button class="icon-btn" title="Próxima (→)" onclick={() => step(1)}><Icon name="forward" /></button>
      <button class="icon-btn" title="Abrir em aba (Enter)" onclick={() => (onopen(current.path, true), (viewing = null))}><Icon name="external" /></button>
      <button class="icon-btn" title="Fechar (Esc)" onclick={() => (viewing = null)}><Icon name="x" /></button>
    </div>
  </div>
{/if}
