use crate::memo_host::MemoHost;
use std::{collections::BTreeMap, sync::Mutex};
use tauri::{Emitter, LogicalSize, Manager, State, WebviewWindow};

pub const TOOLBAR_ROW_HEIGHT: f64 = include!(concat!(env!("OUT_DIR"), "/toolbar_height.rs"));

pub(crate) const WEB_MINIMUM: LogicalSize<f64> = LogicalSize::new(240.0, 160.0);
// Region capture and terminal creation permit even a two-pixel selection.
pub(crate) const REGION_MINIMUM: LogicalSize<f64> = LogicalSize::new(2.0, 2.0);
const FOLDED_HEIGHT: f64 = 24.0;

// Logical pixels, shared by natural-content measurement and editor entry.
pub const AUTO_HEIGHT_MAX: f64 = 420.0;

// Preserve the current top unless growing would cross the work area's bottom.
// A display shorter than the target caps growth without shrinking a larger note.
fn editor_frame(y: i32, height: u32, scale: f64, top: i32, work_height: u32) -> (i32, u32) {
    let target = ((AUTO_HEIGHT_MAX / 2.0 * scale).round() as u32).min(work_height);
    if height >= target {
        return (y, height);
    }
    let bottom = i64::from(top) + i64::from(work_height);
    let y = i64::from(y).clamp(i64::from(top), bottom - i64::from(target));
    (y as i32, target)
}

#[tauri::command]
pub fn enter_note_editor(window: WebviewWindow, revision: u64) -> Result<(), String> {
    let id = MemoHost::note_id(window.label()).ok_or("텍스트 메모에서만 편집할 수 있습니다")?;
    let notes = window.state::<crate::AppNotes>();
    let editable = notes
        .lock()
        .map_err(|e| e.to_string())?
        .get(id)
        .is_some_and(|note| note.revision == revision && note.capture.is_none());
    if !editable || folded(&window) || !window.is_visible().map_err(|e| e.to_string())? {
        return Ok(());
    }
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let position = window.outer_position().map_err(|e| e.to_string())?;
    let size = window.outer_size().map_err(|e| e.to_string())?;
    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("화면을 찾지 못했습니다")?;
    let work = monitor.work_area();
    let (y, height) = editor_frame(
        position.y,
        size.height,
        scale,
        work.position.y,
        work.size.height,
    );
    if height == size.height {
        return Ok(());
    }
    // Editing owns a growing frame; queued entrance animation must not overwrite it.
    crate::entrance::cancel(&window)?;
    crate::entrance::place(
        &window,
        crate::entrance::Destination {
            position: tauri::PhysicalPosition::new(position.x, y),
            scale,
            size: tauri::PhysicalSize::new(size.width, height),
        },
    )
}

#[derive(Default)]
struct SizeState {
    content_height: Option<f64>,
    pending: Option<crate::entrance::Presentation>,
    image_size: Option<LogicalSize<f64>>,
    image_toolbar_below: bool,
    expanded: Option<LogicalSize<f64>>,
    contact: crate::warp::Contact,
    work_area_restore: Option<WorkAreaRestore>,
}
#[derive(Default)]
pub struct Sizes(Mutex<BTreeMap<String, SizeState>>);

impl SizeState {
    fn minimum(&self, window: &WebviewWindow, folded: bool) -> Result<LogicalSize<f64>, String> {
        let host = MemoHost::from_label(window.label()).ok_or("메모 창을 찾을 수 없습니다")?;
        let config = crate::memo_window_config(window.app_handle());
        let text_width = config.min_width.unwrap_or_default();
        if folded {
            let width = if self.image_size.is_some() {
                REGION_MINIMUM.width
            } else {
                text_width
            };
            return Ok(LogicalSize::new(width, FOLDED_HEIGHT));
        }
        Ok(match host {
            MemoHost::Web(_) => WEB_MINIMUM,
            MemoHost::Terminal(_) => REGION_MINIMUM,
            MemoHost::Note(_) if self.image_size.is_some() => REGION_MINIMUM,
            MemoHost::Note(_) => {
                LogicalSize::new(text_width, config.min_height.unwrap_or_default())
            }
        })
    }
}

