//! Crastum native host: Tauri 2 window, typed commands over `atlas-core` and the durable
//! store `atlas-store` (docs/storage.md).

pub mod commands;
pub mod commands_learning;
pub mod commands_notes;
pub mod commands_places;
pub mod commands_threads;
pub mod copies;
pub mod diagnostics;
#[cfg(target_os = "linux")]
mod engine;
pub mod links;
pub mod log;
pub mod store;
pub mod sync;
pub mod tutor;
pub mod updates;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::store::AppStore;

/// Longest wait at exit for running requests to end.
const EXIT_WAIT: Duration = Duration::from_millis(1500);

/// Label of the only window; capabilities/main.json grants commands to it alone.
pub const MAIN_WINDOW: &str = "main";

/// Process-wide state shared by commands and window callbacks.
#[derive(Debug, Default)]
pub struct HostState {
    /// Set after the first successful `sine_height` call.
    pub(crate) served: AtomicBool,
    /// Smoke mode (`ATLAS_SMOKE_EXIT_MS`): quit this many ms after the UI shows a native result.
    smoke_exit_ms: Option<u64>,
    /// Smoke mode screen preset (`ATLAS_SMOKE_ROUTE`, `ATLAS_SMOKE_THEME`), debug builds only.
    smoke_preset: Option<SmokePreset>,
    /// Store smoke (`ATLAS_SMOKE_STORE=save|verify|answer|reopen|tutor`), debug builds only.
    smoke_store: Option<SmokeStore>,
    /// Loopback model of the tutor smoke (`ATLAS_SMOKE_TUTOR`), debug builds only.
    smoke_tutor: Option<tutor::Provider>,
    exit_scheduled: AtomicBool,
}

/// Debug-only store smoke: a stand-in for the stage 02 wiring that proves a real window
/// writes the native store. `Save` persists the lesson slider through `thread_state_save`
/// and quits after the first save; `Verify` reopens the thread through `thread_open`,
/// logs the stored scene and quits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmokeStore {
    /// Save the slider value.
    Save,
    /// Read it back after a restart.
    Verify,
    /// Stage 02: answer the first sine task and write a note through the real UI, driven
    /// by real key presses; the script only moves the focus. The note save ends the run.
    Answer,
    /// Stage 02: after a restart, the UI shows the next task (the answer was kept) and the
    /// note; the script reports both in the document title, which ends the run.
    Reopen,
    /// Stage 05ui: ask the hint skill of the current task through a loopback model
    /// (`ATLAS_SMOKE_TUTOR`) and wait for the streamed reply.
    /// The script only moves the focus (the smoke presses Return); the final document
    /// title `smoke-tutor done code=...` ends the run.
    Tutor,
    /// Stage 04: Practice › Review days later (`ATLAS_SMOKE_CLOCK_MS`, the page clock
    /// moves with it). The script only moves the focus and reports it in the title:
    /// confidence (Right x3 = 4), the explorer (Right x35), Check (Return). The title
    /// `smoke-review done correct=...` after the verdict ends the run.
    Review,
    /// Stage 04: after a restart, the review tab counts the answer; the script reports the
    /// count line in the title, which ends the run.
    Reviewed,
    /// Stage 06: input-to-next-frame latency of the lesson slider in the real WebView. After
    /// the lesson shows its slider the script moves it 120 times (one change per frame,
    /// each waits for the frame it caused) and reports the percentiles in the title
    /// `smoke-perf ...`, which ends the run. Debug builds only (docs/quality.md).
    Perf,
}

/// Polls for an element, then acts on it (stage 02 smoke scripts).
const WAIT: &str = "const q=s=>document.querySelector(s);\
const wait=(f,then)=>{const v=f();if(v){then(v)}else{setTimeout(()=>wait(f,then),100)}};";

/// Thread the store smoke writes (not a learner thread).
pub const SMOKE_THREAD: &str = "t-store-smoke";

impl SmokeStore {
    /// Parses the env value; anything else is ignored.
    pub fn parse(v: Option<&str>) -> Option<SmokeStore> {
        match v {
            Some("save") => Some(SmokeStore::Save),
            Some("verify") => Some(SmokeStore::Verify),
            Some("answer") => Some(SmokeStore::Answer),
            Some("reopen") => Some(SmokeStore::Reopen),
            Some("tutor") => Some(SmokeStore::Tutor),
            Some("review") => Some(SmokeStore::Review),
            Some("reviewed") => Some(SmokeStore::Reviewed),
            Some("perf") => Some(SmokeStore::Perf),
            _ => None,
        }
    }

