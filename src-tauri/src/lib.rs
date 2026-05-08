mod capture;
mod ipc;
mod llm;
mod storage;
mod tray;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::audio::AudioRecorder;
use capture::CaptureManager;
use ipc::commands;
use llm::LlmRouter;
use storage::MemoryStore;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    load_env_files();

    let llm_router = Arc::new(LlmRouter::from_env());
    let memory_store = Arc::new(MemoryStore::from_env());
    let capture_manager = Arc::new(CaptureManager::new());
    let audio_recorder = Arc::new(AudioRecorder::new());

    log_startup_status(&llm_router, &memory_store);

    tauri::Builder::default()
        .manage(llm_router)
        .manage(memory_store)
        .manage(capture_manager)
        .manage(audio_recorder)
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::app_status,
            commands::llm_configured_providers,
            commands::memory_configured,
            commands::chat_complete,
            commands::index_memory,
            commands::search_memory,
            commands::capture_start,
            commands::capture_stop,
            commands::capture_set_paused,
            commands::audio_probe,
            commands::recording_start,
            commands::recording_stop,
        ])
        .setup(|app| {
            tray::create_tray(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Load `.env.local` then `.env`, searching:
///   1. the current working directory
///   2. every parent of the running binary (up to 6 levels)
///
/// Logs every file it actually loads so you can see in the dev terminal
/// whether your keys made it in. dotenvy doesn't overwrite already-set
/// vars, so the first file found wins.
fn load_env_files() {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut next = exe.parent().map(Path::to_path_buf);
        for _ in 0..6 {
            match next {
                Some(dir) => {
                    if !candidates.iter().any(|c| c == &dir) {
                        candidates.push(dir.clone());
                    }
                    next = dir.parent().map(Path::to_path_buf);
                }
                None => break,
            }
        }
    }

    let mut loaded: Vec<PathBuf> = Vec::new();
    for dir in &candidates {
        for filename in [".env.local", ".env"] {
            let path = dir.join(filename);
            if path.is_file() && dotenvy::from_path(&path).is_ok() {
                loaded.push(path);
            }
        }
    }

    if loaded.is_empty() {
        eprintln!("[littlebird] no .env or .env.local found. Searched:");
        for dir in &candidates {
            eprintln!("[littlebird]   {}", dir.display());
        }
    } else {
        for path in &loaded {
            eprintln!("[littlebird] loaded env from {}", path.display());
        }
    }
}

fn log_startup_status(router: &Arc<LlmRouter>, memory: &Arc<MemoryStore>) {
    let providers = router.configured_ids();
    if providers.is_empty() {
        eprintln!("[littlebird] no LLM provider keys detected");
    } else {
        eprintln!("[littlebird] LLM fallback chain: {}", providers.join(" → "));
    }
    eprintln!(
        "[littlebird] memory store: {}",
        if memory.is_configured() {
            "configured"
        } else {
            "not configured (need GEMINI_API_KEY + SUPABASE_URL + SUPABASE_SERVICE_KEY)"
        }
    );
    let supabase_url_set = std::env::var("SUPABASE_URL").map(|s| !s.is_empty()).unwrap_or(false);
    let service_key_set = std::env::var("SUPABASE_SERVICE_KEY").map(|s| !s.is_empty()).unwrap_or(false);
    eprintln!(
        "[littlebird] supabase: url={} service_key={}",
        if supabase_url_set { "set" } else { "MISSING" },
        if service_key_set { "set" } else { "MISSING" }
    );
}
