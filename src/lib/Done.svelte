<script lang="ts">
  import { t } from "./i18n.svelte";
  import { api, baseName } from "./api";
  import Icon from "./Icon.svelte";

  /** Resultado pronto: atalhos para abrir e mostrar na pasta. */
  let { paths, note, onagain }: { paths: string[]; note?: string; onagain?: () => void } = $props();
</script>

<div class="done layer" role="status">
  <span class="ok"><Icon name="check" size={18} stroke={2} /></span>
  <div class="txt">
    <b>{paths.length === 1 ? t("Pronto") : t("Pronto: {n} arquivos", { n: paths.length })}</b>
    <span class="muted">{paths.length === 1 ? baseName(paths[0]) : t("na pasta de {name}", { name: baseName(paths[0]) })}{note ? ` · ${note}` : ""}</span>
  </div>
  <div class="act">
    {#if paths.length === 1}<button class="btn small" onclick={() => api.open(paths[0])}>{t("Abrir")}</button>{/if}
    <button class="btn small" onclick={() => api.reveal(paths[0])}>{t("Mostrar na pasta")}</button>
    {#if onagain}<button class="btn small subtle" onclick={onagain}>{t("Fazer outro")}</button>{/if}
  </div>
</div>

<style>
  .done { display: flex; align-items: center; gap: 14px; padding: 12px 14px; margin-top: 16px; }
  .ok { width: 32px; height: 32px; border-radius: 50%; display: grid; place-items: center; background: var(--ok-soft); color: var(--ok); flex: none; }
  .txt { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .txt .muted { font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .act { display: flex; gap: 6px; flex: none; }
</style>
