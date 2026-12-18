/*
 * Plugins nativos do Silex: reescritas em Rust dos plugins do Obsidian.
 * Cada um declara suas configurações por esquema; a tela de Configurações
 * desenha os campos e grava em config.plugin_settings[id].
 */
import type { VaultConfig } from "../components/Settings.svelte";

export type Field =
  | { key: string; type: "text" | "textarea"; label: string; desc?: string; placeholder?: string }
  | { key: string; type: "number"; label: string; desc?: string; min: number; max: number; step?: number }
  | { key: string; type: "toggle"; label: string; desc?: string }
  | { key: string; type: "select"; label: string; desc?: string; options: [string, string][] }
  | { key: string; type: "list"; label: string; desc?: string; placeholder?: string }
  | { key: string; type: "pairs"; label: string; desc?: string; columns: [string, string]; fields: [string, string] }
  | { key: string; type: "secret"; label: string; desc?: string; secret: "typesafe" | "anthropic" | "openai" | "gemini" }
  | { key: string; type: "action"; label: string; desc?: string; button: string; action: string }
  | { key: string; type: "heading"; label: string; desc?: string }
  /** Lista de conexões com projetos do Docket (chave no cofre de credenciais). */
  | { key: string; type: "docket"; label: string; desc?: string };

export type CorePlugin = {
  id: string;
  name: string;
  /** Plugin do Obsidian que este substitui */
  origin: string;
  description: string;
  icon: string;
  /** Plugin interno que só continua para quem já o usava: fora da lista para os demais */
  legacy?: boolean;
  defaults: Record<string, unknown>;
  fields: Field[];
};

