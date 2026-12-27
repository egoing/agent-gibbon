use crate::placement::Rect;
use std::{collections::BTreeMap, sync::Mutex};
use tauri::{Manager, State};

#[derive(Default)]
pub struct Warp {
    initial_y: f64,
    contact: Contact,
}
pub type Warps = Mutex<BTreeMap<String, Warp>>;

pub(crate) fn is_note_label(label: &str) -> bool {
    crate::memo_host::MemoHost::note_id(label).is_some()
}

// Require an observed outside-to-inside transition. Window movement alone must
// not re-arm contact; the pointer must actually leave at a different position.
#[derive(Default)]
pub(crate) struct Contact {
    blocked_at: Option<(f64, f64)>,
    was_outside: bool,
}
impl Contact {
    pub(crate) fn block(&mut self, cursor: (f64, f64)) {
        self.blocked_at = Some(cursor);
        self.was_outside = false;
    }

    pub(crate) fn trigger(
        &mut self,
        pressed: bool,
        inside: bool,
        focused: bool,
        cursor: (f64, f64),
    ) -> bool {
        let entered = inside && self.was_outside;
        self.was_outside = !inside;
        if !inside && self.blocked_at != Some(cursor) {
            self.blocked_at = None;
        }
        if focused {
            self.block(cursor);
            return false;
        }
        if pressed && entered && self.blocked_at.is_none() {
            self.block(cursor);
            true
        } else {
            false
        }
    }
}

pub fn remember(
    app: &tauri::AppHandle,
    window: &tauri::WebviewWindow,
    y: i64,
    work_y: i32,
    scale: f64,
) -> Result<(), String> {
    app.state::<Warps>()
        .lock()
        .map_err(|e| e.to_string())?
        .insert(
            window.label().into(),
            Warp {
                initial_y: (y as f64 - f64::from(work_y)) / scale,
                ..Warp::default()
            },
        );
    Ok(())
}

fn destination(area: Rect, current: Rect, initial_y: i64, gap: i64) -> Result<(i32, i32), String> {
    if current.width > area.width - 2 * gap || current.height > area.height - 2 * gap {
        return Err("메모가 화면보다 큽니다. 크기를 줄인 후 워프하세요".into());
    }
    let on_left = current.x * 2 + current.width < area.x * 2 + area.width;
    let x = if on_left {
        area.x + area.width - current.width - gap
    } else {
        area.x + gap
    };
    let y = (area.y + initial_y).clamp(area.y + gap, area.y + area.height - current.height - gap);
    Ok((x as i32, y as i32))
}

fn move_note(window: &tauri::WebviewWindow, warp: &mut Warp) -> Result<(), String> {
    crate::monitor_layout::manual(window);
    crate::entrance::finish(window)?;
    crate::layout::mark(window, true);
    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("메모가 있는 모니터를 찾을 수 없습니다")?;
    let area = monitor.work_area();
    let p = window.outer_position().map_err(|e| e.to_string())?;
    let s = window.outer_size().map_err(|e| e.to_string())?;
    let (x, y) = destination(
        Rect {
            x: area.position.x.into(),
            y: area.position.y.into(),
            width: area.size.width.into(),
            height: area.size.height.into(),
        },
        Rect {
            x: p.x.into(),
            y: p.y.into(),
            width: s.width.into(),
            height: s.height.into(),
        },
        (warp.initial_y * monitor.scale_factor()).round() as i64,
        0,
    )?;
    window
        .set_position(tauri::PhysicalPosition::new(x, y))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn warp_note(window: tauri::WebviewWindow, state: State<Warps>) -> Result<(), String> {
    if crate::stash::owns(&window) {
        return Ok(());
    }
    let mut warps = state.lock().map_err(|e| e.to_string())?;
    let warp = warps
        .get_mut(window.label())
        .ok_or("최초 위치가 아직 준비되지 않았습니다")?;
    let cursor = window.cursor_position().map_err(|e| e.to_string())?;
    warp.contact.block((cursor.x, cursor.y));
    move_note(&window, warp)
}

#[cfg(target_os = "macos")]
pub(crate) fn only_modifier_macos(
    flags: objc2_app_kit::NSEventModifierFlags,
    expected: objc2_app_kit::NSEventModifierFlags,
) -> bool {
    flags.intersection(objc2_app_kit::NSEventModifierFlags::DeviceIndependentFlagsMask) == expected
}

pub(crate) fn close_shortcut_pressed() -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSEvent, NSEventModifierFlags as Flags};
        NSEvent::modifierFlags_class().contains(Flags::Control | Flags::Option | Flags::Command)
    }
    #[cfg(windows)]
    {
        // The chord belongs to stash; pointer contact never hides a memo.
        crate::windows_contact::modifiers().stash_chord()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    false
}