    /// Script run before the page. It uses only commands the capability grants to the
    /// window, through the same IPC bridge the UI uses.
    fn init_script(self) -> String {
        let ipc = "const inv=(c,a)=>window.__TAURI_INTERNALS__.invoke(c,a);\
const err=e=>console.error('store smoke',e);";
        match self {
            SmokeStore::Save => format!(
                "(()=>{{{ipc}\
let ready=null,timer=null;\
const thread=()=>ready||(ready=inv('thread_create',{{request:{{id:'{SMOKE_THREAD}',subject:'math',title:'Store smoke',kind:'lesson',topic:'sine'}}}}));\
document.addEventListener('input',ev=>{{const el=ev.target;\
if(!(el instanceof HTMLInputElement)||el.dataset.testid!=='scene-slider')return;\
const v=Number(el.value);clearTimeout(timer);\
timer=setTimeout(()=>{{thread().then(()=>inv('thread_state_save',{{request:{{thread_id:'{SMOKE_THREAD}',seq:Date.now(),note:'',draft:'',scene:{{param:v}},view:{{route:'lesson'}}}}}})).catch(err)}},300)}},true);\
const focus=()=>{{const el=document.querySelector('[data-testid=scene-slider]');if(el){{el.focus()}}else{{setTimeout(focus,100)}}}};\
if(document.readyState==='loading'){{document.addEventListener('DOMContentLoaded',focus)}}else{{focus()}}}})()"
            ),
            SmokeStore::Verify => format!(
                "(()=>{{{ipc}\
const go=()=>{{if(!window.__TAURI_INTERNALS__){{setTimeout(go,50);return}}\
inv('thread_open',{{request:{{thread_id:'{SMOKE_THREAD}'}}}}).catch(err)}};go()}})()"
            ),
            // Focus moves only: the answer, Enter, the note text and Escape are real keys.
            SmokeStore::Answer => format!(
                "(()=>{{{WAIT}\
wait(()=>q('[data-testid=question][data-task]')&&q('[data-testid=scene-slider]'),s=>s.focus());\
wait(()=>q('[data-testid=feedback-correct]')&&q('[data-testid=open-notes]'),b=>b.focus());\
wait(()=>q('[data-testid=notes-input]'),n=>n.focus())}})()"
            ),
            SmokeStore::Reopen => format!(
                "(()=>{{{WAIT}\
wait(()=>{{const e=q('[data-testid=question][data-task]');return e&&e.dataset.task!=='highest-point'&&q('[data-testid=open-notes]')?e:null}},e=>{{\
const task=e.dataset.task;q('[data-testid=open-notes]').click();\
wait(()=>{{const n=q('[data-testid=notes-input]');return n&&n.value?n:null}},n=>{{document.title='smoke-reopen task='+task+' note='+n.value}})}})}})()"
            ),
            // Focus moves only: the activation is a real Return press.
            SmokeStore::Tutor => format!(
                "(()=>{{{WAIT}\
wait(()=>{{const b=q('[data-testid=tutor-ask-hint]');return b&&!b.disabled?b:null}},b=>{{b.focus();document.title='smoke-tutor focus=hint';\
wait(()=>q('[data-testid=tutor-message][data-source=model][data-state=done]'),m=>{{document.title='smoke-tutor done code='+(m.dataset.code||'valid')}})}})}})()"
            ),
            // Focus moves only: the confidence, the explorer and Check get real key presses.
            SmokeStore::Review => format!(
                "(()=>{{{clock}{WAIT}\
wait(()=>q('[data-testid=review-item] [data-testid=scene-slider]')&&q('[data-testid=review-item] [data-testid=evidence-confidence] [role=radio]'),r=>{{r.focus();document.title='smoke-review focus=confidence';\
wait(()=>{{const c=q('[data-testid=evidence-confidence]');return c&&c.dataset.value==='4'?c:null}},()=>{{q('[data-testid=review-item] [data-testid=scene-slider]').focus();document.title='smoke-review focus=slider';\
wait(()=>{{const s=q('[data-testid=review-item] [data-testid=scene-slider]');return s&&s.value==='90'?s:null}},()=>{{q('[data-testid=review-check]').focus();document.title='smoke-review focus=check';\
wait(()=>q('[data-testid=review-verdict]'),v=>{{document.title='smoke-review done correct='+v.dataset.correct}})}})}})}})}})()",
                clock = review_clock()
            ),
            // Synthetic slider events: the value is set through the native setter and an `input`
            // event is dispatched, so the page's own `input` handler runs (no key or pointer
            // goes through the window system here; the web build is measured with real key
            // events). One change per frame. A
            // change is timed from the dispatch to the next animation frame (`raf`, the
            // update is in the DOM and about to paint) and to the task after that frame was
            // painted (`paint`, a message sent from the frame callback).
            SmokeStore::Perf => format!(
                "(()=>{{{WAIT}\
wait(()=>q('[data-testid=question][data-task]')&&q('[data-testid=scene-slider]'),s=>{{\
const lo=Number(s.min),hi=Number(s.max),st=Number(s.step)||1;\
const ch=new MessageChannel();const raf=[],paint=[];\
const frame=()=>new Promise(r=>requestAnimationFrame(r));\
const shot=async(v)=>{{const t0=performance.now();\
const desc=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value');desc.set.call(s,String(v));\
s.dispatchEvent(new Event('input',{{bubbles:true}}));\
await frame();const t1=performance.now();\
await new Promise(r=>{{ch.port1.onmessage=r;ch.port2.postMessage(0)}});\
return [t1-t0,performance.now()-t0]}};\
const run=async()=>{{await frame();await frame();\
for(let i=0;i<124;i++){{const v=lo+((i*7+3)%Math.max(1,Math.floor((hi-lo)/st)))*st;\
const [a,b]=await shot(v);if(i>=4){{raf.push(a);paint.push(b)}}}}\
const pct=(x,p)=>x.slice().sort((m,n)=>m-n)[Math.min(x.length-1,Math.ceil(p*x.length)-1)].toFixed(1);\
document.title='smoke-perf n='+paint.length+' raf_p50='+pct(raf,.5)+' raf_p95='+pct(raf,.95)+' paint_p50='+pct(paint,.5)+' paint_p95='+pct(paint,.95)+' paint_max='+pct(paint,1)}};\
setTimeout(()=>run().catch(e=>{{document.title='smoke-perf failed '+e}}),1500)}})}})()"
            ),
            SmokeStore::Reviewed => format!(
                "(()=>{{{clock}{WAIT}\
wait(()=>q('[data-testid=review-today]'),e=>{{document.title='smoke-reviewed '+e.textContent.trim().replace(/\\s+/g,' ')}})}})()",
                clock = review_clock()
            ),
        }
    }
}