pub(crate) fn minimum(window: &WebviewWindow) -> Result<LogicalSize<f64>, String> {
    let sizes = window.state::<Sizes>();
    let states = sizes.0.lock().map_err(|e| e.to_string())?;
    let default = SizeState::default();
    let state = states.get(window.label()).unwrap_or(&default);
    state.minimum(window, state.expanded.is_some())
}

pub fn set_image_toolbar_below(window: &WebviewWindow, below: bool) -> Result<(), String> {
    window
        .state::<Sizes>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .entry(window.label().into())
        .or_default()
        .image_toolbar_below = below;
    Ok(())
}
pub fn image_toolbar_below(window: &WebviewWindow) -> bool {
    window
        .state::<Sizes>()
        .0
        .lock()
        .ok()
        .and_then(|states| states.get(window.label()).map(|s| s.image_toolbar_below))
        .unwrap_or(false)
}

// Per-window zoom is checkpointed separately from temporary display recovery.
// Store destination scale with the frame, rather than converting on another monitor.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct WorkAreaRestore {
    frame: crate::entrance::Destination,
    expanded: Option<LogicalSize<f64>>,
    excluded: bool,
    recovery: crate::monitor_layout::RecoveryPoint,
}
impl WorkAreaRestore {
    pub(crate) fn valid(&self) -> bool {
        let f = self.frame;
        f.scale.is_finite()
            && (0.25..=8.).contains(&f.scale)
            && (1..=100_000).contains(&f.size.width)
            && (1..=100_000).contains(&f.size.height)
            && self.expanded.is_none_or(|s| {
                s.width.is_finite()
                    && s.height.is_finite()
                    && s.width > 0.
                    && s.height > 0.
                    && s.width <= 100_000.
                    && s.height <= 100_000.
            })
            && self.recovery.validate()
    }
}
pub(crate) fn work_area_snapshot(w: &WebviewWindow) -> Option<WorkAreaRestore> {
    w.state::<Sizes>()
        .0
        .lock()
        .ok()?
        .get(w.label())?
        .work_area_restore
        .clone()
}
pub(crate) fn restore_work_area(
    w: &WebviewWindow,
    value: Option<WorkAreaRestore>,
) -> Result<(), String> {
    w.state::<Sizes>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .entry(w.label().into())
        .or_default()
        .work_area_restore = value;
    if work_area_active(w) {
        set_image_ratio(w, None)?;
    }
    Ok(())
}

pub fn work_area_active(window: &WebviewWindow) -> bool {
    window
        .state::<Sizes>()
        .0
        .lock()
        .ok()
        .and_then(|states| {
            states
                .get(window.label())
                .map(|s| s.work_area_restore.is_some())
        })
        .unwrap_or(false)
}

fn chrome_window(view: &tauri::Webview) -> Result<WebviewWindow, String> {
    let label = view.label();
    if label != "main"
        && !["note-", "terminal-", "webview-"]
            .iter()
            .any(|prefix| label.starts_with(prefix))
    {
        return Err("메모 툴바에서만 실행할 수 있습니다".into());
    }
    crate::web::managed_window(view.app_handle(), view.window().label())
        .ok_or("메모 창을 찾을 수 없습니다".into())
}

#[tauri::command]
pub fn chrome_drag(view: tauri::Webview) -> Result<(), String> {
    crate::entrance::drag_note(chrome_window(&view)?)
}

