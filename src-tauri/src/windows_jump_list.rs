use std::{
    sync::{mpsc, Arc, Mutex},
    thread,
    time::Duration,
};

use serde_json::{json, Value};
use tauri::AppHandle;
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        Foundation::HWND,
        Storage::EnhancedStorage::PKEY_Title,
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize,
                StructuredStorage::{PropVariantClear, PROPVARIANT, PROPVARIANT_0_0_0},
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
            },
            Variant::VT_LPWSTR,
        },
        UI::{
            Shell::{
                Common::{IObjectArray, IObjectCollection},
                DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
                PropertiesSystem::IPropertyStore,
                SHStrDupW, SetCurrentProcessExplicitAppUserModelID, ShellLink,
            },
            WindowsAndMessaging::{
                AllowSetForegroundWindow, SetForegroundWindow, ShowWindow, SW_RESTORE,
            },
        },
    },
};

use crate::{
    ipc,
    model::{Action, Request},
};

pub(crate) const FOCUS_FLAG: &str = "--jump-list-focus";

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    label: String,
    title: String,
}

pub(crate) fn register(app_id: &str) -> bool {
    // The NSIS shortcut uses the Tauri bundle identifier. Isolated development
    // instances must not replace the installed app's list.
    if crate::instance::current().id.is_some() {
        return false;
    }
    // SAFETY: Called before Tauri creates any taskbar windows.
    match unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(app_id)) } {
        Ok(()) => true,
        Err(error) => {
            eprintln!("점프 목록 앱 ID를 등록하지 못했습니다: {error}");
            false
        }
    }
}

fn visible_memos(app: &AppHandle) -> impl Iterator<Item = (tauri::WebviewWindow, String)> {
    crate::memo_host::titled_windows(app)
        .into_iter()
        .filter(|(window, _)| window.is_visible().unwrap_or(false))
}

#[derive(Default)]
pub(crate) struct Publisher {
    closed: Arc<Mutex<bool>>,
}

impl Publisher {
    pub(crate) fn start(&self, app: &AppHandle) {
        let app = app.clone();
        let closed = self.closed.clone();
        thread::spawn(move || {
            let mut previous = None;
            loop {
                let (tx, rx) = mpsc::channel();
                let target = app.clone();
                if app
                    .run_on_main_thread(move || {
                        let mut entries: Vec<_> = visible_memos(&target)
                            .map(|(window, title)| Entry {
                                label: window.label().into(),
                                title,
                            })
                            .collect();
                        entries.sort_unstable();
                        let _ = tx.send(entries);
                    })
                    .is_err()
                {
                    return;
                }
                let Ok(entries) = rx.recv_timeout(Duration::from_secs(15)) else {
                    return;
                };
                {
                    let Ok(closed) = closed.lock() else { return };
                    if *closed {
                        return;
                    }
                    if previous.as_ref() != Some(&entries) {
                        if let Err(error) = publish(&app.config().identifier, &entries) {
                            eprintln!("점프 목록을 갱신하지 못했습니다: {error}");
                        }
                        previous = Some(entries);
                    }
                }
                thread::sleep(Duration::from_millis(500));
            }
        });
    }

    pub(crate) fn clear(&self, app: &AppHandle) {
        let Ok(mut closed) = self.closed.lock() else {
            return;
        };
        *closed = true;
        if let Err(error) = publish(&app.config().identifier, &[]) {
            eprintln!("점프 목록을 비우지 못했습니다: {error}");
        }
    }
}

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: Balances the successful CoInitializeEx on this thread.
        unsafe { CoUninitialize() }
    }
}

fn publish(app_id: &str, entries: &[Entry]) -> Result<(), Box<dyn std::error::Error>> {
    let executable = std::env::current_exe()?;
    let path = HSTRING::from(executable.as_path());
    // SAFETY: Initialize COM on this thread. All COM objects are local and
    // released before the apartment guard.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _apartment = Apartment;
        let list: ICustomDestinationList =
            CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        list.SetAppID(&HSTRING::from(app_id))?;
        let links: IObjectCollection =
            CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        for entry in entries {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&path)?;
            let pid = std::process::id();
            // Memo host labels contain only ASCII letters, digits, '-' and '_'.
            link.SetArguments(&HSTRING::from(format!(
                "{FOCUS_FLAG} {pid} {}",
                entry.label
            )))?;
            let properties: IPropertyStore = link.cast()?;
            let title = HSTRING::from(entry.title.replace('\0', "\u{fffd}"));
            let mut value = PROPVARIANT::default();
            let text = SHStrDupW(&title)?;
            let inner = &mut value.Anonymous.Anonymous;
            inner.vt = VT_LPWSTR;
            inner.Anonymous = PROPVARIANT_0_0_0 { pwszVal: text };
            let stored = properties.SetValue(&PKEY_Title, &value);
            PropVariantClear(&mut value)?;
            stored?;
            properties.Commit()?;
            links.AddObject(&link)?;
        }
        let tasks: IObjectArray = links.cast()?;
        let _removed: IObjectArray = list.BeginList(&mut 0)?;
        let result = (|| {
            if !entries.is_empty() {
                list.AddUserTasks(&tasks)?;
            }
            list.CommitList()
        })();
        if result.is_err() {
            let _ = list.AbortList();
        }
        result?;
    }
    Ok(())
}

pub(crate) fn forward(pid: &str, label: &str) {
    let Ok(pid) = pid.parse::<u32>() else { return };
    if pid == 0 || pid == u32::MAX {
        return;
    }
    let Ok(stream) = ipc::connect() else { return };
    // SAFETY: Explorer launched this process in response to the user's
    // selection. Grant the running app the foreground permission if available.
    let _ = unsafe { AllowSetForegroundWindow(pid) };
    let _ = ipc::exchange(
        stream,
        &Request {
            action: Action::JumpListFocus(pid),
            id: Some(label.into()),
            url: None,
            change_mode: None,
            highlight: None,
            source_path: None,
            color: None,
            title: None,
            markdown: None,
            status: None,
        },
    );
}

pub(crate) fn focus(app: &AppHandle, pid: u32, label: Option<&str>) -> Result<Value, String> {
    if pid != std::process::id() || crate::privacy::onboarding_required(app) {
        return Ok(json!({"ok":true,"focused":false}));
    }
    let Some((window, _)) = visible_memos(app).find(|(w, _)| Some(w.label()) == label) else {
        return Ok(json!({"ok":true,"focused":false}));
    };
    let _activity = crate::updater::activity(app)?;
    let hwnd = HWND(window.hwnd().map_err(|e| e.to_string())?.0);
    // SAFETY: This is a live memo HWND and the IPC handler runs on its UI thread.
    let focused = unsafe {
        if window.is_minimized().unwrap_or(false) {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd).as_bool()
    };
    Ok(json!({"ok":true,"focused":focused}))
}
