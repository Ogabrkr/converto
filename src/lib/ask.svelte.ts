/** Pedido de senha de PDF, mostrado pela janela principal. */
class Ask {
  req = $state<{ name: string; wrong: boolean; resolve: (v: string | null) => void } | null>(null);

  password(name: string, wrong = false): Promise<string | null> {
    this.req?.resolve(null);
    return new Promise((resolve) => (this.req = { name, wrong, resolve }));
  }
  answer(v: string | null) {
    const r = this.req;
    this.req = null;
    r?.resolve(v);
  }
}

export const ask = new Ask();

/**
 * Roda `fn` com a senha do PDF quando ele tiver uma; pergunta de novo se estiver errada.
 * Devolve null se a pessoa desistir.
 */
export async function withPassword<T>(path: string, fn: (pw: string | null) => Promise<T>, known: string | null = null): Promise<{ value: T; password: string | null } | null> {
  let pw = known;
  let wrong = false;
  for (;;) {
    try {
      return { value: await fn(pw), password: pw };
    } catch (e) {
      if (String(e) !== "needs_password") throw e;
      pw = await ask.password(path.split(/[\/]/).pop() ?? path, wrong);
      if (pw == null) return null;
      wrong = true;
    }
  }
}