/// The page clock of the review smoke: the host's offset (`ATLAS_SMOKE_CLOCK_MS`), so the
/// learner's local midnight the UI sends lies within a day of the host's now, and the
/// route Practice › Review.
fn review_clock() -> String {
    let off = store::clock_offset_ms();
    format!(
        "const __d=Date.now.bind(Date);Date.now=()=>__d()+{off};\
try{{sessionStorage.setItem('atlas.demo.route','practice/review')}}catch(e){{}}"
    )
}

/// Route and theme a smoke run opens with. Validated against fixed allowlists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmokePreset {
    pub route: &'static str,
    pub theme: &'static str,
}

const SMOKE_ROUTES: [&str; 7] = [
    "lesson", "plan", "practice", "lab", "library", "skills", "settings",
];
const SMOKE_THEMES: [&str; 3] = ["dark", "light", "auto"];

impl SmokePreset {
    /// Parses the preset; unknown values are rejected rather than passed to the page.
    pub fn parse(route: Option<&str>, theme: Option<&str>) -> Option<Self> {
        if route.is_none() && theme.is_none() {
            return None;
        }
        let route = SMOKE_ROUTES
            .iter()
            .copied()
            .find(|r| Some(*r) == route.or(Some("lesson")))?;
        let theme = SMOKE_THEMES
            .iter()
            .copied()
            .find(|t| Some(*t) == theme.or(Some("dark")))?;
        Some(Self { route, theme })
    }

    /// Script run before the page: seeds the demo storage keys the UI reads at startup
    /// (`ui/public/theme-init.js` and the router). Values come from the allowlists above.
    fn init_script(&self) -> String {
        format!(
            "try{{localStorage.setItem('atlas.demo.theme','{}');sessionStorage.setItem('atlas.demo.route','{}')}}catch(e){{}}",
            self.theme, self.route
        )
    }

