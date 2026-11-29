use crate::capture::SelectionMode;

pub(super) struct CaptureAction {
    pub(super) id: &'static str,
    pub(super) title: &'static str,
    pub(super) shortcut: &'static str,
    pub(super) mode: SelectionMode,
}

pub(super) const CAPTURE_ACTIONS: &[CaptureAction] = &[
    CaptureAction {
        id: "capture-image",
        title: "이미지 캡처",
        shortcut: "Ctrl+Shift+1",
        mode: SelectionMode::Image,
    },
    CaptureAction {
        id: "capture-text",
        title: "텍스트",
        shortcut: "Ctrl+Shift+2",
        mode: SelectionMode::Text,
    },
    CaptureAction {
        id: "capture-terminal",
        title: "터미널",
        shortcut: "Ctrl+Shift+3",
        mode: SelectionMode::Terminal,
    },
    CaptureAction {
        id: "capture-web",
        title: "웹 브라우저",
        shortcut: "Ctrl+Shift+4",
        mode: SelectionMode::Web,
    },
];

pub(super) fn capture_action(id: &str) -> Option<&'static CaptureAction> {
    CAPTURE_ACTIONS.iter().find(|action| action.id == id)
}

#[cfg(any(windows, test))]
impl CaptureAction {
    pub(super) fn icon(&self) -> &'static [u8] {
        match self.mode {
            SelectionMode::Image => include_bytes!("../../icons/tabler/crop.png"),
            SelectionMode::Text => include_bytes!("../../icons/tabler/file-text.png"),
            SelectionMode::Terminal => include_bytes!("../../icons/tabler/terminal-2.png"),
            SelectionMode::Web => include_bytes!("../../icons/tabler/browser.png"),
        }
    }
}
