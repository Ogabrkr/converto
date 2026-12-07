//! Fila de conversões: estado dos jobs, despacho em paralelo e execução dos motores.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

use crate::formats::{self, Category, Engine};
use crate::modules::{self, Module};
use crate::store::{now_secs, HistoryItem, Store};
use crate::util::{hidden_command, unique_path};
use crate::{meta, pdf};
use crate::i18n;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Na lista, esperando o usuário apertar "Converter".
    Pending,
    Queued,
    Running,
    Done,
    Error,
    Canceled,
}

#[derive(Clone, Debug, Serialize)]
pub struct Job {
    pub id: u64,
    pub input: String,
    /// vários arquivos de entrada (juntar PDFs)
    pub inputs: Vec<String>,
    pub name: String,
    pub ext: String,
    pub category: Option<Category>,
    pub size: u64,
    pub targets: Vec<String>,
    pub target: Option<String>,
    pub status: Status,
    /// 0..1; -1 = sem como medir (barra indeterminada)
    pub progress: f64,
    pub note: Option<String>,
    pub output: Option<String>,
    pub size_out: u64,
    pub error: Option<String>,
    /// "needs_office", "needs_password"…
    pub error_code: Option<String>,
    /// "app", "shell" (botão direito) ou "watch" (pasta mágica)
    pub origin: String,
    /// trecho escolhido [início, fim] em segundos
    pub trim: Option<[f64; 2]>,
    #[serde(skip)]
    pub opts: JobOpts,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct JobOpts {
    /// pasta de saída fixa (pasta mágica)
    pub out_dir: Option<String>,
    /// depois de pronto, mover o original para cá
    pub move_to: Option<String>,
}

type Fail = (String, Option<String>, Option<PathBuf>);

fn fail(msg: impl Into<String>) -> Fail {
    (msg.into(), None, None)
}

pub struct Queue {
    jobs: Mutex<Vec<Job>>,
    cv: Condvar,
    children: Mutex<HashMap<u64, Arc<Mutex<Child>>>>,
    next_id: AtomicU64,
}

static OFFICE_LOCK: Mutex<()> = Mutex::new(());

impl Queue {
    pub fn new() -> Arc<Queue> {
        Arc::new(Queue {
            jobs: Mutex::new(vec![]),
            cv: Condvar::new(),
            children: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        })
    }

    pub fn list(&self) -> Vec<Job> {
        self.jobs.lock().unwrap().clone()
    }

    pub fn add(&self, app: &AppHandle, paths: &[String], target: Option<&str>, start: bool, origin: &str) -> Vec<Job> {
        self.add_with(app, paths, target, start, origin, JobOpts::default())
    }

    /// Adiciona arquivos (pastas são ignoradas aqui; o app as expande antes).
    pub fn add_with(&self, app: &AppHandle, paths: &[String], target: Option<&str>, start: bool, origin: &str, opts: JobOpts) -> Vec<Job> {
        let mut added = vec![];
        {
            let mut jobs = self.jobs.lock().unwrap();
            for p in paths {
                let path = Path::new(p);
                if !path.is_file() {
                    continue;
                }
                let ext = formats::ext_of(path);
                let targets: Vec<String> = formats::targets_for(&ext).into_iter().map(String::from).collect();
                let tgt = match target {
                    Some(t) if targets.iter().any(|x| x == t) => Some(t.to_string()),
                    _ => formats::default_target(&ext).map(String::from),
                };
                // Mesmo arquivo já na lista? Não duplica, a não ser que seja para fazer outra coisa com ele
                // (ex.: cortar um trecho e também caber em 16 MB).
                if jobs.iter().any(|j| {
                    j.input == *p
                        && j.inputs.len() <= 1
                        && matches!(j.status, Status::Pending | Status::Queued | Status::Running)
                        && (target.is_none() || j.target == tgt)
                }) {
                    continue;
                }
                let unknown = targets.is_empty();
                // cortar precisa do trecho escolhido na janela antes
                let needs_trim = tgt.as_deref() == Some("trim");
                let job = Job {
                    id: self.next_id.fetch_add(1, Ordering::SeqCst),
                    input: p.clone(),
                    inputs: vec![p.clone()],
                    name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    category: formats::category_of(&ext),
                    ext,
                    size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
                    targets,
                    target: tgt,
                    status: if unknown { Status::Error } else if start && !needs_trim { Status::Queued } else { Status::Pending },
                    progress: 0.0,
                    note: None,
                    output: None,
                    size_out: 0,
                    error: unknown.then(|| i18n::t("Formato não suportado")),
                    error_code: None,
                    origin: origin.to_string(),
                    trim: None,
                    opts: opts.clone(),
                };
                jobs.push(job.clone());
                added.push(job);
            }
        }
        for j in &added {
            let _ = app.emit("job", j);
        }
        self.cv.notify_all();
        added
    }

