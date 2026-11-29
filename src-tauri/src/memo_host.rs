//! Identity of a user memo's top-level window. Child WebViews and utility
//! windows have no memo identity, even when they are visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemoHost<'a> {
    Note(&'a str),
    Terminal(&'a str),
    Web(&'a str),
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