#[tauri::command]
pub fn poll_warp(window: tauri::WebviewWindow, state: State<Warps>) -> Result<bool, String> {
    poll(&window, &state)
}

#[cfg(windows)]
pub fn poll_native(window: &tauri::WebviewWindow) -> Result<(), String> {
    poll(window, &window.state::<Warps>()).map(|_| ())
}

fn poll(window: &tauri::WebviewWindow, state: &Warps) -> Result<bool, String> {
    if !is_note_label(window.label()) {
        return Ok(false);
    }
    if crate::capture::active(window.app_handle())
        || crate::stash::owns(window)
        || crate::stash::chord_busy(window.app_handle())
        || close_shortcut_pressed()
    {
        // Input paused by capture/stash cannot become a delayed pointer entry
        // when the overlay or chord ends with the pointer already inside.
        if let Some(warp) = state
            .lock()
            .map_err(|e| e.to_string())?
            .get_mut(window.label())
        {
            warp.contact = Contact::default();
        }
        return Ok(false);
    }
    #[cfg(target_os = "macos")]
    let alt = only_modifier_macos(
        objc2_app_kit::NSEvent::modifierFlags_class(),
        objc2_app_kit::NSEventModifierFlags::Option,
    );
    #[cfg(windows)]
    let alt = crate::windows_contact::modifiers().alt_only();
    #[cfg(not(any(target_os = "macos", windows)))]
    let alt = false;
    let mut warps = state.lock().map_err(|e| e.to_string())?;
    let Some(warp) = warps.get_mut(window.label()) else {
        return Ok(false);
    };
    if !window.is_visible().map_err(|e| e.to_string())? {
        warp.contact = Contact::default();
        return Ok(false);
    }
    let cursor = window.cursor_position().map_err(|e| e.to_string())?;
    let p = window.outer_position().map_err(|e| e.to_string())?;
    let s = window.outer_size().map_err(|e| e.to_string())?;
    let inside = cursor.x >= p.x as f64
        && cursor.y >= p.y as f64
        && cursor.x < p.x as f64 + s.width as f64
        && cursor.y < p.y as f64 + s.height as f64;
    // Option contact is deliberate even in the active editor. Fold uses its own focus policy.
    let moving = warp
        .contact
        .trigger(alt, inside, false, (cursor.x, cursor.y));
    if moving {
        move_note(window, warp)?;
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    #[test]
    fn option_contact_requires_option_without_other_modifiers() {
        use objc2_app_kit::NSEventModifierFlags as F;
        let others = [
            F::Control,
            F::Shift,
            F::Command,
            F::Function,
            F::CapsLock,
            F::Help,
            F::NumericPad,
        ];
        for bits in 0..(1 << others.len()) {
            let extra = others
                .iter()
                .enumerate()
                .fold(F::empty(), |flags, (i, flag)| {
                    if bits & (1 << i) != 0 {
                        flags | *flag
                    } else {
                        flags
                    }
                });
            assert!(!only_modifier_macos(extra, F::Option));
            let eligible = only_modifier_macos(F::Option | extra, F::Option);
            assert_eq!(eligible, bits == 0, "mask {bits}");
            let mut contact = Contact::default();
            assert!(!contact.trigger(eligible, false, false, (0., 0.)));
            assert_eq!(
                contact.trigger(eligible, true, false, (10., 10.)),
                bits == 0
            );
            assert!(!contact.trigger(true, true, false, (11., 10.)));
            assert!(!contact.trigger(true, false, false, (0., 0.)));
            assert!(contact.trigger(true, true, false, (10., 10.)));
        }
        assert!(only_modifier_macos(
            F::Option | F::from_bits_retain(1),
            F::Option
        ));
    }

    #[test]
    fn native_contact_targets_only_memo_windows() {
        for label in ["main", "note-work", "note-agent-work", "note-manager"] {
            assert!(is_note_label(label), "{label}");
        }
        for label in [
            "manager",
            "agent-work",
            "feedback-main",
            "capture-1-0",
            "stash-indicator",
            "",
        ] {
            assert!(!is_note_label(label), "{label}");
        }
    }

    #[test]
    fn paused_contact_cannot_fire_on_resume_inside() {
        let mut contact = Contact::default();
        assert!(!contact.trigger(true, false, false, (0., 20.)));
        // Capture/stash takes ownership before entry is sampled.
        contact = Contact::default();
        assert!(!contact.trigger(true, true, false, (10., 20.)));
        assert!(!contact.trigger(true, false, false, (0., 20.)));
        assert!(contact.trigger(true, true, false, (10., 20.)));
    }
    #[test]
    fn sides_initial_height_and_monitor_bounds() {
        let area = Rect {
            x: -1600,
            y: -100,
            width: 1600,
            height: 900,
        };
        let mut note = Rect {
            x: -400,
            y: 450,
            width: 300,
            height: 240,
        };
        assert_eq!(destination(area, note, 70, 8).unwrap(), (-1592, -30));
        note.x = -1592;
        assert_eq!(destination(area, note, 70, 8).unwrap(), (-308, -30));
        assert_eq!(destination(area, note, 9999, 8).unwrap().1, 552);
        assert_eq!(destination(area, note, -999, 8).unwrap().1, -92);
        note.width = 1600;
        assert!(destination(area, note, 70, 8).is_err());
    }
    #[test]
    fn contact_requires_entry_and_does_not_retrigger_on_key_press_inside() {
        let mut c = Contact::default();
        assert!(!c.trigger(true, true, false, (10., 20.)));
        assert!(!c.trigger(false, true, false, (10., 20.)));
        assert!(!c.trigger(true, true, false, (10., 20.)));
        assert!(!c.trigger(true, false, false, (0., 20.)));
        assert!(c.trigger(true, true, false, (10., 20.)));
        assert!(!c.trigger(false, true, false, (10., 20.)));
        assert!(!c.trigger(true, true, false, (10., 20.)));
    }

    #[test]
    fn movement_does_not_bounce_but_real_exit_rearms() {
        let mut c = Contact::default();
        assert!(!c.trigger(true, false, false, (0., 20.)));
        assert!(c.trigger(true, true, false, (10., 20.)));
        assert!(!c.trigger(true, false, false, (10., 20.)));
        assert!(!c.trigger(true, true, false, (11., 20.)));
        assert!(!c.trigger(true, false, false, (30., 20.)));
        assert!(c.trigger(true, true, false, (40., 20.)));
    }

    #[test]
    fn focused_note_and_focus_loss_inside_do_not_trigger() {
        let mut c = Contact::default();
        assert!(!c.trigger(true, false, true, (0., 20.)));
        assert!(!c.trigger(true, true, true, (10., 20.)));
        assert!(!c.trigger(true, true, false, (10., 20.)));
        assert!(!c.trigger(true, false, false, (0., 20.)));
        assert!(c.trigger(true, true, false, (10., 20.)));
    }

    #[test]
    fn entering_without_key_then_pressing_inside_does_not_trigger() {
        let mut c = Contact::default();
        assert!(!c.trigger(false, false, false, (0., 20.)));
        assert!(!c.trigger(false, true, false, (10., 20.)));
        assert!(!c.trigger(true, true, false, (11., 20.)));
    }
}
