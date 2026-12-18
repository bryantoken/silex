<script lang="ts" module>
  export type FolderNode = { kind: "folder"; name: string; path: string; children: TreeNode[] };
  export type FileNode = { kind: "file"; name: string; path: string; extension: string };
  export type TreeNode = FolderNode | FileNode;
  export type Note = { path: string; name: string; rel: string };
</script>

<script lang="ts">
  // Início: a página de cada aba nova. Hora e data, busca rápida por título,
  // os "apps" (Notas, Galeria, Documentos, Silex AI) e as notas recentes.
  // "Notas" abre um navegador de pastas no estilo do app Arquivos, ou por tags.
  import Icon from "../components/Icon.svelte";
  import Logo from "../components/Logo.svelte";
  import { WALLPAPERS, builtinThumb } from "../wallpapers";


  let {
    vaultName,
    tree,
    notes,
    tags,
    recent,
    counts,
    clock = true,
    ai = false,
    wallpaper = "",
    onwallpaper,
    onpickwallpaper,
    onopen,
    onview,
    onai,
    onsearch,
  }: {
    vaultName: string;
    tree: FolderNode;
    notes: Note[];
    /** tag → caminhos das notas */
    tags: Map<string, string[]>;
    recent: Note[];
    counts: { images: number; docs: number };
    clock?: boolean;
    ai?: boolean;
    /** "" = nenhum, "builtin:<id>" ou caminho da imagem própria */
    wallpaper?: string;
    onwallpaper: (v: string) => void;
    /** Escolher uma imagem do computador */
    onpickwallpaper: () => void;
    onopen: (path: string, newTab: boolean) => void;
    onview: (v: "gallery" | "documents") => void;
    onai: () => void;
    onsearch: (q: string) => void;
  } = $props();

  // ---------- Hora ----------
  let now = $state(new Date());
  $effect(() => {
    if (!clock) return;
    const t = setInterval(() => (now = new Date()), 15_000);
    return () => clearInterval(t);
  });
  const timeFmt = new Intl.DateTimeFormat("pt-BR", { hour: "2-digit", minute: "2-digit" });
  const dateFmt = new Intl.DateTimeFormat("pt-BR", { weekday: "short", day: "numeric", month: "short" });

  // ---------- Wallpaper ----------
  let picking = $state(false);
  function closePicker(e: PointerEvent) {
    if (!(e.target as HTMLElement).closest(".sx-home-wp, .sx-home-wp-btn")) picking = false;
  }
  $effect(() => {
    if (!picking) return;
    window.addEventListener("pointerdown", closePicker, true);
    return () => window.removeEventListener("pointerdown", closePicker, true);
  });

  // ---------- Busca rápida por título ----------
  let query = $state("");
  let sel = $state(0);
  let found = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    const out: [number, Note][] = [];
    for (const n of notes) {
      const name = n.name.toLowerCase();
      const i = name.indexOf(q);
      if (i >= 0) out.push([i === 0 ? 0 : 1, n]);
      else if (n.rel.toLowerCase().includes(q)) out.push([2, n]);
      if (out.length > 400) break;
    }
    return out.sort((a, b) => a[0] - b[0] || a[1].name.length - b[1].name.length).slice(0, 6).map((x) => x[1]);
  });
  $effect(() => {
    void query;
    sel = 0;
  });

  function searchKey(e: KeyboardEvent) {
    const total = found.length + 1;
    if (e.key === "ArrowDown") sel = (sel + 1) % total;
    else if (e.key === "ArrowUp") sel = (sel - 1 + total) % total;
    else if (e.key === "Enter" && query.trim()) {
      if (sel < found.length) onopen(found[sel].path, e.ctrlKey || e.metaKey);
      else onsearch(query.trim());
    } else if (e.key === "Escape") query = "";
    else return;
    e.preventDefault();
  }

  // ---------- App Notas ----------
  const isFolder = (n: TreeNode): n is FolderNode => n.kind === "folder";
  let browsing = $state(false);
  let mode = $state<"folders" | "tags">("folders");
  let trail = $state<FolderNode[]>([]);
  let tag = $state<string | null>(null);
  let folder = $derived(trail.at(-1) ?? tree);
  // Se a árvore recarregar, volta a pasta aberta para o nó novo (ou à raiz)
  $effect(() => {
    const t = tree;
    const fresh: FolderNode[] = [];
    let cur: FolderNode = t;
    for (const f of trail) {
      const next = cur.children.filter(isFolder).find((c) => c.path === f.path);
      if (!next) break;
      fresh.push(next);
      cur = next;
    }
    if (fresh.length !== trail.length || fresh.some((f, i) => f !== trail[i])) trail = fresh;
  });

  const isNote = (n: TreeNode): n is FileNode => n.kind === "file" && /\.md$/i.test(n.name);
  const count = (f: FolderNode) => f.children.filter((c) => c.kind === "folder" || isNote(c)).length;
  const title = (name: string) => name.replace(/\.md$/i, "");
  let subfolders = $derived(folder.children.filter(isFolder));
  let folderNotes = $derived(folder.children.filter(isNote));
  let tagList = $derived([...tags].sort((a, b) => b[1].length - a[1].length || a[0].localeCompare(b[0], "pt")));
  let byPath = $derived(new Map(notes.map((n) => [n.path, n])));
  let tagNotes = $derived(tag ? (tags.get(tag) ?? []).map((p) => byPath.get(p)).filter((n): n is Note => !!n) : []);

  function back() {
    if (mode === "tags" && tag) tag = null;
    else if (mode === "folders" && trail.length) trail = trail.slice(0, -1);
    else browsing = false;
  }
