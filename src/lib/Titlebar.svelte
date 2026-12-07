<script lang="ts">
  import { t } from "./i18n.svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Logo from "./Logo.svelte";
  let { title = "Converto" }: { title?: string } = $props(); // i18n-ignore
  const win = getCurrentWindow();
  let maximized = $state(false);
  win.isMaximized().then((m) => (maximized = m));
  win.onResized(async () => (maximized = await win.isMaximized()));
</script>

<header class="tb" data-tauri-drag-region>
  <span class="mark" data-tauri-drag-region>
    <Logo size={16} />
    <span data-tauri-drag-region>{title}</span>
  </span>
  <div class="ctl">
    <button aria-label={t("Minimizar")} onclick={() => win.minimize()}>
      <svg width="10" height="10" aria-hidden="true"><path d="M0 5.5h10" stroke="currentColor" /></svg>
    </button>
    <button aria-label={maximized ? t("Restaurar") : t("Maximizar")} onclick={() => win.toggleMaximize()}>
      {#if maximized}
        <svg width="10" height="10" aria-hidden="true"><path d="M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z" fill="none" stroke="currentColor" /></svg>
      {:else}
        <svg width="10" height="10" aria-hidden="true"><rect x=".5" y=".5" width="9" height="9" rx="1" fill="none" stroke="currentColor" /></svg>
      {/if}
    </button>
    <button class="close" aria-label={t("Fechar")} onclick={() => win.close()}>
      <svg width="10" height="10" aria-hidden="true"><path d="M.5.5l9 9M9.5.5l-9 9" stroke="currentColor" /></svg>
    </button>
  </div>
</header>

<style>
  .tb {
    height: 40px;
    display: flex;
    align-items: center;
    padding-left: 16px;
    background: var(--rail);
    flex: none;
  }
  .mark { display: flex; align-items: center; gap: 10px; font-size: 12px; color: var(--text-2); }
  .ctl { margin-left: auto; display: flex; height: 100%; }
  .ctl button { width: 46px; height: 100%; display: grid; place-items: center; color: var(--text); }
  .ctl button:hover { background: var(--layer-hover); }
  .ctl button:active { background: var(--layer-press); }
  .ctl .close:hover { background: #c42b1c; color: #fff; }
  .ctl .close:active { background: #c84031; color: #fff; }
</style>