    /// The lesson preset waits for the native command; other screens for their page title.
    fn ready(&self, served: bool, title: &str) -> bool {
        if self.route == "lesson" {
            served
        } else {
            title != "Crastum" && !title.is_empty()
        }
    }
}

impl HostState {
    fn from_env() -> Self {
        // Test-only hook: compiled into debug builds only, so release binaries ignore it.
        #[cfg(debug_assertions)]
        let smoke_exit_ms = std::env::var("ATLAS_SMOKE_EXIT_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok());
        #[cfg(not(debug_assertions))]
        let smoke_exit_ms = None;
        #[cfg(debug_assertions)]
        let smoke_preset = {
            let route = std::env::var("ATLAS_SMOKE_ROUTE").ok();
            let theme = std::env::var("ATLAS_SMOKE_THEME").ok();
            let preset = SmokePreset::parse(route.as_deref(), theme.as_deref());
            if preset.is_none() && (route.is_some() || theme.is_some()) {
                eprintln!("atlas-desktop: ignoring unknown smoke preset {route:?} {theme:?}");
            }
            preset
        };
        #[cfg(not(debug_assertions))]
        let smoke_preset = None;
        #[cfg(debug_assertions)]
        let smoke_store = SmokeStore::parse(std::env::var("ATLAS_SMOKE_STORE").ok().as_deref());
        #[cfg(not(debug_assertions))]
        let smoke_store = None;
        #[cfg(debug_assertions)]
        let smoke_tutor = std::env::var("ATLAS_SMOKE_TUTOR").ok().and_then(|v| {
            let p = tutor::parse_smoke_tutor(&v);
            if p.is_none() {
                eprintln!("atlas-desktop: ignoring ATLAS_SMOKE_TUTOR (kind openai_compatible or ollama, loopback endpoint, model)");
            }
            p
        });
        #[cfg(not(debug_assertions))]
        let smoke_tutor = None;
        Self {
            smoke_exit_ms,
            smoke_preset,
            smoke_store,
            smoke_tutor,
            ..Self::default()
        }
    }
}

/// Quits after `smoke_exit_ms` once (smoke runs only).
fn schedule_smoke_exit<R: tauri::Runtime>(app: &AppHandle<R>, state: &HostState) {
    if let Some(ms) = state.smoke_exit_ms
        && !state.exit_scheduled.swap(true, Ordering::SeqCst)
    {
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            eprintln!("atlas-desktop: smoke mode exit");
            handle.exit(0);
        });
    }
}

/// Store smoke, save phase: the first save of the smoke thread ends the run.
pub(crate) fn smoke_store_saved<R: tauri::Runtime>(app: &AppHandle<R>) {
    let state = app.state::<HostState>();
    if state.smoke_store == Some(SmokeStore::Save) {
        eprintln!("atlas-desktop: smoke store saved thread {SMOKE_THREAD}");
        schedule_smoke_exit(app, &state);
    }
}

/// Store smoke, answer phase (stage 02): the note saved after the answer ends the run.
pub(crate) fn smoke_store_noted<R: tauri::Runtime>(app: &AppHandle<R>) {
    let state = app.state::<HostState>();
    if state.smoke_store == Some(SmokeStore::Answer) {
        eprintln!("atlas-desktop: smoke store noted");
        schedule_smoke_exit(app, &state);
    }
}

/// Store smoke, verify phase: logs the scene stored before the restart and ends the run.
pub(crate) fn smoke_store_opened<R: tauri::Runtime>(
    app: &AppHandle<R>,
    detail: &atlas_store::ThreadDetail,
) {
    let state = app.state::<HostState>();
    if state.smoke_store == Some(SmokeStore::Verify) && detail.thread.id == SMOKE_THREAD {
        let scene = detail
            .state
            .as_ref()
            .map(|s| s.scene.to_string())
            .unwrap_or_else(|| "none".to_owned());
        eprintln!("atlas-desktop: smoke store reopened thread {SMOKE_THREAD} scene {scene}");
        schedule_smoke_exit(app, &state);
    }
}

/// The data directory (or `CRASTUM_DATA_DIR`).
fn data_dir(app: &AppHandle) -> Result<store::DataDir, atlas_store::StoreError> {
    store::resolve_data_dir(
        store::data_dir_override(|name| std::env::var_os(name)),
        app.path().data_dir().ok(),
    )
}

