<script lang="ts">
  /*
   * Estrutura da janela:
   *
   *   .sx-app
   *   ├─ .sx-rail       trilho de ações
   *   ├─ .sx-sidebar    painéis Arquivos / Busca
   *   ├─ .sx-splitter   redimensiona a barra lateral
   *   └─ .sx-main
   *      ├─ .sx-tabbar  abas (cada uma com histórico próprio)
   *      └─ .sx-canvas  view ativa: nota, grafo, imagem, PDF, planilha...
   *
   * Sobreposições: seletor de cofres, paleta (Ctrl+P / Ctrl+O), configurações.
   */
  import "./styles/silex.css";
  import "./styles/components.css";
  import "./styles/plugins.css";
  import "./styles/minimal.css";
  import { invoke, convertFileSrc } from "@tauri-apps/api/core";
  import { openFile as openDialog } from "./lib/dialogs";
  import { openUrl, openPath, revealItemInDir } from "@tauri-apps/plugin-opener";
  import { SvelteSet } from "svelte/reactivity";
  import { onMount, tick, untrack } from "svelte";
  import type { EditorView } from "@codemirror/view";
  import Editor, { resetEditorStates, renameEditorState, dropEditorState } from "./lib/editor/Editor.svelte";
  import { connectPropertyTypes } from "./lib/editor/widgets";
  import type { EditorHost, BlockResult } from "./lib/editor/context";
  import * as ed from "./lib/editor/commands";
  import { TASK_STATUSES } from "./lib/editor/tasks";
  import { CALLOUT_TYPES } from "./lib/editor/callouts";
  import { popupMenu, type MenuEntry } from "./lib/menu";
  import { installSelects } from "./lib/selects";
  import { applyAppearance } from "./lib/appearance";
  import { wallpaperUrl } from "./lib/wallpapers";
  import { fileKind, KIND_ICON } from "./lib/viewers/kinds";
  import Icon from "./lib/components/Icon.svelte";
  import Logo from "./lib/components/Logo.svelte";
  import Wordmark from "./lib/components/Wordmark.svelte";
  import Palette, { type PaletteItem } from "./lib/components/Palette.svelte";
  import Settings, {
    type VaultConfig,
    type PluginInfo,
    type HotkeyCommand,
  } from "./lib/components/Settings.svelte";
  import { comboOf, showCombo } from "./lib/hotkeys";
  import { getVersion } from "@tauri-apps/api/app";
  import { check as checkUpdate, type Update } from "@tauri-apps/plugin-updater";
  import { relaunch } from "@tauri-apps/plugin-process";
  import VaultPicker, { type SavedVault } from "./lib/components/VaultPicker.svelte";
  import GraphView, { type GraphNote } from "./lib/components/GraphView.svelte";
  import Gallery from "./lib/views/Gallery.svelte";
  import Documents from "./lib/views/Documents.svelte";
  import Home from "./lib/views/Home.svelte";
  import MediaView from "./lib/viewers/MediaView.svelte";
  import PdfView from "./lib/viewers/PdfView.svelte";
  import SheetView from "./lib/viewers/SheetView.svelte";
  import CanvasView from "./lib/viewers/CanvasView.svelte";
  import ExcalidrawView from "./lib/viewers/ExcalidrawView.svelte";
  import { emptyDrawing } from "./lib/viewers/excalidrawFormat";
  import PromptModal, { type TplPrompt } from "./lib/components/PromptModal.svelte";
  import FormatDock from "./lib/components/FormatDock.svelte";
  import ExportModal from "./lib/components/ExportModal.svelte";
  import Outline from "./lib/components/Outline.svelte";
  import WindowControls from "./lib/components/WindowControls.svelte";
  import { splitLink } from "./lib/markdown/links";
  import { findHeading } from "./lib/markdown/headings";
  import { revealPos, toggleFoldAt } from "./lib/editor/folding";
  import { noteToHtml } from "./lib/markdown/exportHtml";
  import ChatPanel, { type ChatSettings } from "./lib/plugins/ChatPanel.svelte";
  import { chatStore } from "./lib/plugins/chat.svelte";
  import type { LinkTarget } from "./lib/editor/context";
  import Mesa from "./lib/plugins/mesa/Mesa.svelte";
  import type { Settings as MesaSettings } from "./lib/plugins/mesa/core";
  import { enabledCore, pluginSettings } from "./lib/plugins/registry";

  type FolderNode = { kind: "folder"; name: string; path: string; children: TreeNode[] };
  type FileNode = { kind: "file"; name: string; path: string; extension: string };
  type TreeNode = FolderNode | FileNode;
  type SearchHit = { path: string; title: string; score: number; snippet: { text: string; hl: boolean }[] };
  type Tab = { id: number; history: string[]; index: number; pinned?: boolean };
  type Doc = { content: string; saved: string };

  const GRAPH = "silex:graph";
  const MESA = "silex:mesa";
  const GALLERY = "silex:gallery";
  const DOCS = "silex:documents";
  const HOME = "silex:home";
  const VIEW_TITLES: Record<string, string> = { [GRAPH]: "Grafo", [MESA]: "Mesa", [GALLERY]: "Galeria", [DOCS]: "Documentos", [HOME]: "Início" };
  const VIEW_ICONS: Record<string, string> = { [GRAPH]: "graph", [MESA]: "clipboard", [GALLERY]: "photos", [DOCS]: "files", [HOME]: "home" };
  const isView = (p: string | null) => !!p && p.startsWith("silex:");
  const AUTOSAVE_MS = 1000;
  const SEARCH_DEBOUNCE_MS = 120;
  const DEFAULT_CONFIG: VaultConfig = {
    theme: "",
    snippets: [],
    plugins: [],
    accent_hue: 214,
    accent: "",
    color_scheme: "dark",
    font_size: 16,
    line_width: 720,
    readable_line_width: true,
    core_plugins: null,
    plugin_settings: {},
    hotkeys: {},
  };

  // Listas suspensas (<select>) do app e dos plugins abrem no tema do Silex
  installSelects();

  // ---------- Estado ----------

  let vaults = $state<SavedVault[]>([]);
  let showVaults = $state(false);
  let booting = $state(true);

  let tree = $state<FolderNode | null>(null);
  let notes = $state<GraphNote[]>([]);
  let config = $state<VaultConfig>({ ...DEFAULT_CONFIG });
  /** Modo foco: só o texto na tela (no Minimalist, as barras aparecem sob o mouse) */
  let focusMode = $state(localStorage.getItem("silex.focus") === "1");
  /** No modo foco, a barra lateral só aparece flutuando, aberta pelo trilho */
  let focusSide = $state(false);
  $effect(() => {
    if (!focusMode) focusSide = false;
  });
  // Abrir um arquivo fecha o painel flutuante
  $effect(() => {
    void activePath;
    untrack(() => (focusSide = false));
  });
  $effect(() => {
    if (!focusSide) return;
    const close = (e: Event) => {
      if (e instanceof KeyboardEvent ? e.key === "Escape" : !(e.target as HTMLElement).closest?.(".sx-sidebar, .sx-rail, .sx-menu, .sx-overlay")) focusSide = false;
    };
    window.addEventListener("pointerdown", close, true);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("pointerdown", close, true);
      window.removeEventListener("keydown", close);
    };
  });
  /** Botão do trilho para um painel da barra lateral (no foco, abre/fecha o painel flutuante) */
  function railPanel(p: "files" | "search") {
    if (focusMode) {
      if (focusSide && sidebarOpen && panel === p) focusSide = false;
      else if (p === "search") openSearch();
      else {
        sidebarOpen = true;
        panel = p;
        focusSide = true;
      }
      return;
    }
    if (p === "search") openSearch();
    else if (sidebarOpen && panel === "files") sidebarOpen = false;
    else {
      sidebarOpen = true;
      panel = "files";
    }
  }
  $effect(() => {
    try {
      localStorage.setItem("silex.focus", focusMode ? "1" : "0");
    } catch {}
  });
  let plugins = $state<PluginInfo[]>([]);
  const expanded = new SvelteSet<string>();
  let selectedFolder = $state<string | null>(null);
  let renaming = $state<string | null>(null);
  /** Itens marcados na árvore com Ctrl+clique / Shift+clique (mover e excluir em lote) */
  const picked = new SvelteSet<string>();
  let pickAnchor: string | null = null;

  let nextTabId = 1;
  let tabs = $state<Tab[]>([{ id: nextTabId++, history: [], index: -1 }]);
  let activeId = $state(1);
  let docs = $state<Record<string, Doc>>({});
  let saving = $state(false);
  let toast = $state<{ text: string; error: boolean } | null>(null);

  let panel = $state<"files" | "search" | "outline">("files");
  let sidebarOpen = $state(true);
  let sidebarWidth = $state(272);
  let palette = $state<"commands" | "files" | null>(null);
  let settingsOpen = $state(false);
  let livePreview = $state(true);

  let query = $state("");
  let hits = $state<SearchHit[]>([]);
  let searchMs = $state<number | null>(null);
  let searchInput = $state<HTMLInputElement>();
  let editor = $state<ReturnType<typeof Editor>>();
  let titleInput = $state<HTMLInputElement>();

  const saveTimers = new Map<string, ReturnType<typeof setTimeout>>();

  // ---------- Derivados ----------

  const sep = /[\\/]/;
  const pathOf = (t: Tab) => (t.index >= 0 ? t.history[t.index] : null);
  const baseName = (p: string) => p.split(sep).pop() ?? p;
  const stem = (p: string) => baseName(p).replace(/\.md$/i, "");
  const relative = (p: string) => (tree && p.startsWith(tree.path) ? p.slice(tree.path.length + 1) : p);
  const dirOf = (p: string) => p.replace(/[\\/][^\\/]*$/, "");
  const tabTitle = (p: string | null) =>
    !p ? "Nova aba" : isView(p) ? (VIEW_TITLES[p] ?? p) : fileKind(p) === "markdown" ? stem(p) : fileKind(p) === "excalidraw" ? baseName(p).replace(/\.excalidraw(\.md)?$/i, "") : baseName(p);

  let activeTab = $derived(tabs.find((t) => t.id === activeId) ?? tabs[0]);
  let activePath = $derived(activeTab ? pathOf(activeTab) : null);
  let activeKind = $derived(activePath && !isView(activePath) ? fileKind(activePath) : null);
  let activeDoc = $derived(activePath && activeKind === "markdown" ? docs[activePath] : undefined);

  let crumbs = $derived(activePath && !isView(activePath) && tree ? relative(activePath).split(sep).slice(0, -1) : []);

  // ---------- Plugins nativos ----------
  let core = $derived(enabledCore(config));
  let templaterCfg = $derived(pluginSettings<any>(config, "templater"));
  let excalidrawCfg = $derived(pluginSettings<any>(config, "excalidraw"));
  let exportCfg = $derived(pluginSettings<any>(config, "export"));
  let mesaCfg = $derived(pluginSettings<MesaSettings>(config, "mesa"));
  let chatCfg = $derived(pluginSettings<ChatSettings>(config, "chat"));

  // ---------- Chat ----------
  // O painel só existe enquanto está aberto (nada do chat fica em memória fechado)
  // "full" = Silex AI em tela cheia (aberto pelo Início); não fica salvo como modo preferido
  let chatMode = $state<"closed" | "popup" | "side" | "full">("closed");
  let chatWidth = $state(420);
  function lastChatMode(): "popup" | "side" {
    try {
      return localStorage.getItem("silex.chat.mode") === "side" ? "side" : "popup";
    } catch {
      return "popup";
    }
  }
  function setChatMode(m: "closed" | "popup" | "side" | "full") {
    chatMode = m;
    if (m === "popup" || m === "side") {
      try {
        localStorage.setItem("silex.chat.mode", m);
      } catch {}
    }
  }
  const toggleChat = () => setChatMode(chatMode === "closed" ? lastChatMode() : "closed");

  function startChatResize(e: PointerEvent) {
    const startX = e.clientX;
    const startW = chatWidth;
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => (chatWidth = Math.min(760, Math.max(320, startW - (ev.clientX - startX))));
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
  }
  let settingsFocus = $state<string | null>(null);
  let promptState = $state<{ title: string; prompts: TplPrompt[]; resolve: (a: string[] | null) => void } | null>(null);
  let mesaCapture = $state<{ text: string; source: string | null; n: number } | null>(null);
  let pandoc = $state<string | null>(null);

  /** Notas abertas recentemente (para o Jev Home), por cofre */
  let recent = $state<string[]>([]);
  function touchRecent(path: string) {
    if (fileKind(path) !== "markdown") return;
    recent = [path, ...recent.filter((p) => p !== path)].slice(0, 30);
    try {
      localStorage.setItem(`silex.recent:${tree?.path}`, JSON.stringify(recent));
    } catch {}
  }
  // Contagem de palavras com atraso: contar o documento inteiro a cada tecla pesava em notas grandes
  let wordCount = $state(0);
  let countedPath: string | null = null;
  $effect(() => {
    const text = activeDoc?.content ?? "";
    const path = activePath;
    const count = () => {
      countedPath = path;
      const body = text.replace(/^---\n[\s\S]*?\n---\n?/, "");
      wordCount = (body.match(/\S+/g) ?? []).length;
    };
    if (path !== countedPath) return count();
    const t = setTimeout(count, 400);
    return () => clearTimeout(t);
  });

  let backlinks = $derived.by(() => {
    if (!activePath || activeKind !== "markdown") return 0;
    const target = stem(activePath).toLowerCase();
    return notes.filter(
      (n) => n.absolute_path !== activePath && n.links.some((l) => baseName(l).toLowerCase() === target),
    ).length;
  });

  let saveState = $derived(
    saving ? "saving" : activeDoc && activeDoc.content !== activeDoc.saved ? "dirty" : "saved",
  );

  /** Todos os arquivos do cofre, para resolver [[links]]/anexos e o seletor rápido. */
  let files = $derived.by(() => {
    const out: FileNode[] = [];
    const walk = (nodes: TreeNode[]) => {
      for (const n of nodes) n.kind === "folder" ? walk(n.children) : out.push(n);
    };
    if (tree) walk(tree.children);
    return out;
  });

  let fileIndex = $derived.by(() => {
    const byName = new Map<string, string>();
    const byRel = new Map<string, string>();
    for (const f of files) {
      const name = f.name.toLowerCase();
      if (!byName.has(name)) byName.set(name, f.path);
      byRel.set(relative(f.path).replace(/\\/g, "/").toLowerCase(), f.path);
    }
    return { byName, byRel };
  });

  /** Sugestões do [[autocompletar]]: nome curto quando único, senão o caminho relativo. Recentes primeiro. */
  let linkTargets = $derived.by(() => {
    const label = (f: FileNode) => (fileKind(f.path) === "markdown" ? stem(f.name) : f.name);
    const count = new Map<string, number>();
    for (const f of files) count.set(label(f).toLowerCase(), (count.get(label(f).toLowerCase()) ?? 0) + 1);
    const rank = new Map(recent.map((p, i) => [p, i]));
    const sorted = [...files].sort((a, b) => (rank.get(a.path) ?? 1e9) - (rank.get(b.path) ?? 1e9));
    const notesOnly: LinkTarget[] = [];
    const all: LinkTarget[] = [];
    const byPath = new Map<string, string>();
    for (const f of sorted) {
      const kind = fileKind(f.path);
      const rel = relative(f.path).replace(/\\/g, "/");
      const name = label(f);
      const t: LinkTarget = {
        label: name,
        link: count.get(name.toLowerCase()) === 1 ? name : kind === "markdown" ? rel.replace(/\.md$/i, "") : rel,
        detail: rel.includes("/") ? rel.slice(0, rel.lastIndexOf("/")) : "",
      };
      all.push(t);
      byPath.set(f.path, t.link);
      if (kind === "markdown" || kind === "excalidraw" || kind === "canvas") notesOnly.push(t);
    }
    return { notes: notesOnly, all, byPath };
  });

  /** Pastas do cofre (destinos de "Mover para…"). */
  let folders = $derived.by(() => {
    const out: string[] = [];
    const walk = (nodes: TreeNode[]) => {
      for (const n of nodes) if (n.kind === "folder") out.push(n.path), walk(n.children);
    };
    if (tree) walk(tree.children);
    return out;
  });

  let blockLangs = $derived(
    new Set([...plugins.filter((p) => p.enabled).flatMap((p) => p.code_blocks), ...(core.has("numerals") ? ["math", "numerals"] : [])]),
  );

  // ---------- Atualização ----------
  // Ao abrir (e a cada 6 h) consulta a última Release do GitHub; instala só quando o usuário pede

  let appVersion = $state("");
  let update = $state<Update | null>(null);
  let updating = $state<number | null>(null);

  async function lookForUpdate(manual = false) {
    try {
      const u = await checkUpdate();
      if (u) update = u;
      else if (manual) notify(`Você já está na versão mais recente (${appVersion}).`);
    } catch (e) {
      if (manual) fail(e);
    }
  }

  async function installUpdate() {
    const u = update;
    if (!u || updating !== null) return;
    await Promise.all(Object.keys(docs).map(save));
    let total = 0;
    let got = 0;
    updating = 0;
    try {
      await u.downloadAndInstall((ev) => {
        if (ev.event === "Started") total = ev.data.contentLength ?? 0;
        else if (ev.event === "Progress") {
          got += ev.data.chunkLength;
          updating = total ? got / total : 0;
        }
      });
      await relaunch();
    } catch (e) {
      updating = null;
      fail(e);
    }
  }

  // ---------- Tipos das propriedades ----------
  // Clicar no ícone de uma propriedade troca o tipo dela (Data, Lista...); vale para o cofre todo
  connectPropertyTypes({
    get: () => (config.property_types ?? {}) as Record<string, string>,
    set: (key, type) => {
      updateConfig({ ...config, property_types: { ...(config.property_types ?? {}), [key]: type } });
    },
  });

  // ---------- Avisos ----------

  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  function notify(text: string, error = false) {
    toast = { text, error };
    clearTimeout(toastTimer);
    if (!error) toastTimer = setTimeout(() => (toast = null), 3500);
  }
  const fail = (e: unknown) => notify(String(e), true);

  // ---------- Cofres ----------

  async function loadVault(path: string) {
    try {
      // Salva o que estiver pendente no cofre atual antes de trocar
      await Promise.all(Object.keys(docs).map(save));
      const opened = await invoke<{ tree: FolderNode; config: VaultConfig }>("open_vault", { vaultPath: path });
      tree = opened.tree;
      config = { ...DEFAULT_CONFIG, ...opened.config };
      expanded.clear();
      picked.clear();
      pickAnchor = null;
      selectedFolder = null;
      docs = {};
      resetEditorStates();
      try {
        recent = JSON.parse(localStorage.getItem(`silex.recent:${opened.tree.path}`) ?? "[]");
      } catch {
        recent = [];
      }
      // Abas fixadas voltam ao reabrir o cofre (vistas que não existem mais, como as do Jev, ficam de fora)
      const pinnedPaths = loadPinned(opened.tree.path);
      const restored: Tab[] = [];
      for (const p of pinnedPaths) {
        if (isView(p) ? !(p in VIEW_TITLES) : !treeHas(opened.tree, p)) continue;
        if (!isView(p) && fileKind(p) === "markdown") await ensureDoc(p).catch(() => {});
        restored.push({ id: nextTabId++, history: [p], index: 0, pinned: true });
      }
      const first = blankTab(opened.config);
      tabs = [...restored, first];
      activeId = restored.length ? restored[0].id : first.id;
      closedTabs = [];
      query = "";
      hits = [];
      toast = null;
      showVaults = false;
      vaults = await invoke<SavedVault[]>("list_vaults");
      applyAppearance(config);
      plugins = await invoke<PluginInfo[]>("list_plugins");
      notes = await invoke<GraphNote[]>("index_vault");
      docketAgendar(0);
    } catch (e) {
      fail(e);
    }
  }

  async function pickVault() {
    const dir = await openDialog({ directory: true, title: "Abrir pasta como cofre" });
    if (typeof dir === "string") await loadVault(dir);
  }

  async function forgetVault(path: string) {
    vaults = await invoke<SavedVault[]>("forget_vault", { path });
  }

  async function refreshTree(reindex = true) {
    if (!tree) return;
    tree = await invoke<FolderNode>("read_tree");
    if (reindex) notes = await invoke<GraphNote[]>("index_vault");
    if (query) runSearch();
  }

  async function updateConfig(next: VaultConfig) {
    const mesaChanged = JSON.stringify(next.plugin_settings?.mesa) !== JSON.stringify(config.plugin_settings?.mesa);
    config = next;
    try {
      plugins = await invoke<PluginInfo[]>("save_vault_config", { config: next });
      // A Mesa também espelha a configuração em Mesa/Core/Configuracao.md (como o original)
      if (mesaChanged && enabledCore(next).has("mesa")) await invoke("mesa_save_settings", { settings: pluginSettings(next, "mesa") });
      applyAppearance(next);
    } catch (e) {
      fail(e);
    }
  }

  // ---------- Árvore ----------

  function toggleFolder(path: string) {
    selectedFolder = path;
    if (expanded.has(path)) expanded.delete(path);
    else expanded.add(path);
  }

  /** Abre as pastas acima de `path` na árvore. */
  function reveal(path: string) {
    if (!tree) return;
    let dir = path;
    while ((dir = dirOf(dir)) && dir.length > tree.path.length) expanded.add(dir);
  }

  // ---------- Documentos ----------

  async function ensureDoc(path: string) {
    if (docs[path]) return;
    const content = await invoke<string>("read_note", { filePath: path });
    docs[path] = { content, saved: content };
  }

  /** Salvamentos em andamento por nota. Os comandos rodam fora da thread da janela e
   *  em paralelo, então dois salvamentos da mesma nota entram em fila (o mais novo grava por último). */
  const saveChains = new Map<string, Promise<void>>();

  function save(path: string): Promise<void> {
    clearTimeout(saveTimers.get(path));
    saveTimers.delete(path);
    const next = (saveChains.get(path) ?? Promise.resolve()).then(() => saveNow(path));
    saveChains.set(path, next);
    next.finally(() => saveChains.get(path) === next && saveChains.delete(path));
    return next;
  }

  // Docket: sincroniza ao abrir o cofre e 30 s depois do último salvamento (em segundo plano, sem travar).
  let docketTimer: ReturnType<typeof setTimeout> | undefined;
  function docketAgendar(ms = 30_000) {
    const d = pluginSettings<any>(config, "docket");
    if (!enabledCore(config).has("docket") || !d.auto || !d.url || !d.conexoes?.length) return;
    clearTimeout(docketTimer);
    docketTimer = setTimeout(() => invoke("docket_sincronizar").catch(() => {}), ms);
  }

  async function saveNow(path: string) {
    const doc = docs[path];
    if (!doc || doc.content === doc.saved) return;
    const snapshot = doc.content;
    saving = true;
    try {
      const note = await invoke<GraphNote>("save_note", { filePath: path, content: snapshot });
      doc.saved = snapshot;
      docketAgendar();
      const i = notes.findIndex((n) => n.absolute_path === path);
      if (i >= 0) notes[i] = note;
      else notes.push(note);
    } catch (e) {
      fail(e);
    } finally {
      saving = false;
    }
  }

  /** Ao voltar para o app, recarrega notas abertas que mudaram no disco (OneDrive, outro editor...). */
  async function reloadChanged() {
    // Só as notas visíveis em alguma aba (as outras são relidas ao abrir)
    const open = new Set(tabs.map(pathOf).filter((p): p is string => !!p && !isView(p)));
    for (const [path, doc] of Object.entries(docs)) {
      if (!open.has(path)) continue;
      if (doc.content !== doc.saved) continue; // não sobrescreve edição pendente
      const disk = await invoke<string>("read_note", { filePath: path }).catch(() => null);
      if (disk !== null && disk !== doc.saved && docs[path] === doc && doc.content === doc.saved) {
        doc.content = disk;
        doc.saved = disk;
      }
    }
  }

  function onEdit(path: string, value: string) {
    if (!docs[path]) return;
    docs[path].content = value;
    clearTimeout(saveTimers.get(path));
    saveTimers.set(path, setTimeout(() => save(path), AUTOSAVE_MS));
  }

  async function createNote(folder: string, name?: string) {
    const path = await invoke<string>("create_note", { folder, name: name ?? null });
    // Templater: template da pasta em notas novas (se configurado)
    if (core.has("templater")) {
      const tpl = await invoke<string | null>("templater_for_folder", { target: path }).catch(() => null);
      if (tpl) {
        const r = await renderTemplate(tpl, path);
        if (r) {
          await invoke("save_note", { filePath: path, content: r.text }).catch(fail);
          delete docs[path];
          pendingCursor = r.cursor;
        }
      }
    }
    // Árvore e índice (grafo/backlinks) atualizam em segundo plano: reindexar o cofre
    // inteiro levava segundos e segurava a abertura da nota
    refreshTree(false)
      .then(() => reveal(path))
      .catch(fail);
    invoke<GraphNote[]>("index_vault")
      .then((n) => (notes = n))
      .catch(fail);
    return path;
  }

  // ---------- Templater ----------

  let pendingCursor: number | null = null;

  /** Depois de aplicar um template com tp.file.cursor(), leva o cursor até lá. */
  function jumpToPendingCursor() {
    const pos = pendingCursor;
    pendingCursor = null;
    const v = view();
    if (pos === null || !v || !templaterCfg.auto_jump_to_cursor) return false;
    v.dispatch({ selection: { anchor: Math.min(pos, v.state.doc.length) }, scrollIntoView: true });
    v.focus();
    return true;
  }

  function askPrompts(title: string, prompts: TplPrompt[]): Promise<string[] | null> {
    return new Promise((resolve) => {
      promptState = { title, prompts, resolve };
      openPrompt = promptState;
    });
  }

  // Paleta e modal fecham (estado = null) antes de entregar a escolha; por isso a
  // promessa pendente fica numa variável comum, e não no estado reativo
  let openPrompt: { resolve: (a: string[] | null) => void } | null = null;
  function submitPrompts(answers: string[]) {
    openPrompt?.resolve(answers);
    openPrompt = null;
  }
  function closePrompts() {
    promptState = null;
    // fechar sem enviar cancela; enviar já resolveu (submit vem logo depois do fechamento)
    setTimeout(() => {
      openPrompt?.resolve(null);
      openPrompt = null;
    }, 0);
  }

  /** Renderiza um template para a nota alvo, perguntando o que tp.system.prompt pedir. */
  async function renderTemplate(template: string, target: string): Promise<{ text: string; cursor: number | null } | null> {
    let clipboard = "";
    try {
      clipboard = await navigator.clipboard.readText();
    } catch {}
    try {
      type R = { text: string; prompts: TplPrompt[]; cursor: number | null };
      let r = await invoke<R>("templater_render", { template, target, answers: [], clipboard });
      if (r.prompts.length) {
        const answers = await askPrompts(stem(template), r.prompts);
        if (!answers) return null;
        r = await invoke<R>("templater_render", { template, target, answers, clipboard });
      }
      return { text: r.text, cursor: r.cursor };
    } catch (e) {
      fail(e);
      return null;
    }
  }

  async function pickTemplate(): Promise<string | null> {
    const list = await invoke<{ path: string; name: string; folder: string }[]>("templater_list").catch(() => []);
    if (!list.length) {
      notify("Nenhum template encontrado. Defina a pasta em Configurações › Plugins › Templater.", true);
      return null;
    }
    return new Promise((resolve) => {
      templatePick = { items: list, resolve };
      openTemplate = templatePick;
    });
  }
  let templatePick = $state<{ items: { path: string; name: string; folder: string }[]; resolve: (p: string | null) => void } | null>(null);
  let openTemplate: { resolve: (p: string | null) => void } | null = null;
  let templateItems = $derived(
    (templatePick?.items ?? []).map((t) => ({
      id: t.path,
      title: t.name,
      detail: t.folder,
      icon: "file",
      run: () => {
        openTemplate?.resolve(t.path);
        openTemplate = null;
      },
    })),
  );
  function closeTemplatePick() {
    templatePick = null;
    setTimeout(() => {
      openTemplate?.resolve(null);
      openTemplate = null;
    }, 0);
  }

  async function insertTemplate() {
    const v = view();
    if (!v || !activePath || activeKind !== "markdown") return notify("Abra uma nota para inserir o template.", true);
    const tpl = await pickTemplate();
    if (!tpl) return;
    const target = activePath;
    const r = await renderTemplate(tpl, target);
    if (!r) return;
    const from = v.state.selection.main.from;
    v.dispatch(v.state.replaceSelection(r.text));
    if (r.cursor !== null && templaterCfg.auto_jump_to_cursor) {
      const pos = from + r.cursor;
      v.dispatch({ selection: { anchor: pos } });
    }
    v.focus();
  }

  async function noteFromTemplate() {
    if (!tree) return;
    const tpl = await pickTemplate();
    if (!tpl) return;
    try {
      const path = await invoke<string>("create_note", { folder: selectedFolder ?? tree.path, name: null });
      await refreshTree(false);
      const r = await renderTemplate(tpl, path);
      if (r) await invoke("save_note", { filePath: path, content: r.text });
      notes = await invoke<GraphNote[]>("index_vault");
      reveal(path);
      pendingCursor = r?.cursor ?? null;
      await openFile(path);
      await tick();
      jumpToPendingCursor() || (titleInput?.focus(), titleInput?.select());
    } catch (e) {
      fail(e);
    }
  }

  async function replaceTemplatesInNote() {
    const v = view();
    if (!v || !activePath) return;
    await save(activePath);
    const r = await renderTemplate(activePath, activePath);
    if (r) ed.setContent(v, r.text);
  }

  // ---------- Exportar ----------

  let exportState = $state<{ note: string; format: string; label: string } | null>(null);

  /** HTML da nota igual à leitura (LaTeX, Mermaid, callouts, grifos...). `standalone`: fontes embutidas para o arquivo .html. */
  async function exportHtml(note: string, standalone: boolean) {
    const md = docs[note]?.content ?? (await invoke<string>("read_note", { filePath: note }));
    return noteToHtml(
      md,
      {
        title: stem(note),
        resolveFile,
        assetUrl: (p) => convertFileSrc(p),
        readNote: editorHost.readNote,
        renderBlock: (lang, source, content) => invoke<BlockResult>("render_block", { lang, source, path: note, content }),
        blockLangs,
      },
      standalone,
    );
  }

  async function exportNote(format: "pdf" | "html" | "docx" | "epub" | "odt" | "rtf" | "tex" | "pptx") {
    if (!activePath || activeKind !== "markdown") return notify("Abra uma nota para exportar.", true);
    await save(activePath);
    const note = activePath;
    try {
      if (format === "pdf") {
        // PDF pelo diálogo de impressão do sistema (escolha "Salvar como PDF"),
        // a partir do mesmo HTML da exportação .html
        const html = await exportHtml(note, false);
        const frame = document.createElement("iframe");
        frame.style.cssText = "position:fixed;width:0;height:0;border:0;opacity:0";
        document.body.appendChild(frame);
        frame.srcdoc = html;
        await new Promise((r) => (frame.onload = r));
        await Promise.all([...frame.contentDocument!.images].map((img) => (img.complete ? null : new Promise((r) => (img.onload = img.onerror = r)))));
        frame.contentWindow!.focus();
        frame.contentWindow!.print();
        setTimeout(() => frame.remove(), 60_000);
        return;
      }
      const names: Record<string, string> = { html: "HTML", docx: "Word", epub: "EPUB", odt: "OpenDocument", rtf: "RTF", tex: "LaTeX", pptx: "PowerPoint" };
      exportState = { note, format, label: names[format] };
    } catch (e) {
      fail(e);
    }
  }

  // ---------- Canvas / Excalidraw ----------

  async function newCanvas() {
    if (!tree) return;
    try {
      const path = await invoke<string>("create_file", {
        folder: selectedFolder ?? tree.path,
        name: "Sem título",
        ext: "canvas",
        content: JSON.stringify({ nodes: [], edges: [] }, null, "	"),
      });
      await refreshTree(false);
      reveal(path);
      await openFile(path);
    } catch (e) {
      fail(e);
    }
  }

  async function newDrawing() {
    if (!tree) return;
    const folder = excalidrawCfg.folder?.trim() ? `${tree.path}${tree.path.includes("\\") ? "\\" : "/"}${excalidrawCfg.folder.trim()}` : tree.path;
    const stamp = new Date();
    const pad = (n: number) => String(n).padStart(2, "0");
    const name = `${excalidrawCfg.filenamePrefix ?? "Drawing "}${stamp.getFullYear()}-${pad(stamp.getMonth() + 1)}-${pad(stamp.getDate())} ${pad(stamp.getHours())}.${pad(stamp.getMinutes())}.${pad(stamp.getSeconds())}`;
    try {
      if (excalidrawCfg.folder?.trim()) await invoke("create_folder", { parent: tree.path, name: excalidrawCfg.folder.trim() }).catch(() => {});
      const path = await invoke<string>("create_file", { folder, name, ext: "excalidraw.md", content: emptyDrawing() });
      await refreshTree();
      reveal(path);
      await openFile(path);
    } catch (e) {
      fail(e);
    }
  }

  async function newNote(folder?: string) {
    if (!tree) return;
    try {
      const path = await createNote(folder ?? selectedFolder ?? tree.path);
      await openFile(path);
      await tick();
      jumpToPendingCursor() || (titleInput?.focus(), titleInput?.select());
    } catch (e) {
      fail(e);
    }
  }

  /**
   * Duplica uma nota na mesma pasta: "Nome duplicata1", "Nome duplicata2"...
   * Duplicar uma duplicata continua a sequência do original. Leva as edições
   * ainda não salvas. Desenhos (.excalidraw.md) mantêm a extensão dupla.
   */
  async function duplicateNote(path: string) {
    try {
      const drawing = /\.excalidraw\.md$/i.test(path);
      const name = baseName(path).replace(drawing ? /\.excalidraw\.md$/i : /\.md$/i, "");
      const base = name.replace(/ duplicata\d+$/, "");
      const dir = dirOf(path);
      const taken = new Set(files.filter((f) => dirOf(f.path) === dir).map((f) => f.name.toLowerCase()));
      let n = 1;
      while (taken.has(`${base} duplicata${n}${drawing ? ".excalidraw" : ""}.md`.toLowerCase())) n++;
      const content = docs[path]?.content ?? (await invoke<string>("read_note", { filePath: path }));
      const copy = await invoke<string>("create_note", { folder: dir, name: `${base} duplicata${n}${drawing ? ".excalidraw" : ""}` });
      await invoke("save_note", { filePath: copy, content });
      await refreshTree(false);
      reveal(copy);
      invoke<GraphNote[]>("index_vault")
        .then((x) => (notes = x))
        .catch(fail);
      await openFile(copy);
      notify(`Duplicada como “${stem(copy).replace(/\.excalidraw$/i, "")}”.`);
    } catch (e) {
      fail(e);
    }
  }

  async function newFolder(parent?: string) {
    if (!tree) return;
    try {
      const path = await invoke<string>("create_folder", { parent: parent ?? selectedFolder ?? tree.path, name: null });
      await refreshTree(false);
      reveal(path);
      expanded.add(dirOf(path));
      selectedFolder = path;
      renaming = path;
    } catch (e) {
      fail(e);
    }
  }

  /** Atualiza abas, cache e estados do editor depois de renomear/mover. */
  function remapPaths(from: string, to: string) {
    const map = (p: string) => (p === from ? to : p.startsWith(from + "\\") || p.startsWith(from + "/") ? to + p.slice(from.length) : p);
    for (const t of tabs) t.history = t.history.map(map);
    const nextDocs: Record<string, Doc> = {};
    for (const [k, v] of Object.entries(docs)) {
      nextDocs[map(k)] = v;
      if (map(k) !== k) renameEditorState(k, map(k));
    }
    docs = nextDocs;
    for (const e of [...expanded]) {
      if (map(e) !== e) {
        expanded.delete(e);
        expanded.add(map(e));
      }
    }
    if (selectedFolder) selectedFolder = map(selectedFolder);
  }

  async function renamePath(path: string, rawName: string) {
    renaming = null;
    let name = rawName.trim();
    const isNote = fileKind(path) === "markdown";
    if (!name || name === (isNote ? stem(path) : baseName(path))) return;
    if (isNote && !/\.md$/i.test(name)) name += ".md";
    try {
      await save(path);
      const next = await invoke<string>("rename_path", { path, newName: name });
      remapPaths(path, next);
      await refreshTree();
    } catch (e) {
      fail(e);
    }
  }

  const isUnder = (p: string, root: string) => p === root || p.startsWith(root + "\\") || p.startsWith(root + "/");
  const canMoveTo = (path: string, folder: string) => dirOf(path) !== folder && !isUnder(folder, path);
  /** Tira da lista os itens que já estão dentro de outra pasta da lista (movê-la já os leva). */
  const topLevel = (paths: string[]) => paths.filter((p) => !paths.some((q) => q !== p && isUnder(p, q)));

  // ----- Árvore atualizada no lugar (sem reler o cofre do disco) -----

  function findFolder(node: FolderNode, path: string): FolderNode | null {
    if (node.path === path) return node;
    for (const c of node.children) if (c.kind === "folder" && isUnder(path, c.path)) return findFolder(c, path);
    return null;
  }

  function detachNode(node: FolderNode, path: string): TreeNode | null {
    const i = node.children.findIndex((c) => c.path === path);
    if (i >= 0) return node.children.splice(i, 1)[0];
    for (const c of node.children) if (c.kind === "folder" && isUnder(path, c.path)) return detachNode(c, path);
    return null;
  }

  function rebase(n: TreeNode, from: string, to: string): TreeNode {
    const path = to + n.path.slice(from.length);
    return n.kind === "folder"
      ? { kind: "folder", name: n.name, path, children: n.children.map((c) => rebase(c, from, to)) }
      : { kind: "file", name: n.name, path, extension: n.extension };
  }

  /** Insere mantendo a ordem do Rust: pastas primeiro, depois arquivos, por nome sem caixa. */
  function insertSorted(folder: FolderNode, node: TreeNode) {
    const key = node.name.toLowerCase();
    let i = folder.children.findIndex((c) =>
      c.kind === node.kind ? c.name.toLowerCase() > key : c.kind === "file",
    );
    if (i < 0) i = folder.children.length;
    folder.children.splice(i, 0, node);
  }

  /** Move o nó na árvore em memória; devolve false se não achou (aí relê do disco). */
  function moveInTree(from: string, to: string): boolean {
    if (!tree) return false;
    const target = findFolder(tree, dirOf(to));
    if (!target) return false;
    const node = detachNode(tree, from);
    if (!node) return false;
    insertSorted(target, rebase(node, from, to));
    return true;
  }

  /** Move arquivos/pastas para outra pasta (arrastar e soltar, "Mover para…"), vários de uma vez. */
  async function movePaths(paths: string[], folder: string) {
    const list = topLevel(paths).filter((p) => canMoveTo(p, folder));
    if (!list.length || !tree) return;
    try {
      // Grava edições pendentes antes: o salvamento automático escreveria no caminho antigo
      await Promise.all(Object.keys(docs).filter((k) => list.some((p) => isUnder(k, p))).map(save));
      const r = await invoke<{ moved: [string, string][]; errors: string[] }>("move_paths", { paths: list, targetFolder: folder });
      let treeOk = true;
      for (const [from, to] of r.moved) {
        remapPaths(from, to);
        const map = (p: string) => (isUnder(p, from) ? to + p.slice(from.length) : p);
        notes = notes.map((n) =>
          isUnder(n.absolute_path, from) ? { ...n, absolute_path: map(n.absolute_path), relative_path: relative(map(n.absolute_path)) } : n,
        );
        recent = recent.map(map);
        treeOk = moveInTree(from, to) && treeOk;
      }
      if (!treeOk) await refreshTree(false);
      picked.clear();
      if (r.moved.length > 1) for (const [, to] of r.moved) picked.add(to);
      if (folder !== tree?.path) expanded.add(folder);
      if (r.moved.length) reveal(r.moved[0][1]);
      if (query) runSearch();
      const where = folder === tree?.path ? tree?.name : relative(folder).replace(/\\/g, "/");
      if (r.errors.length) notify(r.errors.join("\n"), true);
      else if (r.moved.length) notify(r.moved.length === 1 ? `Movido para ${where}` : `${r.moved.length} itens movidos para ${where}`);
    } catch (e) {
      fail(e);
    }
  }

  // ---------- Arrastar e soltar na árvore ----------

  /** Itens sendo arrastados (todos os marcados, se o arrasto começou num deles) */
  let dragPaths = $state<string[]>([]);
  let dropFolder = $state<string | null>(null);
  let dragOpenTimer: ReturnType<typeof setTimeout> | undefined;

  function onTreeDragStart(e: DragEvent, node: TreeNode) {
    if (picked.size > 1 && picked.has(node.path)) dragPaths = topLevel([...picked]);
    else {
      picked.clear();
      dragPaths = [node.path];
    }
    const dt = e.dataTransfer!;
    dt.effectAllowed = "copyMove";
    // Solto no editor, vira link para o(s) arquivo(s)
    const linkOf = (p: string) => {
      if (!files.some((f) => f.path === p)) return baseName(p);
      const link = linkTargets.byPath.get(p) ?? stem(p);
      return fileKind(p) === "markdown" ? `[[${link}]]` : `![[${link}]]`;
    };
    dt.setData("text/plain", dragPaths.map(linkOf).join("\n"));
  }

  function onTreeDragOver(e: DragEvent, folder: string) {
    if (!dragPaths.length || !dragPaths.some((p) => canMoveTo(p, folder))) return;
    e.preventDefault();
    e.stopPropagation();
    e.dataTransfer!.dropEffect = "move";
    if (dropFolder !== folder) {
      dropFolder = folder;
      // Pasta fechada abre depois de um instante com o item em cima
      clearTimeout(dragOpenTimer);
      if (!expanded.has(folder)) dragOpenTimer = setTimeout(() => dropFolder === folder && expanded.add(folder), 650);
    }
  }

  function onTreeDrop(e: DragEvent, folder: string) {
    const paths = dragPaths;
    if (!paths.length) return;
    e.preventDefault();
    e.stopPropagation();
    endTreeDrag();
    movePaths(paths, folder);
  }

  function endTreeDrag() {
    clearTimeout(dragOpenTimer);
    dragPaths = [];
    dropFolder = null;
  }

  // ----- Seleção múltipla na árvore -----

  /** Caminhos na ordem em que aparecem na árvore (pastas abertas incluídas), para o Shift+clique. */
  function visiblePaths(): string[] {
    const out: string[] = [];
    const walk = (nodes: TreeNode[]) => {
      for (const n of nodes) {
        out.push(n.path);
        if (n.kind === "folder" && expanded.has(n.path)) walk(n.children);
      }
    };
    if (tree) walk(tree.children);
    return out;
  }

  /** Clique na árvore: Ctrl marca/desmarca, Shift marca o intervalo, clique simples abre. */
  function onTreeClick(e: MouseEvent, node: TreeNode) {
    if (e.shiftKey) {
      const list = visiblePaths();
      const from = list.indexOf(pickAnchor ?? activePath ?? node.path);
      const to = list.indexOf(node.path);
      picked.clear();
      if (from < 0) picked.add(node.path);
      else for (let i = Math.min(from, to); i <= Math.max(from, to); i++) picked.add(list[i]);
      if (from < 0) pickAnchor = node.path;
      return;
    }
    if (e.ctrlKey || e.metaKey) {
      // O primeiro Ctrl+clique leva junto o item que já estava selecionado
      if (!picked.size) {
        const first = pickAnchor ?? (activePath && !isView(activePath) ? activePath : null);
        if (first && first !== node.path && visiblePaths().includes(first)) picked.add(first);
      }
      if (picked.has(node.path)) picked.delete(node.path);
      else picked.add(node.path);
      pickAnchor = node.path;
      return;
    }
    picked.clear();
    pickAnchor = node.path;
    if (node.kind === "folder") toggleFolder(node.path);
    else openFile(node.path);
  }

  // ---------- Seleção por área (arrastar no vazio da árvore, como na área de trabalho) ----------
  // Coordenadas no espaço do conteúdo rolável do .sx-sidebar-body. Ctrl/Shift somam à seleção.
  let marquee = $state<{ x0: number; y0: number; x1: number; y1: number } | null>(null);

  function startMarquee(e: PointerEvent) {
    const body = e.currentTarget as HTMLElement;
    if (e.button !== 0 || (e.target as HTMLElement).closest(".sx-tree-row, .sx-tree-rename, input")) return;
    e.preventDefault();
    // Posições lidas a cada movimento: a barra "N selecionados" aparece no meio
    // do arrasto e empurra a lista para baixo
    const at = (ev: PointerEvent) => {
      const box = body.getBoundingClientRect();
      return {
        x: Math.max(0, Math.min(body.clientWidth, ev.clientX - box.left)),
        y: Math.max(0, Math.min(body.scrollHeight, ev.clientY - box.top + body.scrollTop)),
      };
    };
    const p0 = at(e);
    const base = e.ctrlKey || e.metaKey || e.shiftKey ? new Set(picked) : new Set<string>();
    const rowsNow = () => {
      const box = body.getBoundingClientRect();
      return [...body.querySelectorAll<HTMLElement>(".sx-tree-row[data-path]")].map((el) => {
        const r = el.getBoundingClientRect();
        return { path: el.dataset.path!, top: r.top - box.top + body.scrollTop, bottom: r.bottom - box.top + body.scrollTop, left: r.left - box.left, right: r.right - box.left };
      });
    };
    let moved = false;
    let last = e;
    let scroller = 0;
    const update = (ev: PointerEvent) => {
      const p = at(ev);
      if (!moved && Math.hypot(p.x - p0.x, p.y - p0.y) < 4) return;
      moved = true;
      marquee = { x0: p0.x, y0: p0.y, x1: p.x, y1: p.y };
      const top = Math.min(p0.y, p.y), bottom = Math.max(p0.y, p.y);
      const left = Math.min(p0.x, p.x), right = Math.max(p0.x, p.x);
      picked.clear();
      for (const x of base) picked.add(x);
      for (const r of rowsNow()) if (r.bottom > top && r.top < bottom && r.right > left && r.left < right) picked.add(r.path);
    };
    // Perto da borda de cima/baixo a lista rola sozinha
    const tickScroll = () => {
      const box = body.getBoundingClientRect();
      const y = last.clientY;
      const dy = y < box.top + 24 ? -12 : y > box.bottom - 24 ? 12 : 0;
      if (dy && moved) {
        body.scrollTop += dy;
        update(last);
      }
      scroller = requestAnimationFrame(tickScroll);
    };
    scroller = requestAnimationFrame(tickScroll);
    const move = (ev: PointerEvent) => {
      last = ev;
      update(ev);
    };
    const up = () => {
      cancelAnimationFrame(scroller);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      marquee = null;
      if (!moved && !base.size) {
        // Clique simples no vazio: limpa a seleção
        picked.clear();
        selectedFolder = null;
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }

  let movePick = $state<string[] | null>(null);
  /** Destinos de "Mover para…". O caminho fica numa constante local: a paleta
   *  fecha (movePick = null) antes de executar o item escolhido. */
  let moveItems = $derived.by(() => {
    const from = movePick;
    const vault = tree;
    if (!from || !vault) return [];
    return [vault.path, ...folders]
      .filter((f) => from.some((p) => canMoveTo(p, f)))
      .map((f) => ({
        id: f,
        title: f === vault.path ? `${vault.name} (raiz)` : relative(f).replace(/\\/g, "/"),
        icon: "folder",
        run: () => movePaths(from, f),
      }));
  });

  /** Confirmação no tema do app (sem diálogo do sistema). */
  let confirmState = $state<{ text: string; ok: string; resolve: (v: boolean) => void } | null>(null);
  function confirmIn(text: string, ok: string): Promise<boolean> {
    return new Promise((resolve) => (confirmState = { text, ok, resolve }));
  }
  function answerConfirm(v: boolean) {
    confirmState?.resolve(v);
    confirmState = null;
  }

  async function deletePaths(paths: string[]) {
    const list = topLevel(paths);
    if (!list.length) return;
    const text = list.length === 1 ? `Mover “${baseName(list[0])}” para a Lixeira?` : `Mover ${list.length} itens para a Lixeira?`;
    if (!(await confirmIn(text, "Mover para a Lixeira"))) return;
    try {
      for (const p of list) clearTimeout(saveTimers.get(p));
      await invoke("delete_paths", { paths: list });
      const gone = (p: string) => list.some((root) => isUnder(p, root));
      for (const t of [...tabs]) if (pathOf(t) && gone(pathOf(t)!)) closeTab(t.id, true);
      for (const t of tabs) {
        const cur = pathOf(t);
        t.history = t.history.filter((p) => !gone(p));
        t.index = cur ? t.history.indexOf(cur) : -1;
      }
      for (const k of Object.keys(docs)) if (gone(k)) delete docs[k];
      notes = notes.filter((n) => !gone(n.absolute_path));
      recent = recent.filter((p) => !gone(p));
      picked.clear();
      let treeOk = true;
      if (tree) for (const p of list) treeOk = !!detachNode(tree, p) && treeOk;
      if (!treeOk) await refreshTree(false);
      if (query) runSearch();
    } catch (e) {
      fail(e);
    }
  }
  const deletePath = (path: string) => deletePaths([path]);

  /** Resolve [[alvo]] como o Obsidian: caminho relativo ou nome do arquivo, com ou sem .md. */
  function resolveFile(name: string): string | null {
    const clean = name.replace(/\\/g, "/").replace(/^\.\//, "").trim().toLowerCase();
    const { byName, byRel } = fileIndex;
    const withMd = /\.[a-z0-9]{1,5}$/i.test(clean) ? clean : `${clean}.md`;
    return byRel.get(withMd) ?? byRel.get(clean) ?? byName.get(baseName(withMd)) ?? byName.get(baseName(clean)) ?? null;
  }

  async function followLink(target: string, newTab: boolean) {
    if (!tree) return;
    // [[Nota#Cabeçalho]] abre a nota e rola até o cabeçalho; [[#Cabeçalho]] fica na mesma nota
    const { file, heading, path: headingPath } = splitLink(target);
    if (!file) {
      if (heading) goToHeading(headingPath);
      return;
    }
    try {
      const path = resolveFile(file) ?? (await createNote(tree.path, baseName(file)));
      await openFile(path, newTab);
      if (heading) {
        await tick();
        requestAnimationFrame(() => goToHeading(headingPath));
      }
    } catch (e) {
      fail(e);
    }
  }

  function goToHeading(headingPath: string[]) {
    const heading = headingPath[headingPath.length - 1] ?? "";
    const v = view();
    if (!v) return;
    const h = findHeading(v.state.doc.toString(), headingPath);
    if (h) revealPos(v, h.from);
    else notify(`Cabeçalho “${heading}” não encontrado`, true);
  }

  async function openOutline() {
    sidebarOpen = true;
    panel = "outline";
  }

  // ---------- Busca ----------

  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  let searchSeq = 0;

  async function runSearch() {
    const seq = ++searchSeq;
    const q = query.trim();
    if (!q || !tree) {
      hits = [];
      searchMs = null;
      return;
    }
    const t0 = performance.now();
    try {
      const result = await invoke<SearchHit[]>("search_vault", { query: q, limit: 100 });
      if (seq !== searchSeq) return;
      hits = result;
      searchMs = performance.now() - t0;
    } catch (e) {
      fail(e);
    }
  }

  function onQuery() {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(runSearch, SEARCH_DEBOUNCE_MS);
  }

  async function openSearch() {
    sidebarOpen = true;
    panel = "search";
    if (focusMode) focusSide = true;
    await tick();
    searchInput?.focus();
    searchInput?.select();
  }

  // ---------- Abas ----------

  const treeHas = (node: TreeNode, path: string): boolean =>
    node.path === path || (node.kind === "folder" && isUnder(path, node.path) && node.children.some((c) => treeHas(c, path)));

  async function openFile(path: string, inNewTab = false) {
    touchRecent(path);
    // Aba fixada não troca de arquivo: o novo abre ao lado
    if (!inNewTab && activeTab?.pinned && pathOf(activeTab) && pathOf(activeTab) !== path) inNewTab = true;
    if (!isView(path) && fileKind(path) === "markdown") {
      try {
        await ensureDoc(path);
      } catch (e) {
        fail(e);
        return;
      }
    }
    if (inNewTab) {
      const tab: Tab = { id: nextTabId++, history: [path], index: 0 };
      tabs.splice(tabs.findIndex((t) => t.id === activeId) + 1, 0, tab);
      activeId = tab.id;
      return;
    }
    const tab = activeTab;
    const current = pathOf(tab);
    if (current === path) return;
    if (current && !isView(current)) save(current);
    tab.history = [...tab.history.slice(0, tab.index + 1), path];
    tab.index = tab.history.length - 1;
  }

  /** Abre (ou foca) uma vista especial: grafo, Mesa. */
  function openView(v: string, reuse = true) {
    const existing = reuse ? tabs.find((t) => pathOf(t) === v) : undefined;
    if (existing) activeId = existing.id;
    else openFile(v, pathOf(activeTab) !== null);
  }
  const openGraph = () => openView(GRAPH);

  // Galeria (imagens) e Documentos (o que não é nota nem imagem), a partir da árvore já carregada
  const libItem = (f: FileNode) => ({ path: f.path, rel: relative(f.path).replace(/\\/g, "/"), name: f.name });
  let homeCfg = $derived(pluginSettings<any>(config, "home"));
  // Wallpaper do Início: a pasta das imagens próprias precisa ser liberada antes de carregar
  let wallpaperReady = $state(false);
  invoke("wallpaper_ready").then(() => (wallpaperReady = true)).catch(() => {});
  let homeWallpaper = $derived.by(() => {
    const v: string = homeCfg.wallpaper ?? "";
    if (!v || (!v.startsWith("builtin:") && !wallpaperReady)) return null;
    return wallpaperUrl(v);
  });
  function setHomeWallpaper(v: string) {
    updateConfig({ ...config, plugin_settings: { ...config.plugin_settings, home: { ...homeCfg, wallpaper: v } } });
  }
  async function pickHomeWallpaper() {
    const file = await openDialog({ title: "Escolher wallpaper", filters: [{ name: "Imagens", extensions: ["jpg", "jpeg", "png", "webp", "gif", "bmp"] }] });
    if (typeof file !== "string") return;
    try {
      setHomeWallpaper(await invoke<string>("import_wallpaper", { path: file }));
    } catch (e) {
      fail(e);
    }
  }
  let noteItems = $derived(files.filter((f) => /\.md$/i.test(f.name) && fileKind(f.path) === "markdown").map((f) => ({ ...libItem(f), name: stem(f.name) })));
  let recentItems = $derived.by(() => {
    const byPath = new Map(noteItems.map((n) => [n.path, n]));
    return recent.map((p) => byPath.get(p)).filter((n) => !!n);
  });
  let tagIndex = $derived.by(() => {
    const out = new Map<string, string[]>();
    for (const n of notes) for (const t of n.tags) out.set(t, [...(out.get(t) ?? []), n.absolute_path]);
    return out;
  });

  let galleryItems = $derived(files.filter((f) => fileKind(f.path) === "image").map(libItem));
  let docItems = $derived(
    files
      .filter((f) => {
        const k = fileKind(f.path);
        return k !== "markdown" && k !== "image" && k !== "excalidraw";
      })
      .map(libItem),
  );

  function libraryMenu(e: MouseEvent, path: string) {
    e.preventDefault();
    popupMenu([
      { text: "Abrir em nova aba", action: () => openFile(path, true) },
      { text: "Abrir no aplicativo padrão", action: () => openPath(path) },
      "separator",
      { text: "Mostrar na árvore", action: () => ((sidebarOpen = true), (panel = "files"), reveal(path)) },
      { text: "Mostrar no Explorador", action: () => revealItemInDir(path) },
      { text: "Copiar caminho", action: () => navigator.clipboard.writeText(path) },
    ]);
  }

  /** Caminho absoluto a partir do relativo ao cofre ("pasta/nota.md"). */
  function absFromRel(rel: string) {
    const root = tree?.path ?? "";
    const win = root.includes("\\");
    return `${root}${win ? "\\" : "/"}${win ? rel.replace(/\//g, "\\") : rel}`;
  }

  function openPluginSettings(id: string) {
    settingsFocus = id;
    settingsOpen = true;
  }

  /** Botões das configurações dos plugins (testar chave, reindexar...). */
  async function pluginAction(plugin: string, action: string): Promise<string | void> {
    switch (action) {
      case "jev-test-mesa": {
        const v = await invoke<number>("jev_test", { model: mesaCfg.jevModel || "jev-latest" });
        return `Jev funcionando (${v.toFixed(2)}).`;
      }
      case "llm-test":
        await invoke("llm_test", { provider: mesaCfg.provider, model: mesaCfg.model });
        return "Conexão funcionando.";
      case "docket-sync": {
        const rs = await invoke<any[]>("docket_sincronizar");
        if (!rs.length) return "Nada configurado: preencha o endereço e conecte um projeto.";
        return rs
          .map((r) => (r.ok ? `${r.projeto}: ${r.resultado.total} notas (+${r.resultado.enviados}, −${r.resultado.removidos})` : `${r.projeto}: ${r.erro}`))
          .join(" · ");
      }
    }
  }

  /** Aba nova: abre no Início, se o plugin estiver ligado e configurado para isso */
  function blankTab(cfg: VaultConfig = config): Tab {
    const home = enabledCore(cfg).has("home") && pluginSettings<any>(cfg, "home").newTab;
    return { id: nextTabId++, history: home ? [HOME] : [], index: home ? 0 : -1 };
  }

  function newTab() {
    const tab = blankTab();
    tabs.push(tab);
    activeId = tab.id;
  }

  /** Fecha a aba. Aba fixada só fecha com force (menu da aba). */
  function closeTab(id: number, force = false) {
    const i = tabs.findIndex((t) => t.id === id);
    if (i < 0) return;
    if (tabs[i].pinned && !force) return notify("Aba fixada. Desafixe (clique direito) para fechar.");
    const path = pathOf(tabs[i]);
    if (path && !isView(path)) save(path);
    if (tabs[i].history.length) closedTabs = [...closedTabs.slice(-19), { history: [...tabs[i].history], index: tabs[i].index }];
    tabs.splice(i, 1);
    if (tabs.length === 0) tabs.push({ id: nextTabId++, history: [], index: -1 });
    if (id === activeId) activeId = tabs[Math.min(i, tabs.length - 1)].id;
    if (path && !isView(path)) setTimeout(() => forgetDoc(path), AUTOSAVE_MS + 500);
  }

  /** Libera da memória a nota que não está mais em nenhuma aba (já salva). */
  function forgetDoc(path: string) {
    const doc = docs[path];
    if (!doc || doc.content !== doc.saved || saveTimers.has(path) || saveChains.has(path)) return;
    if (tabs.some((t) => t.history.includes(path))) return;
    delete docs[path];
    dropEditorState(path);
  }

  // Abas fechadas recentemente (Ctrl+Shift+T reabre)
  let closedTabs = $state<{ history: string[]; index: number }[]>([]);
  async function reopenTab() {
    const last = closedTabs.at(-1);
    if (!last) return;
    closedTabs = closedTabs.slice(0, -1);
    const path = last.history[last.index];
    if (path && !isView(path) && fileKind(path) === "markdown") await ensureDoc(path).catch(() => {});
    const tab: Tab = { id: nextTabId++, history: last.history, index: last.index };
    tabs.push(tab);
    activeId = tab.id;
  }

  function togglePinTab(id: number) {
    const tab = tabs.find((t) => t.id === id);
    if (!tab) return;
    tab.pinned = !tab.pinned;
    sortPinned();
  }
  /** Fixadas ficam sempre à esquerda, na ordem em que estão */
  function sortPinned() {
    tabs = [...tabs.filter((t) => t.pinned), ...tabs.filter((t) => !t.pinned)];
  }

  const pinnedKey = (vault: string) => `silex.pinned:${vault}`;
  function loadPinned(vault: string): string[] {
    try {
      const v = JSON.parse(localStorage.getItem(pinnedKey(vault)) ?? "[]");
      return Array.isArray(v) ? v.filter((p) => typeof p === "string") : [];
    } catch {
      return [];
    }
  }
  $effect(() => {
    const vault = tree?.path;
    const paths = tabs.filter((t) => t.pinned).map(pathOf).filter((p): p is string => !!p);
    if (!vault) return;
    try {
      localStorage.setItem(pinnedKey(vault), JSON.stringify(paths));
    } catch {}
  });

  function goTab(n: number) {
    const t = n === 9 ? tabs.at(-1) : tabs[n - 1];
    if (t) activeId = t.id;
  }

  function cycleTab(dir: 1 | -1) {
    const i = tabs.findIndex((t) => t.id === activeId);
    activeId = tabs[(i + dir + tabs.length) % tabs.length].id;
  }

  async function navigate(dir: 1 | -1) {
    const tab = activeTab;
    const next = tab.index + dir;
    if (next < 0 || next >= tab.history.length) return;
    const current = pathOf(tab);
    if (current && !isView(current)) save(current);
    const target = tab.history[next];
    if (fileKind(target) === "markdown" && !isView(target)) await ensureDoc(target).catch(fail);
    tab.index = next;
  }

  let draggedTab: number | null = null;
  let dropTarget = $state<number | null>(null);
  function onTabDrop(targetId: number) {
    dropTarget = null;
    if (draggedTab === null || draggedTab === targetId) return;
    const [moved] = tabs.splice(
      tabs.findIndex((t) => t.id === draggedTab),
      1,
    );
    tabs.splice(
      tabs.findIndex((t) => t.id === targetId),
      0,
      moved,
    );
    draggedTab = null;
    sortPinned();
  }

  // ---------- Editor ----------

  const view = (): EditorView | undefined => editor?.getView();

  const editorHost: Omit<EditorHost, "path"> = {
    openLink: followLink,
    openExternal: (url) => {
      if (/^https?:\/\//i.test(url)) openUrl(url);
      else followLink(decodeURIComponent(url), false);
    },
    resolveFile,
    assetUrl: (p) => convertFileSrc(p),
    renderBlock: (lang, source, content) =>
      invoke<BlockResult>("render_block", { lang, source, path: activePath ?? "", content }),
    blockLangs: () => blockLangs,
    excelPaste: () => core.has("excel-paste"),
    taskMenu: (v, pos) =>
      popupMenu(
        TASK_STATUSES.map((s) => ({
          text: `[${s.char}]  ${s.label}`,
          checked: v.state.sliceDoc(pos, pos + 1) === s.char,
          action: () => v.dispatch({ changes: { from: pos, to: pos + 1, insert: s.char } }),
        })),
      ),
    linkTargets: (embed) => (embed ? linkTargets.all : linkTargets.notes),
    readNote: (p) => (docs[p] ? Promise.resolve(docs[p].content) : invoke<string>("read_note", { filePath: p }).catch(() => null)),
    saveImage: async (data, ext) => {
      const note = activePath;
      if (!note || activeKind !== "markdown") return null;
      try {
        // Bytes crus no corpo da requisição (sem JSON); o Rust grava na pasta de anexos
        const name = await invoke<string>("save_attachment", data, {
          headers: { "x-note": encodeURIComponent(note), "x-ext": ext },
        });
        await refreshTree(false);
        return name;
      } catch (e) {
        fail(e);
        return null;
      }
    },
  };

  let showDock = $state(true);
  try {
    showDock = localStorage.getItem("silex.dock") !== "0";
  } catch {}
  function toggleDock() {
    showDock = !showDock;
    try {
      localStorage.setItem("silex.dock", showDock ? "1" : "0");
    } catch {}
  }

  function insertMenu(v: EditorView): MenuEntry[] {
    return [
      { text: "Tabela", action: () => ed.insertTable(v) },
      { text: "Bloco de código", action: () => ed.insertCodeBlock(v) },
      { text: "Link para nota", action: () => ed.insertWikilink(v) },
      { text: "Bloco rustview", action: () => ed.insertBlock(v, RUSTVIEW_SAMPLE) },
      "separator",
      ...CALLOUT_TYPES.map((c) => ({
        text: `Callout: ${c.title}`,
        action: () => ed.insertBlock(v, `> [!${c.type}] ${c.title}\n> `),
      })),
    ];
  }

  function editorMenu(v: EditorView) {
    popupMenu([
      "cut",
      "copy",
      "paste",
      "selectAll",
      "separator",
      {
        text: "Formatar",
        items: [
          { text: "Negrito", action: () => ed.toggleWrap(v, "**") },
          { text: "Itálico", action: () => ed.toggleWrap(v, "*") },
          { text: "Realce", action: () => ed.toggleWrap(v, "==") },
          { text: "Tachado", action: () => ed.toggleWrap(v, "~~") },
          { text: "Código", action: () => ed.toggleWrap(v, "`") },
          "separator",
          { text: "Lista", action: () => ed.toggleLinePrefix(v, "bullet") },
          { text: "Lista numerada", action: () => ed.toggleLinePrefix(v, "number") },
          { text: "Citação", action: () => ed.toggleLinePrefix(v, "quote") },
        ],
      },
      { text: "Inserir", items: insertMenu(v) },
      {
        text: "Tarefa",
        items: TASK_STATUSES.map((s) => ({ text: `[${s.char}]  ${s.label}`, action: () => ed.setTaskStatus(v, s.char) })),
      },
      "separator",
      { text: "Adicionar propriedade", action: () => ed.addProperty(v) },
    ]);
  }

  const RUSTVIEW_SAMPLE = [
    "```rustview",
    "let tasks = current().tasks;",
    'let feitas = count(tasks, |t| t.status == "x");',
    "header(3, `Tarefas: ${feitas}/${tasks.len()}`);",
    "```",
  ].join("\n");

  async function runPluginCommand(plugin: string, command: string) {
    const v = view();
    const path = activeKind === "markdown" ? activePath : null;
    try {
      const out = await invoke<{ actions: { type: string; text?: string; target?: string }[] }>("run_plugin_command", {
        plugin,
        command,
        note: { path: path ?? "", content: v?.state.doc.toString() ?? "", selection: v ? ed.selectionText(v) : "" },
      });
      for (const a of out.actions ?? []) {
        if (a.type === "replace_selection" && v) ed.replaceSelection(v, a.text ?? "");
        else if (a.type === "set_content" && v) ed.setContent(v, a.text ?? "");
        else if (a.type === "notice") notify(a.text ?? "");
        else if (a.type === "open" && a.target) followLink(a.target, false);
      }
    } catch (e) {
      fail(e);
    }
  }

  // ---------- Menus da árvore ----------

  function treeMenu(e: MouseEvent, node: TreeNode | null) {
    e.preventDefault();
    e.stopPropagation();
    if (!tree) return;
    const root = tree.path;
    if (!node) {
      popupMenu([
        { text: "Nova nota", action: () => newNote(root) },
        { text: "Nova pasta", action: () => newFolder(root) },
        "separator",
        { text: "Mostrar no Explorador", action: () => openPath(root) },
      ]);
      return;
    }
    // Clique direito num item marcado (com outros): ações em lote
    if (picked.size > 1 && picked.has(node.path)) {
      const many = topLevel([...picked]);
      popupMenu([
        { text: `Mover ${many.length} itens para…`, action: () => (movePick = many) },
        { text: `Excluir ${many.length} itens`, action: () => deletePaths(many) },
        "separator",
        { text: "Limpar seleção", action: () => picked.clear() },
      ]);
      return;
    }
    picked.clear();
    const common: MenuEntry[] = [
      { text: "Renomear", action: () => (renaming = node.path) },
      { text: "Mover para…", action: () => (movePick = [node.path]) },
      { text: "Excluir", action: () => deletePath(node.path) },
      "separator",
      { text: "Mostrar no Explorador", action: () => revealItemInDir(node.path) },
      { text: "Copiar caminho", action: () => navigator.clipboard.writeText(node.path) },
    ];
    if (node.kind === "folder") {
      popupMenu([
        { text: "Nova nota aqui", action: () => newNote(node.path) },
        { text: "Nova pasta aqui", action: () => newFolder(node.path) },
        "separator",
        ...common,
      ]);
    } else {
      popupMenu([
        { text: "Abrir em nova aba", action: () => openFile(node.path, true) },
        ...(fileKind(node.path) === "other" ? [{ text: "Abrir no aplicativo padrão", action: () => openPath(node.path) }] : []),
        ...(/\.md$/i.test(node.path) ? [{ text: "Duplicar", action: () => duplicateNote(node.path) }] : []),
        "separator",
        ...common,
      ]);
    }
  }

  function tabMenu(e: MouseEvent, tab: Tab) {
    e.preventDefault();
    const path = pathOf(tab);
    popupMenu([
      { text: tab.pinned ? "Desafixar aba" : "Fixar aba", action: () => togglePinTab(tab.id) },
      "separator",
      { text: "Fechar", action: () => closeTab(tab.id, true) },
      { text: "Fechar outras abas", action: () => closeOthers(tab.id) },
      ...(path && /\.md$/i.test(path) ? (["separator", { text: "Duplicar nota", action: () => duplicateNote(path) }] as MenuEntry[]) : []),
      ...(path && !isView(path)
        ? (["separator", { text: "Mostrar no Explorador", action: () => revealItemInDir(path) }] as MenuEntry[])
        : []),
    ]);
  }

  /** Fecha as outras abas (as fixadas ficam) */
  function closeOthers(id: number) {
    tabs.filter((t) => t.id !== id && !t.pinned).forEach((t) => closeTab(t.id));
  }

  // ---------- Paleta ----------

  /** Comando da paleta. hotkey é o atalho padrão; editor = só com o editor focado;
   *  typing = false não dispara com o foco num campo de texto. */
  type Command = PaletteItem & { when?: boolean; editor?: boolean; typing?: boolean };

  let baseCommands = $derived.by((): Command[] => {
    const hasNote = activeKind === "markdown";
    const v = () => view();
    const items: Command[] = [
      { id: "palette", title: "Abrir paleta de comandos", hotkey: "Ctrl+P", icon: "command", run: () => openPalette("commands") },
      { id: "note.save", title: "Salvar agora", hotkey: "Ctrl+S", icon: "check", run: () => activeDoc && activePath && save(activePath) },
      { id: "note.new", title: "Criar nova nota", hotkey: "Ctrl+N", icon: "edit", run: () => newNote() },
      { id: "folder.new", title: "Criar nova pasta", hotkey: "Ctrl+Shift+N", icon: "folder-plus", run: () => newFolder() },
      { id: "switcher", title: "Abrir arquivo rapidamente", hotkey: "Ctrl+O", icon: "file", run: () => openPalette("files") },
      { id: "search", title: "Buscar no cofre", hotkey: "Ctrl+Shift+F", icon: "search", run: openSearch },
      { id: "graph", title: "Abrir visualização em grafo", hotkey: "Ctrl+G", icon: "graph", run: openGraph },
      { id: "home.open", title: "Abrir Início", icon: "home", when: !!tree && core.has("home"), run: () => openView(HOME) },
      { id: "gallery", title: "Abrir galeria de imagens", icon: "photos", when: !!tree, run: () => openView(GALLERY) },
      { id: "documents", title: "Abrir documentos (PDFs, planilhas e outros)", icon: "files", when: !!tree, run: () => openView(DOCS) },
      { id: "settings", title: "Abrir configurações", hotkey: "Ctrl+,", icon: "settings", run: () => (settingsOpen = true) },
      { id: "vaults", title: "Trocar de cofre…", hotkey: "Ctrl+Shift+O", icon: "vaults", run: () => (showVaults = true) },
      {
        id: "prop.add",
        title: "Adicionar propriedade à nota",
        icon: "list",
        when: hasNote,
        run: () => {
          const ev = v();
          if (ev) ed.addProperty(ev);
        },
      },
      {
        id: "note.rename",
        title: "Renomear arquivo atual",
        hotkey: "F2",
        icon: "pencil",
        when: !!activeKind,
        typing: false,
        run: () => (activeKind === "markdown" ? tick().then(() => (titleInput?.focus(), titleInput?.select())) : activePath && (renaming = activePath)),
      },
      { id: "note.duplicate", title: "Duplicar nota atual", icon: "copy", when: !!activePath && /\.md$/i.test(activePath), run: () => activePath && duplicateNote(activePath) },
      { id: "note.move", title: "Mover arquivo atual para…", icon: "folder-input", when: !!activeKind, run: () => activePath && (movePick = [activePath]) },
      { id: "dock", title: showDock ? "Ocultar barra de formatação" : "Mostrar barra de formatação", icon: "bold", when: hasNote, run: toggleDock },
      { id: "note.delete", title: "Excluir arquivo atual", icon: "trash", when: !!activeKind, run: () => activePath && deletePath(activePath) },
      { id: "note.reveal", title: "Revelar arquivo na árvore", hotkey: "Ctrl+Shift+E", icon: "folder", when: !!activeKind, run: () => {
          if (!activePath) return;
          sidebarOpen = true;
          panel = "files";
          reveal(activePath);
        } },
      { id: "source", title: livePreview ? "Mudar para modo fonte (Markdown cru)" : "Mudar para visualização ao vivo", hotkey: "Ctrl+E", icon: "code", when: hasNote, run: () => (livePreview = !livePreview) },
      { id: "sidebar", title: "Alternar barra lateral", hotkey: "Ctrl+B", icon: "sidebar", run: () => (sidebarOpen = !sidebarOpen) },
      { id: "focus", title: focusMode ? "Sair do modo foco" : "Entrar no modo foco", hotkey: "Ctrl+Alt+F", icon: "target", run: () => (focusMode = !focusMode) },
      { id: "outline", title: "Mostrar sumário da nota", hotkey: "Ctrl+Shift+U", icon: "list", when: hasNote, run: openOutline },
      { id: "fold.toggle", title: "Retrair/expandir seção ou lista no cursor", icon: "collapse", when: hasNote, run: () => {
          const v = view();
          if (v) toggleFoldAt(v, v.state.selection.main.head);
        } },
      { id: "tab.new", title: "Nova aba", hotkey: "Ctrl+T", icon: "plus", run: newTab },
      { id: "tab.close", title: "Fechar aba", hotkey: "Ctrl+W", icon: "x", run: () => closeTab(activeId) },
      { id: "tab.reopen", title: "Reabrir aba fechada", hotkey: "Ctrl+Shift+T", icon: "undo", run: reopenTab },
      { id: "tab.pin", title: activeTab?.pinned ? "Desafixar aba" : "Fixar aba", hotkey: "Ctrl+Alt+P", icon: "pin", run: () => togglePinTab(activeId) },
      { id: "tab.close-others", title: "Fechar outras abas", icon: "x", run: () => closeOthers(activeId) },
      { id: "tab.next", title: "Próxima aba", hotkey: "Ctrl+Tab", icon: "forward", run: () => cycleTab(1) },
      { id: "tab.prev", title: "Aba anterior", hotkey: "Ctrl+Shift+Tab", icon: "back", run: () => cycleTab(-1) },
      ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => ({
        id: `tab.go.${n}`,
        title: n === 9 ? "Ir para a última aba" : `Ir para a aba ${n}`,
        hotkey: `Ctrl+${n}`,
        icon: "file",
        run: () => goTab(n),
      })),
      { id: "nav.back", title: "Voltar", hotkey: "Alt+ArrowLeft", icon: "back", run: () => navigate(-1) },
      { id: "nav.forward", title: "Avançar", hotkey: "Alt+ArrowRight", icon: "forward", run: () => navigate(1) },
      { id: "app.update", title: "Verificar atualizações do Silex", icon: "download", run: () => lookForUpdate(true) },
      { id: "vault.reload", title: "Recarregar cofre", icon: "refresh", run: () => refreshTree() },
      { id: "task.toggle", title: "Alternar tarefa", hotkey: "Ctrl+L", icon: "check", when: hasNote, editor: true, run: () => {
          const ev = v();
          if (ev) ed.setTaskStatus(ev, null);
        } },
      ...TASK_STATUSES.map((s) => ({
        id: `task.${s.name}`,
        title: `Tarefa: marcar como ${s.label.toLowerCase()} [${s.char}]`,
        icon: "check",
        when: hasNote,
        run: () => {
          const ev = v();
          if (ev) ed.setTaskStatus(ev, s.char);
        },
      })),
      ...CALLOUT_TYPES.map((c) => ({
        id: `callout.${c.type}`,
        title: `Inserir callout: ${c.title}`,
        icon: "quote",
        when: hasNote,
        run: () => {
          const ev = v();
          if (ev) ed.insertBlock(ev, `> [!${c.type}] ${c.title}\n> `);
        },
      })),
      { id: "insert.rustview", title: "Inserir bloco rustview", icon: "code", when: hasNote, run: () => {
          const ev = v();
          if (ev) ed.insertBlock(ev, RUSTVIEW_SAMPLE);
        } },
      { id: "insert.link", title: "Inserir link para nota", hotkey: "Ctrl+K", icon: "link", when: hasNote, editor: true, run: () => {
          const ev = v();
          if (ev) ed.insertWikilink(ev);
        } },
      { id: "insert.table", title: "Inserir tabela", icon: "sheet", when: hasNote, run: () => {
          const ev = v();
          if (ev) ed.insertTable(ev);
        } },
      { id: "line.up", title: "Mover linha para cima", hotkey: "Ctrl+Shift+ArrowUp", icon: "back", when: hasNote, editor: true, run: () => {
          const ev = v();
          if (ev) ed.moveLines(ev, -1, livePreview);
        } },
      { id: "line.down", title: "Mover linha para baixo", hotkey: "Ctrl+Shift+ArrowDown", icon: "forward", when: hasNote, editor: true, run: () => {
          const ev = v();
          if (ev) ed.moveLines(ev, 1, livePreview);
        } },
      // ----- Plugins nativos -----
      { id: "mesa.open", title: "Mesa: abrir mesa", hotkey: "Ctrl+Shift+M", icon: "clipboard", when: core.has("mesa"), run: () => openView(MESA) },
      { id: "mesa.capture", title: "Mesa: capturar tarefa", hotkey: "Ctrl+Alt+N", icon: "plus", when: core.has("mesa"), run: () => {
          openView(MESA);
          mesaCapture = { text: "", source: null, n: Date.now() };
        } },
      { id: "mesa.capture-sel", title: "Mesa: capturar seleção como tarefa", icon: "plus", when: core.has("mesa") && hasNote, run: () => {
          const ev = v();
          const text = ev ? ed.selectionText(ev) : "";
          const source = activePath ? relative(activePath).replace(/\\/g, "/") : null;
          openView(MESA);
          mesaCapture = { text, source, n: Date.now() };
        } },
      { id: "tpl.insert", title: "Templater: inserir template", icon: "file", when: core.has("templater") && hasNote, run: insertTemplate },
      { id: "tpl.new", title: "Templater: criar nota a partir de template", icon: "file", when: core.has("templater"), run: noteFromTemplate },
      { id: "tpl.replace", title: "Templater: substituir templates na nota atual", icon: "refresh", when: core.has("templater") && hasNote, run: replaceTemplatesInNote },
      { id: "export.pdf", title: "Exportar: PDF", icon: "pdf", when: core.has("export") && hasNote, run: () => exportNote("pdf") },
      { id: "export.html", title: "Exportar: HTML", icon: "file", when: core.has("export") && hasNote, run: () => exportNote("html") },
      { id: "export.docx", title: "Exportar: Word (.docx)", icon: "file", when: core.has("export") && hasNote, run: () => exportNote("docx") },
      ...(["epub", "odt", "rtf", "tex", "pptx"] as const).map((f) => ({
        id: `export.${f}`,
        title: `Exportar: ${f.toUpperCase()} (Pandoc)`,
        icon: "file",
        when: core.has("export") && hasNote && !!pandoc,
        run: () => exportNote(f),
      })),
      { id: "chat.toggle", title: "Chat: abrir/fechar", hotkey: "Ctrl+J", icon: "chat", when: core.has("chat"), run: toggleChat },
      { id: "chat.popup", title: "Chat: abrir em janela flutuante", icon: "popup", when: core.has("chat"), run: () => setChatMode("popup") },
      { id: "chat.side", title: "Chat: abrir no painel lateral", icon: "panel-right", when: core.has("chat"), run: () => setChatMode("side") },
      { id: "canvas.new", title: "Criar novo canvas", icon: "graph", when: core.has("canvas"), run: newCanvas },
      { id: "excalidraw.new", title: "Excalidraw: criar novo desenho", icon: "pencil", when: core.has("excalidraw"), run: newDrawing },
      { id: "numerals.insert", title: "Numerals: inserir bloco de cálculo", icon: "target", when: core.has("numerals") && hasNote, run: () => {
          const ev = v();
          if (ev) ed.insertBlock(ev, "```math\nvalor = 1500\nvalor * 12\n@prev + 10%\n```", 8);
        } },
      ...plugins
        .filter((p) => p.enabled)
        .flatMap((p) =>
          p.commands.map((c) => ({
            id: `plugin.${p.id}.${c.id}`,
            title: `${p.name}: ${c.name}`,
            icon: "zap",
            run: () => runPluginCommand(p.id, c.id),
          })),
        ),
    ];
    return items;
  });
  // Atalho efetivo: o do usuário (config.hotkeys; "" = nenhum) ou o padrão
  let allCommands = $derived.by((): Command[] => {
    const custom = (config.hotkeys ?? {}) as Record<string, string>;
    return baseCommands.map((i) => (i.id in custom ? { ...i, hotkey: custom[i.id] } : i));
  });
  let commandItems = $derived(allCommands.filter((i) => i.when !== false).map((i) => ({ ...i, hotkey: showCombo(i.hotkey) })));
  let hotkeyCommands = $derived<HotkeyCommand[]>(baseCommands.map((c) => ({ id: c.id, title: c.title, hotkey: c.hotkey })));
  let bindings = $derived.by(() => {
    const m = new Map<string, Command>();
    for (const c of allCommands) if (c.hotkey && c.when !== false && !m.has(c.hotkey)) m.set(c.hotkey, c);
    return m;
  });

  let fileItems = $derived(
    files.map((f) => ({
      id: f.path,
      title: fileKind(f.path) === "markdown" ? stem(f.name) : f.name,
      detail: relative(dirOf(f.path)) === relative(f.path) ? "" : relative(dirOf(f.path)),
      icon: KIND_ICON[fileKind(f.path)],
      run: ({ ctrl }: { ctrl: boolean }) => openFile(f.path, ctrl),
    })),
  );

  function openPalette(mode: "commands" | "files") {
    if (!tree && mode === "files") return;
    palette = mode;
  }

  // ---------- Configurações ----------

  async function installPlugin() {
    const file = await openDialog({ title: "Instalar plugin", filters: [{ name: "Plugin do Silex", extensions: ["wasm"] }] });
    if (typeof file !== "string") return;
    try {
      plugins = await invoke<PluginInfo[]>("install_plugin", { source: file });
      const installed = plugins.find((p) => p.file === baseName(file));
      if (installed && !installed.error && !config.plugins.includes(installed.id)) {
        await updateConfig({ ...config, plugins: [...config.plugins, installed.id] });
      }
      notify(installed?.error ? `Plugin inválido: ${installed.error}` : `Plugin “${installed?.name}” instalado.`, !!installed?.error);
    } catch (e) {
      fail(e);
    }
  }

  // ---------- Barra lateral ----------

  function autofocusBtn(node: HTMLButtonElement) {
    requestAnimationFrame(() => node.focus());
  }

  function autofocus(node: HTMLInputElement) {
    requestAnimationFrame(() => {
      node.focus();
      node.select();
    });
  }

  function startResize(e: PointerEvent) {
    const startX = e.clientX;
    const startW = sidebarWidth;
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => {
      sidebarWidth = Math.min(560, Math.max(200, startW + ev.clientX - startX));
    };
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
  }

  // ---------- Atalhos ----------

  // Fase de captura: o atalho vale antes do editor tratar a tecla
  function onKeydown(e: KeyboardEvent) {
    if (palette || settingsOpen || showVaults || movePick || confirmState || exportState || templatePick || promptState) return;
    // Seleção múltipla na árvore: Esc limpa, Delete exclui os marcados
    const typingHere = (e.target as HTMLElement)?.matches?.("input, textarea, select, [contenteditable]");
    if (picked.size && !typingHere && (e.key === "Escape" || e.key === "Delete")) {
      const inTree = (document.activeElement as HTMLElement | null)?.closest?.(".sx-sidebar");
      if (e.key === "Escape") {
        picked.clear();
        if (inTree) e.preventDefault();
        return;
      }
      if (inTree) {
        e.preventDefault();
        deletePaths([...picked]);
        return;
      }
    }
    const combo = comboOf(e);
    const cmd = combo ? bindings.get(combo) : undefined;
    if (!cmd) return;
    const typing = (e.target as HTMLElement)?.matches?.("input, textarea, select, [contenteditable]");
    if (cmd.editor && !view()?.hasFocus) return;
    if (cmd.typing === false && typing) return;
    e.preventDefault();
    e.stopPropagation();
    cmd.run({ ctrl: false });
  }

  /** Menu de contexto nativo também em campos de texto; o menu HTML do webview fica desativado. */
  function onContextMenu(e: MouseEvent) {
    if (e.defaultPrevented) return;
    e.preventDefault();
    const t = e.target as HTMLElement;
    if (t.closest("input, textarea, [contenteditable]")) popupMenu(["cut", "copy", "paste", "separator", "selectAll"]);
  }

  onMount(() => {
    (async () => {
      try {
        vaults = await invoke<SavedVault[]>("list_vaults");
        if (vaults.length) await loadVault(vaults[0].path);
        else showVaults = true;
      } catch (e) {
        fail(e);
        showVaults = true;
      } finally {
        booting = false;
      }
    })();
    getVersion().then((v) => (appVersion = v)).catch(() => {});
    const firstCheck = setTimeout(() => lookForUpdate(), 4000);
    const updateTimer = setInterval(() => lookForUpdate(), 6 * 3600e3);
    const flush = () => Object.keys(docs).forEach(save);
    // Arquivo solto fora do editor: sem isso o webview navegaria até ele
    const noFileDrop = (e: DragEvent) => {
      if (!e.defaultPrevented && e.dataTransfer?.types.includes("Files")) e.preventDefault();
    };
    window.addEventListener("beforeunload", flush);
    window.addEventListener("focus", reloadChanged);
    window.addEventListener("dragover", noFileDrop);
    window.addEventListener("drop", noFileDrop);
    return () => {
      clearTimeout(firstCheck);
      clearInterval(updateTimer);
      window.removeEventListener("beforeunload", flush);
      window.removeEventListener("focus", reloadChanged);
      window.removeEventListener("dragover", noFileDrop);
      window.removeEventListener("drop", noFileDrop);
    };
  });
</script>

<svelte:window onkeydowncapture={onKeydown} oncontextmenu={onContextMenu} />

{#snippet treeItems(nodes: TreeNode[])}
  {#each nodes as node (node.path)}
    {#if renaming === node.path}
      {@const isNote = node.kind === "file" && fileKind(node.path) === "markdown"}
      <input
        class="sx-tree-rename"
        value={isNote ? stem(node.name) : node.name}
        spellcheck="false"
        onkeydown={(e) => {
          if (e.key === "Enter") renamePath(node.path, e.currentTarget.value);
          if (e.key === "Escape") renaming = null;
          e.stopPropagation();
        }}
        onblur={(e) => renaming === node.path && renamePath(node.path, e.currentTarget.value)}
        use:autofocus
      />
      {#if node.kind === "folder" && expanded.has(node.path)}
        <div class="sx-tree-children">{@render treeItems(node.children)}</div>
      {/if}
    {:else if node.kind === "folder"}
      {@const open = expanded.has(node.path)}
      <button
        class="sx-tree-row"
        class:is-selected={selectedFolder === node.path}
        class:is-drop-target={dropFolder === node.path}
        class:is-dragging={dragPaths.includes(node.path)}
        class:is-picked={picked.has(node.path)}
        data-path={node.path}
        aria-expanded={open}
        draggable="true"
        onclick={(e) => onTreeClick(e, node)}
        oncontextmenu={(e) => treeMenu(e, node)}
        ondragstart={(e) => onTreeDragStart(e, node)}
        ondragover={(e) => onTreeDragOver(e, node.path)}
        ondrop={(e) => onTreeDrop(e, node.path)}
        ondragend={endTreeDrag}
      >
        <span class="chevron" class:is-open={open}><Icon name="chevron" size={14} stroke={2} /></span>
        <span class="label">{node.name}</span>
      </button>
      {#if open}
        <div class="sx-tree-children">{@render treeItems(node.children)}</div>
      {/if}
    {:else}
      {@const kind = fileKind(node.path)}
      <button
        class="sx-tree-row"
        class:is-active={node.path === activePath}
        class:is-muted={kind === "other"}
        class:is-dragging={dragPaths.includes(node.path)}
        class:is-picked={picked.has(node.path)}
        data-path={node.path}
        title={relative(node.path)}
        draggable="true"
        onclick={(e) => onTreeClick(e, node)}
        onauxclick={(e) => e.button === 1 && openFile(node.path, true)}
        oncontextmenu={(e) => treeMenu(e, node)}
        ondragstart={(e) => onTreeDragStart(e, node)}
        ondragover={(e) => onTreeDragOver(e, dirOf(node.path))}
        ondrop={(e) => onTreeDrop(e, dirOf(node.path))}
        ondragend={endTreeDrag}
      >
        <span class="file-dot"><Icon name={KIND_ICON[kind]} size={kind === "markdown" ? 14 : 13} stroke={kind === "markdown" ? 4 : 1.8} /></span>
        <span class="label">{kind === "markdown" || kind === "excalidraw" ? tabTitle(node.path) : node.name}</span>
        {#if kind === "excalidraw"}<span class="ext">desenho</span>{:else if kind !== "markdown" && node.extension}<span class="ext">{node.extension}</span>{/if}
      </button>
    {/if}
  {/each}
{/snippet}

{#if booting}
  <div class="sx-boot"><Logo size={64} glyph /></div>
{:else}
  <div class="sx-app" class:is-focus={focusMode} class:has-float-side={focusMode && focusSide && sidebarOpen} class:has-chat-side={chatMode === "side" && core.has("chat")}>
    <nav class="sx-rail" aria-label="Ações">
      <button class="sx-rail-brand" title="Cofres" onclick={() => (showVaults = true)}><Logo size={26} glyph /></button>
      <button class="icon-btn sx-rail-focus is-on" title="Sair do modo foco (Ctrl+Alt+F)" onclick={() => (focusMode = false)}><Icon name="target" /></button>
      <button
        class="icon-btn"
        class:is-on={sidebarOpen && panel === "files" && (!focusMode || focusSide)}
        title="Arquivos (Ctrl+B)"
        onclick={() => railPanel("files")}
      >
        <Icon name="sidebar" />
      </button>
      <button class="icon-btn" class:is-on={sidebarOpen && panel === "search" && (!focusMode || focusSide)} title="Buscar no cofre (Ctrl+Shift+F)" onclick={() => railPanel("search")}>
        <Icon name="search" />
      </button>
      {#if core.has("home")}
        <button class="icon-btn" class:is-on={activePath === HOME} title="Início" disabled={!tree} onclick={() => openView(HOME)}><Icon name="home" /></button>
      {/if}
      <button class="icon-btn" class:is-on={activePath === GRAPH} title="Grafo (Ctrl+G)" disabled={!tree} onclick={openGraph}><Icon name="graph" /></button>
      <button class="icon-btn" class:is-on={activePath === GALLERY} title="Galeria" disabled={!tree} onclick={() => openView(GALLERY)}><Icon name="photos" /></button>
      <button class="icon-btn" class:is-on={activePath === DOCS} title="Documentos" disabled={!tree} onclick={() => openView(DOCS)}><Icon name="files" /></button>
      {#if core.has("mesa")}
        <button class="icon-btn" class:is-on={activePath === MESA} title="Mesa (Ctrl+Shift+M)" disabled={!tree} onclick={() => openView(MESA)}><Icon name="clipboard" /></button>
      {/if}
      {#if core.has("chat")}
        <button class="icon-btn sx-rail-chat" class:is-on={chatMode !== "closed"} title={chatStore.running ? "Chat — respondendo em segundo plano" : "Chat (Ctrl+J)"} onclick={toggleChat}>
          <Icon name="chat" />{#if chatStore.running && chatMode === "closed"}<i class="sx-rail-badge"></i>{/if}
        </button>
      {/if}
      <div class="sx-rail-sep"></div>
      <button class="icon-btn" title="Nova nota (Ctrl+N)" disabled={!tree} onclick={() => newNote()}><Icon name="edit" /></button>
      <button class="icon-btn" title="Paleta de comandos (Ctrl+P)" onclick={() => openPalette("commands")}><Icon name="command" /></button>
      <div class="sx-rail-spacer" data-tauri-drag-region></div>
      <button class="icon-btn" title="Trocar de cofre" onclick={() => (showVaults = true)}><Icon name="vaults" /></button>
      <button class="icon-btn" title="Configurações (Ctrl+,)" disabled={!tree} onclick={() => (settingsOpen = true)}><Icon name="settings" /></button>
    </nav>

    {#if sidebarOpen}
      <aside class="sx-sidebar" style:width="{sidebarWidth}px">
        <div class="sx-sidebar-brand" data-tauri-drag-region><Wordmark height={16} /></div>
        <div class="sx-sidebar-head" data-tauri-drag-region>
          <div class="sx-segmented sx-sidetabs" role="tablist">
            <button role="tab" title="Arquivos" aria-selected={panel === "files"} class:is-on={panel === "files"} onclick={() => (panel = "files")}>
              <Icon name="folder" size={14} /><span>Arquivos</span>
            </button>
            <button role="tab" title="Busca (Ctrl+Shift+F)" aria-selected={panel === "search"} class:is-on={panel === "search"} onclick={openSearch}>
              <Icon name="search" size={14} /><span>Busca</span>
            </button>
            <button role="tab" title="Sumário (Ctrl+Shift+U)" aria-selected={panel === "outline"} class:is-on={panel === "outline"} onclick={openOutline}>
              <Icon name="list" size={14} /><span>Sumário</span>
            </button>
          </div>
        </div>

        {#if !tree}
          <div class="sx-sidebar-empty">
            <p>Escolha uma pasta com suas notas Markdown para começar.</p>
            <button class="btn-primary" onclick={pickVault}>Abrir cofre</button>
          </div>
        {:else if panel === "files"}
          <div class="sx-sidebar-tools">
            <button
              class="sx-vault-name"
              class:is-selected={selectedFolder === null}
              class:is-drop-target={dropFolder === tree.path}
              title={tree.path}
              onclick={() => (selectedFolder = null)}
              oncontextmenu={(e) => treeMenu(e, null)}
              ondragover={(e) => tree && onTreeDragOver(e, tree.path)}
              ondrop={(e) => tree && onTreeDrop(e, tree.path)}
            >
              {tree.name}
            </button>
            <div class="tools">
              <button class="icon-btn sm" title="Nova nota" onclick={() => newNote()}><Icon name="edit" size={15} /></button>
              <button class="icon-btn sm" title="Nova pasta" onclick={() => newFolder()}><Icon name="folder-plus" size={15} /></button>
              <button class="icon-btn sm" title="Recarregar" onclick={() => refreshTree()}><Icon name="refresh" size={15} /></button>
              <button class="icon-btn sm" title="Recolher tudo" onclick={() => expanded.clear()}><Icon name="collapse" size={15} /></button>
            </div>
          </div>
          {#if picked.size > 0}
            <div class="sx-pick-bar">
              <span>{picked.size} selecionado{picked.size === 1 ? "" : "s"}</span>
              <button class="icon-btn sm" title="Mover para…" onclick={() => (movePick = topLevel([...picked]))}><Icon name="folder-input" size={15} /></button>
              <button class="icon-btn sm" title="Excluir (Delete)" onclick={() => deletePaths([...picked])}><Icon name="trash" size={15} /></button>
              <button class="icon-btn sm" title="Limpar seleção (Esc)" onclick={() => picked.clear()}><Icon name="x" size={14} stroke={2} /></button>
            </div>
          {/if}
          <div
            class="sx-sidebar-body"
            class:is-drop-target={dropFolder === tree.path}
            role="tree"
            tabindex="-1"
            onpointerdown={startMarquee}
            oncontextmenu={(e) => treeMenu(e, null)}
            ondragover={(e) => tree && onTreeDragOver(e, tree.path)}
            ondragleave={(e) => !e.currentTarget.contains(e.relatedTarget as Node) && (dropFolder = null)}
            ondrop={(e) => tree && onTreeDrop(e, tree.path)}
          >
            {@render treeItems(tree.children)}
            {#if marquee}
              <div
                class="sx-marquee"
                style:left="{Math.min(marquee.x0, marquee.x1)}px"
                style:top="{Math.min(marquee.y0, marquee.y1)}px"
                style:width="{Math.abs(marquee.x1 - marquee.x0)}px"
                style:height="{Math.abs(marquee.y1 - marquee.y0)}px"
              ></div>
            {/if}
          </div>
        {:else if panel === "outline"}
          <div class="sx-sidebar-body">
            {#if activePath && activeDoc}
              <Outline
                content={activeDoc.content}
                path={activePath}
                onjump={(h) => {
                  const v = view();
                  if (v) revealPos(v, Math.min(h.from, v.state.doc.length));
                }}
              />
            {:else}
              <p class="sx-outline-empty">Abra uma nota para ver o sumário.</p>
            {/if}
          </div>
        {:else}
          <div class="sx-search-box">
            <Icon name="search" size={15} />
            <input
              bind:this={searchInput}
              bind:value={query}
              oninput={onQuery}
              onkeydown={(e) => e.key === "Enter" && hits[0] && openFile(hits[0].path, e.ctrlKey || e.metaKey)}
              placeholder="Buscar no cofre…"
              spellcheck="false"
            />
          </div>
          {#if !query}
            <div class="sx-search-help">
              <code>gato preto</code> todos os termos · <code>"frase exata"</code><br />
              <code>"gato preto"~5</code> termos a até 5 palavras<br />
              <code>gato OR cão</code> · <code>-excluir</code> · <code>title:plano</code>
            </div>
          {/if}
          <div class="sx-sidebar-body">
            {#if query && searchMs !== null}
              <div class="sx-search-meta">{hits.length} resultado{hits.length === 1 ? "" : "s"} · {searchMs.toFixed(0)} ms</div>
            {/if}
            {#each hits as hit (hit.path)}
              <button
                class="sx-result"
                class:is-active={hit.path === activePath}
                onclick={(e) => openFile(hit.path, e.ctrlKey || e.metaKey)}
                onauxclick={(e) => e.button === 1 && openFile(hit.path, true)}
              >
                <div class="sx-result-title">{hit.title}</div>
                <div class="sx-result-path">{relative(hit.path)}</div>
                {#if hit.snippet.length}
                  <div class="sx-result-snippet">
                    {#each hit.snippet as seg}{#if seg.hl}<mark>{seg.text}</mark>{:else}{seg.text}{/if}{/each}
                  </div>
                {/if}
              </button>
            {/each}
          </div>
        {/if}
      </aside>
      <div class="sx-splitter" role="separator" aria-orientation="vertical" onpointerdown={startResize}></div>
    {/if}

    <main class="sx-main" style:padding-left={sidebarOpen ? "0" : "var(--sx-gap)"}>
      <div class="sx-tabbar" role="tablist">
        {#each tabs as tab (tab.id)}
          {@const path = pathOf(tab)}
          <div
            class="sx-tab"
            class:is-pinned={tab.pinned}
            class:is-active={tab.id === activeId}
            class:is-drop-target={dropTarget === tab.id}
            role="tab"
            tabindex="0"
            aria-selected={tab.id === activeId}
            draggable="true"
            title={path && !isView(path) ? relative(path) : tabTitle(path)}
            onclick={() => (activeId = tab.id)}
            onkeydown={(e) => e.key === "Enter" && (activeId = tab.id)}
            onauxclick={(e) => e.button === 1 && closeTab(tab.id)}
            oncontextmenu={(e) => tabMenu(e, tab)}
            ondragstart={() => (draggedTab = tab.id)}
            ondragover={(e) => {
              e.preventDefault();
              dropTarget = tab.id;
            }}
            ondragleave={() => dropTarget === tab.id && (dropTarget = null)}
            ondrop={() => onTabDrop(tab.id)}
          >
            {#if tab.pinned}<span class="pin" title="Aba fixada"><Icon name="pin" size={12} stroke={2} /></span>{/if}
            {#if path && isView(path)}<Icon name={VIEW_ICONS[path] ?? "file"} size={13} />{:else if path && fileKind(path) !== "markdown"}<Icon name={KIND_ICON[fileKind(path)]} size={13} />{/if}
            <span class="title">{tabTitle(path)}</span>
            {#if !tab.pinned}
              <button
                class="close"
                aria-label="Fechar aba"
                onclick={(e) => {
                  e.stopPropagation();
                  closeTab(tab.id);
                }}
              >
                <Icon name="x" size={13} stroke={2} />
              </button>
            {/if}
          </div>
        {/each}
        <button class="icon-btn sm" title="Nova aba (Ctrl+T)" onclick={newTab}><Icon name="plus" size={15} stroke={2} /></button>
        <div class="sx-tabbar-fill" data-tauri-drag-region></div>
      </div>

      <section
        class="sx-canvas"
        class:has-wallpaper={activePath === HOME && !!homeWallpaper}
        style:--sx-wallpaper={activePath === HOME && homeWallpaper ? `url("${homeWallpaper}")` : null}
      >
        <header class="sx-view-head" data-tauri-drag-region>
          <div class="sx-view-nav">
            <button class="icon-btn sm" title="Voltar (Alt+←)" disabled={activeTab.index <= 0} onclick={() => navigate(-1)}>
              <Icon name="back" size={16} stroke={2} />
            </button>
            <button
              class="icon-btn sm"
              title="Avançar (Alt+→)"
              disabled={activeTab.index >= activeTab.history.length - 1}
              onclick={() => navigate(1)}
            >
              <Icon name="forward" size={16} stroke={2} />
            </button>
          </div>
          <div class="sx-crumbs">
            {#each crumbs as part}<span>{part}</span><span class="sep">/</span>{/each}
            {#if activePath}<span class="current">{tabTitle(activePath)}</span>{/if}
          </div>
        </header>

        {#if activePath === GRAPH}
          <GraphView {notes} activePath={tabs.map(pathOf).find((p) => p && !isView(p)) ?? null} onopen={(p) => openFile(p, true)} />
        {:else if activePath === HOME && tree}
          <Home
            vaultName={tree.name}
            {tree}
            notes={noteItems}
            tags={tagIndex}
            recent={recentItems}
            counts={{ images: galleryItems.length, docs: docItems.length }}
            clock={homeCfg.clock}
            ai={core.has("chat")}
            wallpaper={homeCfg.wallpaper ?? ""}
            onwallpaper={setHomeWallpaper}
            onpickwallpaper={pickHomeWallpaper}
            onopen={(p, n) => openFile(p, n)}
            onview={(v) => openFile(v === "gallery" ? GALLERY : DOCS)}
            onai={() => setChatMode("full")}
            onsearch={(q) => {
              query = q;
              openSearch();
            }}
          />
        {:else if activePath === GALLERY}
          <Gallery items={galleryItems} onopen={(p, n) => openFile(p, n)} onmenu={libraryMenu} />
        {:else if activePath === DOCS}
          <Documents items={docItems} onopen={(p, n) => openFile(p, n)} onmenu={libraryMenu} />
        {:else if activePath === MESA}
          <Mesa
            settings={mesaCfg}
            files={files.map((f) => ({ path: f.path, rel: relative(f.path).replace(/\\/g, "/"), name: stem(f.name) }))}
            onopen={(rel, n) => openFile(absFromRel(rel), n)}
            onopenlink={(t) => followLink(t, true)}
            onnotify={notify}
            onsettings={() => openPluginSettings("mesa")}
            captureRequest={mesaCapture}
          />
        {:else if activePath && activeKind === "canvas"}
          {#key activePath}
            <CanvasView
              path={activePath}
              vaultRoot={tree?.path ?? ""}
              {resolveFile}
              onopen={(p, n) => openFile(p, n)}
              onopenlink={(t) => followLink(t, true)}
              onnotify={notify}
            />
          {/key}
        {:else if activePath && activeKind === "excalidraw"}
          {#key activePath}
            <ExcalidrawView path={activePath} compress={excalidrawCfg.compress !== false} {resolveFile} onnotify={notify} />
          {/key}
        {:else if activePath && activeKind === "markdown" && activeDoc}
          {@const path = activePath}
          <div class="sx-doc">
            {#key path}
              <input
                class="sx-doc-title"
                bind:this={titleInput}
                value={stem(path)}
                spellcheck="false"
                aria-label="Título da nota"
                onkeydown={(e) => {
                  if (e.key === "Enter" || e.key === "ArrowDown") {
                    e.preventDefault();
                    e.currentTarget.blur();
                    editor?.focus();
                  }
                  if (e.key === "Escape") {
                    e.currentTarget.value = stem(path);
                    e.currentTarget.blur();
                  }
                }}
                onblur={(e) => renamePath(path, e.currentTarget.value)}
              />
            {/key}
            <Editor
              bind:this={editor}
              {path}
              content={activeDoc.content}
              host={editorHost}
              {livePreview}
              onchange={onEdit}
              onblur={save}
              oncontextmenu={editorMenu}
              onexitup={() => {
                titleInput?.focus();
                titleInput?.setSelectionRange(titleInput.value.length, titleInput.value.length);
              }}
            />
          </div>
          {#if showDock}
            <FormatDock {view} />
          {/if}
          <div class="sx-status">
            <button class="sx-status-item" title="Alternar modo fonte (Ctrl+E)" onclick={() => (livePreview = !livePreview)}>
              {livePreview ? "Ao vivo" : "Fonte"}
            </button>
            <span class="sx-status-item" title="Backlinks"><Icon name="link" size={12} stroke={2} /> {backlinks}</span>
            <span class="sx-status-item">{wordCount} palavra{wordCount === 1 ? "" : "s"}</span>
            <span class="sx-status-item" title={saveState === "saved" ? "Salvo" : saveState === "saving" ? "Salvando…" : "Alterações pendentes"}>
              <span class="sx-status-dot" class:is-dirty={saveState === "dirty"} class:is-saving={saveState === "saving"}></span>
              {saveState === "saved" ? "Salvo" : saveState === "saving" ? "Salvando" : "Editado"}
            </span>
          </div>
        {:else if activePath && (activeKind === "image" || activeKind === "video" || activeKind === "audio")}
          <MediaView path={activePath} />
        {:else if activePath && activeKind === "pdf"}
          <PdfView path={activePath} />
        {:else if activePath && activeKind === "sheet"}
          <SheetView path={activePath} />
        {:else if activePath && activeKind === "other"}
          {@const path = activePath}
          <div class="sx-empty">
            <div class="sx-empty-card">
              <Icon name="file" size={44} stroke={1.4} />
              <h2>{baseName(path)}</h2>
              <p>O Silex ainda não visualiza este tipo de arquivo.</p>
              <div class="sx-empty-actions">
                <button onclick={() => openPath(path)}><Icon name="external" size={16} /><span>Abrir no aplicativo padrão</span></button>
                <button onclick={() => revealItemInDir(path)}><Icon name="folder" size={16} /><span>Mostrar no Explorador</span></button>
              </div>
            </div>
          </div>
        {:else}
          <div class="sx-empty">
            <div class="sx-empty-card">
              <Logo size={48} glyph />
              <h2>{tree ? "Nenhuma nota aberta" : "Bem-vindo ao Silex"}</h2>
              <p>{tree ? "Escolha uma nota na barra lateral ou comece por aqui." : "Abra uma pasta de notas Markdown para começar."}</p>
              {#if tree}
                <div class="sx-empty-actions">
                  <button onclick={() => newNote()}><Icon name="edit" size={16} /><span>Nova nota</span><kbd>Ctrl N</kbd></button>
                  <button onclick={() => openPalette("files")}><Icon name="file" size={16} /><span>Abrir arquivo</span><kbd>Ctrl O</kbd></button>
                  <button onclick={() => openPalette("commands")}><Icon name="command" size={16} /><span>Paleta de comandos</span><kbd>Ctrl P</kbd></button>
                  <button onclick={openGraph}><Icon name="graph" size={16} /><span>Grafo</span><kbd>Ctrl G</kbd></button>
                </div>
              {:else}
                <button class="btn-primary" onclick={pickVault}>Abrir cofre</button>
              {/if}
            </div>
          </div>
        {/if}

        {#if update}
          <div class="sx-update" title={update.body ?? ""}>
            <Icon name="download" size={15} />
            <span>
              Nova versão <strong>{update.version}</strong> disponível{updating !== null ? ` · baixando ${Math.round(updating * 100)}%` : ""}
            </span>
            <button class="btn-primary sm" disabled={updating !== null} onclick={installUpdate}>Atualizar e reiniciar</button>
            {#if updating === null}
              <button class="icon-btn sm" title="Depois" aria-label="Lembrar depois" onclick={() => (update = null)}><Icon name="x" size={13} stroke={2} /></button>
            {/if}
          </div>
        {/if}

        {#if toast}
          <button class="sx-toast" class:is-error={toast.error} title="Clique para dispensar" onclick={() => (toast = null)}>{toast.text}</button>
        {/if}
      </section>
    </main>

    {#if chatMode === "side" && core.has("chat")}
      <div class="sx-splitter" role="separator" aria-orientation="vertical" onpointerdown={startChatResize}></div>
      <aside class="sx-chat-side" style:width="{chatWidth}px">
        {@render chatPanel("side")}
      </aside>
    {/if}
  </div>
  {#if chatMode === "popup" && core.has("chat")}
    {@render chatPanel("popup")}
  {/if}
  {#if chatMode === "full" && core.has("chat")}
    <div class="sx-chat-full">
      <header>
        <button class="sx-home-back" onclick={() => setChatMode("closed")}><Icon name="back" size={18} stroke={2} />Voltar</button>
        <strong><Icon name="sparkles" size={16} /> Silex AI</strong>
        <span></span>
      </header>
      <div class="sx-chat-full-body">{@render chatPanel("side")}</div>
    </div>
  {/if}
{/if}
<WindowControls />

{#snippet chatPanel(mode: "popup" | "side")}
  <ChatPanel
    {mode}
    settings={chatCfg}
    notePath={activeKind === "markdown" ? activePath : null}
    noteTitle={activeKind === "markdown" && activePath ? stem(activePath) : null}
    onmode={setChatMode}
    onclose={() => setChatMode("closed")}
    notes={linkTargets.notes}
    onopenlink={(t) => followLink(t, false)}
    onopenpath={(rel) => openFile(absFromRel(rel))}
    onerror={fail}
    onopenurl={(u) => /^https?:\/\//i.test(u) && openUrl(u)}
  />
{/snippet}

{#if templatePick}
  <Palette items={templateItems} placeholder="Escolha um template…" onclose={closeTemplatePick} />
{/if}

{#if movePick && tree}
  <Palette
    items={moveItems}
    placeholder={movePick.length === 1 ? `Mover “${baseName(movePick[0])}” para…` : `Mover ${movePick.length} itens para…`}
    onclose={() => (movePick = null)}
  />
{/if}

{#if exportState}
  {@const ex = exportState}
  <ExportModal
    note={ex.note}
    format={ex.format}
    label={ex.label}
    defaultName={stem(ex.note)}
    openAfter={exportCfg.openAfter !== false}
    ondone={(out, open) => {
      notify(`Exportado: ${baseName(out)}`);
      if (open) openPath(out).catch(fail);
    }}
    onerror={fail}
    onclose={() => (exportState = null)}
    build={ex.format === "html" ? () => exportHtml(ex.note, true) : undefined}
  />
{/if}

{#if confirmState}
  <div
    class="sx-overlay"
    role="presentation"
    onmousedown={(e) => e.target === e.currentTarget && answerConfirm(false)}
    onkeydown={(e) => e.key === "Escape" && answerConfirm(false)}
  >
    <form
      class="sx-prompt"
      onsubmit={(e) => {
        e.preventDefault();
        answerConfirm(true);
      }}
    >
      <div class="sx-prompt-title">Excluir</div>
      <p class="sx-confirm-text">{confirmState.text}</p>
      <div class="mesa-form-actions">
        <button type="button" class="btn-ghost" onclick={() => answerConfirm(false)}>Cancelar</button>
        <button type="submit" class="btn-primary is-danger" use:autofocusBtn>{confirmState.ok}</button>
      </div>
    </form>
  </div>
{/if}

{#if promptState}
  <PromptModal title={promptState.title} prompts={promptState.prompts} onsubmit={submitPrompts} onclose={closePrompts} />
{/if}

{#if palette === "commands"}
  <Palette items={commandItems} placeholder="Digite um comando…" onclose={() => (palette = null)} />
{:else if palette === "files"}
  <Palette
    items={fileItems}
    placeholder="Abrir arquivo…"
    fallback={(q) =>
      tree ? { id: `create:${q}`, title: `Criar nota “${q}”`, icon: "plus", run: ({ ctrl }) => createNote(tree!.path, q).then((p) => openFile(p, ctrl)).catch(fail) } : null}
    onclose={() => (palette = null)}
  />
{/if}

{#if settingsOpen && tree}
  <Settings
    {config}
    {plugins}
    vaultName={tree.name}
    onconfig={updateConfig}
    oninstall={installPlugin}
    onopenplugins={() => invoke<string>("plugins_dir").then(openPath).catch(fail)}
    commands={hotkeyCommands}
    version={appVersion}
    onvaults={() => ((settingsOpen = false), (showVaults = true))}
    onclose={() => {
      settingsOpen = false;
      settingsFocus = null;
    }}
    onaction={pluginAction}
    focusPlugin={settingsFocus}
  />
{/if}

{#if showVaults || (!booting && !tree)}
  <VaultPicker
    {vaults}
    current={tree?.path ?? null}
    onopen={loadVault}
    onforget={forgetVault}
    onpick={pickVault}
    onclose={tree ? () => (showVaults = false) : undefined}
  />
{/if}