export const CORE_PLUGINS: CorePlugin[] = [
  {
    id: "home",
    name: "Início",
    origin: "—",
    description: "Página inicial com busca, hora, notas recentes e atalhos para Notas, Galeria, Documentos e Silex AI.",
    icon: "home",
    defaults: { newTab: true, clock: true, wallpaper: "" },
    fields: [
      { key: "newTab", type: "toggle", label: "Abrir o Início em toda aba nova", desc: "Desligado, a aba nova abre vazia; o Início continua no trilho." },
      { key: "clock", type: "toggle", label: "Mostrar hora e data" },
    ],
  },
  {
    id: "rustview",
    name: "rustview",
    origin: "Dataview",
    description: "Blocos ```rustview com scripts de sintaxe Rust sobre o índice de páginas (tarefas, propriedades, tags).",
    icon: "code",
    defaults: {},
    fields: [],
  },
  {
    id: "templater",
    name: "Templater",
    origin: "Templater",
    description: "Templates com <% tp.* %>: datas, arquivo, frontmatter, perguntas e inclusão de notas.",
    icon: "file",
    defaults: { templates_folder: "", trigger_on_file_creation: false, enable_folder_templates: true, folder_templates: [], auto_jump_to_cursor: true },
    fields: [
      { key: "templates_folder", type: "text", label: "Pasta de templates", desc: "Vazio usa “templates” se existir.", placeholder: "templates" },
      { key: "trigger_on_file_creation", type: "toggle", label: "Aplicar template ao criar nota", desc: "Usa o template da pasta (abaixo) em toda nota nova." },
      { key: "enable_folder_templates", type: "toggle", label: "Templates por pasta" },
      { key: "folder_templates", type: "pairs", label: "Template de cada pasta", desc: "A pasta mais específica vence. Pasta vazia = cofre inteiro.", columns: ["Pasta", "Template (.md)"], fields: ["folder", "template"] },
      { key: "auto_jump_to_cursor", type: "toggle", label: "Ir para tp.file.cursor() depois de inserir" },
    ],
  },
  {
    id: "numerals",
    name: "Numerals",
    origin: "Numerals",
    description: "Blocos ```math viram calculadora: variáveis, porcentagem, @prev, @total e moeda.",
    icon: "target",
    defaults: {},
    fields: [],
  },
  {
    id: "export",
    name: "Exportar",
    origin: "Enhancing Export",
    description: "Exporta a nota para PDF, HTML ou Word (.docx), sem Pandoc. Outros formatos se o Pandoc estiver instalado.",
    icon: "pdf",
    defaults: { openAfter: true },
    fields: [{ key: "openAfter", type: "toggle", label: "Abrir o arquivo depois de exportar" }],
  },
  {
    id: "canvas",
    name: "Canvas",
    origin: "Canvas (núcleo)",
    description: "Quadros .canvas (formato JSON Canvas): cartões, notas, imagens, links, grupos e conexões.",
    icon: "graph",
    defaults: {},
    fields: [],
  },
  {
    id: "excalidraw",
    name: "Excalidraw",
    origin: "Excalidraw",
    description: "Desenhos .excalidraw.md no mesmo formato do Obsidian, com o editor oficial do Excalidraw.",
    icon: "pencil",
    defaults: { folder: "Excalidraw", compress: true, filenamePrefix: "Drawing ", filenameDateTime: "YYYY-MM-DD HH.mm.ss" },
    fields: [
      { key: "folder", type: "text", label: "Pasta dos novos desenhos" },
      { key: "filenamePrefix", type: "text", label: "Prefixo do nome" },
      { key: "filenameDateTime", type: "text", label: "Data no nome (formato moment)" },
      { key: "compress", type: "toggle", label: "Salvar comprimido", desc: "Compatível com o plugin do Obsidian (compressed-json)." },
    ],
  },
  {
    id: "excel-paste",
    name: "Excel para tabela",
    origin: "Excel to Markdown Table",
    description: "Colar células copiadas do Excel gera uma tabela Markdown.",
    icon: "sheet",
    defaults: {},
    fields: [],
  },
  {
    id: "mesa",
    name: "Mesa",
    origin: "Mesa",
    description: "Mesa de projetos com tarefas, calendário, sugestões de IA e painel de consumo. Dados em Markdown na pasta Mesa/.",
    icon: "clipboard",
    defaults: {
      root: "Mesa",
      provider: "openai",
      model: "",
      tone: "Direto, conciso e concreto. Preserve minha intenção.",
      daily: false,
      quick: true,
      capacity: 5,
      limit: 20,
      jev: true,
      jevModel: "jev-1.13.0",
      jevMin: 0.5,
      memory: "Mesa/Core/Memoria.md",
      interests: "Mesa/Core/Interesses.md",
      preferences: "Mesa/Core/Preferencias.md",
      priceIn: 0,
      priceOut: 0,
      jevPrice: 0,
      fx: 0,
    },
    fields: [
      { key: "_ai", type: "heading", label: "IA", desc: "Funciona sem IA. Ao usá-la, o texto da tarefa, o contexto dos projetos e as notas Core configuradas são enviados ao provedor." },
      { key: "root", type: "text", label: "Pasta da Mesa", desc: "Mantenha o mesmo caminho do Obsidian para preservar os vínculos." },
      { key: "provider", type: "select", label: "Provedor", options: [["anthropic", "Anthropic (Claude)"], ["openai", "OpenAI"]] },
      { key: "model", type: "text", label: "Modelo da API", desc: "Um ID disponível na sua conta (ex.: claude-sonnet-5-5)." },
      { key: "_k1", type: "secret", label: "API key da Anthropic", secret: "anthropic" },
      { key: "_k2", type: "secret", label: "API key da OpenAI", secret: "openai" },
      { key: "_t1", type: "action", label: "Testar conexão do provedor", button: "Testar", action: "llm-test" },
      { key: "_jev", type: "heading", label: "Jev (TypeSafe)" },
      { key: "jev", type: "toggle", label: "Usar Jev nas vitórias rápidas e prioridades", desc: "Se falhar, usa o provedor acima (só quando você pede)." },
      { key: "_k3", type: "secret", label: "API key da TypeSafe", secret: "typesafe" },
      { key: "_t2", type: "action", label: "Testar Jev", button: "Testar", action: "jev-test-mesa" },
      { key: "jevModel", type: "text", label: "Modelo do Jev" },
      { key: "jevMin", type: "number", label: "Chance mínima para vitória rápida", min: 0, max: 1, step: 0.05 },
      { key: "_ctx", type: "heading", label: "Contexto" },
      { key: "memory", type: "text", label: "Memória" },
      { key: "interests", type: "text", label: "Interesses" },
      { key: "preferences", type: "text", label: "Preferências" },
      { key: "tone", type: "textarea", label: "Tom do enriquecimento" },
      { key: "_use", type: "heading", label: "Consumo e rotina" },
      { key: "quick", type: "toggle", label: "Sugestões rápidas do dia (“Dá pra fazer hoje”)" },
      { key: "capacity", type: "number", label: "Capacidade diária (tarefas)", min: 1, max: 50 },
      { key: "daily", type: "toggle", label: "Sugerir hoje ao abrir (só Jev)" },
      { key: "limit", type: "number", label: "Limite diário de chamadas neste dispositivo", min: 1, max: 500 },
      { key: "priceIn", type: "number", label: "Preço de entrada (US$/milhão de tokens)", desc: "0 = referência automática pelo modelo.", min: 0, max: 1000, step: 0.01 },
      { key: "priceOut", type: "number", label: "Preço de saída (US$/milhão de tokens)", min: 0, max: 1000, step: 0.01 },
      { key: "jevPrice", type: "number", label: "Preço do Jev por pergunta (US$)", min: 0, max: 10, step: 0.0001 },
      { key: "fx", type: "number", label: "Cotação do dólar (R$)", desc: "0 = mostrar em dólar.", min: 0, max: 100, step: 0.01 },
    ],
  },
  {
    id: "docket",
    legacy: true,
    name: "Docket",
    origin: "—",
    description:
      "Liga pastas do cofre a projetos do Docket (gestão de demandas). Sincroniza ao abrir o cofre e depois de salvar, para a IA do Docket consultar as notas sem o Silex aberto.",
    icon: "link",
    defaults: { url: "", auto: true, conexoes: [] },
    fields: [
      {
        key: "_d",
        type: "heading",
        label: "O que é enviado",
        desc:
          "Das pastas escolhidas e das notas que elas citam por [[link]] (um nível): caminho, propriedades, tags, títulos, links e o texto. O Docket guarda o texto cifrado e só a IA o abre, quando precisa. Pastas ocultas (.silex, .obsidian) nunca são lidas. Cada chave fica no Cofre de Credenciais do Windows.",
      },
      { key: "url", type: "text", label: "Endereço do Docket", placeholder: "https://docket.empresa.com" },
      { key: "auto", type: "toggle", label: "Sincronizar sozinho", desc: "Ao abrir o cofre e 30 s depois de salvar uma nota." },
      { key: "conexoes", type: "docket", label: "Projetos conectados" },
      { key: "_s", type: "action", label: "Sincronizar agora", button: "Sincronizar", action: "docket-sync" },
    ],
  },
  {
    id: "chat",
    name: "Chat",
    origin: "Copilot / Smart Connections",
    description:
      "Chat de IA em janela flutuante ou painel lateral, com várias conversas. Provedores: Claude Code e Codex (CLIs instalados, rodando no cofre) e as APIs da Anthropic, OpenAI e Gemini.",
    icon: "chat",
    defaults: {
      provider: "anthropic",
      anthropicModel: "claude-sonnet-5-5",
      openaiModel: "gpt-5",
      geminiModel: "gemini-2.5-flash",
      claudeModel: "",
      codexModel: "",
      includeNote: true,
      showThinking: true,
      aiFolder: "ai",
      systemPrompt: "",
      claudePath: "",
      codexPath: "",
    },
    fields: [
      {
        key: "provider",
        type: "select",
        label: "Provedor padrão das novas conversas",
        options: [
          ["anthropic", "Anthropic (API)"],
          ["openai", "OpenAI (API)"],
          ["gemini", "Gemini (API)"],
          ["claude-code", "Claude Code (CLI)"],
          ["codex", "Codex (CLI)"],
        ],
      },
      { key: "includeNote", type: "toggle", label: "Enviar a nota aberta como contexto (padrão)" },
      { key: "showThinking", type: "toggle", label: "Mostrar o raciocínio do modelo", desc: "Quando o provedor envia (Claude, Gemini, Codex). Na API da Anthropic liga o pensamento estendido." },
      {
        key: "aiFolder",
        type: "text",
        label: "Pasta da IA no cofre",
        desc: "Anexos do chat (PDFs, imagens, planilhas…) ficam em <pasta>/anexos/AAAA-MM/. É também onde a IA guarda arquivos que criar.",
        placeholder: "ai",
      },
      { key: "systemPrompt", type: "textarea", label: "Instruções do assistente", desc: "Vazio = assistente de notas em português." },
      { key: "_api", type: "heading", label: "APIs", desc: "As chaves ficam no Cofre de Credenciais do Windows, nunca nas notas." },
      { key: "_ka", type: "secret", label: "API key da Anthropic", secret: "anthropic" },
      { key: "anthropicModel", type: "text", label: "Modelo da Anthropic", placeholder: "claude-sonnet-5-5" },
      { key: "_ko", type: "secret", label: "API key da OpenAI", secret: "openai" },
      { key: "openaiModel", type: "text", label: "Modelo da OpenAI", placeholder: "gpt-5" },
      { key: "_kg", type: "secret", label: "API key do Gemini", secret: "gemini" },
      { key: "geminiModel", type: "text", label: "Modelo do Gemini", placeholder: "gemini-2.5-flash" },
      {
        key: "_cli",
        type: "heading",
        label: "CLIs",
        desc: "Usam o login do próprio CLI e rodam com o cofre como pasta de trabalho (podem ler suas notas).",
      },
      { key: "claudeModel", type: "text", label: "Modelo do Claude Code", placeholder: "padrão do CLI" },
      { key: "claudePath", type: "text", label: "Caminho do claude", placeholder: "claude (no PATH)" },
      { key: "codexModel", type: "text", label: "Modelo do Codex", placeholder: "padrão do CLI" },
      { key: "codexPath", type: "text", label: "Caminho do codex", placeholder: "codex (no PATH)" },
    ],
  },
];

