//! Keep the native Edit actions, key equivalents and AppKit window/help roles.
use crate::language::tr;
use tauri::menu::{
    AboutMetadata, Menu, PredefinedMenuItem as Item, Submenu, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID,
};

pub fn install(app: &tauri::AppHandle) -> tauri::Result<()> {
    let about = AboutMetadata {
        name: Some(app.package_info().name.clone()),
        version: Some(app.package_info().version.to_string()),
        copyright: app.config().bundle.copyright.clone(),
        authors: app.config().bundle.publisher.clone().map(|name| vec![name]),
        ..Default::default()
    };
    let application = Submenu::with_items(
        app,
        "Jajan",
        true,
        &[
            &Item::about(app, Some(tr("Jajan 정보")), Some(about))?,
            &Item::separator(app)?,
            &Item::services(app, Some(tr("서비스")))?,
            &Item::separator(app)?,
            &Item::hide(app, Some(tr("Jajan 숨기기")))?,
            &Item::hide_others(app, Some(tr("다른 앱 숨기기")))?,
            &Item::separator(app)?,
            &Item::quit(app, Some(tr("Jajan 종료")))?,
        ],
    )?;
    let file = Submenu::with_items(
        app,
        tr("파일"),
        true,
        &[&Item::close_window(app, Some(tr("창 닫기")))?],
    )?;
    let edit = Submenu::with_items(
        app,
        tr("편집"),
        true,
        &[
            &tauri::menu::MenuItem::with_id(
                app,
                "editor-undo",
                tr("실행 취소"),
                true,
                Some("Cmd+Z"),
            )?,
            &tauri::menu::MenuItem::with_id(
                app,
                "editor-redo",
                tr("다시 실행"),
                true,
                Some("Cmd+Shift+Z"),
            )?,
            &Item::separator(app)?,
            &Item::cut(app, Some(tr("잘라내기")))?,
            &Item::copy(app, Some(tr("복사")))?,
            &Item::paste(app, Some(tr("붙여넣기")))?,
            &tauri::menu::MenuItem::with_id(
                app,
                "editor-paste-plain",
                tr("텍스트로 붙여넣기"),
                true,
                Some("CmdOrCtrl+Shift+V"),
            )?,
            &Item::select_all(app, Some(tr("모두 선택")))?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        tr("보기"),
        true,
        &[&Item::fullscreen(app, Some(tr("전체 화면 전환")))?],
    )?;
    let windows = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        tr("윈도우"),
        true,
        &[
            &Item::minimize(app, Some(tr("최소화")))?,
            &Item::maximize(app, Some(tr("확대")))?,
            &Item::separator(app)?,
            &Item::close_window(app, Some(tr("창 닫기")))?,
        ],
    )?;
    let help = Submenu::with_id_and_items(app, HELP_SUBMENU_ID, tr("도움말"), true, &[])?;
    app.set_menu(Menu::with_items(
        app,
        &[&application, &file, &edit, &view, &windows, &help],
    )?)?;
    Ok(())
}

pub fn history(app: &tauri::AppHandle, redo: bool) {
    use tauri::Manager;
    if let Some(window) = app
        .get_focused_window()
        .and_then(|w| app.get_webview_window(w.label()))
    {
        if crate::memo_host::MemoHost::note_id(window.label()).is_some()
            || window.label() == crate::manager::LABEL
        {
            let command = if redo { "redo" } else { "undo" };
            let _ = window.eval(format!("if (window.dispatchEvent(new Event('jajan-{command}', {{cancelable:true}}))) document.execCommand('{command}')"));
            return;
        }
    }
    // Preserve the normal AppKit responder chain for other surfaces.
    unsafe {
        let application: *mut objc2::runtime::AnyObject =
            objc2::msg_send![objc2::class!(NSApplication), sharedApplication];
        let selector = if redo {
            objc2::sel!(redo:)
        } else {
            objc2::sel!(undo:)
        };
        let _: bool = objc2::msg_send![application, sendAction: selector, to: std::ptr::null::<objc2::runtime::AnyObject>(), from: std::ptr::null::<objc2::runtime::AnyObject>()];
    }
}