#[tauri::command]
pub fn chrome_work_area(view: tauri::Webview) -> Result<bool, String> {
    let window = chrome_window(&view)?;
    if crate::stash::owns(&window) || !window.is_visible().map_err(|e| e.to_string())? {
        return Ok(folded(&window));
    }
    crate::entrance::cancel(&window)?;
    let sizes = window.state::<Sizes>();
    // Copy state and release the lock before native geometry calls can reenter events.
    let (restore, expanded, image) = {
        let mut states = sizes.0.lock().map_err(|e| e.to_string())?;
        let state = states.entry(window.label().into()).or_default();
        (
            state.work_area_restore.clone(),
            state.expanded,
            state.image_size,
        )
    };
    let current = crate::entrance::Destination {
        position: window.outer_position().map_err(|e| e.to_string())?,
        size: window.outer_size().map_err(|e| e.to_string())?,
        scale: window.scale_factor().map_err(|e| e.to_string())?,
    };
    let prior_excluded = crate::layout::excluded(&window);
    let saved = if let Some(saved) = restore.clone() {
        saved
    } else {
        WorkAreaRestore {
            frame: current,
            expanded,
            excluded: prior_excluded,
            recovery: crate::monitor_layout::begin_override(&window)?,
        }
    };
    let destination = if restore.is_some() {
        saved.frame
    } else {
        let monitor = window
            .current_monitor()
            .map_err(|e| e.to_string())?
            .ok_or("화면을 찾을 수 없습니다")?;
        crate::entrance::Destination {
            position: monitor.work_area().position,
            size: monitor.work_area().size,
            scale: monitor.scale_factor(),
        }
    };
    let result = (|| {
        set_image_ratio(&window, None)?;
        crate::layout::mark(&window, true);
        crate::entrance::place(&window, destination)?;
        if restore.is_some() {
            crate::monitor_layout::restore_override(&window, saved.recovery.clone())?;
        }
        if restore.is_some() && saved.expanded.is_none() {
            set_image_ratio(&window, image)?;
        }
        Ok::<(), String>(())
    })();
    if let Err(error) = result {
        let _ = crate::monitor_layout::restore_override(&window, saved.recovery.clone());
        crate::layout::mark(&window, prior_excluded);
        let _ = crate::entrance::place(&window, current);
        let _ = set_image_ratio(&window, if expanded.is_none() { image } else { None });
        sizes
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .entry(window.label().into())
            .or_default()
            .work_area_restore = restore;
        return Err(error);
    }
    let collapsed = restore.is_some() && saved.expanded.is_some();
    {
        let mut states = sizes.0.lock().map_err(|e| e.to_string())?;
        let state = states.entry(window.label().into()).or_default();
        state.expanded = if collapsed { saved.expanded } else { None };
        state.work_area_restore = if restore.is_some() {
            None
        } else {
            Some(saved.clone())
        };
        if let Ok((cursor, _)) = contact_geometry(&window) {
            state.contact.block(cursor);
        }
    }
    if restore.is_some() {
        crate::layout::mark(&window, saved.excluded);
    }
    if let Some(id) = window.label().strip_prefix("webview-") {
        if let Some(content) = view.app_handle().get_webview(&format!("webpage-{id}")) {
            if collapsed {
                content.hide()
            } else {
                content.show()
            }
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(collapsed)
}

// The native constraint applies during live dragging, without resize-event corrections.
pub fn constrain_image(window: &WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    let size = LogicalSize::new(width, height);
    set_image_ratio(window, Some(size))?;
    window
        .state::<Sizes>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .entry(window.label().into())
        .or_default()
        .image_size = Some(size);
    Ok(())
}

fn set_image_ratio(window: &WebviewWindow, size: Option<LogicalSize<f64>>) -> Result<(), String> {
    // Stored sizes describe the initial window, including the fixed toolbar.
    let image = size.map(|s| LogicalSize::new(s.width, s.height - TOOLBAR_ROW_HEIGHT));
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn jajan_set_capture_resize(
                window: *mut std::ffi::c_void,
                ratio: f64,
                toolbar: f64,
            ) -> bool;
        }
        let ptr = window.ns_window().map_err(|e| e.to_string())?;
        let ratio = image.map_or(0.0, |s| s.width / s.height);
        // SAFETY: creation and synchronous fold commands execute on the main thread.
        if !unsafe { jajan_set_capture_resize(ptr, ratio, TOOLBAR_ROW_HEIGHT) } {
            return Err("캡처 창 크기 조절을 설정할 수 없습니다".into());
        }
    }
    #[cfg(windows)]
    crate::windows_window::set_image_ratio(window, image)?;
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = (window, image);
    Ok(())
}

