//! Identity of a user memo's top-level window. Child WebViews and utility
//! windows have no memo identity, even when they are visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemoHost<'a> {
    Note(&'a str),
    Terminal(&'a str),
    Web(&'a str),
}

#[cfg(any(target_os = "macos", windows))]
pub(crate) fn titled_windows(app: &tauri::AppHandle) -> Vec<(tauri::WebviewWindow, String)> {
    use tauri::Manager;

    let notes = app.state::<crate::AppNotes>();
    let titles = notes
        .lock()
        .map(|notes| {
            notes
                .iter()
                .map(|(id, note)| {
                    let title = if note.title.trim().is_empty() {
                        crate::language::tr(if note.capture.is_some() {
                            "화면 캡처"
                        } else {
                            "메모"
                        })
                        .into()
                    } else {
                        note.title.clone()
                    };
                    (crate::label(id), title)
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    titles
        .into_iter()
        .chain(crate::terminal::entries(app).into_iter().map(|terminal| {
            let title = terminal.display_title();
            (terminal.id, title)
        }))
        .filter_map(|(label, title)| app.get_webview_window(&label).map(|window| (window, title)))
        .chain(crate::web::titled_windows(app))
        .filter(|(window, _)| !crate::stash::owns(window))
        .collect()
}

impl<'a> MemoHost<'a> {
    pub(crate) fn from_label(label: &'a str) -> Option<Self> {
        if label == "main" {
            return Some(Self::Note(label));
        }
        let (kind, id) = label.split_once('-')?;
        if id.is_empty() {
            return None;
        }
        match kind {
            "note" => Some(Self::Note(id)),
            "terminal" => Some(Self::Terminal(label)),
            "webview" => Some(Self::Web(id)),
            _ => None,
        }
    }

    pub(crate) fn id(self) -> &'a str {
        match self {
            Self::Note(id) | Self::Terminal(id) | Self::Web(id) => id,
        }
    }

    pub(crate) fn label(self) -> String {
        match self {
            Self::Note("main") => "main".into(),
            Self::Note(id) => format!("note-{id}"),
            Self::Terminal(id) => id.into(),
            Self::Web(id) => format!("webview-{id}"),
        }
    }

    pub(crate) fn note_id(label: &'a str) -> Option<&'a str> {
        match Self::from_label(label)? {
            Self::Note(id) => Some(id),
            _ => None,
        }
    }
}
