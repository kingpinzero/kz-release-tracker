//! Settings and About windows (small modal windows, themed like the main window).

use crate::ui::{make_font, App};
use crate::winutil::*;
use kz_release_tracker::*;
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const ID_TOKEN: i32 = 301;
const ID_SGDB: i32 = 312;
const ID_SGDB_NOTE: i32 = 313;
const ID_NOTE: i32 = 302;
const ID_LAUNCH: i32 = 303;
const ID_THUMBS: i32 = 310;
const ID_THUMBS_NOTE: i32 = 311;
const ID_APPUPD: i32 = 314;
const ID_POPUP: i32 = 315;
const ID_ABOUT: i32 = 304;
const ID_SAVE: i32 = 305;
const ID_CANCEL: i32 = 306;
const ID_COPYVER: i32 = 401;
const ID_CLOSE: i32 = 402;
const ID_LINK: i32 = 403;
const ID_ICON: i32 = 404;
const ID_HEAD: i32 = 405;
const ID_LINK_AUTHOR: i32 = 406;
const ID_LINK_RUST: i32 = 407;
const ID_LINK_PY: i32 = 408;
const ID_CREDITS: i32 = 409;
const ID_CATNAME: i32 = 307;
const ID_CATOK: i32 = 308;

struct Dlg {
    app: *const App,
    done: Cell<bool>,
    save: Cell<bool>,
    brush: Cell<HBRUSH>,
    field: Cell<HBRUSH>,
    value: RefCell<Option<String>>, // what the "new category" box held when OK was pressed
}

fn register(app: &App) {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        let class = w("GRT_Dialog");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(dlg_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: app.hinst,
            hIcon: LoadIconW(app.hinst, int_resource(1)),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
    });
}

/// Outer rounded frame of the token box, in dialog pixels.
fn token_frame(app: &App) -> RECT {
    RECT { left: app.s(14), top: app.s(36), right: app.s(14 + 412), bottom: app.s(36 + 26) }
}

/// Outer rounded frame of the SteamGridDB key box.
fn sgdb_frame(app: &App) -> RECT {
    RECT { left: app.s(14), top: app.s(180), right: app.s(14 + 412), bottom: app.s(180 + 26) }
}