pub fn prepare(
    window: &WebviewWindow,
    presentation: crate::entrance::Presentation,
) -> Result<(), String> {
    if crate::stash::active(window.app_handle()) {
        crate::stash::release(window)?;
        return crate::show_without_focus(window);
    }
    let visible = window.is_visible().map_err(|e| e.to_string())?;
    crate::layout::register(window, visible || pending(window));
    if !visible && !folded(window) && crate::memo_options::restore(window)? {
        cancel(window);
        return crate::show_without_focus(window);
    }
    if visible || image_size(window).is_some() || folded(window) {
        return crate::entrance::show(window, None, presentation);
    }
    window
        .state::<Sizes>()
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .entry(window.label().into())
        .or_default()
        .pending = Some(presentation);
    window.emit("layout-measure", ()).map_err(|e| e.to_string())
}
pub fn pending(window: &WebviewWindow) -> bool {
    window
        .state::<Sizes>()
        .0
        .lock()
        .ok()
        .and_then(|s| s.get(window.label()).map(|s| s.pending.is_some()))
        .unwrap_or(false)
}
pub(crate) fn forget(w: &WebviewWindow) {
    w.state::<Sizes>().0.lock().unwrap().remove(w.label());
}
pub fn cancel(window: &WebviewWindow) {
    if let Ok(mut states) = window.state::<Sizes>().0.lock() {
        if let Some(s) = states.get_mut(window.label()) {
            s.pending = None;
        }
    }
}
pub fn content_height(window: &WebviewWindow) -> f64 {
    window
        .state::<Sizes>()
        .0
        .lock()
        .ok()
        .and_then(|s| s.get(window.label()).and_then(|s| s.content_height))
        .unwrap_or(48.0)
}
pub fn image_size(window: &WebviewWindow) -> Option<LogicalSize<f64>> {
    window
        .state::<Sizes>()
        .0
        .lock()
        .ok()?
        .get(window.label())?
        .image_size
}

// macOS may handle the native resize border before the WebView's grip handler.
// Record only live user resizing, never programmatic fit/fold/placement changes.
#[cfg(target_os = "macos")]
pub fn native_resize(window: &WebviewWindow) -> Result<(), String> {
    let ptr = window.ns_window().map_err(|e| e.to_string())?;
    // SAFETY: the window event callback runs on the main thread and Tauri owns it.
    let live = unsafe { (&*(ptr as *const objc2_app_kit::NSWindow)).inLiveResize() };
    if live {
        manual_resize(window.clone(), window.state::<Sizes>())?;
    }
    Ok(())
}

#[tauri::command]
pub fn manual_resize(window: WebviewWindow, sizes: State<Sizes>) -> Result<(), String> {
    crate::relation_prototype::changed(window.app_handle(), window.label());
    crate::monitor_layout::manual(&window);
    crate::entrance::cancel(&window)?;
    let mut states = sizes.0.lock().map_err(|e| e.to_string())?;
    let state = states.entry(window.label().into()).or_default();
    if state.expanded.is_some() {
        return Err("접힌 메모는 펼친 뒤 크기를 조절하세요".into());
    }
    crate::memo_options::manual(&window);
    crate::layout::mark(&window, true);
    Ok(())
}

#[cfg(windows)]
pub fn native_resize(window: &WebviewWindow) -> Result<(), String> {
    let sizes = window.state::<Sizes>();
    // A programmatic frame update may reenter Resized while fold/fit owns Sizes.
    // Keep WM_SIZING latched until a later native event, measurement, or frame.
    let Ok(states) = sizes.0.try_lock() else {
        return Ok(());
    };
    if !crate::windows_window::take_native_resize(window)? {
        return Ok(());
    }
    let folded = states
        .get(window.label())
        .is_some_and(|s| s.expanded.is_some());
    drop(states);
    crate::entrance::cancel(window)?;
    if folded {
        return Err("접힌 메모는 펼친 뒤 크기를 조절하세요".into());
    }
    crate::memo_options::manual(window);
    crate::layout::mark(window, true);
    Ok(())
}