    /// Juntar vários PDFs num só (vindo do botão direito).
    pub fn add_merge(&self, app: &AppHandle, mut paths: Vec<String>, origin: &str) -> Option<Job> {
        paths.retain(|p| Path::new(p).is_file() && formats::ext_of(Path::new(p)) == "pdf");
        paths.sort_by_key(|p| p.to_lowercase());
        paths.dedup();
        if paths.len() < 2 {
            return None;
        }
        let size = paths.iter().map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();
        let job = Job {
            id: self.next_id.fetch_add(1, Ordering::SeqCst),
            input: paths[0].clone(),
            name: i18n::tf("{n} PDFs juntados", &[("n", &paths.len())]),
            inputs: paths,
            ext: "pdf".into(),
            category: Some(Category::Pdf),
            size,
            targets: vec!["merge".into()],
            target: Some("merge".into()),
            status: Status::Queued,
            progress: 0.0,
            note: None,
            output: None,
            size_out: 0,
            error: None,
            error_code: None,
            origin: origin.to_string(),
            trim: None,
            opts: JobOpts::default(),
        };
        self.jobs.lock().unwrap().push(job.clone());
        let _ = app.emit("job", &job);
        self.cv.notify_all();
        Some(job)
    }

    fn update<F: FnOnce(&mut Job)>(&self, app: &AppHandle, id: u64, f: F) -> Option<Job> {
        let job = {
            let mut jobs = self.jobs.lock().unwrap();
            let j = jobs.iter_mut().find(|j| j.id == id)?;
            f(j);
            j.clone()
        };
        let _ = app.emit("job", &job);
        Some(job)
    }

    pub fn set_target(&self, app: &AppHandle, id: u64, target: &str) {
        self.update(app, id, |j| {
            if matches!(j.status, Status::Pending | Status::Error | Status::Canceled) && j.targets.iter().any(|t| t == target) {
                j.target = Some(target.to_string());
                if j.status != Status::Pending {
                    j.status = Status::Pending;
                    j.error = None;
                    j.error_code = None;
                }
            }
        });
    }

    pub fn set_trim(&self, app: &AppHandle, id: u64, start: f64, end: f64) {
        self.update(app, id, |j| {
            if end > start && start >= 0.0 {
                j.trim = Some([start, end]);
                if j.targets.iter().any(|t| t == "trim") {
                    j.target = Some("trim".into());
                }
            }
        });
    }

    /// Pendentes (ou só os `ids`) → fila. Também reenvia os que deram erro.
    pub fn start(&self, app: &AppHandle, ids: Option<Vec<u64>>) {
        let changed: Vec<Job> = {
            let mut jobs = self.jobs.lock().unwrap();
            jobs.iter_mut()
                .filter(|j| ids.as_ref().map_or(true, |ids| ids.contains(&j.id)))
                .filter(|j| matches!(j.status, Status::Pending | Status::Error | Status::Canceled) && j.target.is_some() && !j.targets.is_empty())
                .filter(|j| j.target.as_deref() != Some("trim") || j.trim.is_some())
                .map(|j| {
                    j.status = Status::Queued;
                    j.progress = 0.0;
                    j.error = None;
                    j.error_code = None;
                    j.clone()
                })
                .collect()
        };
        for j in changed {
            let _ = app.emit("job", &j);
        }
        self.cv.notify_all();
    }

    pub fn cancel(&self, app: &AppHandle, id: u64) {
        if let Some(child) = self.children.lock().unwrap().get(&id) {
            let _ = child.lock().unwrap().kill();
        }
        self.update(app, id, |j| {
            if matches!(j.status, Status::Pending | Status::Queued | Status::Running) {
                j.status = Status::Canceled;
                j.note = None;
            }
        });
    }

    pub fn remove(&self, app: &AppHandle, id: u64) {
        self.cancel(app, id);
        self.jobs.lock().unwrap().retain(|j| j.id != id);
        let _ = app.emit("job-removed", id);
    }

    pub fn clear_finished(&self, app: &AppHandle) {
        let removed: Vec<u64> = {
            let mut jobs = self.jobs.lock().unwrap();
            let ids = jobs.iter().filter(|j| matches!(j.status, Status::Done | Status::Canceled | Status::Error)).map(|j| j.id).collect();
            jobs.retain(|j| !matches!(j.status, Status::Done | Status::Canceled | Status::Error));
            ids
        };
        for id in removed {
            let _ = app.emit("job-removed", id);
        }
    }

    /// Ainda há algo para fazer vindo do botão direito?
    pub fn shell_busy(&self) -> bool {
        self.jobs.lock().unwrap().iter().any(|j| j.origin == "shell" && matches!(j.status, Status::Queued | Status::Running))
    }

    /// Laço de despacho: roda para sempre numa thread própria.
    pub fn run_dispatcher(self: Arc<Self>, app: AppHandle) {
        std::thread::spawn(move || loop {
            let workers = app.state::<Store>().settings.lock().unwrap().workers();
            let next = {
                let mut jobs = self.jobs.lock().unwrap();
                loop {
                    let running = jobs.iter().filter(|j| j.status == Status::Running).count();
                    if running < workers {
                        if let Some(j) = jobs.iter_mut().find(|j| j.status == Status::Queued) {
                            j.status = Status::Running;
                            j.progress = 0.0;
                            break j.clone();
                        }
                    }
                    jobs = self.cv.wait_timeout(jobs, Duration::from_millis(500)).unwrap().0;
                }
            };
            let _ = app.emit("job", &next);
            let q = self.clone();
            let app2 = app.clone();
            std::thread::spawn(move || {
                q.process(&app2, next);
                q.cv.notify_all();
            });
        });
    }

