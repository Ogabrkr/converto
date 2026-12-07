/** Arrastar e soltar: o app escuta uma vez e entrega para a tela que estiver aberta. */
class DropState {
  dragging = $state(false);
  handler: ((paths: string[]) => void) | null = null;

  /** A tela chama ao montar; devolve a função de desligar. */
  use(fn: (paths: string[]) => void) {
    this.handler = fn;
    return () => {
      if (this.handler === fn) this.handler = null;
    };
  }
}

export const drop = new DropState();