#[tauri::command]
pub fn fit_note(
    window: WebviewWindow,
    width: f64,
    height: f64,
    revision: u64,
    resize_for_font: Option<bool>,
    local_flow: Option<u64>,
) -> Result<bool, String> {
    let _scope = crate::local_trace::webview_scope(&window, local_flow);
    let _timing = crate::telemetry::Timing::new("window.fit");
    #[cfg(windows)]
    native_resize(&window)?;
    if !width.is_finite() || !height.is_finite() {
        return Err("유효하지 않은 패널 크기입니다".into());
    }
    let id = crate::memo_host::MemoHost::note_id(window.label()).ok_or("메모 창이 아닙니다")?;
    if window
        .state::<crate::AppNotes>()
        .lock()
        .map_err(|e| e.to_string())?
        .get(id)
        .is_none_or(|note| note.revision != revision)
    {
        return Ok(false);
    }
    let presentation = {
        let state = window.state::<Sizes>();
        let mut states = state.0.lock().map_err(|e| e.to_string())?;
        let s = states.entry(window.label().into()).or_default();
        s.content_height = Some(height.ceil().clamp(48.0, AUTO_HEIGHT_MAX));
        s.pending.take()
    };
    // Ordinary content changes only refresh the cap for the next open.
    if let Some(presentation) = presentation {
        crate::entrance::show(&window, None, presentation)?;
    } else if resize_for_font == Some(true)
        && !folded(&window)
        && !work_area_active(&window)
        && !crate::stash::owns(&window)
        && !crate::layout::overview::protects(&window)
        && window.is_visible().map_err(|e| e.to_string())?
    {
        grow_for_font(&window, height)?;
    }
    Ok(true)
}

fn grow_for_font(window: &WebviewWindow, height: f64) -> Result<(), String> {
    let Some(monitor) = window.current_monitor().map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let work = monitor.work_area();
    let scale = monitor.scale_factor();
    let mut size = window.outer_size().map_err(|e| e.to_string())?;
    let target = ((height.min(AUTO_HEIGHT_MAX) * scale).ceil() as u32).min(work.size.height);
    if size.height >= target {
        return Ok(());
    }
    let mut position = window.outer_position().map_err(|e| e.to_string())?;
    size.height = target;
    position.y = position.y.clamp(
        work.position.y,
        work.position.y + (work.size.height - target) as i32,
    );
    crate::entrance::cancel(window)?;
    crate::entrance::place(
        window,
        crate::entrance::Destination {
            position,
            size,
            scale,
        },
    )
}

pub fn folded(window: &WebviewWindow) -> bool {
    window
        .state::<Sizes>()
        .0
        .lock()
        .ok()
        .and_then(|states| states.get(window.label()).map(|s| s.expanded.is_some()))
        .unwrap_or(false)
}

pub(crate) fn expanded_size(window: &WebviewWindow) -> Option<LogicalSize<f64>> {
    window
        .state::<Sizes>()
        .0
        .lock()
        .ok()?
        .get(window.label())?
        .expanded
}
pub(crate) fn recover_expanded(window: &WebviewWindow, size: LogicalSize<f64>) {
    if let Ok(mut states) = window.state::<Sizes>().0.lock() {
        if let Some(state) = states
            .get_mut(window.label())
            .filter(|s| s.expanded.is_some())
        {
            state.expanded = Some(size);
        }
    };
}
pub(crate) fn restore_fold(
    window: &WebviewWindow,
    expanded: Option<LogicalSize<f64>>,
) -> Result<(), String> {
    if let Some(size) = expanded {
        window.set_size(size).map_err(|e| e.to_string())?;
        let sizes = window.state::<Sizes>();
        let mut states = sizes.0.lock().map_err(|e| e.to_string())?;
        let state = states.entry(window.label().into()).or_default();
        state.expanded = None;
        toggle(window, state)?;
    }
    Ok(())
}

