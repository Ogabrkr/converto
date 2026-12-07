<script lang="ts">
  import { ask } from "./ask.svelte";
  import Icon from "./Icon.svelte";
  let value = $state("");
  let show = $state(false);
  let input = $state<HTMLInputElement | null>(null);
  $effect(() => { if (ask.req) { value = ""; queueMicrotask(() => input?.focus()); } });
  function submit(e: Event) {
    e.preventDefault();
    if (value) ask.answer(value);
  }
</script>

{#if ask.req}
  <div class="scrim" role="presentation" onclick={() => ask.answer(null)}></div>
  <div class="dialog pw" role="dialog" aria-modal="true" aria-labelledby="pw-title" tabindex="-1"
    onkeydown={(e) => e.key === "Escape" && ask.answer(null)}>
  <form onsubmit={submit}>
    <div class="d-body">
      <h2 id="pw-title">Este PDF tem senha</h2>
      <p class="d-sub">{ask.req.name}</p>
      <div class="row">
        <input bind:this={input} class="field" type={show ? "text" : "password"} bind:value placeholder="Senha" aria-label="Senha do PDF" autocomplete="off" />
        <button type="button" class="icon-btn" aria-label={show ? "Esconder a senha" : "Mostrar a senha"} onclick={() => (show = !show)}>
          <Icon name={show ? "unlock" : "lock"} size={18} />
        </button>
      </div>
      {#if ask.req.wrong}<p class="err-text msg">Senha errada. Tente de novo.</p>{/if}
    </div>
    <div class="d-foot">
      <button type="button" class="btn" onclick={() => ask.answer(null)}>Cancelar</button>
      <button type="submit" class="btn primary" disabled={!value}>Abrir</button>
    </div>
  </form>
  </div>
{/if}

<style>
  .pw { width: min(420px, calc(100vw - 48px)); }
  .row { display: flex; gap: 6px; margin-top: 16px; }
  .row .field { flex: 1; }
  .msg { font-size: 13px; margin-top: 8px; }
</style>
