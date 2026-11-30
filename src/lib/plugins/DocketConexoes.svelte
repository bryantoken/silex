<script lang="ts">
  // Conexões com projetos do Docket. A chave vai direto para o Cofre de Credenciais
  // (comando docket_conectar); aqui ficam só o prefixo público, o nome do projeto e as pastas.
  import { invoke } from "@tauri-apps/api/core";

  type Conexao = { prefixo: string; projeto: string; pastas: string[] };
  type Props = { url: string; conexoes: Conexao[]; onchange: (c: Conexao[]) => void };
  let { url, conexoes, onchange }: Props = $props();

  let chave = $state("");
  let pastas = $state("");
  let busy = $state(false);
  let msg = $state("");
  let comChave = $state<boolean[]>([]);

  $effect(() => {
    const ps = conexoes.map((c) => c.prefixo);
    invoke<boolean[]>("docket_chaves", { prefixos: ps }).then((r) => (comChave = r));
  });

  const lista = (s: string) => s.split(/[\n,]/).map((x) => x.trim().replace(/^\/+|\/+$/g, "")).filter(Boolean);

  async function conectar() {
    msg = "";
    if (!url.trim()) return (msg = "Preencha o endereço do Docket acima.");
    if (!lista(pastas).length) return (msg = "Informe ao menos uma pasta (ex.: projects/prisma).");
    busy = true;
    try {
      const r = await invoke<{ prefixo: string; projeto: string }>("docket_conectar", { url, chave });
      const resto = conexoes.filter((c) => c.prefixo !== r.prefixo);
      onchange([...resto, { prefixo: r.prefixo, projeto: r.projeto, pastas: lista(pastas) }]);
      chave = "";
      pastas = "";
      msg = `Conectado ao projeto “${r.projeto}”. Use “Sincronizar” para enviar agora.`;
    } catch (e) {
      msg = String(e);
    } finally {
      busy = false;
    }
  }

  async function remover(c: Conexao) {
    await invoke("docket_esquecer", { prefixo: c.prefixo }).catch(() => {});
    onchange(conexoes.filter((x) => x.prefixo !== c.prefixo));
    msg = `Chave de “${c.projeto}” removida deste computador. Para invalidá-la de vez, revogue no Docket.`;
  }
</script>

<div class="sx-docket">
  {#each conexoes as c, i (c.prefixo)}
    <div class="sx-docket-row">
      <div class="sx-docket-info">
        <div class="name">{c.projeto}</div>
        <div class="desc">
          <code>dk_{c.prefixo}_…</code> · {c.pastas.join(", ") || "sem pasta"}
          {#if comChave[i] === false}<span class="sx-docket-warn"> · sem chave neste computador</span>{/if}
        </div>
        <input
          class="sx-input"
          value={c.pastas.join(", ")}
          placeholder="pastas, separadas por vírgula"
          onchange={(e) => onchange(conexoes.map((x) => (x.prefixo === c.prefixo ? { ...x, pastas: lista(e.currentTarget.value) } : x)))}
        />
      </div>
      <button class="icon-btn sm" title="Remover deste computador" onclick={() => remover(c)}>×</button>
    </div>
  {/each}

  <div class="sx-docket-new">
    <input class="sx-input" type="password" autocomplete="off" placeholder="Chave do projeto (dk_…), gerada no Docket" bind:value={chave} />
    <input class="sx-input" placeholder="Pastas do projeto, ex.: projects/prisma" bind:value={pastas} />
    <button class="btn-ghost" disabled={busy || !chave.trim()} onclick={conectar}>{busy ? "…" : "Conectar"}</button>
  </div>
  {#if msg}<div class="desc sx-ps-msg">{msg}</div>{/if}
</div>

<style>
  .sx-docket { display: flex; flex-direction: column; gap: 8px; width: 100%; }
  .sx-docket-row { display: flex; gap: 8px; align-items: flex-start; padding: 8px; border: 1px solid var(--background-modifier-border, #3334); border-radius: 8px; }
  .sx-docket-info { flex: 1; display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .sx-docket-info .name { font-weight: 600; }
  .sx-docket-info code { font-size: 0.85em; }
  .sx-docket-warn { color: var(--text-error, #e5534b); }
  .sx-docket-new { display: grid; grid-template-columns: 1fr 1fr auto; gap: 8px; }
</style>
