<script lang="ts">
  // Documentos: tudo do cofre que não é nota nem imagem (PDFs, planilhas, mídia, quadros, outros),
  // como a lista do app Arquivos: filtro por tipo, busca e ordem por data, nome ou tamanho.
  import { invoke } from "@tauri-apps/api/core";
  import Icon from "../components/Icon.svelte";
  import { fileKind, KIND_ICON, type FileKind } from "../viewers/kinds";

  type Item = { path: string; rel: string; name: string };
  let {
    items,
    onopen,
    onmenu,
  }: { items: Item[]; onopen: (path: string, newTab: boolean) => void; onmenu: (e: MouseEvent, path: string) => void } = $props();

  const FILTERS: [string, string, (k: FileKind) => boolean][] = [
    ["all", "Todos", () => true],
    ["pdf", "PDF", (k) => k === "pdf"],
    ["sheet", "Planilhas", (k) => k === "sheet"],
    ["media", "Mídia", (k) => k === "video" || k === "audio"],
    ["other", "Outros", (k) => k !== "pdf" && k !== "sheet" && k !== "video" && k !== "audio"],
  ];
  const KIND_COLOR: Partial<Record<FileKind, string>> = {
    pdf: "hsl(4 70% 56%)",
    sheet: "hsl(140 50% 42%)",
    video: "hsl(265 45% 60%)",
    audio: "hsl(265 45% 60%)",
    canvas: "hsl(214 70% 56%)",
  };

  let query = $state("");
  let filter = $state("all");
  let sort = $state<"date" | "name" | "size">("date");
  let meta = $state<Record<string, [number, number]>>({});

  // Tamanho e data vêm do disco numa chamada só (o índice da árvore não guarda isso)
  $effect(() => {
    const paths = items.map((i) => i.path);
    invoke<([number, number] | null)[]>("files_meta", { paths })
      .then((r) => {
        const out: Record<string, [number, number]> = {};
        r.forEach((m, i) => m && (out[paths[i]] = m));
        meta = out;
      })
      .catch(() => {});
  });

  // Tipo calculado uma vez por arquivo (antes era refeito a cada filtro e a cada linha)
  let typed = $derived(items.map((i) => ({ ...i, kind: fileKind(i.path) })));
  let counts = $derived(Object.fromEntries(FILTERS.map(([id, , test]) => [id, typed.filter((i) => test(i.kind)).length])));

  // A lista cresce aos poucos ao rolar, em vez de desenhar milhares de linhas de uma vez
  const PAGE = 150;
  let limit = $state(PAGE);
  $effect(() => {
    void query;
    void filter;
    void sort;
    limit = PAGE;
  });
  function more(el: HTMLElement) {
    const io = new IntersectionObserver((e) => e[0].isIntersecting && (limit += PAGE), { rootMargin: "600px 0px" });
    io.observe(el);
    return { destroy: () => io.disconnect() };
  }

  let shown = $derived.by(() => {
    const q = query.trim().toLowerCase();
    const test = FILTERS.find((f) => f[0] === filter)![2];
    const list = typed.filter((i) => test(i.kind) && (!q || i.rel.toLowerCase().includes(q)));
    const by = {
      date: (a: Item, b: Item) => (meta[b.path]?.[1] ?? 0) - (meta[a.path]?.[1] ?? 0),
      size: (a: Item, b: Item) => (meta[b.path]?.[0] ?? 0) - (meta[a.path]?.[0] ?? 0),
      name: (a: Item, b: Item) => a.name.localeCompare(b.name, "pt", { numeric: true }),
    }[sort];
    return list.sort(by);
  });

  const dirOf = (rel: string) => (rel.includes("/") ? rel.slice(0, rel.lastIndexOf("/")) : "Raiz do cofre");
  const ext = (name: string) => /\.([^.]+)$/.exec(name)?.[1]?.toUpperCase() ?? "";

  function size(n?: number) {
    if (n === undefined) return "";
    if (n < 1024) return `${n} B`;
    if (n < 1024 ** 2) return `${Math.round(n / 1024)} KB`;
    if (n < 1024 ** 3) return `${(n / 1024 ** 2).toFixed(1).replace(".", ",")} MB`;
    return `${(n / 1024 ** 3).toFixed(1).replace(".", ",")} GB`;
  }

  const dayFmt = new Intl.DateTimeFormat("pt-BR", { day: "numeric", month: "short", year: "numeric" });
  const timeFmt = new Intl.DateTimeFormat("pt-BR", { hour: "2-digit", minute: "2-digit" });
  function when(ms?: number) {
    if (!ms) return "";
    const d = new Date(ms);
    const today = new Date();
    const days = Math.floor((new Date(today.toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 864e5);
    if (days === 0) return `Hoje, ${timeFmt.format(d)}`;
    if (days === 1) return `Ontem, ${timeFmt.format(d)}`;
    return dayFmt.format(d).replace(".", "");
  }
</script>

<div class="sx-library">
  <header class="sx-library-head">
    <div>
      <h1>Documentos</h1>
      <p>PDFs, planilhas, mídia e outros arquivos do cofre</p>
    </div>
    <label class="sx-library-search">
      <Icon name="search" size={15} />
      <input placeholder="Buscar documentos" bind:value={query} spellcheck="false" />
    </label>
  </header>

  <div class="sx-library-tools">
    <div class="sx-segmented" role="tablist">
      {#each FILTERS as [id, name]}
        <button class:is-on={filter === id} role="tab" aria-selected={filter === id} onclick={() => (filter = id)}>
          {name}{#if counts[id]}<span class="sx-library-count">{counts[id]}</span>{/if}
        </button>
      {/each}
    </div>
    <label class="sx-library-sort">
      Ordenar por
      <select bind:value={sort}>
        <option value="date">Data</option>
        <option value="name">Nome</option>
        <option value="size">Tamanho</option>
      </select>
    </label>
  </div>

  {#if !items.length}
    <div class="sx-library-empty">
      <Icon name="files" size={32} stroke={1.4} />
      <strong>Nenhum documento no cofre</strong>
      <span>PDFs, planilhas e outros arquivos que você guardar no cofre aparecem aqui.</span>
    </div>
  {:else if !shown.length}
    <div class="sx-library-empty"><strong>Nada encontrado</strong><span>Tente outro termo ou outro filtro.</span></div>
  {:else}
    <div class="sx-group sx-docs">
      {#each shown.slice(0, limit) as item (item.path)}
        {@const kind = item.kind}
        <button
          class="sx-docs-row"
          title={item.rel}
          onclick={(e) => onopen(item.path, e.ctrlKey || e.metaKey)}
          oncontextmenu={(e) => onmenu(e, item.path)}
        >
          <span class="sx-docs-icon" style:color={KIND_COLOR[kind] ?? "var(--sx-text-muted)"}><Icon name={KIND_ICON[kind]} size={22} stroke={1.5} /></span>
          <span class="sx-docs-main">
            <span class="sx-docs-name">{item.name}</span>
            <span class="sx-docs-sub">{dirOf(item.rel)}</span>
          </span>
          <span class="sx-docs-ext">{ext(item.name)}</span>
          <span class="sx-docs-size">{size(meta[item.path]?.[0])}</span>
          <span class="sx-docs-date">{when(meta[item.path]?.[1])}</span>
        </button>
      {/each}
    </div>
    {#if limit < shown.length}<div class="sx-library-more" use:more></div>{/if}
  {/if}
</div>