unsafe fn child(dlg: HWND, app: &App, class: &str, text: &str, style: u32, ex: u32, id: i32, x: i32, y: i32, wd: i32, h: i32) -> HWND {
    let s = |v: i32| app.s(v);
    let hw = CreateWindowExW(ex, w(class).as_ptr(), w(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, s(x), s(y), s(wd), s(h), dlg, id as usize as HMENU, app.hinst, null());
    SendMessageW(hw, WM_SETFONT, app.fonts.get().ui as usize, 1);
    if class == "BUTTON" {
        let dark = app.dark.get();
        let sub = if style & (BS_AUTOCHECKBOX as u32) == BS_AUTOCHECKBOX as u32 && dark { "" } else if dark { "DarkMode_Explorer" } else { "Explorer" };
        SetWindowTheme(hw, w(sub).as_ptr(), if sub.is_empty() { w("").as_ptr() } else { null() });
    }
    hw
}

unsafe fn make_dialog(app: &App, parent: HWND, title: &str, cw: i32, ch: i32, state: &Dlg) -> HWND {
    register(app);
    let mut rc = RECT { left: 0, top: 0, right: app.s(cw), bottom: app.s(ch) };
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
    AdjustWindowRectExForDpi(&mut rc, style, 0, WS_EX_DLGMODALFRAME, app.dpi.get());
    let (ww, wh) = (rc.right - rc.left, rc.bottom - rc.top);
    let mut pr: RECT = std::mem::zeroed();
    GetWindowRect(parent, &mut pr);
    let x = pr.left + ((pr.right - pr.left) - ww) / 2;
    let y = pr.top + ((pr.bottom - pr.top) - wh) / 3;
    CreateWindowExW(WS_EX_DLGMODALFRAME, w("GRT_Dialog").as_ptr(), w(title).as_ptr(), style | WS_CLIPCHILDREN, x.max(0), y.max(0), ww, wh, parent, null_mut(), app.hinst, state as *const Dlg as *const std::ffi::c_void)
}

unsafe fn run_modal(parent: HWND, dlg: HWND, st: &Dlg, app: &App) {
    app.set_titlebar(dlg, app.dark.get());
    EnableWindow(parent, 0);
    ShowWindow(dlg, SW_SHOW);
    UpdateWindow(dlg);
    let mut msg: MSG = std::mem::zeroed();
    while !st.done.get() {
        let r = GetMessageW(&mut msg, null_mut(), 0, 0);
        if r == 0 {
            PostQuitMessage(msg.wParam as i32); // the main window is closing
            break;
        }
        if r < 0 {
            break;
        }
        if IsDialogMessageW(dlg, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    EnableWindow(parent, 1);
    DestroyWindow(dlg);
    SetForegroundWindow(parent);
}

pub fn show_settings(app: &App) {
    unsafe {
        let parent = app.hwnd.get();
        let st = Dlg { app, done: Cell::new(false), save: Cell::new(false), brush: Cell::new(null_mut()), field: Cell::new(null_mut()), value: RefCell::new(None) };
        let dlg = make_dialog(app, parent, t("Settings"), 440, 492, &st);
        if dlg.is_null() {
            return;
        }
        let (token, launch, thumbs, sgdb, appupd, popup) = {
            let d = app.data.borrow();
            (d.settings.token.clone(), d.settings.check_on_launch, d.settings.thumbnails, d.settings.steamgriddb_key.clone(), !d.settings.no_app_update_check, !d.settings.no_cover_popup)
        };
        child(dlg, app, "STATIC", t("GitHub token (optional, used for github.com only)"), SS_LEFT, 0, 300, 14, 14, 412, 18);
        let edit = child(dlg, app, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32, 0, ID_TOKEN, 22, 40, 396, 18);
        SetWindowTextW(edit, w(&token).as_ptr());
        SendMessageW(edit, EM_SETLIMIT, 200, 0);
        child(
            dlg, app, "STATIC",
            t("Not needed for normal use: releases are read from GitHub's public feed. A token only helps if the feed is blocked or for stable-only mode. It is stored in plain text in projects.json and is never written to exported files."),
            SS_LEFT, 0, ID_NOTE, 14, 68, 412, 84,
        );
        child(dlg, app, "STATIC", t("SteamGridDB API key (optional, for covers)"), SS_LEFT, 0, 300, 14, 158, 412, 18);
        let sg = child(dlg, app, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32, 0, ID_SGDB, 22, 184, 396, 18);
        SetWindowTextW(sg, w(&sgdb).as_ptr());
        SendMessageW(sg, EM_SETLIMIT, 100, 0);
        child(
            dlg, app, "STATIC",
            t("A free key from steamgriddb.com (Preferences > API) lets \"Find covers online\" also look up games the Libretro archive does not have, such as modern ones. It is sent to steamgriddb.com only, stored in plain text in projects.json and never exported."),
            SS_LEFT, 0, ID_SGDB_NOTE, 14, 212, 412, 76,
        );
        let cb = child(dlg, app, "BUTTON", t("Check for updates when the app starts"), WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, ID_LAUNCH, 14, 294, 412, 22);
        SendMessageW(cb, BM_SETCHECK, if launch { BST_CHECKED } else { BST_UNCHECKED } as usize, 0);
        let tb = child(dlg, app, "BUTTON", t("Show a small picture next to each project"), WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, ID_THUMBS, 14, 322, 412, 22);
        SendMessageW(tb, BM_SETCHECK, if thumbs { BST_CHECKED } else { BST_UNCHECKED } as usize, 0);
        child(
            dlg, app, "STATIC",
            t("Downloaded from the internet when you turn this on: the picture of each project's owner. They are kept in a \"thumbs\" folder next to projects.json."),
            SS_LEFT, 0, ID_THUMBS_NOTE, 34, 346, 392, 36,
        );
        let ab = child(dlg, app, "BUTTON", &tr!("Tell me when a new version of {} is out", APP_NAME), WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, ID_APPUPD, 14, 386, 412, 22);
        SendMessageW(ab, BM_SETCHECK, if appupd { BST_CHECKED } else { BST_UNCHECKED } as usize, 0);
        let pb = child(dlg, app, "BUTTON", t("Show the large cover when the mouse rests on a project"), WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, ID_POPUP, 14, 414, 412, 22);
        SendMessageW(pb, BM_SETCHECK, if popup { BST_CHECKED } else { BST_UNCHECKED } as usize, 0);
        child(dlg, app, "BUTTON", t("About"), WS_TABSTOP | BS_PUSHBUTTON as u32, 0, ID_ABOUT, 14, 448, 84, 28);
        child(dlg, app, "BUTTON", t("Save"), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, ID_SAVE, 426 - 84 - 8 - 84, 448, 84, 28);
        child(dlg, app, "BUTTON", t("Cancel"), WS_TABSTOP | BS_PUSHBUTTON as u32, 0, ID_CANCEL, 426 - 84, 448, 84, 28);
        SetFocus(edit);
        run_modal_keep(parent, dlg, &st, app, edit);
        if st.save.get() {
            // read back before the window is destroyed: run_modal_keep stored them
        }
    }
}

/// A small window asking for a category name. `None` when cancelled or left blank.
pub fn show_category_prompt(app: &App) -> Option<String> {
    unsafe {
        let parent = app.hwnd.get();
        let st = Dlg { app, done: Cell::new(false), save: Cell::new(false), brush: Cell::new(null_mut()), field: Cell::new(null_mut()), value: RefCell::new(None) };
        let dlg = make_dialog(app, parent, t("New category"), 440, 124, &st);
        if dlg.is_null() {
            return None;
        }
        child(dlg, app, "STATIC", t("Name of the new category"), SS_LEFT, 0, 300, 14, 14, 412, 18);
        let edit = child(dlg, app, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, ID_CATNAME, 22, 40, 396, 18);
        SendMessageW(edit, EM_SETLIMIT, MAX_CATEGORY_LEN, 0);
        child(dlg, app, "BUTTON", "OK", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, ID_CATOK, 426 - 84 - 8 - 84, 80, 84, 28);
        child(dlg, app, "BUTTON", t("Cancel"), WS_TABSTOP | BS_PUSHBUTTON as u32, 0, ID_CANCEL, 426 - 84, 80, 84, 28);
        SetFocus(edit);
        run_modal(parent, dlg, &st, app);
        let name = st.value.borrow().clone();
        name.map(|n| clean_category(&n)).filter(|n| !n.is_empty())
    }
}

/// A small window asking for a name, starting from `initial` (Rename in the grid). `None` when cancelled.
pub fn show_name_prompt(app: &App, title: &str, label: &str, initial: &str) -> Option<String> {
    unsafe {
        let parent = app.hwnd.get();
        let st = Dlg { app, done: Cell::new(false), save: Cell::new(false), brush: Cell::new(null_mut()), field: Cell::new(null_mut()), value: RefCell::new(None) };
        let dlg = make_dialog(app, parent, title, 440, 124, &st);
        if dlg.is_null() {
            return None;
        }
        child(dlg, app, "STATIC", label, SS_LEFT, 0, 300, 14, 14, 412, 18);
        let edit = child(dlg, app, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, ID_CATNAME, 22, 40, 396, 18);
        SetWindowTextW(edit, w(initial).as_ptr());
        SendMessageW(edit, EM_SETLIMIT, 120, 0);
        child(dlg, app, "BUTTON", "OK", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, ID_CATOK, 426 - 84 - 8 - 84, 80, 84, 28);
        child(dlg, app, "BUTTON", t("Cancel"), WS_TABSTOP | BS_PUSHBUTTON as u32, 0, ID_CANCEL, 426 - 84, 80, 84, 28);
        SetFocus(edit);
        SendMessageW(edit, EM_SETSEL, 0, -1);
        run_modal(parent, dlg, &st, app);
        let name = st.value.borrow().clone();
        name
    }
}

// The values must be read before the window is destroyed, so the modal loop for Settings
// collects them when Save is pressed (see dlg_proc, ID_SAVE).
unsafe fn run_modal_keep(parent: HWND, dlg: HWND, st: &Dlg, app: &App, _edit: HWND) {
    run_modal(parent, dlg, st, app);
}

pub fn show_about(app: &App, parent: HWND) {
    unsafe {
        let st = Dlg { app, done: Cell::new(false), save: Cell::new(false), brush: Cell::new(null_mut()), field: Cell::new(null_mut()), value: RefCell::new(None) };
        let dlg = make_dialog(app, parent, &tr!("About {}", APP_NAME), 470, 430, &st);
        if dlg.is_null() {
            return;
        }
        let icon = child(dlg, app, "STATIC", "", SS_ICON, 0, ID_ICON, 16, 16, 48, 48);
        let hicon = LoadImageW(app.hinst, int_resource(1), IMAGE_ICON, app.s(48), app.s(48), LR_DEFAULTCOLOR);
        SendMessageW(icon, STM_SETIMAGE, IMAGE_ICON as usize, hicon as isize);
        let head = child(dlg, app, "STATIC", APP_NAME, SS_LEFT, 0, ID_HEAD, 80, 14, 374, 26);
        SendMessageW(head, WM_SETFONT, make_font("Segoe UI", 14, 700, app.dpi.get()) as usize, 1);
        child(dlg, app, "STATIC", &tr!("Version {}  -  by {}", APP_VERSION, APP_AUTHOR), SS_LEFT, 0, 410, 80, 42, 374, 18);
        child(
            dlg, app, "STATIC",
            t("Tracks the latest release of the projects you follow on GitHub, GitLab, Codeberg and other Git servers. No account, login or token needed."),
            SS_LEFT, 0, ID_NOTE, 80, 66, 374, 52,
        );
        let mut y = 124;
        if !REPO_URL.is_empty() {
            child(dlg, app, "STATIC", REPO_URL, SS_LEFT | SS_NOTIFY, 0, ID_LINK, 80, y, 374, 18);
            y += 24;
        }
        // credits: the people whose work this app is built on, with their links
        let credits = child(dlg, app, "STATIC", t("Credits"), SS_LEFT, 0, ID_CREDITS, 16, y + 8, 438, 20);
        SendMessageW(credits, WM_SETFONT, app.fonts.get().bold as usize, 1);
        child(
            dlg, app, "STATIC",
            &tr!("This app is built on the work of {}. Thank you: without it, this app would not exist.", UPSTREAM_AUTHOR),
            SS_LEFT, 0, 411, 16, y + 30, 438, 36,
        );
        child(dlg, app, "STATIC", UPSTREAM_AUTHOR_URL, SS_LEFT | SS_NOTIFY, 0, ID_LINK_AUTHOR, 32, y + 68, 422, 18);
        child(dlg, app, "STATIC", t("GitHub Release Tracker (Rust edition), the app this one is based on:"), SS_LEFT, 0, 412, 16, y + 94, 438, 18);
        child(dlg, app, "STATIC", UPSTREAM_RUST_URL, SS_LEFT | SS_NOTIFY, 0, ID_LINK_RUST, 32, y + 114, 422, 18);
        child(dlg, app, "STATIC", t("GitHub Release Tracker (Python / tkinter), the original version:"), SS_LEFT, 0, 413, 16, y + 140, 438, 18);
        child(dlg, app, "STATIC", UPSTREAM_PYTHON_URL, SS_LEFT | SS_NOTIFY, 0, ID_LINK_PY, 32, y + 160, 422, 18);
        child(
            dlg, app, "STATIC",
            &format!(
                "MIT License. Copyright (c) 2026 {}; modifications copyright (c) 2026 {}. Built with Rust, serde, serde_json and windows-sys.",
                UPSTREAM_AUTHOR, APP_AUTHOR
            ),
            SS_LEFT, 0, ID_NOTE, 16, y + 190, 438, 36,
        );
        child(dlg, app, "BUTTON", t("Copy version"), WS_TABSTOP | BS_PUSHBUTTON as u32, 0, ID_COPYVER, 470 - 16 - 84 - 8 - 96, y + 238, 96, 28);
        child(dlg, app, "BUTTON", t("Close"), WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, ID_CLOSE, 470 - 16 - 84, y + 238, 84, 28);
        run_modal(parent, dlg, &st, app);
    }
}

fn is_link(id: i32) -> bool {
    matches!(id, ID_LINK | ID_LINK_AUTHOR | ID_LINK_RUST | ID_LINK_PY)
}

unsafe fn text_of(h: HWND) -> String {
    let n = GetWindowTextLengthW(h) as usize;
    let mut buf = vec![0u16; n + 2];
    GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    from_wide_buf(&buf)
}

/// The one text box of a dialog (the token in Settings, the name in "New category").
unsafe fn main_edit(hwnd: HWND) -> HWND {
    let e = GetDlgItem(hwnd, ID_TOKEN);
    if e.is_null() { GetDlgItem(hwnd, ID_CATNAME) } else { e }
}

unsafe extern "system" fn dlg_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE || msg == WM_CREATE {
        if msg == WM_CREATE {
            let cs = &*(lp as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        }
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let st = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Dlg;
    if st.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let st = &*st;
    let app = &*st.app;
    let p = app.pal();
    match msg {
        WM_ERASEBKGND => {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            if st.brush.get().is_null() {
                st.brush.set(CreateSolidBrush(p.bg));
            }
            FillRect(wp as HDC, &rc, st.brush.get());
            // rounded frame around each text box (the edit controls themselves are borderless)
            for (edit, fr) in [(main_edit(hwnd), token_frame(app)), (GetDlgItem(hwnd, ID_SGDB), sgdb_frame(app))] {
                if edit.is_null() {
                    continue;
                }
                let fill = CreateSolidBrush(p.field);
                let pen = CreatePen(PS_SOLID, 1, if GetFocus() == edit { p.sel_bg } else { p.border });
                let (ob, op) = (SelectObject(wp as HDC, fill as HGDIOBJ), SelectObject(wp as HDC, pen as HGDIOBJ));
                let e = app.s(8);
                RoundRect(wp as HDC, fr.left, fr.top, fr.right, fr.bottom, e, e);
                SelectObject(wp as HDC, ob);
                SelectObject(wp as HDC, op);
                DeleteObject(fill as HGDIOBJ);
                DeleteObject(pen as HGDIOBJ);
            }
            1
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            for (edit, fr) in [(main_edit(hwnd), token_frame(app)), (GetDlgItem(hwnd, ID_SGDB), sgdb_frame(app))] {
                if !edit.is_null() && x >= fr.left && x < fr.right && y >= fr.top && y < fr.bottom {
                    SetFocus(edit);
                }
            }
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLORDLG => {
            let id = GetDlgCtrlID(lp as HWND);
            SetTextColor(wp as HDC, if id == ID_NOTE || id == ID_SGDB_NOTE { p.sub_fg } else if is_link(id) { p.link } else { p.fg });
            SetBkColor(wp as HDC, p.bg);
            if st.brush.get().is_null() {
                st.brush.set(CreateSolidBrush(p.bg));
            }
            st.brush.get() as LRESULT
        }
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, p.fg);
            SetBkColor(wp as HDC, p.field);
            if st.field.get().is_null() {
                st.field.set(CreateSolidBrush(p.field));
            }
            st.field.get() as LRESULT
        }
        WM_SETCURSOR => {
            if is_link(GetDlgCtrlID(wp as HWND)) {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_COMMAND => {
            let id = loword(wp) as i32;
            if (id == ID_TOKEN || id == ID_CATNAME || id == ID_SGDB) && (hiword(wp) == EN_SETFOCUS || hiword(wp) == EN_KILLFOCUS) {
                let fr = if id == ID_SGDB { sgdb_frame(app) } else { token_frame(app) };
                InvalidateRect(hwnd, &fr, 1);
            }
            match id {
                ID_SAVE | 1 if !GetDlgItem(hwnd, ID_TOKEN).is_null() => {
                    let token = text_of(GetDlgItem(hwnd, ID_TOKEN)).trim().to_string();
                    let sgdb = text_of(GetDlgItem(hwnd, ID_SGDB)).trim().to_string();
                    let launch = SendMessageW(GetDlgItem(hwnd, ID_LAUNCH), BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    let thumbs = SendMessageW(GetDlgItem(hwnd, ID_THUMBS), BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    let appupd = SendMessageW(GetDlgItem(hwnd, ID_APPUPD), BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    let popup = SendMessageW(GetDlgItem(hwnd, ID_POPUP), BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    {
                        let mut d = app.data.borrow_mut();
                        d.settings.token = token.chars().take(200).collect();
                        d.settings.steamgriddb_key = sgdb.chars().take(100).collect();
                        d.settings.check_on_launch = launch;
                        d.settings.thumbnails = thumbs;
                        if appupd && d.settings.no_app_update_check {
                            d.settings.app_update_checked.clear(); // turned on again: look at the next start
                        }
                        d.settings.no_app_update_check = !appupd;
                        d.settings.no_cover_popup = !popup;
                    }
                    if !popup {
                        app.hide_cover();
                    }
                    app.persist();
                    app.thumbs_setting_changed();
                    app.set_status(t("Settings saved."));
                    st.save.set(true);
                    st.done.set(true);
                }
                ID_CATOK | 1 if !GetDlgItem(hwnd, ID_CATNAME).is_null() => {
                    *st.value.borrow_mut() = Some(text_of(GetDlgItem(hwnd, ID_CATNAME)));
                    st.done.set(true);
                }
                ID_CANCEL | 2 | ID_CLOSE => st.done.set(true),
                1 => st.done.set(true), // Enter in About
                ID_ABOUT => show_about(app, hwnd),
                ID_COPYVER => {
                    let ver = format!("{} v{}", APP_NAME, APP_VERSION);
                    copy_to_clipboard(hwnd, &ver);
                    app.set_status(&tr!("Copied: {}", ver));
                }
                ID_LINK => shell_open(REPO_URL),
                ID_LINK_AUTHOR => shell_open(UPSTREAM_AUTHOR_URL),
                ID_LINK_RUST => shell_open(UPSTREAM_RUST_URL),
                ID_LINK_PY => shell_open(UPSTREAM_PYTHON_URL),
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            st.done.set(true);
            0
        }
        WM_DESTROY => {
            for b in [st.brush.replace(null_mut()), st.field.replace(null_mut())] {
                if !b.is_null() {
                    DeleteObject(b as HGDIOBJ);
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
