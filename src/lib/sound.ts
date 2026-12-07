/**
 * Som da intro, sintetizado na hora (nenhum arquivo de áudio no app).
 * Discreto: um sopro filtrado acompanhando a linha e dois toques de sino suaves no fim.
 */
export function playIntroSound(laserAt: number, revealAt: number) {
  let ctx: AudioContext;
  try {
    ctx = new AudioContext();
  } catch {
    return () => {};
  }
  const t0 = ctx.currentTime + 0.05;
  const master = ctx.createGain();
  master.gain.value = 0.55;
  const comp = ctx.createDynamicsCompressor();
  comp.threshold.value = -18;
  comp.ratio.value = 3;
  master.connect(comp).connect(ctx.destination);

  // sopro: ruído rosado passando por um passa-banda que sobe junto com a linha
  const a = t0 + laserAt;
  const len = Math.floor(ctx.sampleRate * 1.3);
  const buf = ctx.createBuffer(1, len, ctx.sampleRate);
  const d = buf.getChannelData(0);
  let b0 = 0, b1 = 0, b2 = 0;
  for (let i = 0; i < len; i++) {
    const w = Math.random() * 2 - 1;
    b0 = 0.997 * b0 + w * 0.029591;
    b1 = 0.985 * b1 + w * 0.032534;
    b2 = 0.95 * b2 + w * 0.048056;
    d[i] = (b0 + b1 + b2 + w * 0.0555) * 0.6;
  }
  const noise = ctx.createBufferSource();
  noise.buffer = buf;
  const bp = ctx.createBiquadFilter();
  bp.type = "bandpass";
  bp.Q.value = 1.4;
  bp.frequency.setValueAtTime(500, a);
  bp.frequency.exponentialRampToValueAtTime(2600, a + 1.0);
  const g1 = ctx.createGain();
  g1.gain.setValueAtTime(0.0001, a);
  g1.gain.exponentialRampToValueAtTime(0.07, a + 0.35);
  g1.gain.exponentialRampToValueAtTime(0.0001, a + 1.2);
  noise.connect(bp).connect(g1).connect(master);
  noise.start(a);
  noise.stop(a + 1.3);

  // dois toques: senoides com ataque macio e cauda longa (quinta justa, sem batida)
  const bell = (freq: number, at: number, peak: number) => {
    const o = ctx.createOscillator();
    o.type = "sine";
    o.frequency.value = freq;
    const o2 = ctx.createOscillator();
    o2.type = "sine";
    o2.frequency.value = freq * 2;
    const g = ctx.createGain();
    const g2 = ctx.createGain();
    g2.gain.value = 0.12;
    g.gain.setValueAtTime(0.0001, at);
    g.gain.exponentialRampToValueAtTime(peak, at + 0.03);
    g.gain.exponentialRampToValueAtTime(0.0001, at + 1.6);
    o.connect(g);
    o2.connect(g2).connect(g);
    g.connect(master);
    o.start(at);
    o2.start(at);
    o.stop(at + 1.7);
    o2.stop(at + 1.7);
  };
  const r = t0 + revealAt;
  bell(659.25, r, 0.06); // mi
  bell(987.77, r + 0.14, 0.045); // si

  return () => {
    master.gain.setTargetAtTime(0, ctx.currentTime, 0.08);
    setTimeout(() => ctx.close(), 500);
  };
}