fn toggle(window: &WebviewWindow, state: &mut SizeState) -> Result<(), String> {
    crate::entrance::cancel(window)?;
    crate::layout::mark(window, true);
    if let Some(size) = state.expanded {
        window
            .set_min_size(Some(state.minimum(window, false)?))
            .map_err(|e| e.to_string())?;
        window.set_size(size).map_err(|e| e.to_string())?;
        set_image_ratio(
            window,
            if state.work_area_restore.is_some() {
                None
            } else {
                state.image_size
            },
        )?;
        state.expanded = None;
    } else {
        let size = window
            .inner_size()
            .map_err(|e| e.to_string())?
            .to_logical::<f64>(window.scale_factor().map_err(|e| e.to_string())?);
        set_image_ratio(window, None)?;
        window
            .set_min_size(Some(state.minimum(window, true)?))
            .map_err(|e| e.to_string())?;
        window
            .set_size(LogicalSize::new(size.width, FOLDED_HEIGHT))
            .map_err(|e| e.to_string())?;
        state.expanded = Some(size);
    }
    Ok(())
}

#[tauri::command]
pub fn toggle_fold(window: WebviewWindow, sizes: State<Sizes>) -> Result<bool, String> {
    if !fold_contact_enabled(window.label()) || crate::stash::owns(&window) {
        return Ok(folded(&window));
    }
    let mut states = sizes.0.lock().map_err(|e| e.to_string())?;
    let state = states.entry(window.label().into()).or_default();
    let (cursor, _) = contact_geometry(&window)?;
    state.contact.block(cursor);
    toggle(&window, state)?;
    Ok(state.expanded.is_some())
}