/// The opener for the data directory. A failure does not stop the app: the slot keeps the
/// typed reason, which every store command returns.
fn store_opener(dir: Result<store::DataDir, atlas_store::StoreError>) -> store::Opener {
    std::sync::Arc::new(move || {
        let opened = dir.clone().and_then(|d| {
            let database = d.dir.join(atlas_store::DB_FILE);
            let had_database = database.exists();
            let has_earlier = d
                .legacy
                .as_ref()
                .is_some_and(|l| l.join(atlas_store::DB_FILE).exists());
            let store = store::open_moved(&d, store::now())?;
            if !had_database && has_earlier {
                log::event("store_moved", &[]);
            }
            Ok(store)
        });
        match &opened {
            Ok(s) => {
                let m = s.migration();
                log::event(
                    "store_opened",
                    &[("schema", m.to.into()), ("migrated_from", m.from.into())],
                );
            }
            Err(e) => log::event("store_failed", &[("code", e.code().into())]),
        }
        opened
    })
}

/// A second start raises the first window. Its arguments and folder are never read.
fn raise_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Shows the page's title in the title bar and ends a smoke run that reports through it.
fn title_changed<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>, title: &str) {
    // A title can name the learner's topic: only for the smoke scripts, never in a release.
    #[cfg(debug_assertions)]
    eprintln!("atlas-desktop: window title {title:?}");
    if let Err(e) = window.set_title(title) {
        eprintln!("atlas-desktop: set_title failed: {e}");
    }
    let state = window.state::<HostState>();
    if state.smoke_store == Some(SmokeStore::Reopen) && title.starts_with("smoke-reopen ") {
        eprintln!("atlas-desktop: smoke store reopened in the UI: {title}");
        schedule_smoke_exit(window.app_handle(), &state);
    }
    if (state.smoke_store == Some(SmokeStore::Review) && title.starts_with("smoke-review done"))
        || (state.smoke_store == Some(SmokeStore::Reviewed) && title.starts_with("smoke-reviewed "))
    {
        eprintln!("atlas-desktop: smoke review finished in the UI: {title}");
        schedule_smoke_exit(window.app_handle(), &state);
    }
    if state.smoke_store == Some(SmokeStore::Perf) && title.starts_with("smoke-perf ") {
        eprintln!("atlas-desktop: smoke perf finished in the UI: {title}");
        schedule_smoke_exit(window.app_handle(), &state);
    }
    if state.smoke_store == Some(SmokeStore::Tutor) && title.starts_with("smoke-tutor done") {
        eprintln!("atlas-desktop: smoke tutor finished in the UI: {title}");
        schedule_smoke_exit(window.app_handle(), &state);
    }
    if state.smoke_store.is_some() {
        // The store smoke ends on its own command, not on the title.
        return;
    }
    let served = state.served.load(Ordering::SeqCst);
    let ready = match &state.smoke_preset {
        Some(preset) => preset.ready(served, title),
        None => served,
    };
    if let Some(ms) = state.smoke_exit_ms
        && ready
        && !state.exit_scheduled.swap(true, Ordering::SeqCst)
    {
        let handle = window.app_handle().clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            eprintln!("atlas-desktop: smoke mode exit");
            handle.exit(0);
        });
    }
}

/// Opens the window, then the store: a migration or a locked database never delays the first
/// frame, and commands issued meanwhile wait for it. `scripts` run before the page.
fn open_app(
    app: &mut tauri::App,
    scripts: [Option<String>; 2],
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = data_dir(app.handle());
    if let Ok(d) = &dir {
        log::init(&d.dir);
    }
    log::event(
        "app_start",
        &[
            ("version", env!("CARGO_PKG_VERSION").into()),
            ("os", std::env::consts::OS.into()),
            ("arch", std::env::consts::ARCH.into()),
        ],
    );
    let copied = dir.as_ref().ok().map(|d| d.dir.clone());
    let store = AppStore::opening(store_opener(dir));
    app.manage(store.clone());
    let sync = sync::SyncState::new(
        store.clone(),
        tutor::keyring::KeyringBackend::Native,
        sync::Pace::default(),
    );
    app.manage(sync.clone());
    let mut builder = WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::default());
    for script in scripts.into_iter().flatten() {
        builder = builder.initialization_script(script);
    }
    // Linux and Windows: the page draws the title bar, so there is one bar and not two (D-126).
    // macOS keeps its own.
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder
            .decorations(false)
            .initialization_script("window.__CRASTUM_OWN_FRAME__=true");
    }
    #[cfg(target_os = "linux")]
    if engine::page_drives_frames() {
        builder = builder.initialization_script("window.__CRASTUM_DRIVE_FRAMES__=true");
    }
    builder
        .title("Crastum")
        .inner_size(1200.0, 760.0)
        .min_inner_size(360.0, 480.0)
        // Mirror document.title into the native title bar and the list of windows.
        .on_document_title_changed(|window, title| title_changed(&window, &title))
        .build()?;
    #[cfg(target_os = "linux")]
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        window.with_webview(|view| engine::full_pace(&view.inner()))?;
    }
    std::thread::spawn(move || {
        store.open_now();
        sync.start();
        if let Some(dir) = copied {
            copies::run(&store, &dir);
        }
    });
    Ok(())
}

