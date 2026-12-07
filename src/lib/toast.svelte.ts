/** Avisos curtos no rodapé da janela. */
class Toasts {
  msg = $state<{ text: string; action?: { label: string; run: () => void } } | null>(null);
  #t: number | undefined;

  show(text: string, action?: { label: string; run: () => void }) {
    clearTimeout(this.#t);
    this.msg = { text, action };
    this.#t = window.setTimeout(() => (this.msg = null), action ? 6000 : 3200);
  }
  hide() {
    this.msg = null;
  }
}

export const toast = new Toasts();