</script>

<div class="sx-home">
  <div class="sx-home-corner">
    {#if clock && !browsing}
      <span class="sx-home-clock" title={new Intl.DateTimeFormat("pt-BR", { dateStyle: "full" }).format(now)}>
        <span class="date">{dateFmt.format(now).replace(/\./g, "")}</span>
        <span class="time">{timeFmt.format(now)}</span>
      </span>
    {/if}
    <button class="sx-home-wp-btn" class:is-on={picking} title="Wallpaper" aria-label="Wallpaper" onclick={() => (picking = !picking)}>
      <Icon name="image" size={15} stroke={1.8} />
    </button>
    {#if picking}
      <div class="sx-home-wp" role="dialog" aria-label="Wallpaper">
        <div class="sx-home-wp-grid">
          <button class="sx-home-wp-none" class:is-on={!wallpaper} title="Sem wallpaper" onclick={() => onwallpaper("")}>
            <Icon name="x" size={16} stroke={1.8} /><span>Nenhum</span>
          </button>
          {#each WALLPAPERS as w (w.id)}
            <button class:is-on={wallpaper === `builtin:${w.id}`} title={w.name} onclick={() => onwallpaper(`builtin:${w.id}`)}>
              <img src={builtinThumb(w.id)} alt={w.name} loading="lazy" draggable="false" />
            </button>
          {/each}
        </div>
        <button class="sx-home-wp-own" class:is-on={!!wallpaper && !wallpaper.startsWith("builtin:")} onclick={onpickwallpaper}>
          <Icon name="plus" size={14} stroke={2} />Usar uma imagem minha…
        </button>
      </div>
    {/if}
  </div>
  {#if !browsing}
    <div class="sx-home-main">
      <header class="sx-home-head">
        <Logo size={56} glyph name />
        <div class="sx-home-vault">{vaultName}</div>
      </header>

      <div class="sx-home-search" class:has-results={!!query.trim()}>
        <label>
          <Icon name="search" size={18} />
          <!-- svelte-ignore a11y_autofocus -->
          <input placeholder="Buscar notas em {vaultName}" bind:value={query} onkeydown={searchKey} spellcheck="false" autofocus />
          {#if query}<button class="icon-btn" title="Limpar" onclick={() => (query = "")}><Icon name="x" size={14} /></button>{/if}
        </label>
        {#if query.trim()}
          <div class="sx-home-results">
            {#each found as n, i (n.path)}
              <button class:is-selected={sel === i} onmouseenter={() => (sel = i)} onclick={(e) => onopen(n.path, e.ctrlKey || e.metaKey)}>
                <Icon name="file" size={16} />
                <span class="name">{n.name}</span>
                <span class="where">{n.rel.includes("/") ? n.rel.slice(0, n.rel.lastIndexOf("/")) : ""}</span>
              </button>
            {/each}
            <button class:is-selected={sel === found.length} onmouseenter={() => (sel = found.length)} onclick={() => onsearch(query.trim())}>
              <Icon name="search" size={16} />
              <span class="name">Buscar “{query.trim()}” no conteúdo das notas</span>
            </button>
          </div>
        {/if}
      </div>

      <div class="sx-home-apps">
        <button onclick={() => ((browsing = true), (mode = "folders"))}>
          <span class="sx-home-app-icon"><Icon name="folder" size={22} stroke={1.6} /></span>
          <span class="label">Notas</span>
          <span class="sub">{notes.length} {notes.length === 1 ? "nota" : "notas"}</span>
        </button>
        <button onclick={() => onview("gallery")}>
          <span class="sx-home-app-icon"><Icon name="photos" size={22} stroke={1.6} /></span>
          <span class="label">Galeria</span>
          <span class="sub">{counts.images} {counts.images === 1 ? "imagem" : "imagens"}</span>
        </button>
        <button onclick={() => onview("documents")}>
          <span class="sx-home-app-icon"><Icon name="files" size={22} stroke={1.6} /></span>
          <span class="label">Documentos</span>
          <span class="sub">{counts.docs} {counts.docs === 1 ? "arquivo" : "arquivos"}</span>
        </button>
        {#if ai}
          <button onclick={onai}>
            <span class="sx-home-app-icon"><Icon name="sparkles" size={22} stroke={1.6} /></span>
            <span class="label">Silex AI</span>
            <span class="sub">Converse com suas notas</span>
          </button>
        {/if}
      </div>

      {#if recent.length}
        <section class="sx-home-recent">
          <h2>Recentes</h2>
          <div class="sx-group">
            {#each recent.slice(0, 8) as n (n.path)}
              <button class="sx-home-row" onclick={(e) => onopen(n.path, e.ctrlKey || e.metaKey)}>
                <Icon name="file" size={17} />
                <span class="name">{n.name}</span>
                <span class="where">{n.rel.includes("/") ? n.rel.slice(0, n.rel.lastIndexOf("/")) : vaultName}</span>
              </button>
            {/each}
          </div>
        </section>
      {/if}
    </div>
  {:else}
    <div class="sx-home-browse">
      <header class="sx-home-bar">
        <button class="sx-home-back" onclick={back}>
          <Icon name="back" size={18} stroke={2} />
          {mode === "tags" && tag ? "Tags" : mode === "folders" && trail.length ? (trail.at(-2)?.name ?? "Notas") : "Início"}
        </button>
        <div class="sx-segmented" role="tablist">
          <button class:is-on={mode === "folders"} onclick={() => ((mode = "folders"), (tag = null))}>Pastas</button>
          <button class:is-on={mode === "tags"} onclick={() => (mode = "tags")}>Tags</button>
        </div>
      </header>

      {#if mode === "folders"}
        <h1>{trail.length ? folder.name : "Notas"}</h1>
        {#if trail.length}
          <div class="sx-home-crumbs">
            <button onclick={() => (trail = [])}>Notas</button>
            {#each trail as f, i (f.path)}
              <span>/</span><button onclick={() => (trail = trail.slice(0, i + 1))}>{f.name}</button>
            {/each}
          </div>
        {/if}
        {#if !subfolders.length && !folderNotes.length}
          <div class="sx-library-empty"><strong>Pasta vazia</strong></div>
        {/if}
        <div class="sx-home-grid">
          {#each subfolders as f (f.path)}
            <button class="sx-home-item" onclick={() => (trail = [...trail, f])} title={f.name}>
              <span class="sx-home-folder"><Icon name="folder-fill" size={64} stroke={1.2} /></span>
              <span class="name">{f.name}</span>
              <span class="sub">{count(f)} {count(f) === 1 ? "item" : "itens"}</span>
            </button>
          {/each}
          {#each folderNotes as n (n.path)}
            <button class="sx-home-item" onclick={(e) => onopen(n.path, e.ctrlKey || e.metaKey)} title={title(n.name)}>
              <span class="sx-home-doc"><Icon name="file" size={52} stroke={1} /></span>
              <span class="name">{title(n.name)}</span>
            </button>
          {/each}
        </div>
      {:else if !tag}
        <h1>Tags</h1>
        {#if !tagList.length}
          <div class="sx-library-empty"><strong>Nenhuma tag ainda</strong><span>Use #tag nas notas ou tags: nas propriedades.</span></div>
        {:else}
          <div class="sx-home-tags">
            {#each tagList as [t, list] (t)}
              <button onclick={() => (tag = t)}><Icon name="hash" size={15} />{t}<span>{list.length}</span></button>
            {/each}
          </div>
        {/if}
      {:else}
        <h1>#{tag}</h1>
        <div class="sx-group">
          {#each tagNotes as n (n.path)}
            <button class="sx-home-row" onclick={(e) => onopen(n.path, e.ctrlKey || e.metaKey)}>
              <Icon name="file" size={17} />
              <span class="name">{n.name}</span>
              <span class="where">{n.rel.includes("/") ? n.rel.slice(0, n.rel.lastIndexOf("/")) : vaultName}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>