export const DEFAULT_CORE = ["home", "rustview", "excel-paste", "templater", "numerals", "export", "canvas", "excalidraw", "chat"];

/**
 * Plugins que chegaram depois de muita gente já ter a lista salva: entram ligados
 * para todos, a não ser que a pessoa os desligue (fica "-id" na lista).
 */
const ADDED_LATER = ["home"];

export function enabledCore(cfg: VaultConfig): Set<string> {
  const list = cfg.core_plugins ?? DEFAULT_CORE;
  const on = new Set(list.filter((id) => !id.startsWith("-")));
  for (const id of ADDED_LATER) if (!list.includes(`-${id}`)) on.add(id);
  return on;
}

/** Nova lista de plugins nativos ao ligar/desligar um deles. */
export function toggledCore(cfg: VaultConfig, id: string, enable: boolean): string[] {
  const next = new Set(enabledCore(cfg));
  if (enable) next.add(id);
  else next.delete(id);
  const out = [...next];
  for (const later of ADDED_LATER) if (!next.has(later)) out.push(`-${later}`);
  return out;
}

/**
 * Plugins nativos que aparecem em Configurações. Um plugin `legacy` (o Docket,
 * sistema interno) só aparece para quem já o usa: ativo ou com algo configurado.
 */
export function listedCore(cfg: VaultConfig): CorePlugin[] {
  const on = enabledCore(cfg);
  return CORE_PLUGINS.filter((p) => {
    if (!p.legacy || on.has(p.id)) return true;
    const saved = (cfg.plugin_settings?.[p.id] ?? {}) as Record<string, unknown>;
    return Object.values(saved).some((v) => (Array.isArray(v) ? v.length > 0 : typeof v === "string" ? v.trim() !== "" : false));
  });
}

