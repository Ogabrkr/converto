<script lang="ts">
  import { t } from "./i18n.svelte";
  import { onMount } from "svelte";
  import { playIntroSound } from "./sound";
  import Logo from "./Logo.svelte";

  let { sound = true, ondone }: { sound?: boolean; ondone: () => void } = $props();

  let root: HTMLDivElement;
  let file: HTMLDivElement;
  let after: HTMLDivElement;
  let laser: HTMLDivElement;
  let logo: HTMLDivElement;
  let finished = false;
  let stopSound = () => {};

  const E = "cubic-bezier(.2,.8,.2,1)";
  const LASER_AT = 0.5;
  const SWEEP = 1.05;
  const REVEAL_AT = LASER_AT + SWEEP + 0.05;

  function finish() {
    if (finished) return;
    finished = true;
    stopSound();
    stopSound = () => {};
    root.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 260, easing: "ease-out", fill: "forwards" }).onfinish = () => ondone();
  }

  onMount(() => {
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const skip = () => finish();
    addEventListener("keydown", skip);
    addEventListener("pointerdown", skip);
    const timers: number[] = [];
    const at = (s: number, fn: () => void) => timers.push(window.setTimeout(fn, s * 1000));

    if (reduced) {
      file.style.opacity = "0";
      logo.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 400, fill: "both" });
      at(1.2, finish);
    } else {
      if (sound) stopSound = playIntroSound(LASER_AT, REVEAL_AT);
      file.animate(
        [{ opacity: 0, transform: "translate(-50%,-46%) scale(.96)" }, { opacity: 1, transform: "translate(-50%,-50%) scale(1)" }],
        { duration: 450, easing: E, fill: "both" },
      );
      at(LASER_AT, () => {
        const ms = SWEEP * 1000;
        laser.animate(
          [
            { top: "calc(50% - 92px)", opacity: 0 },
            { opacity: 1, offset: 0.06 },
            { opacity: 1, offset: 0.94 },
            { top: "calc(50% + 92px)", opacity: 0 },
          ],
          { duration: ms, easing: "cubic-bezier(.45,0,.55,1)", fill: "both" },
        );
        after.animate([{ clipPath: "inset(0 0 100% 0)" }, { clipPath: "inset(0 0 0% 0)" }], {
          duration: ms * 0.9, delay: ms * 0.06, easing: "cubic-bezier(.45,0,.55,1)", fill: "both",
        });
      });
      at(REVEAL_AT + 0.15, () => {
        file.animate(
          [{ opacity: 1, transform: "translate(-50%,-50%) scale(1)" }, { opacity: 0, transform: "translate(-50%,-50%) scale(.92)" }],
          { duration: 360, easing: E, fill: "forwards" },
        );
        logo.animate(
          [{ opacity: 0, transform: "translate(-50%,-42%)" }, { opacity: 1, transform: "translate(-50%,-50%)" }],
          { duration: 600, delay: 220, easing: E, fill: "both" },
        );
      });
      at(REVEAL_AT + 1.6, finish);
    }
    return () => {
      timers.forEach(clearTimeout);
      removeEventListener("keydown", skip);
      removeEventListener("pointerdown", skip);
      stopSound();
    };
  });
</script>

{#snippet sheet(ext: string, cls: string)}
  <svg class="sheet {cls}" viewBox="0 0 140 172" aria-hidden="true">
    <path class="pg" d="M12 2h82l44 44v114a10 10 0 0 1-10 10H12A10 10 0 0 1 2 160V12A10 10 0 0 1 12 2Z" />
    <path class="fold" d="M94 2v34a10 10 0 0 0 10 10h34" />
    <rect class="ln" x="22" y="62" width="80" height="7" rx="3.5" />
    <rect class="ln" x="22" y="78" width="96" height="7" rx="3.5" />
    <rect class="ln" x="22" y="94" width="64" height="7" rx="3.5" />
    <rect class="tag" x="0" y="118" width={ext.length > 3 ? 92 : 76} height="34" rx="5" />
    <text x={ext.length > 3 ? 46 : 38} y="142" text-anchor="middle">{ext}</text>
  </svg>
{/snippet}

<div class="intro" bind:this={root} role="presentation">
  <div class="file" bind:this={file}>
    {@render sheet("DOCX", "docx")}
    <div class="after" bind:this={after}>{@render sheet("PDF", "pdf")}</div>
  </div>
  <div class="laser" bind:this={laser}></div>
  <div class="logo" bind:this={logo}>
    <Logo size={44} />
    <div>
      <div class="word">Converto</div> <!-- i18n-ignore -->
      <div class="tag-line">{t("Converta arquivos no seu computador")}</div>
    </div>
  </div>
  <div class="hint">{t("Clique ou aperte qualquer tecla para pular")}</div>
</div>

<style>
  .intro { position: fixed; inset: 0; z-index: 100; background: var(--ground); overflow: hidden; cursor: pointer; }
  .file { position: absolute; left: 50%; top: 50%; width: 140px; height: 172px; transform: translate(-50%, -50%); opacity: 0; }
  .sheet { position: absolute; inset: 0; width: 100%; height: 100%; filter: drop-shadow(0 6px 18px rgba(20, 30, 60, 0.12)); }
  .pg { fill: var(--layer); stroke: var(--stroke-strong); stroke-width: 2; }
  .fold { fill: var(--layer-2); stroke: var(--stroke-strong); stroke-width: 2; stroke-linejoin: round; }
  .ln { fill: var(--stroke); }
  .docx .tag { fill: var(--c-document); }
  .pdf .tag { fill: var(--c-pdf); }
  text { font: 700 19px/1 var(--font); fill: #fff; letter-spacing: 0.04em; }
  .after { position: absolute; inset: 0; clip-path: inset(0 0 100% 0); }
  .laser {
    position: absolute;
    left: calc(50% - 130px);
    width: 260px;
    height: 2px;
    top: calc(50% - 92px);
    opacity: 0;
    border-radius: 1px;
    background: linear-gradient(90deg, transparent, var(--acc) 18%, var(--acc) 82%, transparent);
  }
  .logo { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); display: flex; align-items: center; gap: 16px; opacity: 0; white-space: nowrap; }
  .word { font: 600 44px/1.05 var(--font-display); letter-spacing: -0.02em; color: var(--text); }
  .tag-line { margin-top: 6px; color: var(--text-2); font-size: 14px; }
  .hint { position: absolute; bottom: 22px; width: 100%; text-align: center; color: var(--text-3); font-size: 12px; }
</style>
