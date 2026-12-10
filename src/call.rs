//! Voice and video calls in their own FIG Light window (not a bare browser popup), in the same
//! signed-in profile. Facebook, Messenger and Instagram get the camera and microphone without a prompt.

use std::cell::{Cell, RefCell};

use tao::{
    dpi::LogicalSize,
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    window::{Icon, Theme, Window, WindowBuilder, WindowId},
};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::*, PermissionRequestedEventHandler, WindowCloseRequestedEventHandler,
};
use wry::{NewWindowFeatures, NewWindowResponse, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

use crate::{icon_rgba, is_app_page, is_main_page, send, UserEvent};

thread_local! {
    // The event loop's window target, so a call window can be made from inside a webview handler.
    static TARGET: Cell<usize> = const { Cell::new(0) };
    static CALLS: RefCell<Vec<(Window, WebView)>> = const { RefCell::new(Vec::new()) };
}

/// Called from the event loop: remember where windows are made.
pub fn remember(target: &EventLoopWindowTarget<UserEvent>) {
    TARGET.with(|t| t.set(target as *const _ as usize));
}

fn target() -> Option<&'static EventLoopWindowTarget<UserEvent>> {
    let p = TARGET.with(|t| t.get());
    // SAFETY: set from the running event loop on this (the main) thread. On Windows the event
    // loop never returns, so the target it hands out lives until the process exits.
    (p != 0).then(|| unsafe { &*(p as *const EventLoopWindowTarget<UserEvent>) })
}

/// Make the call window for a page's `window.open` and hand its webview to WebView2.
pub fn open(features: NewWindowFeatures, proxy: &EventLoopProxy<UserEvent>) -> NewWindowResponse {
    match build(features, proxy) {
        Some(r) => r,
        None => NewWindowResponse::Allow, // fall back to WebView2's own window rather than no call
    }
}

fn build(features: NewWindowFeatures, proxy: &EventLoopProxy<UserEvent>) -> Option<NewWindowResponse> {
    let target = target()?;
    let (w, h) = features.size.map(|s| (s.width.max(640.0), s.height.max(480.0))).unwrap_or((1000.0, 700.0));
    let win = WindowBuilder::new()
        .with_title("Call · FIG Light")
        .with_theme(Some(Theme::Dark))
        .with_background_color((13, 15, 19, 255))
        .with_inner_size(LogicalSize::new(w, h))
        .with_min_inner_size(LogicalSize::new(480.0, 360.0))
        .with_window_icon(Icon::from_rgba(icon_rgba(false), 32, 32).ok())
        .with_visible(false)
        .build(target)
        .ok()?;
    { use tao::platform::windows::WindowExtWindows; crate::shortcut::set_window_id(win.hwnd()); } // groups with the main window
    win.set_visible(true);
    let id = win.id();
    let p_nav = proxy.clone();
    let p_new = proxy.clone();
    let wv = WebViewBuilder::new()
        .with_environment(features.opener.environment)
        .with_background_color((13, 15, 19, 255))
        .with_document_title_changed_handler(move |t| set_title(id, &t))
        .with_navigation_handler(move |url| {
            if url == "about:blank" || is_app_page(&url) { return true; }
            send(&p_nav, UserEvent::External(url));
            false
        })
        .with_new_window_req_handler(move |url, _| {
            if !is_app_page(&url) { send(&p_new, UserEvent::External(url)); }
            NewWindowResponse::Deny
        })
        .build(&win)
        .ok()?;
    let core = wv.webview();
    allow_camera_and_mic(&core);
    crate::trackers::block(&core);
    // The page hangs up with window.close(): close the window too.
    let p_close = proxy.clone();
    let handler = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
        send(&p_close, UserEvent::CallClosed(id));
        Ok(())
    }));
    let mut token = Default::default();
    let _ = unsafe { core.add_WindowCloseRequested(&handler, &mut token) };
    win.set_focus();
    CALLS.with(|c| c.borrow_mut().push((win, wv)));
    Some(NewWindowResponse::Create { webview: core })
}

/// Camera and microphone without WebView2's prompt, only for the main Facebook, Messenger and
/// Instagram pages themselves (www.facebook.com and so on). Every other page, including Meta's other
/// domains and other sites framed inside a Facebook page, still gets the normal question.
pub fn allow_camera_and_mic(core: &ICoreWebView2) {
    let handler = PermissionRequestedEventHandler::create(Box::new(|_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
        let mut uri = Default::default();
        unsafe {
            args.PermissionKind(&mut kind)?;
            args.Uri(&mut uri)?;
        }
        let uri = webview2_com::take_pwstr(uri);
        let av = kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA || kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE;
        if av && is_main_page(&uri) {
            unsafe { args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)? };
        }
        Ok(())
    }));
    let mut token = Default::default();
    let _ = unsafe { core.add_PermissionRequested(&handler, &mut token) };
}

fn set_title(id: WindowId, title: &str) {
    CALLS.with(|c| {
        if let Ok(c) = c.try_borrow() {
            if let Some((w, _)) = c.iter().find(|(w, _)| w.id() == id) {
                let t = title.trim();
                w.set_title(&if t.is_empty() || t.starts_with("about:") { "Call · FIG Light".into() } else { format!("{t} · FIG Light") });
            }
        }
    });
}

pub fn is_call(id: WindowId) -> bool {
    CALLS.with(|c| c.borrow().iter().any(|(w, _)| w.id() == id))
}

/// Close a call window: the page goes first, which ends the call.
pub fn close(id: WindowId) {
    let gone = CALLS.with(|c| {
        let mut c = c.borrow_mut();
        c.iter().position(|(w, _)| w.id() == id).map(|i| c.remove(i))
    });
    if let Some((win, wv)) = gone {
        drop(wv);
        drop(win);
    }
}