#[tauri::command]
pub fn chrome_fold(view: tauri::Webview, sizes: State<Sizes>) -> Result<bool, String> {
    let window = crate::web::managed_window(view.app_handle(), view.window().label())
        .ok_or("메모 창을 찾을 수 없습니다")?;
    let collapsed = toggle_fold(window, sizes)?;
    if let Some(id) = view.label().strip_prefix("webview-") {
        if let Some(content) = view.app_handle().get_webview(&format!("webpage-{id}")) {
            if collapsed {
                content.hide()
            } else {
                content.show()
            }
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(collapsed)
}

#[tauri::command]
pub fn poll_fold(window: WebviewWindow, sizes: State<Sizes>) -> Result<bool, String> {
    if !fold_contact_enabled(window.label()) {
        return Ok(false);
    }
    if crate::capture::active(window.app_handle())
        || crate::stash::owns(&window)
        || crate::stash::chord_busy(window.app_handle())
    {
        let mut states = sizes.0.lock().map_err(|e| e.to_string())?;
        let state = states.entry(window.label().into()).or_default();
        // Entry observed before capture/stash must not trigger later inside.
        state.contact = crate::warp::Contact::default();
        return Ok(state.expanded.is_some());
    }
    #[cfg(target_os = "macos")]
    let control = control_only_macos(objc2_app_kit::NSEvent::modifierFlags_class());
    #[cfg(windows)]
    let control = {
        let modifiers = crate::windows_contact::modifiers();
        modifiers.control_only()
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let control = false;
    let mut states = sizes.0.lock().map_err(|e| e.to_string())?;
    let state = states.entry(window.label().into()).or_default();
    if !window.is_visible().map_err(|e| e.to_string())? {
        state.contact = crate::warp::Contact::default();
        return Ok(state.expanded.is_some());
    }
    let (cursor, rect) = contact_geometry(&window)?;
    let inside = contains_contact(rect, cursor, state.expanded.is_some());
    if state.contact.trigger(
        control,
        inside,
        window.is_focused().map_err(|e| e.to_string())?,
        cursor,
    ) {
        toggle(&window, state)?;
    }
    Ok(state.expanded.is_some())
}

#[cfg(target_os = "macos")]
fn control_only_macos(flags: objc2_app_kit::NSEventModifierFlags) -> bool {
    use objc2_app_kit::NSEventModifierFlags as Flags;
    crate::warp::only_modifier_macos(flags, Flags::Control)
}

fn fold_contact_enabled(label: &str) -> bool {
    MemoHost::from_label(label).is_some()
}

// Convert non-macOS physical values together so the folded margin stays 4 DIP.
type ContactGeometry = ((f64, f64), (f64, f64, f64, f64));
fn contact_geometry(window: &WebviewWindow) -> Result<ContactGeometry, String> {
    #[cfg(target_os = "macos")]
    {
        let ptr = window.ns_window().map_err(|e| e.to_string())?;
        // SAFETY: synchronous commands and event monitors run on the main thread;
        // Tauri owns the window throughout this borrow.
        let frame = unsafe { (&*(ptr as *const objc2_app_kit::NSWindow)).frame() };
        let cursor = objc2_app_kit::NSEvent::mouseLocation();
        Ok((
            (cursor.x, cursor.y),
            (
                frame.origin.x,
                frame.origin.y,
                frame.size.width,
                frame.size.height,
            ),
        ))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let c = window.cursor_position().map_err(|e| e.to_string())?;
        let p = window.outer_position().map_err(|e| e.to_string())?;
        let s = window.outer_size().map_err(|e| e.to_string())?;
        let scale = window.scale_factor().map_err(|e| e.to_string())?;
        Ok((
            (c.x / scale, c.y / scale),
            (
                p.x as f64 / scale,
                p.y as f64 / scale,
                s.width as f64 / scale,
                s.height as f64 / scale,
            ),
        ))
    }
}

fn contains_contact(
    (x, y, w, h): (f64, f64, f64, f64),
    (cx, cy): (f64, f64),
    folded: bool,
) -> bool {
    let margin = if folded { 4.0 } else { 0.0 };
    cx >= x - margin && cy >= y - margin && cx < x + w + margin && cy < y + h + margin
}

#[cfg(target_os = "macos")]
pub fn install_contact_monitor(app: &tauri::AppHandle) {
    use block2::RcBlock;
    use objc2::{rc::Retained, runtime::AnyObject};
    use objc2_app_kit::{NSEvent, NSEventMask};
    use std::{cell::RefCell, ptr::NonNull};
    // Monitor tokens remain owned on the main thread for the app lifetime.
    struct Monitor(Retained<AnyObject>);
    impl Drop for Monitor {
        fn drop(&mut self) {
            // SAFETY: this token came from an NSEvent monitor registration.
            unsafe { NSEvent::removeMonitor(&self.0) };
        }
    }
    thread_local! { static MONITORS: RefCell<Vec<Monitor>> = const { RefCell::new(Vec::new()) }; }
    fn sample(app: &tauri::AppHandle) {
        if crate::capture::active(app) {
            return;
        }
        for window in crate::web::managed_windows(app).into_values() {
            if !fold_contact_enabled(window.label()) {
                continue;
            }
            if let Err(error) = poll_fold(window.clone(), window.state::<Sizes>()) {
                eprintln!("접촉 감지 실패: {error}");
            }
            if let Err(error) = crate::sync_opacity(window) {
                eprintln!("롤오버 표시 실패: {error}");
            }
        }
    }
    let mask = NSEventMask::MouseMoved
        | NSEventMask::LeftMouseDragged
        | NSEventMask::RightMouseDragged
        | NSEventMask::OtherMouseDragged
        | NSEventMask::FlagsChanged;
    let handle = app.clone();
    let global = RcBlock::new(move |_: NonNull<NSEvent>| sample(&handle));
    let handle = app.clone();
    let local = RcBlock::new(move |event: NonNull<NSEvent>| {
        sample(&handle);
        event.as_ptr()
    });
    let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global);
    // SAFETY: the local handler returns the original valid event unchanged.
    let local = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) };
    MONITORS.with(|tokens| {
        tokens
            .borrow_mut()
            .extend(global.into_iter().chain(local).map(Monitor));
    });
}

