import { listen } from "@tauri-apps/api/event";
import { api, type Job, type ModuleProgress } from "./api";

/** Estado da fila, sincronizado com o backend pelos eventos "job" e "job-removed". */
class JobStore {
  list = $state<Job[]>([]);
  /** downloads de motores em andamento, por chave */
  modules = $state<Record<string, ModuleProgress>>({});
  #ready: Promise<void> | null = null;

  init() {
    this.#ready ??= (async () => {
      this.list = await api.listJobs();
      await listen<Job>("job", (e) => this.upsert(e.payload));
      await listen<number>("job-removed", (e) => {
        this.list = this.list.filter((j) => j.id !== e.payload);
      });
      await listen<ModuleProgress>("module", (e) => {
        const p = e.payload;
        this.modules = { ...this.modules, [p.module]: p };
        if (p.progress >= 1 || p.progress < 0) {
          setTimeout(() => {
            const { [p.module]: _, ...rest } = this.modules;
            this.modules = rest;
          }, p.progress < 0 ? 6000 : 1200);
        }
      });
    })();
    return this.#ready;
  }

  upsert(job: Job) {
    const i = this.list.findIndex((j) => j.id === job.id);
    if (i === -1) this.list.push(job);
    else this.list[i] = job;
  }

  get pending() {
    return this.list.filter((j) => j.status === "pending");
  }
  get active() {
    return this.list.filter((j) => j.status === "queued" || j.status === "running");
  }
  get finished() {
    return this.list.filter((j) => j.status === "done" || j.status === "error" || j.status === "canceled");
  }
  /** download de motor ainda rodando (para mostrar a barra) */
  get downloading() {
    return Object.values(this.modules).filter((m) => m.progress >= 0 && m.progress < 1);
  }
}

export const jobs = new JobStore();