    fn process(&self, app: &AppHandle, job: Job) {
        let id = job.id;
        let result = self.convert(app, &job);
        self.children.lock().unwrap().remove(&id);
        let canceled = self.jobs.lock().unwrap().iter().any(|j| j.id == id && j.status == Status::Canceled);
        if canceled {
            let partial = match &result {
                Ok(o) => Some(o.clone()),
                Err((_, _, p)) => p.clone(),
            };
            if let Some(p) = partial {
                if p.is_file() {
                    let _ = std::fs::remove_file(p);
                }
            }
            return;
        }
        match result {
            Ok(out) => {
                let size_out = if out.is_file() { std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0) } else { dir_size(&out) };
                let out_s = out.display().to_string();
                if let Some(dest) = &job.opts.move_to {
                    let _ = std::fs::create_dir_all(dest);
                    let src = Path::new(&job.input);
                    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let target = unique_path(Path::new(dest), &stem, &job.ext);
                    let _ = std::fs::rename(src, target);
                }
                if let Some(j) = self.update(app, id, |j| {
                    j.status = Status::Done;
                    j.progress = 1.0;
                    j.output = Some(out_s.clone());
                    j.size_out = size_out;
                }) {
                    app.state::<Store>().push_history(HistoryItem {
                        input: j.input, output: out_s, target: j.target.unwrap_or_default(),
                        ok: true, size_in: j.size, size_out, time: now_secs(),
                    });
                }
            }
            Err((msg, code, partial)) => {
                if let Some(p) = partial {
                    if p.is_file() {
                        let _ = std::fs::remove_file(p);
                    }
                }
                self.update(app, id, |j| {
                    j.status = Status::Error;
                    j.note = None;
                    j.error = Some(capitalize(&msg));
                    j.error_code = code;
                });
            }
        }
    }