#[cfg(test)]
mod contact_tests {
    use super::*;
    #[test]
    fn editor_grows_without_shrinking_or_moving_large_frames() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let target = (AUTO_HEIGHT_MAX / 2.0 * scale).round() as u32;
            assert_eq!(editor_frame(100, 32, scale, 0, 2000), (100, target));
            for height in [target, target + 1, 1000] {
                assert_eq!(editor_frame(1900, height, scale, 0, 2000), (1900, height));
            }
        }
    }
    #[test]
    fn editor_respects_work_area_and_negative_monitor_coordinates() {
        assert_eq!(editor_frame(950, 32, 1.0, 30, 1000), (820, 210));
        assert_eq!(editor_frame(-50, 48, 2.0, -1000, 1000), (-420, 420));
        assert_eq!(editor_frame(-1100, 48, 1.0, -1000, 1000), (-1000, 210));
        assert_eq!(editor_frame(40, 32, 2.0, 20, 150), (20, 150));
        assert_eq!(editor_frame(40, 200, 2.0, 20, 150), (40, 200));
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_contact_folding_accepts_only_control() {
        use objc2_app_kit::NSEventModifierFlags as Flags;
        let others = [
            Flags::Shift,
            Flags::Option,
            Flags::Command,
            Flags::Function,
            Flags::CapsLock,
            Flags::Help,
            Flags::NumericPad,
        ];
        for bits in 0..(1 << others.len()) {
            let extra = others
                .iter()
                .enumerate()
                .fold(Flags::empty(), |flags, (i, flag)| {
                    if bits & (1 << i) != 0 {
                        flags | *flag
                    } else {
                        flags
                    }
                });
            assert!(!control_only_macos(extra));
            let eligible = control_only_macos(Flags::Control | extra);
            assert_eq!(eligible, bits == 0, "modifier mask {bits}");
            let mut contact = crate::warp::Contact::default();
            assert!(!contact.trigger(eligible, false, false, (0., 0.)));
            assert_eq!(
                contact.trigger(eligible, true, false, (10., 10.)),
                bits == 0
            );
            // Releasing an extra key while already inside is not a new gesture.
            assert!(!contact.trigger(true, true, false, (11., 10.)));
            assert!(!contact.trigger(true, false, false, (0., 0.)));
            assert!(contact.trigger(true, true, false, (10., 10.)));
        }
        // Device-specific low bits do not represent additional modifier keys.
        assert!(control_only_macos(
            Flags::Control | Flags::from_bits_retain(1)
        ));
    }

    #[test]
    fn update_notice_is_excluded_while_memo_windows_keep_contact_folding() {
        assert!(!fold_contact_enabled("updater-notice"));
        assert!(fold_contact_enabled("main"));
        assert!(fold_contact_enabled("note-work"));
    }

    #[test]
    fn folded_margin_handles_small_title_and_negative_coordinates() {
        let rect = (-300., -100., 300., 12.);
        assert!(contains_contact(rect, (-150., -103.), true));
        assert!(!contains_contact(rect, (-150., -103.), false));
        assert!(!contains_contact(rect, (-150., -105.), true));
        assert!(!contains_contact(rect, (5., -95.), true));
    }
    #[test]
    fn rapid_exit_and_reentry_rearms_without_bouncing_after_resize() {
        let mut contact = crate::warp::Contact::default();
        assert!(!contact.trigger(true, false, false, (100., 80.)));
        assert!(contact.trigger(true, true, false, (100., 100.)));
        assert!(!contact.trigger(true, false, false, (100., 100.)));
        assert!(!contact.trigger(true, false, false, (100., 80.)));
        assert!(contact.trigger(true, true, false, (100., 100.)));
        assert!(!contact.trigger(true, true, false, (101., 100.)));
        assert!(!contact.trigger(false, true, false, (101., 100.)));
        assert!(!contact.trigger(true, true, false, (101., 100.)));
    }
}