/// The page scripts of a smoke run; an everyday start has none.
fn smoke_scripts(state: &HostState) -> [Option<String>; 2] {
    let preset = state.smoke_preset.as_ref().map(|p| {
        eprintln!(
            "atlas-desktop: smoke preset route={} theme={}",
            p.route, p.theme
        );
        p.init_script()
    });
    let store = state.smoke_store.map(|m| {
        eprintln!("atlas-desktop: smoke store {m:?}");
        m.init_script()
    });
    [preset, store]
}

/// The tutor as this start needs it: a smoke run brings its own provider.
fn tutor_state(state: &HostState) -> tutor::TutorState {
    let mut tutor = tutor::TutorState::new(tutor::keyring::KeyringBackend::Native);
    if let Some(p) = state.smoke_tutor.clone() {
        eprintln!(
            "atlas-desktop: smoke tutor provider {} kind {:?}",
            p.id, p.kind
        );
        tutor = tutor.with_smoke(p);
    }
    // A smoke run says itself what is connected.
    if state.smoke_tutor.is_none() && state.smoke_exit_ms.is_none() {
        tutor = tutor.with_auto_connect();
    }
    tutor
}

/// Starts the application. Blocks until the last window closes or the app exits.
pub fn run() {
    log::install_panic_hook();
    // An app started from an icon has a short PATH; the login shell is asked meanwhile.
    atlas_tutor::adapters::start_path_discovery();
    std::thread::spawn(atlas_tutor::adapters::sweep_stale_runs);
    let state = HostState::from_env();
    let scripts = smoke_scripts(&state);
    let tutor_state = tutor_state(&state);
    let mut builder = tauri::Builder::default();
    // First plugin, so a second start ends before anything else happens. A data folder of
    // its own (smoke runs, separate profiles) may run beside the everyday app.
    if store::data_dir_override(|name| std::env::var_os(name)).is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            raise_main_window(app)
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .manage(tutor_state)
        .manage(updates::UpdateState::default())
        .invoke_handler(tauri::generate_handler![
            commands::sine_height,
            commands::pack_list,
            commands::store_status,
            commands::thread_list,
            commands::thread_create,
            commands::thread_open,
            commands::thread_rename,
            commands::thread_archive,
            commands::thread_delete,
            commands::thread_pin,
            commands::thread_set_mode,
            commands::thread_state_save,
            commands::message_append,
            commands::message_search,
            commands::note_list,
            commands::note_save,
            commands::note_delete,
            commands::preferences_get,
            commands::preferences_update,
            commands::ui_state_load,
            commands::ui_state_put,
            tutor::converse::converse_ask,
            tutor::chat::chat_send,
            tutor::chat::chat_cancel,
            tutor::redraw::chat_redraw,
            tutor::ready::chat_ready,
            tutor::ready::tutor_claude_ready_set,
            tutor::practice::practice_from_thread,
            tutor::practice::practice_grade_rubric,
            tutor::practice::practice_begin,
            tutor::program::tutor_program_pick,
            tutor::address::tutor_address_confirm,
            links::open_link,
            commands::session_begin,
            commands::session_open,
            commands::draft_save,
            commands::hint_request,
            commands::solution_offer,
            commands::solution_decline,
            commands::solution_confirm,
            commands::attempt_submit,
            commands::run_start,
            commands::run_status,
            commands::runs_open,
            commands::run_pending_save,
            commands::run_answer,
            commands::run_finish,
            commands::plan_get,
            commands::plan_propose,
            commands::plan_propose_placement,
            commands::plan_apply,
            commands::plan_undo,
            commands::backup_export,
            commands::thread_export_markdown,
            commands::backup_preview,
            commands::backup_restore,
            commands::backup_discard,
            commands_places::folder_list,
            commands_places::folder_save,
            commands_places::folder_delete,
            commands_places::thread_place,
            commands_places::skill_list,
            commands_places::task_withdraw,
            commands_places::task_restore,
            commands_places::withdrawn_list,
            commands_places::thread_aside_get,
            commands_places::thread_aside_put,
            commands_places::goal_list,
            commands_places::goal_save,
            commands_places::goal_step,
            commands_places::goal_delete,
            tutor::places::goal_draft,
            tutor::places::goal_draft_cancel,
            tutor::places::topic_label,
            commands_learning::review_queue,
            commands_learning::review_answer,
            commands_learning::attempt_submit_with_evidence,
            commands_learning::run_answer_with_evidence,
            commands_learning::calibration,
            commands_learning::knowledge_map,
            commands_learning::plan_graph,
            commands_learning::mixed_check_start,
            commands_learning::lab_pack,
            commands_learning::lab_reading,
            commands::tutor_config_get,
            tutor::model::tutor_model_set,
            commands::tutor_provider_save,
            commands::tutor_provider_remove,
            commands::tutor_key_set,
            commands::tutor_key_clear,
            commands::tutor_keyring_set,
            commands::tutor_slots_set,
            commands::tutor_active_set,
            commands::tutor_detect_local,
            tutor::auto::tutor_connect_found,
            tutor::auto::tutor_subscriptions,
            commands::tutor_test,
            commands::tutor_skills_get,
            commands::tutor_instruction_set,
            commands::tutor_ask,
            commands::tutor_cancel,
            commands::tutor_meter_get,
            commands::draft_ask,
            commands::generated_save,
            commands::generated_discard,
            commands::generated_list,
            commands::generated_clear,
            commands::pdf_import,
            diagnostics::diagnostics_export,
            updates::update_check,
            sync::commands::sync_config_get,
            sync::commands::sync_config_save,
            sync::commands::sync_test,
            sync::commands::sync_now,
            sync::commands::sync_status,
            sync::commands::sync_disconnect,
            sync::commands::sync_watch,
        ])
        .setup(move |app| open_app(app, scripts))
        .build(tauri::generate_context!())
        .expect("error while starting the Crastum desktop host")
        .run(on_event);
}