    /// Arquivo de saída: mesma pasta (ou a pasta fixa), nome com sufixo, nunca sobrescreve.
    fn output_path(&self, app: &AppHandle, job: &Job, ext: &str, suffix: &str) -> PathBuf {
        let input = Path::new(&job.input);
        let s = app.state::<Store>().settings.lock().unwrap().clone();
        let dir = if let Some(d) = &job.opts.out_dir {
            let _ = std::fs::create_dir_all(d);
            PathBuf::from(d)
        } else {
            match (s.output_mode.as_str(), s.output_dir) {
                ("fixed", Some(d)) if Path::new(&d).is_dir() => PathBuf::from(d),
                _ => input.parent().map(Path::to_path_buf).unwrap_or_default(),
            }
        };
        let stem = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "arquivo".into());
        let stem = if suffix.is_empty() { stem } else { format!("{stem} ({suffix})") };
        unique_path(&dir, &stem, ext)
    }

    fn convert(&self, app: &AppHandle, job: &Job) -> Result<PathBuf, Fail> {
        let input = PathBuf::from(&job.input);
        let target = job.target.clone().ok_or(fail(i18n::t("sem formato de destino")))?;
        let cat = job.category;
        let ext = job.ext.as_str();

        if formats::is_transcription(cat, &target) {
            return self.run_whisper(app, job, &target);
        }
        if let Some(mb) = formats::fit_mb(&target) {
            return match cat {
                Some(Category::Video) => self.fit_video(app, job, mb),
                Some(Category::Audio) => self.fit_audio(app, job, mb),
                Some(Category::Image) => self.fit_image(app, job, mb),
                _ => Err(fail(i18n::t("ação não disponível para este tipo"))),
            };
        }
        match target.as_str() {
            "trim" => return self.trim(app, job),
            "clean" => return self.clean(app, job),
            "merge" => {
                let out = self.output_path(app, job, "pdf", &i18n::t("juntado"));
                let items = pdf_pages_of(app, &job.inputs)?;
                let o = out.clone();
                self.update(app, job.id, |j| j.progress = -1.0);
                pdf::run(app, move |ctx| pdf::compose(ctx, &items, &HashMap::new(), &o)).map_err(pdf_fail)?;
                return Ok(out);
            }
            "compress" => {
                let out = self.output_path(app, job, "pdf", &i18n::t("comprimido"));
                self.update(app, job.id, |j| j.progress = -1.0);
                let shrank = pdf::compress(&input, &out).map_err(pdf_fail)?;
                if !shrank {
                    self.update(app, job.id, |j| j.note = Some(i18n::t("já estava otimizado")));
                }
                return Ok(out);
            }
            "ocr" => {
                let out = self.output_path(app, job, "pdf", &i18n::t("pesquisável"));
                if pdf::needs_password(&input) {
                    return Err((i18n::t("PDF com senha. Use PDF › Tirar a senha antes"), Some("needs_password".into()), None));
                }
                let (o, i, app2, id) = (out.clone(), input.clone(), app.clone(), job.id);
                let q = app.state::<Arc<Queue>>().inner().clone();
                pdf::run(app, move |ctx| {
                    pdf::make_searchable(ctx, &i, &o, &|p| {
                        q.update(&app2, id, |j| j.progress = p.min(0.99));
                    })
                })
                .map_err(pdf_fail)?;
                return Ok(out);
            }
            _ => {}
        }
        match formats::engine_for(ext, &target) {
            Some(Engine::Ffmpeg) => self.run_ffmpeg(app, job, &target),
            Some(Engine::Office) => self.run_office(app, job, &target),
            Some(Engine::Pdf) => self.run_pdf(app, job, &target),
            None => Err(fail(i18n::t("formato não suportado"))),
        }
    }

    fn spawn_tracked(&self, id: u64, mut cmd: std::process::Command) -> std::io::Result<Arc<Mutex<Child>>> {
        let child = Arc::new(Mutex::new(cmd.spawn()?));
        self.children.lock().unwrap().insert(id, child.clone());
        Ok(child)
    }

    fn is_canceled(&self, id: u64) -> bool {
        self.jobs.lock().unwrap().iter().any(|j| j.id == id && j.status == Status::Canceled)
    }

    // ------------------------------------------------------------ FFmpeg

    fn ffmpeg(&self, app: &AppHandle, id: u64) -> Result<PathBuf, Fail> {
        let p = match modules::find_ffmpeg(app) {
            Some(p) => p,
            None => {
                self.update(app, id, |j| { j.note = Some(i18n::t("baixando o motor de mídia…")); j.progress = -1.0; });
                modules::ensure_ffmpeg(app).map_err(|e| (e, Some("needs_ffmpeg".into()), None))?
            }
        };
        if self.is_canceled(id) {
            return Err(fail("cancelado"));
        }
        self.update(app, id, |j| { j.note = None; j.progress = 0.0; });
        Ok(p)
    }

    fn probe(ffmpeg: &Path, input: &Path) -> formats::Probe {
        let out = hidden_command(ffmpeg)
            .args(["-hide_banner", "-nostdin", "-i"])
            .arg(input)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output();
        out.map(|o| formats::parse_probe(&String::from_utf8_lossy(&o.stderr))).unwrap_or_default()
    }

    /// Roda o FFmpeg com `args` (já com -i e saída), mapeando o progresso para [lo, hi].
    fn exec_ffmpeg(&self, app: &AppHandle, id: u64, ffmpeg: &Path, args: Vec<OsString>, dur: Option<f64>, range: (f64, f64)) -> Result<(), String> {
        // a saída é o último argumento; o -progress tem que vir antes dela
        let mut all: Vec<OsString> = vec!["-hide_banner".into(), "-nostdin".into(), "-y".into()];
        let (head, last) = args.split_at(args.len().saturating_sub(1));
        all.extend(head.iter().cloned());
        all.extend(["-progress".into(), "pipe:1".into(), "-nostats".into()]);
        all.extend(last.iter().cloned());
        let mut cmd = hidden_command(ffmpeg);
        cmd.args(&all).stdout(Stdio::piped()).stderr(Stdio::piped());
        let child = self.spawn_tracked(id, cmd).map_err(|e| i18n::tf("não consegui rodar o FFmpeg: {e}", &[("e", &e)]))?;
        let (stdout, stderr) = {
            let mut c = child.lock().unwrap();
            (c.stdout.take().unwrap(), c.stderr.take().unwrap())
        };
        let err_thread = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = BufReader::new(stderr).read_to_string(&mut s);
            s
        });
        let dur = dur.filter(|d| *d > 0.0);
        if dur.is_none() {
            self.update(app, id, |j| j.progress = -1.0);
        }
        let mut last_emit = Instant::now();
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let (Some(d), Some(v)) = (dur, line.strip_prefix("out_time_us=")) {
                if let Ok(us) = v.trim().parse::<f64>() {
                    if last_emit.elapsed() > Duration::from_millis(150) {
                        last_emit = Instant::now();
                        let p = range.0 + (range.1 - range.0) * (us / 1e6 / d).clamp(0.0, 1.0);
                        self.update(app, id, |j| j.progress = p.min(0.999));
                    }
                }
            }
        }
        let status = child.lock().unwrap().wait().map_err(|e| e.to_string())?;
        let err_text = err_thread.join().unwrap_or_default();
        if !status.success() {
            return Err(ffmpeg_error(&err_text));
        }
        Ok(())
    }

    fn run_ffmpeg(&self, app: &AppHandle, job: &Job, target: &str) -> Result<PathBuf, Fail> {
        let ffmpeg = self.ffmpeg(app, job.id)?;
        let input = Path::new(&job.input);
        let probe = Self::probe(&ffmpeg, input);
        let out = self.output_path(app, job, target, "");
        let mut args: Vec<OsString> = vec!["-i".into(), input.into()];
        args.extend(formats::ffmpeg_args(&job.ext, target, &probe).into_iter().map(OsString::from));
        args.push(out.clone().into());
        self.exec_ffmpeg(app, job.id, &ffmpeg, args, probe.duration_s, (0.0, 1.0)).map_err(|e| (e, None, Some(out.clone())))?;
        if !out.is_file() {
            return Err((i18n::t("o FFmpeg não gerou o arquivo"), None, None));
        }
        Ok(out)
    }

    fn trim(&self, app: &AppHandle, job: &Job) -> Result<PathBuf, Fail> {
        let [a, b] = job.trim.ok_or(fail(i18n::t("escolha o trecho antes de cortar")))?;
        let ffmpeg = self.ffmpeg(app, job.id)?;
        let input = Path::new(&job.input);
        let probe = Self::probe(&ffmpeg, input);
        let ext = formats::trim_ext(&job.ext);
        let out = self.output_path(app, job, ext, &i18n::t("trecho"));
        let len = (b - a).max(0.05);
        let mut args: Vec<OsString> = vec!["-ss".into(), format!("{a:.3}").into(), "-i".into(), input.into(), "-t".into(), format!("{len:.3}").into()];
        args.extend(formats::trim_args(&job.ext, &probe).into_iter().map(OsString::from));
        args.push(out.clone().into());
        self.exec_ffmpeg(app, job.id, &ffmpeg, args, Some(len), (0.0, 1.0)).map_err(|e| (e, None, Some(out.clone())))?;
        Ok(out)
    }

    fn clean(&self, app: &AppHandle, job: &Job) -> Result<PathBuf, Fail> {
        let input = Path::new(&job.input);
        let ext = formats::output_ext(&job.ext, "clean");
        let out = self.output_path(app, job, &ext, &i18n::t("sem dados"));
        match job.category {
            Some(Category::Pdf) => {
                pdf::clean(input, &out).map_err(pdf_fail)?;
                return Ok(out);
            }
            Some(Category::Image) => {
                let data = std::fs::read(input).map_err(|e| fail(e.to_string()))?;
                if let Some(r) = meta::strip_image(&job.ext, &data) {
                    let bytes = r.map_err(fail)?;
                    std::fs::write(&out, bytes).map_err(|e| fail(e.to_string()))?;
                    return Ok(out);
                }
                if matches!(job.ext.as_str(), "bmp" | "ico") {
                    // não guardam metadados
                    std::fs::copy(input, &out).map_err(|e| fail(e.to_string()))?;
                    return Ok(out);
                }
                let ffmpeg = self.ffmpeg(app, job.id)?;
                let probe = Self::probe(&ffmpeg, input);
                let recipe = formats::ffmpeg_args(&job.ext, &ext, &probe);
                if recipe.is_empty() {
                    return Err(fail(i18n::t("não sei limpar este formato")));
                }
                let mut args: Vec<OsString> = vec!["-i".into(), input.into(), "-map_metadata".into(), "-1".into()];
                args.extend(recipe.into_iter().map(OsString::from));
                args.push(out.clone().into());
                self.exec_ffmpeg(app, job.id, &ffmpeg, args, None, (0.0, 1.0)).map_err(|e| (e, None, Some(out.clone())))?;
                Ok(out)
            }
            _ => {
                let ffmpeg = self.ffmpeg(app, job.id)?;
                let probe = Self::probe(&ffmpeg, input);
                let mut args: Vec<OsString> = vec!["-i".into(), input.into()];
                for a in ["-map", "0", "-map_metadata", "-1", "-map_chapters", "-1", "-c", "copy"] {
                    args.push(a.into());
                }
                if matches!(ext.as_str(), "mp4" | "mov" | "m4a") {
                    args.extend(["-movflags".into(), "+faststart".into()]);
                }
                args.push(out.clone().into());
                self.exec_ffmpeg(app, job.id, &ffmpeg, args, probe.duration_s, (0.0, 1.0)).map_err(|e| (e, None, Some(out.clone())))?;
                Ok(out)
            }
        }
    }

    // ------------------------------------------------------------ caber em X MB

    fn fit_video(&self, app: &AppHandle, job: &Job, mb: f64) -> Result<PathBuf, Fail> {
        let ffmpeg = self.ffmpeg(app, job.id)?;
        let input = Path::new(&job.input);
        let probe = Self::probe(&ffmpeg, input);
        let out = self.output_path(app, job, "mp4", &format!("{} MB", mb));
        let limit = (mb * 1024.0 * 1024.0) as u64;
        if job.size <= limit && job.ext == "mp4" {
            std::fs::copy(input, &out).map_err(|e| fail(e.to_string()))?;
            self.update(app, job.id, |j| j.note = Some(i18n::t("já cabia")));
            return Ok(out);
        }
        let dur = probe.duration_s.filter(|d| *d > 0.1).ok_or(fail(i18n::t("não consegui ler a duração do vídeo")))?;
        let has_audio = probe.audio.is_some();
        let total_kbps = limit as f64 * 8.0 * 0.96 / dur / 1000.0;
        let audio_kbps = if !has_audio { 0.0 } else if total_kbps < 400.0 { 48.0 } else if total_kbps < 1200.0 { 96.0 } else { 128.0 };
        let mut video_kbps = total_kbps - audio_kbps;
        if video_kbps < 60.0 {
            return Err(fail(i18n::tf("o vídeo é longo demais para caber em {mb} MB com qualidade aceitável; corte um trecho antes", &[("mb", &mb)])));
        }
        let passlog = std::env::temp_dir().join(format!("converto-pass-{}-{}", std::process::id(), job.id));
        let result = (|| {
            for attempt in 0..2 {
                let height = if video_kbps < 350.0 { 360 } else if video_kbps < 800.0 { 480 } else if video_kbps < 1800.0 { 720 } else { 1080 };
                let vf = format!("scale=-2:'min({height},ih)':flags=lanczos,format=yuv420p");
                let vk = format!("{}k", video_kbps.round() as i64);
                let common = |pass: &str| -> Vec<OsString> {
                    let mut a: Vec<OsString> = vec!["-i".into(), input.into(), "-map".into(), "0:v:0".into()];
                    if has_audio && pass == "2" {
                        a.extend(["-map".into(), "0:a:0".into()]);
                    }
                    for s in ["-c:v", "libx264", "-preset", "medium", "-b:v", &vk, "-maxrate", &format!("{}k", (video_kbps * 1.4) as i64),
                        "-bufsize", &format!("{}k", (video_kbps * 2.0) as i64), "-vf", &vf, "-pass", pass] {
                        a.push(s.into());
                    }
                    a.push("-passlogfile".into());
                    a.push(passlog.clone().into());
                    a
                };
                let mut p1 = common("1");
                p1.extend(["-an".into(), "-f".into(), "null".into(), "NUL".into()]);
                self.exec_ffmpeg(app, job.id, &ffmpeg, p1, Some(dur), (0.0, 0.45))?;
                if self.is_canceled(job.id) {
                    return Err("cancelado".to_string());
                }
                let mut p2 = common("2");
                if has_audio {
                    p2.extend(["-c:a".into(), "aac".into(), "-b:a".into(), format!("{}k", audio_kbps as i64).into()]);
                }
                p2.extend(["-movflags".into(), "+faststart".into(), out.clone().into()]);
                self.exec_ffmpeg(app, job.id, &ffmpeg, p2, Some(dur), (0.45, 1.0))?;
                let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(u64::MAX);
                if size <= limit || attempt == 1 {
                    return Ok(());
                }
                video_kbps *= 0.92 * limit as f64 / size as f64;
                self.update(app, job.id, |j| j.note = Some(i18n::t("ajustando para caber…")));
            }
            Ok(())
        })();
        for suffix in ["-0.log", "-0.log.mbtree", "-0.log.temp", "-0.log.mbtree.temp"] {
            let mut p = passlog.clone().into_os_string();
            p.push(suffix);
            let _ = std::fs::remove_file(p);
        }
        result.map_err(|e| (e, None, Some(out.clone())))?;
        Ok(out)
    }

    fn fit_audio(&self, app: &AppHandle, job: &Job, mb: f64) -> Result<PathBuf, Fail> {
        let ffmpeg = self.ffmpeg(app, job.id)?;
        let input = Path::new(&job.input);
        let probe = Self::probe(&ffmpeg, input);
        let dur = probe.duration_s.filter(|d| *d > 0.1).ok_or(fail(i18n::t("não consegui ler a duração do áudio")))?;
        let kbps = (mb * 1024.0 * 1024.0 * 8.0 * 0.97 / dur / 1000.0).floor();
        if kbps < 32.0 {
            return Err(fail(i18n::tf("o áudio é longo demais para caber em {mb} MB", &[("mb", &mb)])));
        }
        let out = self.output_path(app, job, "mp3", &format!("{} MB", mb));
        let mut args: Vec<OsString> = vec!["-i".into(), input.into(), "-vn".into(), "-c:a".into(), "libmp3lame".into(), "-b:a".into()];
        args.push(format!("{}k", kbps.min(320.0) as i64).into());
        args.push(out.clone().into());
        self.exec_ffmpeg(app, job.id, &ffmpeg, args, Some(dur), (0.0, 1.0)).map_err(|e| (e, None, Some(out.clone())))?;
        Ok(out)
    }

    fn fit_image(&self, app: &AppHandle, job: &Job, mb: f64) -> Result<PathBuf, Fail> {
        let input = Path::new(&job.input);
        let limit = (mb * 1024.0 * 1024.0) as u64;
        let out = self.output_path(app, job, "jpg", &format!("{} MB", mb));
        if job.size <= limit && matches!(job.ext.as_str(), "jpg" | "jpeg") {
            std::fs::copy(input, &out).map_err(|e| fail(e.to_string()))?;
            self.update(app, job.id, |j| j.note = Some(i18n::t("já cabia")));
            return Ok(out);
        }
        let ffmpeg = self.ffmpeg(app, job.id)?;
        let flatten = "format=yuva444p,split[a][b];[a]drawbox=c=white:t=fill,format=yuv444p[bg];[bg][b]overlay";
        let scales = [1.0, 0.8, 0.64, 0.5, 0.4, 0.3, 0.2];
        let qs = [3, 6, 10, 16, 24];
        let total = (scales.len() * qs.len()) as f64;
        let mut step = 0.0;
        for s in scales {
            for q in qs {
                step += 1.0;
                self.update(app, job.id, |j| j.progress = (step / total).min(0.95));
                let vf = format!("scale='trunc(iw*{s}/2)*2':-2,{flatten},format=yuvj444p");
                let args: Vec<OsString> = vec!["-i".into(), input.into(), "-frames:v".into(), "1".into(), "-update".into(), "1".into(),
                    "-vf".into(), vf.into(), "-q:v".into(), q.to_string().into(), out.clone().into()];
                self.exec_ffmpeg(app, job.id, &ffmpeg, args, None, (0.0, 1.0)).map_err(|e| (e, None, Some(out.clone())))?;
                if self.is_canceled(job.id) {
                    return Err(fail("cancelado"));
                }
                if std::fs::metadata(&out).map(|m| m.len()).unwrap_or(u64::MAX) <= limit {
                    return Ok(out);
                }
            }
        }
        Err((i18n::tf("não consegui deixar a imagem com menos de {mb} MB", &[("mb", &mb)]), None, Some(out)))
    }

    // ------------------------------------------------------------ transcrição

    fn run_whisper(&self, app: &AppHandle, job: &Job, target: &str) -> Result<PathBuf, Fail> {
        let ffmpeg = self.ffmpeg(app, job.id)?;
        let (model_kind, lang) = {
            let s = app.state::<Store>().settings.lock().unwrap().clone();
            (s.whisper_model, s.whisper_lang)
        };
        let model_mod = if model_kind == "accurate" { Module::ModelAccurate } else { Module::ModelFast };
        let whisper = match modules::find(app, Module::Whisper) {
            Some(p) => p,
            None => {
                self.update(app, job.id, |j| { j.note = Some(i18n::t("baixando o motor de transcrição…")); j.progress = -1.0; });
                modules::ensure(app, Module::Whisper).map_err(fail)?
            }
        };
        let model = match modules::find(app, model_mod) {
            Some(p) => p,
            None => {
                self.update(app, job.id, |j| { j.note = Some(i18n::t("baixando o modelo de voz (só na primeira vez)…")); j.progress = -1.0; });
                modules::ensure(app, model_mod).map_err(fail)?
            }
        };
        if self.is_canceled(job.id) {
            return Err(fail("cancelado"));
        }
        self.update(app, job.id, |j| { j.note = Some(i18n::t("preparando o áudio…")); j.progress = 0.0; });
        let input = Path::new(&job.input);
        let probe = Self::probe(&ffmpeg, input);
        if probe.audio.is_none() {
            return Err(fail(i18n::t("este arquivo não tem áudio")));
        }
        let base = std::env::temp_dir().join(format!("converto-whisper-{}-{}", std::process::id(), job.id));
        let wav = base.with_extension("wav");
        let args: Vec<OsString> = vec!["-i".into(), input.into(), "-vn".into(), "-ar".into(), "16000".into(), "-ac".into(), "1".into(),
            "-c:a".into(), "pcm_s16le".into(), wav.clone().into()];
        let cleanup = || {
            let _ = std::fs::remove_file(&wav);
            let _ = std::fs::remove_file(base.with_extension("txt"));
            let _ = std::fs::remove_file(base.with_extension("srt"));
        };
        if let Err(e) = self.exec_ffmpeg(app, job.id, &ffmpeg, args, probe.duration_s, (0.0, 0.08)) {
            cleanup();
            return Err(fail(e));
        }
        self.update(app, job.id, |j| j.note = Some(i18n::t("transcrevendo…")));
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
        let mut cmd = hidden_command(&whisper);
        cmd.arg("-m").arg(&model).arg("-f").arg(&wav)
            .args(["-l", if lang.is_empty() { "auto" } else { &lang }])
            .args(["-t", &threads.to_string()])
            .arg(if target == "srt" { "-osrt" } else { "-otxt" })
            .arg("-of").arg(&base)
            .arg("-pp")
            .current_dir(whisper.parent().unwrap_or(Path::new(".")))
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let child = match self.spawn_tracked(job.id, cmd) {
            Ok(c) => c,
            Err(e) => {
                cleanup();
                return Err(fail(i18n::tf("não consegui rodar o Whisper: {e}", &[("e", &e)])));
            }
        };
        let stderr = child.lock().unwrap().stderr.take().unwrap();
        let mut tail = String::new();
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(i) = line.find("progress =") {
                let pct: String = line[i + 10..].chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(p) = pct.parse::<f64>() {
                    self.update(app, job.id, |j| j.progress = (0.08 + 0.92 * p / 100.0).min(0.99));
                }
            } else {
                tail = line;
            }
        }
        let status = child.lock().unwrap().wait();
        let produced = base.with_extension(target);
        if !matches!(status, Ok(s) if s.success()) || !produced.is_file() {
            cleanup();
            return Err(fail(if tail.trim().is_empty() { i18n::t("a transcrição falhou") } else { i18n::tf("a transcrição falhou: {e}", &[("e", &tail.trim())]) }));
        }
        let out = self.output_path(app, job, target, "");
        let moved = std::fs::rename(&produced, &out).or_else(|_| std::fs::copy(&produced, &out).map(|_| ()));
        cleanup();
        moved.map_err(|e| fail(e.to_string()))?;
        self.update(app, job.id, |j| j.note = None);
        Ok(out)
    }

    // ------------------------------------------------------------ PDF

    fn run_pdf(&self, app: &AppHandle, job: &Job, target: &str) -> Result<PathBuf, Fail> {
        let input = PathBuf::from(&job.input);
        if job.category == Some(Category::Image) {
            // imagem → PDF (formatos que o decodificador interno não abre passam pelo FFmpeg)
            let out = self.output_path(app, job, "pdf", "");
            let mut tmp = None;
            let src = if matches!(job.ext.as_str(), "jpg" | "jpeg" | "png" | "bmp") {
                input.clone()
            } else {
                let ffmpeg = self.ffmpeg(app, job.id)?;
                let t = std::env::temp_dir().join(format!("converto-img-{}-{}.png", std::process::id(), job.id));
                let args: Vec<OsString> = vec!["-i".into(), input.clone().into(), "-frames:v".into(), "1".into(), "-update".into(), "1".into(), t.clone().into()];
                self.exec_ffmpeg(app, job.id, &ffmpeg, args, None, (0.0, 0.5)).map_err(fail)?;
                tmp = Some(t.clone());
                t
            };
            let o = out.clone();
            let r = pdf::run(app, move |ctx| pdf::images_to_pdf(ctx, &[src], &o));
            if let Some(t) = tmp {
                let _ = std::fs::remove_file(t);
            }
            r.map_err(pdf_fail)?;
            return Ok(out);
        }
        if pdf::needs_password(&input) {
            return Err((i18n::t("PDF com senha. Use PDF › Tirar a senha antes"), Some("needs_password".into()), None));
        }
        match target {
            "png" | "jpg" => {
                let dir = self.output_path(app, job, target, "").parent().map(Path::to_path_buf).unwrap_or_default();
                let (fmt, app2, id) = (target.to_string(), app.clone(), job.id);
                let q = app.state::<Arc<Queue>>().inner().clone();
                pdf::run(app, move |ctx| {
                    pdf::to_images(ctx, &input, &fmt, &dir, &|p| {
                        q.update(&app2, id, |j| j.progress = p.min(0.99));
                    })
                })
                .map_err(pdf_fail)
            }
            "txt" => {
                let out = self.output_path(app, job, "txt", "");
                let o = out.clone();
                self.update(app, job.id, |j| j.progress = -1.0);
                pdf::run(app, move |ctx| pdf::to_text(ctx, &input, &o)).map_err(pdf_fail)?;
                Ok(out)
            }
            _ => Err(fail(i18n::t("formato não suportado"))),
        }
    }

    // ------------------------------------------------------------ LibreOffice

    fn run_office(&self, app: &AppHandle, job: &Job, target: &str) -> Result<PathBuf, Fail> {
        let id = job.id;
        let input = Path::new(&job.input);
        let soffice = modules::find_office().ok_or((
            i18n::t("precisa do LibreOffice para converter documentos"),
            Some("needs_office".to_string()),
            None,
        ))?;
        self.update(app, id, |j| { j.progress = -1.0; j.note = Some(i18n::t("na fila do LibreOffice…")); });
        // O LibreOffice não gosta de duas conversões ao mesmo tempo com o mesmo perfil.
        let _g = OFFICE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        if self.is_canceled(id) {
            return Err(fail("cancelado"));
        }
        self.update(app, id, |j| j.note = None);
        let base = modules::modules_dir(app);
        let profile = base.join("lo-profile");
        let tmp = std::env::temp_dir().join(format!("converto-office-{}-{id}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let profile_url = format!("file:///{}", profile.display().to_string().replace('\\', "/").replace(' ', "%20"));
        let mut cmd = hidden_command(&soffice);
        cmd.arg(format!("-env:UserInstallation={profile_url}"))
            .args(["--headless", "--norestore", "--nologo", "--convert-to", target, "--outdir"])
            .arg(&tmp)
            .arg(input)
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let child = self.spawn_tracked(id, cmd).map_err(|e| fail(i18n::tf("não consegui abrir o LibreOffice: {e}", &[("e", &e)])))?;
        let status = child.lock().unwrap().wait().map_err(|e| fail(e.to_string()))?;
        let stem = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let produced = tmp.join(format!("{stem}.{target}"));
        if !status.success() || !produced.is_file() {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(fail(i18n::t("o LibreOffice não conseguiu converter este arquivo")));
        }
        let out = self.output_path(app, job, target, "");
        if std::fs::rename(&produced, &out).is_err() {
            std::fs::copy(&produced, &out).map_err(|e| fail(e.to_string()))?;
        }
        let _ = std::fs::remove_dir_all(&tmp);
        Ok(out)
    }
}

/// Todas as páginas de cada PDF, em ordem.
fn pdf_pages_of(app: &AppHandle, files: &[String]) -> Result<Vec<pdf::PageRef>, Fail> {
    let files = files.to_vec();
    pdf::run(app, move |ctx| {
        let mut items = vec![];
        for f in &files {
            let info = pdf::info(ctx, f, None)?;
            for i in 0..info.pages.len() {
                items.push(pdf::PageRef { path: f.clone(), page: i as i32, rotate: 0 });
            }
        }
        Ok(items)
    })
    .map_err(pdf_fail)
}

fn pdf_fail(e: String) -> Fail {
    if e == "needs_password" {
        (i18n::t("PDF com senha. Use PDF › Tirar a senha antes"), Some("needs_password".into()), None)
    } else {
        (e, None, None)
    }
}

fn dir_size(p: &Path) -> u64 {
    std::fs::read_dir(p)
        .map(|rd| rd.flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum())
        .unwrap_or(0)
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Mensagem curta e legível a partir do stderr do FFmpeg.
fn ffmpeg_error(stderr: &str) -> String {
    let l = stderr.to_ascii_lowercase();
    if l.contains("invalid data found") {
        return i18n::t("arquivo corrompido ou não é do tipo que parece");
    }
    if l.contains("does not contain any stream") || l.contains("output file is empty") || l.contains("matches no streams") {
        return i18n::t("o arquivo não tem a faixa necessária (ex.: vídeo sem áudio)");
    }
    if l.contains("permission denied") {
        return i18n::t("sem permissão para gravar na pasta de saída");
    }
    if l.contains("no space left") {
        return i18n::t("disco cheio");
    }
    stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|s| !s.is_empty() && !s.starts_with("Conversion failed"))
        .map(String::from)
        .unwrap_or_else(|| i18n::t("falha na conversão"))
        .chars()
        .take(160)
        .collect()
}