export function pluginSettings<T = Record<string, unknown>>(cfg: VaultConfig, id: string): T {
  const def = CORE_PLUGINS.find((p) => p.id === id)?.defaults ?? {};
  const saved = (cfg.plugin_settings?.[id] ?? {}) as Record<string, unknown>;
  const merged: Record<string, unknown> = { ...structuredClone(def), ...saved };
  // Objetos aninhados (keys, features) mesclam campo a campo
  for (const [k, v] of Object.entries(def)) {
    if (v && typeof v === "object" && !Array.isArray(v)) merged[k] = { ...v, ...((saved[k] as object) ?? {}) };
  }
  return merged as T;
}

export function getPath(obj: Record<string, unknown>, key: string): unknown {
  return key.split(".").reduce<unknown>((o, k) => (o as Record<string, unknown> | undefined)?.[k], obj);
}

/** Cópia profunda de dados de configuração. JSON em vez de structuredClone porque valores
 *  vindos de estado do Svelte ($state) são proxies, que o structuredClone recusa (DataCloneError). */
const copiaJson = <T>(v: T): T => (v === undefined ? v : JSON.parse(JSON.stringify(v)));

export function setPath(obj: Record<string, unknown>, key: string, value: unknown): Record<string, unknown> {
  const out = copiaJson(obj);
  const parts = key.split(".");
  let cur = out as Record<string, unknown>;
  for (const p of parts.slice(0, -1)) cur = (cur[p] ??= {}) as Record<string, unknown>;
  cur[parts[parts.length - 1]] = copiaJson(value);
  return out;
}