/// What the host does by itself when the window gets the focus or the app ends.
fn on_event(app: &tauri::AppHandle, event: tauri::RunEvent) {
    match event {
        // The process ends right after this: running programs end and clean up first.
        tauri::RunEvent::Exit => app.state::<tutor::TutorState>().stop_all(EXIT_WAIT),
        tauri::RunEvent::WindowEvent {
            event: tauri::WindowEvent::Focused(true),
            ..
        } => {
            if let Some(sync) = app.try_state::<sync::SyncState>() {
                sync.focused();
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{SmokePreset, SmokeStore};

    #[test]
    fn store_smoke_accepts_only_known_modes() {
        assert_eq!(SmokeStore::parse(Some("save")), Some(SmokeStore::Save));
        assert_eq!(SmokeStore::parse(Some("verify")), Some(SmokeStore::Verify));
        assert_eq!(SmokeStore::parse(Some("answer")), Some(SmokeStore::Answer));
        assert_eq!(SmokeStore::parse(Some("reopen")), Some(SmokeStore::Reopen));
        assert_eq!(SmokeStore::parse(Some("drop table")), None);
        // The stage 02 scripts only move focus or read the page: no command of their own.
        assert!(!SmokeStore::Answer.init_script().contains("invoke"));
        assert!(!SmokeStore::Reopen.init_script().contains("invoke"));
        assert_eq!(SmokeStore::parse(None), None);
        // The scripts call only granted store commands, never a plugin or a path.
        let save = SmokeStore::Save.init_script();
        assert!(save.contains("'thread_state_save'") && save.contains("'thread_create'"));
        assert!(!save.contains("plugin:"));
        assert!(SmokeStore::Verify.init_script().contains("'thread_open'"));
    }

    #[test]
    fn perf_smoke_times_the_slider_and_reports_only_in_the_title() {
        assert_eq!(SmokeStore::parse(Some("perf")), Some(SmokeStore::Perf));
        let s = SmokeStore::Perf.init_script();
        for t in [
            "scene-slider",
            "requestAnimationFrame",
            "MessageChannel",
            "smoke-perf n=",
            "paint_p95=",
        ] {
            assert!(s.contains(t), "{t}");
        }
        // No host command is called and nothing is clicked: only the slider's own events.
        assert!(!s.contains("invoke") && !s.contains("click()"));
        let (open, close) = (s.matches('{').count(), s.matches('}').count());
        assert_eq!(open, close, "unbalanced braces in the perf script");
        assert_eq!(s.matches('(').count(), s.matches(')').count());
    }

    #[test]
    fn review_smoke_moves_focus_only_and_the_clock_is_bounded() {
        assert_eq!(SmokeStore::parse(Some("review")), Some(SmokeStore::Review));
        assert_eq!(
            SmokeStore::parse(Some("reviewed")),
            Some(SmokeStore::Reviewed)
        );
        for m in [SmokeStore::Review, SmokeStore::Reviewed] {
            let s = m.init_script();
            assert!(!s.contains("invoke") && !s.contains("click()"), "{m:?}");
            assert!(s.contains("practice/review"));
        }
        let s = SmokeStore::Review.init_script();
        for t in [
            "evidence-confidence",
            "scene-slider",
            "review-check",
            "smoke-review done correct=",
        ] {
            assert!(s.contains(t), "{t}");
        }
        use crate::store::parse_clock_offset as p;
        assert_eq!(p(Some("259200000")), 259_200_000);
        assert_eq!(p(Some("-1")), 0);
        assert_eq!(p(Some("99999999999")), 0);
        assert_eq!(p(Some("soon")), 0);
        assert_eq!(p(None), 0);
    }

    #[test]
    fn tutor_smoke_moves_focus_only_and_accepts_loopback_models_only() {
        assert_eq!(SmokeStore::parse(Some("tutor")), Some(SmokeStore::Tutor));
        let script = SmokeStore::Tutor.init_script();
        assert!(!script.contains("invoke") && !script.contains("click()"));
        for t in ["tutor-ask-hint", "smoke-tutor done code="] {
            assert!(script.contains(t), "{t}");
        }
        assert!(
            !script.contains("consent"),
            "nothing is asked before sending"
        );
        let p = crate::tutor::parse_smoke_tutor("ollama|http://127.0.0.1:11434|qwen2.5:7b")
            .expect("loopback ollama");
        assert_eq!(p.id, crate::tutor::SMOKE_PROVIDER);
        assert!(
            crate::tutor::parse_smoke_tutor("openai_compatible|http://localhost:9/v1|m").is_some()
        );
        for bad in [
            "anthropic|https://api.anthropic.com|m",
            "openai_compatible|https://api.openai.com/v1|m",
            "claude_cli|/usr/bin/claude|m",
            "ollama|http://127.0.0.1:11434",
            "ollama|http://10.0.0.2:11434|m",
        ] {
            assert!(crate::tutor::parse_smoke_tutor(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn smoke_preset_accepts_only_allowlisted_values() {
        assert_eq!(SmokePreset::parse(None, None), None);
        assert_eq!(
            SmokePreset::parse(Some("plan"), Some("light")),
            Some(SmokePreset {
                route: "plan",
                theme: "light"
            })
        );
        assert_eq!(
            SmokePreset::parse(None, Some("light")),
            Some(SmokePreset {
                route: "lesson",
                theme: "light"
            })
        );
        assert_eq!(SmokePreset::parse(Some("plan');alert(1)//"), None), None);
        assert_eq!(SmokePreset::parse(Some("plan"), Some("sepia")), None);
    }

    #[test]
    fn lesson_preset_waits_for_the_native_command() {
        let lesson = SmokePreset::parse(Some("lesson"), Some("dark")).unwrap();
        assert!(!lesson.ready(false, "Lesson · Crastum"));
        assert!(lesson.ready(true, "Crastum · sin 55° = 0.8192 (native)"));
        let plan = SmokePreset::parse(Some("plan"), Some("dark")).unwrap();
        assert!(!plan.ready(false, "Crastum"));
        assert!(plan.ready(false, "My plan · Crastum"));
    }
}
