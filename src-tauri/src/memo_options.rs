use crate::entrance::Destination;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Mutex,
};
use tauri::{Manager, WebviewWindow};

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Options {
    restore_layout: bool,
    include_memos: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    options: Options,
    frames: BTreeMap<String, Destination>,
    #[serde(skip)]
    manual: BTreeSet<String>,
}

pub(crate) struct Preferences {
    path: PathBuf,
    saved: Mutex<Saved>,
}

impl Preferences {
    pub(crate) fn load(store: &crate::storage::Store) -> Self {
        let path = store.0.join(".memo-options.json");
        let saved = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            saved: Mutex::new(saved),
        }
    }
}

#[tauri::command]
pub(crate) fn memo_options(
    window: WebviewWindow,
    options: Option<Options>,
) -> Result<Options, String> {
    if window.label() != crate::manager::LABEL {
        return Err("메모 관리 창에서만 사용할 수 있습니다".into());
    }
    let prefs = window.state::<Preferences>();
    let mut saved = prefs.saved.lock().map_err(|e| e.to_string())?;
    if let Some(next) = options {
        let previous = saved.options;
        saved.options = next;
        let removed = (!next.restore_layout).then(|| std::mem::take(&mut saved.frames));
        if let Err(error) = crate::storage::replace_json(&prefs.path, &*saved) {
            saved.options = previous;
            if let Some(frames) = removed {
                saved.frames = frames;
            }
            return Err(error);
        }
    }
    Ok(saved.options)
}

pub(crate) fn include_memos(app: &tauri::AppHandle) -> bool {
    app.state::<Preferences>()
        .saved
        .lock()
        .unwrap()
        .options
        .include_memos
}

pub(crate) fn manual(w: &WebviewWindow) {
    if let Some(prefs) = w.try_state::<Preferences>() {
        prefs.saved.lock().unwrap().manual.insert(w.label().into());
    }
}

// Capture the final frame at hide, after native dragging/resizing has ended.
pub(crate) fn remember(w: &WebviewWindow) -> Result<(), String> {
    let prefs = w.state::<Preferences>();
    {
        let saved = prefs.saved.lock().unwrap();
        if !saved.options.restore_layout || !saved.manual.contains(w.label()) {
            return Ok(());
        }
    }
    if !w.is_visible().unwrap_or(false)
        || crate::stash::owns(w)
        || crate::layout::overview::protects(w)
        || crate::sizing::work_area_active(w)
    {
        return Ok(());
    }
    let scale = w.scale_factor().map_err(|e| e.to_string())?;
    let frame = Destination {
        position: w.outer_position().map_err(|e| e.to_string())?,
        size: match crate::sizing::expanded_size(w) {
            Some(size) => size.to_physical(scale),
            None => w.outer_size().map_err(|e| e.to_string())?,
        },
        scale,
    };
    let mut saved = prefs.saved.lock().unwrap();
    if saved.options.restore_layout {
        saved.frames.insert(w.label().into(), frame);
        crate::storage::replace_json(&prefs.path, &*saved)?;
    }
    Ok(())
}

pub(crate) fn restore(w: &WebviewWindow) -> Result<bool, String> {
    let prefs = w.state::<Preferences>();
    let Some(mut frame) = ({
        let saved = prefs.saved.lock().unwrap();
        saved
            .frames
            .get(w.label())
            .copied()
            .filter(|_| saved.options.restore_layout)
    }) else {
        return Ok(false);
    };
    let screens = w.available_monitors().map_err(|e| e.to_string())?;
    let Some(screen) = screens.iter().find(|m| {
        let pos = m.position();
        let size = m.size();
        let dx = i64::from(frame.position.x) - i64::from(pos.x);
        let dy = i64::from(frame.position.y) - i64::from(pos.y);
        dx >= 0
            && dx < i64::from(size.width)
            && dy >= 0
            && dy < i64::from(size.height)
            && m.scale_factor() == frame.scale
    }) else {
        return Ok(false);
    };
    let work = screen.work_area();
    if frame.size.width > work.size.width
        || frame.size.height > work.size.height
        || frame.size.width == 0
        || frame.size.height == 0
    {
        return Ok(false);
    }
    frame.position.x = frame.position.x.clamp(
        work.position.x,
        work.position.x + (work.size.width - frame.size.width) as i32,
    );
    frame.position.y = frame.position.y.clamp(
        work.position.y,
        work.position.y + (work.size.height - frame.size.height) as i32,
    );
    crate::entrance::place(w, frame)?;
    crate::layout::mark(w, true);
    manual(w);
    Ok(true)
}
