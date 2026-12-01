//! The main window: toolbar, list view, status bar, dark/light theme, DPI scaling.

mod grid;

use crate::dialogs;
use crate::http::WinHttpNet;
use crate::winutil::*;
use crate::APP;
use kz_release_tracker::*;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::GetFileAttributesW;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

// control ids
pub const ID_ENTRY: i32 = 101;
pub const ID_ADD: i32 = 102;
pub const ID_CHECK: i32 = 103;
pub const ID_SEEN: i32 = 104;
pub const ID_OPEN: i32 = 105;
pub const ID_REMOVE: i32 = 106;
pub const ID_SETTINGS: i32 = 107;
pub const ID_THEME: i32 = 108;
pub const ID_EXPORT: i32 = 109;
pub const ID_IMPORT: i32 = 110;
pub const ID_LIST: i32 = 111;
pub const ID_STATUS: i32 = 112;
pub const ID_LABEL: i32 = 113;
pub const ID_PENCIL: i32 = 114;
pub const ID_CATEGORY: i32 = 115;
pub const ID_TABS: i32 = 116;
pub const ID_SYSTEM: i32 = 117;
pub const ID_SEARCH: i32 = 118;
pub const ID_SEEN_ALL: i32 = 119;
pub const ID_LANG: i32 = 120;
pub const ID_VIEW: i32 = 121;
pub const ID_GRID: i32 = 122;
const TIMER_PENCIL: usize = 77;
const TIMER_COVER: usize = 78;
const COVER_DELAY_MS: u128 = 450; // the mouse must rest this long on a row before its cover appears
const G_EDIT: u16 = 0xE70F;
// popup menu ids
const M_OPEN: u32 = 201;
const M_REPO: u32 = 202;
const M_SEEN: u32 = 203;
const M_RENAME: u32 = 204;
const M_RESET: u32 = 205;
const M_PRE: u32 = 206;
const M_REMOVE: u32 = 207;
const M_COPY: u32 = 208;
const M_COVER: u32 = 209;
const M_COVER_CLEAR: u32 = 210;
const M_COVER_FIND: u32 = 211;
const M_NOTES: u32 = 212;
const M_COVER_PICK_BASE: u32 = 4000; // + index in the list of versions offered
const M_CAT_NONE: u32 = 230;
const M_TAB_DELETE: u32 = 232;
const M_CAT_PROMPT: u32 = 233;
const M_CAT_BASE: u32 = 1000; // + index in the category list
const M_SEARCH_BASE: u32 = 2000; // + index in the search results
const M_LANG_BASE: u32 = 3000; // + index in LANGS
const BADGE_RED: u32 = 0x0030_3BFF; // #FF3B30, the red of an iOS badge (COLORREF is 0x00BBGGRR)
// private window messages
const WM_JOB: u32 = WM_APP + 1;
const WM_RELAYOUT: u32 = WM_APP + 2;
const WM_RENAMED: u32 = WM_APP + 3;
const WM_TRACKED: u32 = WM_APP + 4;
const WM_STARTUP: u32 = WM_APP + 5;

const COLS: [(&str, &str); 6] = [
    ("name", "Project"),
    ("repo", "Repository"),
    ("release", "Current release"),
    ("published", "Published"),
    ("status", "Status"),
    ("checked", "Last checked"),
];

// Segoe MDL2 Assets glyphs (present on Windows 10 and 11)
const G_REFRESH: u16 = 0xE72C;
const G_CHECKLIST: u16 = 0xE9D5; // list with check marks
const G_EYE: u16 = 0xE73A; // checkbox with a check mark (was an eye)
const G_OPEN: u16 = 0xE8A7;
const G_TRASH: u16 = 0xE74D;
const G_GEAR: u16 = 0xE713;
const G_PLUS: u16 = 0xE710;
const G_IMPORT: u16 = 0xE896;
const G_EXPORT: u16 = 0xE898;
const G_TAG: u16 = 0xE8EC;
const G_SEARCH: u16 = 0xE721;
const G_MOON: u16 = 0xE708;
const G_SUN: u16 = 0xE706;
const G_NEON: u16 = 0xE945; // lightning bolt
const G_GRID: u16 = 0xE80A; // four squares
const G_LIST: u16 = 0xE8FD; // bulleted list

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub fg: u32,
    pub field: u32,
    pub sel_bg: u32,
    pub sel_fg: u32,
    pub btn_bg: u32,
    pub btn_active: u32,
    pub border: u32,
    pub update_bg: u32,
    pub update_fg: u32,
    pub error_fg: u32,
    pub none_fg: u32,
    pub sub_fg: u32,
    pub line: u32,
    pub link: u32,
    pub head_bg: u32,
    /// The Neon theme: shapes with glow and gradients instead of plain boxes.
    pub neon: bool,
    /// The two glow colours of the Neon theme (the plain themes use their highlight colour for both).
    pub accent: u32,
    pub accent2: u32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: hex(0x202124), fg: hex(0xe8eaed), field: hex(0x2b2d31), sel_bg: hex(0x2f6fbf), sel_fg: hex(0xffffff),
            btn_bg: hex(0x3a3d42), btn_active: hex(0x4a4d52), border: hex(0x4a4d52), update_bg: hex(0x4d4210),
            update_fg: hex(0xffe9a6), error_fg: hex(0xff8a80), none_fg: hex(0x9aa0a6), sub_fg: hex(0x9aa0a6),
            line: hex(0x3d4046), link: hex(0x4da3ff), head_bg: hex(0x33363b),
            neon: false, accent: hex(0x2f6fbf), accent2: hex(0x2f6fbf),
        }
    } else {
        Palette {
            bg: hex(0xf3f3f3), fg: hex(0x1b1b1b), field: hex(0xffffff), sel_bg: hex(0x0078d4), sel_fg: hex(0xffffff),
            btn_bg: hex(0xe1e1e1), btn_active: hex(0xd0d0d0), border: hex(0xbdbdbd), update_bg: hex(0xfff3cd),
            update_fg: hex(0x1b1b1b), error_fg: hex(0xb00020), none_fg: hex(0x777777), sub_fg: hex(0x666666),
            line: hex(0xd4d4d4), link: hex(0x0b57d0), head_bg: hex(0xe5e5e5),
            neon: false, accent: hex(0x0078d4), accent2: hex(0x0078d4),
        }
    }
}

/// Deep blue-black with cyan and magenta light.
pub fn palette_neon() -> Palette {
    Palette {
        bg: hex(0x070912), fg: hex(0xe9edff), field: hex(0x0d1024), sel_bg: hex(0x3a1747), sel_fg: hex(0xffffff),
        btn_bg: hex(0x12162d), btn_active: hex(0x1d2347), border: hex(0x2f3768), update_bg: hex(0x180f2b),
        update_fg: hex(0xff7be8), error_fg: hex(0xff6b6b), none_fg: hex(0x6b7399), sub_fg: hex(0x8b93c4),
        line: hex(0x1b2142), link: hex(0x19f0ff), head_bg: hex(0x0a0d1c),
        neon: true, accent: hex(0x19f0ff), accent2: hex(0xff3ddb),
    }
}

/// What a list row says about its project (the Neon theme draws each differently).
#[derive(Clone, Copy, PartialEq)]
enum RowKind {
    Plain,
    Update,
    UpToDate,
    NoRelease,
    Error,
}

const OK_GREEN: u32 = 0x00A8_F04D; // #4DF0A8 as a COLORREF

#[derive(Clone, Copy)]
struct Ctl {
    label: HWND,
    entry: HWND,
    combo: HWND,
    tabs: HWND,
    list: HWND,
    grid: HWND,
    header: HWND,
    status: HWND,
    tip: HWND,
}

#[derive(Clone, Copy)]
pub struct Fonts {
    pub ui: HFONT,
    pub bold: HFONT,
    pub icon: HFONT,
    pub badge: HFONT,
    /// Neon list rows: a size up, for readability.
    pub row: HFONT,
    pub row_bold: HFONT,
}

#[derive(Clone, Copy)]
struct Brushes {
    bg: HBRUSH,
    field: HBRUSH,
}

/// A project found by the add thread, with the name suggested from its text and the category chosen
/// when the button was pressed.
pub struct Added {
    info: RepoInfo,
    latest: Option<Release>,
    name: Option<String>,
    category: String,
}

pub enum Job {
    Search { query: String, hits: Vec<SearchHit>, problems: Vec<String> },
    Added(Result<Added, String>),
    Checked { results: Vec<(String, Option<Release>, Option<String>)>, rate: Option<i64> },
    /// One picture arrived (project key, the picture).
    Thumb(String, Pixmap),
    /// The picture download is over.
    ThumbsDone { ok: usize, missing: usize },
    /// A search for covers is over.
    Covers(CoverReport),
    /// The look for a newer version of this app is over (None = up to date or no answer).
    AppUpdate(Option<Release>),
    /// README and release info saved: how many projects, how many READMEs, the folder, the first error.
    Notes { projects: usize, readmes: usize, folder: Option<PathBuf>, error: Option<String> },
}

/// What a search for covers found, for the status line (or the menu of versions to choose from).
#[derive(Default)]
pub struct CoverReport {
    found: Vec<String>, // keys of the projects that got a cover
    already: usize,
    no_system: usize,
    not_found: usize,
    failed: usize,
    first_error: Option<String>,
    /// The name of the project, when the search was for one project.
    single: Option<String>,
    /// Versions to choose from: project key, name, and the label and source of each.
    choose: Option<(String, String, Vec<(String, CoverSource)>)>,
}

/// Where a cover can be had.
#[derive(Clone)]
enum CoverSource {
    /// A file of a Libretro archive (archive, file name).
    Libretro(&'static str, String),
    /// The grids of a SteamGridDB game.
    Grid(u64),
}

fn fetch_source(net: &WinHttpNet, key: &str, src: &CoverSource) -> Result<Vec<u8>, GitHubError> {
    match src {
        CoverSource::Libretro(system, file) => download_cover(net, system, file),
        CoverSource::Grid(id) => download_grid(net, key, *id),
    }
}

pub struct App {
    pub hinst: HINSTANCE,
    pub hwnd: Cell<HWND>,
    ctl: Cell<Ctl>,
    pub data: RefCell<Data>,
    view: RefCell<Vec<usize>>,
    pub dark: Cell<bool>,
    pub dpi: Cell<u32>,
    pub fonts: Cell<Fonts>,
    brushes: Cell<Brushes>,
    busy: Cell<bool>,
    suppress: Cell<bool>,
    col_base: RefCell<Vec<i32>>, // preferred widths at 96 DPI
    net: Arc<WinHttpNet>,
    data_path: PathBuf,
    sort_col: RefCell<String>,
    sort_asc: Cell<bool>,
    tip_text: RefCell<Vec<u16>>,
    pending_rename: RefCell<Option<(String, String)>>,
    status_text: RefCell<String>,
    pencil: Cell<HWND>,
    pencil_row: Cell<isize>,
    entry_frame: Cell<RECT>,
    neon: Cell<bool>,                    // the Neon theme (dark is also set then)
    fx_cache: RefCell<std::collections::HashMap<String, Pixmap>>, // shapes already computed
    thumbs: RefCell<std::collections::HashMap<String, Pixmap>>, // pictures by project key
    thumbs_tried: RefCell<std::collections::HashSet<String>>,   // projects already tried this run
    covers: RefCell<std::collections::HashMap<String, Option<Pixmap>>>, // covers by project key (None = none)
    cover_wnd: Cell<HWND>,                // the popup that shows a cover
    cover_row: Cell<isize>,               // the row the mouse rests on (-1 = none)
    cover_since: Cell<Option<std::time::Instant>>,
    cover_shown: Cell<bool>,
    cover_cache_key: RefCell<String>,     // fx_cache key of the picture the popup shows
    cover_busy: Cell<bool>,               // a search for covers is running
    notes_busy: Cell<bool>,               // README / release info being saved
    grid_mode: Cell<bool>,                // the grid is shown instead of the list
    grid_scroll: Cell<i32>,               // how far the grid is scrolled, in pixels
    grid_hot: Cell<isize>,                // the tile under the mouse
    grid_focus: Cell<isize>,              // the tile with the keyboard focus
    grid_anchor: Cell<isize>,             // where a Shift selection starts
    cover_card: RefCell<Option<(String, String, Rgb)>>, // name, system and colour of the card shown when there is no cover
    row_il: Cell<isize>,                 // image list that sets the height of the list rows (Neon)
    list_rect: Cell<RECT>,               // where the list is, for the rounded panel around it (Neon)
    cat_filter: RefCell<Option<String>>, // the selected tab: None = All
    tab_hot: Cell<isize>,
    tab_scroll: Cell<i32>,
    tab_gutter: Cell<i32>, // width of each scroll arrow of the tab strip; 0 while every tab fits
}

fn null_ctl() -> Ctl {
    Ctl { label: null_mut(), entry: null_mut(), combo: null_mut(), tabs: null_mut(), list: null_mut(), grid: null_mut(), header: null_mut(), status: null_mut(), tip: null_mut() }
}

fn data_file() -> PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from("."));
    // Portable first: next to the exe. If that folder is read-only, use %APPDATA%.
    let probe = exe_dir.join(format!(".write_test_{}", std::process::id()));
    if std::fs::write(&probe, b"x").is_ok() {
        let _ = std::fs::remove_file(&probe);
        return exe_dir.join("projects.json");
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let appdata = PathBuf::from(appdata);
        let d = appdata.join("KZReleaseTracker");
        if std::fs::create_dir_all(&d).is_ok() {
            let file = d.join("projects.json");
            // the list kept by GitHub Release Tracker, the app this one descends from, comes along
            let old = appdata.join("GitHubReleaseTracker").join("projects.json");
            if !file.exists() && old.exists() {
                let _ = std::fs::copy(&old, &file);
            }
            return file;
        }
    }
    exe_dir.join("projects.json")
}

fn load_data(path: &PathBuf) -> Data {
    match std::fs::read_to_string(path) {
        Ok(text) => parse_data(&text).unwrap_or_else(|| {
            let mut bak = path.clone().into_os_string();
            bak.push(".bak");
            let _ = std::fs::rename(path, PathBuf::from(bak));
            Data::default()
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data::default(),
        Err(_) => {
            let mut bak = path.clone().into_os_string();
            bak.push(".bak");
            let _ = std::fs::rename(path, PathBuf::from(bak));
            Data::default()
        }
    }
}

fn write_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, text.as_bytes())?;
    std::fs::rename(&tmp, path)
}

#[allow(dead_code)]
fn system_dark() -> bool {
    use windows_sys::Win32::System::Registry::*;
    unsafe {
        let mut v: u32 = 1;
        let mut sz = 4u32;
        let r = RegGetValueW(
            HKEY_CURRENT_USER,
            w("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
            w("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut v as *mut u32 as *mut c_void,
            &mut sz,
        );
        r == 0 && v == 0
    }
}

/// A palette colour for the shape renderer.
fn rgb(c: u32) -> Rgb {
    rgb_from_colorref(c)
}

fn colorref_of(c: Rgb) -> u32 {
    c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16
}

/// `a` moved a fraction `t` of the way towards `b`, as a COLORREF.
fn mix_colorref(a: Rgb, b: Rgb, t: f32) -> u32 {
    let m = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    colorref_of(Rgb(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2)))
}

/// Blend a premultiplied pixel buffer onto a device context with its top left corner at (x, y).
unsafe fn blend_pixmap(hdc: HDC, x: i32, y: i32, pm: &Pixmap) {
    if pm.w == 0 || pm.h == 0 {
        return;
    }
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = pm.w as i32;
    bi.bmiHeader.biHeight = -(pm.h as i32); // top-down
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut c_void = null_mut();
    let dib = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if dib.is_null() || bits.is_null() {
        return;
    }
    std::ptr::copy_nonoverlapping(pm.px.as_ptr(), bits as *mut u32, pm.w * pm.h);
    let mem = CreateCompatibleDC(hdc);
    let old = SelectObject(mem, dib as HGDIOBJ);
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    AlphaBlend(hdc, x, y, pm.w as i32, pm.h as i32, mem, 0, 0, pm.w as i32, pm.h as i32, blend);
    SelectObject(mem, old);
    DeleteDC(mem);
    DeleteObject(dib as HGDIOBJ);
}

pub fn make_font(face: &str, pt: i32, weight: i32, dpi: u32) -> HFONT {
    unsafe { CreateFontW(-(pt * dpi as i32 / 72), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, w(face).as_ptr()) }
}

impl App {
    pub fn new(hinst: HINSTANCE) -> App {
        let data_path = data_file();
        let data = load_data(&data_path);
        let (dark, neon) = match data.settings.theme.as_str() {
            "neon" => (true, true),
            "dark" => (true, false),
            "light" => (false, false),
            _ => (true, true), // no choice made yet: Neon
        };
        // the saved choice, else the language of Windows (Italian, Spanish; English for anything else)
        let language = Lang::from_code(&data.settings.language).unwrap_or_else(|| Lang::from_langid(unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }));
        set_lang(language);
        let sort_col = data.settings.sort_col.clone();
        let sort_asc = data.settings.sort_asc;
        let grid_view = data.settings.grid_view;
        App {
            hinst,
            hwnd: Cell::new(null_mut()),
            ctl: Cell::new(null_ctl()),
            data: RefCell::new(data),
            view: RefCell::new(Vec::new()),
            dark: Cell::new(dark),
            dpi: Cell::new(96),
            fonts: Cell::new(Fonts { ui: null_mut(), bold: null_mut(), icon: null_mut(), badge: null_mut(), row: null_mut(), row_bold: null_mut() }),
            brushes: Cell::new(Brushes { bg: null_mut(), field: null_mut() }),
            busy: Cell::new(false),
            suppress: Cell::new(false),
            col_base: RefCell::new(COL_BASE.to_vec()),
            net: Arc::new(WinHttpNet::new()),
            data_path,
            sort_col: RefCell::new(sort_col),
            sort_asc: Cell::new(sort_asc),
            tip_text: RefCell::new(w("")),
            pending_rename: RefCell::new(None),
            status_text: RefCell::new(String::new()),
            pencil: Cell::new(null_mut()),
            pencil_row: Cell::new(-1),
            entry_frame: Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }),
            neon: Cell::new(neon),
            fx_cache: RefCell::new(std::collections::HashMap::new()),
            thumbs: RefCell::new(std::collections::HashMap::new()),
            thumbs_tried: RefCell::new(std::collections::HashSet::new()),
            covers: RefCell::new(std::collections::HashMap::new()),
            cover_wnd: Cell::new(null_mut()),
            cover_row: Cell::new(-1),
            cover_since: Cell::new(None),
            cover_shown: Cell::new(false),
            cover_cache_key: RefCell::new(String::new()),
            cover_busy: Cell::new(false),
            notes_busy: Cell::new(false),
            grid_mode: Cell::new(grid_view),
            grid_scroll: Cell::new(0),
            grid_hot: Cell::new(-1),
            grid_focus: Cell::new(-1),
            grid_anchor: Cell::new(-1),
            cover_card: RefCell::new(None),
            row_il: Cell::new(0),
            list_rect: Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }),
            cat_filter: RefCell::new(None),
            tab_hot: Cell::new(-1),
            tab_scroll: Cell::new(0),
            tab_gutter: Cell::new(0),
        }
    }

    pub fn pal(&self) -> Palette {
        if self.neon.get() {
            palette_neon()
        } else {
            palette(self.dark.get())
        }
    }

    /// A rounded box with optional border, fill and glow, blended onto `hdc`. `rc` is the box itself;
    /// `margin` is the room around it that the glow may use.
    unsafe fn neon_box(&self, hdc: HDC, rc: RECT, margin: i32, radius: i32, st: &Style) {
        let w = (rc.right - rc.left + 2 * margin).max(1) as usize;
        let h = (rc.bottom - rc.top + 2 * margin).max(1) as usize;
        // the same shape is asked for again and again (rows, tabs, badges): compute it once
        let key = format!("{}x{}:{}:{}:{:?}", w, h, margin, radius, st);
        let mut cache = self.fx_cache.borrow_mut();
        if cache.len() > 400 {
            cache.clear();
        }
        let pm = cache.entry(key).or_insert_with(|| render_box(w, h, margin as f32, radius as f32, st));
        blend_pixmap(hdc, rc.left - margin, rc.top - margin, pm);
    }

    pub fn s(&self, v: i32) -> i32 {
        v * self.dpi.get() as i32 / 96
    }

    // ------------------------------------------------------------------ window
    pub fn create_main_window(&self) -> bool {
        unsafe {
            let class = w("GRT_MainWindow");
            let icon = LoadIconW(self.hinst, int_resource(1));
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0, // no CS_HREDRAW/CS_VREDRAW: controls are laid out by hand, a full repaint per resize step is wasted work
                lpfnWndProc: Some(main_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: self.hinst,
                hIcon: icon,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
                hIconSm: icon,
            };
            RegisterClassExW(&wc);
            let title = format!("{} v{}", APP_NAME, APP_VERSION);
            let hwnd = CreateWindowExW(
                0, class.as_ptr(), w(&title).as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                CW_USEDEFAULT, CW_USEDEFAULT, 1260, 600, null_mut(), null_mut(), self.hinst, null(),
            );
            if hwnd.is_null() {
                return false;
            }
            // Start size: wide enough for every column, never bigger than the screen; centered.
            let dpi = self.dpi.get() as i32;
            let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let mut rc = RECT { left: 0, top: 0, right: 1260 * dpi / 96, bottom: 560 * dpi / 96 };
            AdjustWindowRectExForDpi(&mut rc, WS_OVERLAPPEDWINDOW, 0, 0, dpi as u32);
            let (mut ww, mut wh) = (rc.right - rc.left, rc.bottom - rc.top);
            ww = ww.min(sw - 40);
            wh = wh.min(sh - 80);
            SetWindowPos(hwnd, null_mut(), ((sw - ww) / 2).max(0), ((sh - wh) / 3).max(0), ww, wh, SWP_NOZORDER);
            ShowWindow(hwnd, SW_SHOWNORMAL);
            UpdateWindow(hwnd);
            PostMessageW(hwnd, WM_STARTUP, 0, 0);
            true
        }
    }

    pub fn pre_translate(&self, msg: &MSG) -> bool {
        unsafe {
            let main = self.hwnd.get();
            if main.is_null() {
                return false;
            }
            let ctl = self.ctl.get();
            let focus = GetFocus();
            // The rename box lives inside the list view: it must get Enter/Esc itself.
            if !focus.is_null() && GetParent(focus) == ctl.list {
                return false;
            }
            if msg.hwnd == main || IsChild(main, msg.hwnd) != 0 {
                return IsDialogMessageW(main, msg) != 0;
            }
            false
        }
    }

    fn on_create(&self, hwnd: HWND) {
        unsafe {
            self.hwnd.set(hwnd);
            let d = GetDpiForWindow(hwnd);
            self.dpi.set(if d == 0 { 96 } else { d });
            self.make_fonts();
            let hi = self.hinst;
            let mk = |class: &str, text: &str, style: u32, ex: u32, id: i32| -> HWND {
                CreateWindowExW(ex, w(class).as_ptr(), w(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, 0, 0, 10, 10, hwnd, id as usize as HMENU, hi, null())
            };
            let label = mk("STATIC", t("Project (repo URL or owner/repo):"), SS_LEFT | SS_CENTERIMAGE, 0, ID_LABEL);
            let entry = mk("EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, ID_ENTRY);
            // editable drop-down: pick a known category or type a new one
            let combo = mk("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWN as u32 | CBS_AUTOHSCROLL as u32, 0, ID_CATEGORY);
            let tabs = mk("STATIC", "", SS_NOTIFY, 0, ID_TABS);
            for (id, _) in BUTTONS {
                mk("BUTTON", button_label(id), WS_TABSTOP | BS_OWNERDRAW as u32, 0, id);
            }
            let list = mk(
                "SysListView32", "",
                WS_TABSTOP | WS_CLIPSIBLINGS | LVS_REPORT | LVS_OWNERDATA | LVS_SHOWSELALWAYS | LVS_EDITLABELS,
                0, ID_LIST,
            );
            let status = mk("STATIC", t("Add a project to get started."), SS_LEFT | SS_CENTERIMAGE | SS_NOTIFY | SS_ENDELLIPSIS, 0, ID_STATUS);
            let tip = CreateWindowExW(
                WS_EX_TOPMOST, w("tooltips_class32").as_ptr(), null(), WS_POPUP | TTS_NOPREFIX | TTS_ALWAYSTIP,
                CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, hwnd, null_mut(), hi, null(),
            );
            SendMessageW(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP) as isize);
            let header = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
            let grid = {
                let class = w("KZ_Grid");
                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    style: CS_DBLCLKS,
                    lpfnWndProc: Some(grid::grid_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hi,
                    hIcon: null_mut(),
                    hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                    hbrBackground: null_mut(),
                    lpszMenuName: null(),
                    lpszClassName: class.as_ptr(),
                    hIconSm: null_mut(),
                };
                RegisterClassExW(&wc);
                CreateWindowExW(0, class.as_ptr(), null(), WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | WS_VSCROLL, 0, 0, 10, 10, hwnd, ID_GRID as usize as HMENU, hi, null())
            };
            self.ctl.set(Ctl { label, entry, combo, tabs, list, grid, header, status, tip });
            SendMessageW(combo, CB_SETCUEBANNER, 0, w(t("Category (optional)")).as_ptr() as isize);
            SendMessageW(combo, CB_LIMITTEXT, MAX_CATEGORY_LEN, 0);
            windows_sys::Win32::UI::Shell::SetWindowSubclass(tabs, Some(tabs_sub), 3, 0);
            windows_sys::Win32::UI::Shell::SetWindowSubclass(combo, Some(combo_sub), 4, 0);
            for i in 0..COLS.len() {
                let mut text = w(col_title(i));
                let mut col: LVCOLUMNW = std::mem::zeroed();
                col.mask = LVCF_TEXT | LVCF_WIDTH | LVCF_FMT;
                col.fmt = LVCFMT_LEFT;
                col.cx = self.s(COL_BASE[i]);
                col.pszText = text.as_mut_ptr();
                SendMessageW(list, LVM_INSERTCOLUMNW, i, &col as *const LVCOLUMNW as isize);
            }
            SendMessageW(entry, EM_SETLIMIT, 300, 0);
            // hover pencil (rename): a small owner-drawn button that floats over the list
            let pencil = mk("BUTTON", "", BS_OWNERDRAW as u32 | WS_CLIPSIBLINGS, 0, ID_PENCIL);
            ShowWindow(pencil, SW_HIDE);
            self.pencil.set(pencil);
            windows_sys::Win32::UI::Shell::SetWindowSubclass(list, Some(list_sub), 1, 0);
            windows_sys::Win32::UI::Shell::SetWindowSubclass(header, Some(header_sub), 2, 0);
            // tooltip for the icon-only theme button
            let mut ti: TTTOOLINFOW = std::mem::zeroed();
            ti.cbSize = std::mem::size_of::<TTTOOLINFOW>() as u32;
            ti.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
            ti.hwnd = hwnd;
            ti.uId = GetDlgItem(hwnd, ID_THEME) as usize;
            ti.lpszText = -1isize as *mut u16; // LPSTR_TEXTCALLBACK
            SendMessageW(tip, TTM_ADDTOOLW, 0, &ti as *const TTTOOLINFOW as isize);
            for id in [ID_LANG, ID_EXPORT, ID_IMPORT, ID_VIEW] {
                ti.uId = GetDlgItem(hwnd, id) as usize;
                SendMessageW(tip, TTM_ADDTOOLW, 0, &ti as *const TTTOOLINFOW as isize);
            }
            self.apply_fonts();
            self.apply_theme();
            self.update_headings();
            self.refresh_categories();
            self.render();
            self.layout();
            self.apply_view(false);
        }
    }

    fn make_fonts(&self) {
        let dpi = self.dpi.get();
        let old = self.fonts.get();
        self.fonts.set(Fonts { ui: make_font("Segoe UI", 9, 400, dpi), bold: make_font("Segoe UI", 9, 700, dpi), icon: make_font("Segoe MDL2 Assets", 10, 400, dpi), badge: make_font("Segoe UI", 8, 700, dpi), row: make_font("Segoe UI", 10, 400, dpi), row_bold: make_font("Segoe UI", 10, 700, dpi) });
        unsafe {
            for f in [old.ui, old.bold, old.icon, old.badge, old.row, old.row_bold] {
                if !f.is_null() {
                    DeleteObject(f as HGDIOBJ);
                }
            }
        }
    }

    fn apply_fonts(&self) {
        unsafe {
            let (f, c) = (self.fonts.get(), self.ctl.get());
            for h in [c.label, c.entry, c.combo, c.list, c.status] {
                SendMessageW(h, WM_SETFONT, f.ui as usize, 1);
            }
            // the selection field of the category box is as tall as the repo box next to it
            SendMessageW(c.combo, CB_SETITEMHEIGHT, usize::MAX, (self.s(28) - 4) as isize);
            // The list view hands its font to the header; set the bold one afterwards.
            SendMessageW(c.header, WM_SETFONT, f.bold as usize, 1);
        }
        self.refresh_list_layout();
    }

    // ------------------------------------------------------------------ theme
    pub fn apply_theme(&self) {
        unsafe {
            let (p, c) = (self.pal(), self.ctl.get());
            let old = self.brushes.get();
            self.brushes.set(Brushes { bg: CreateSolidBrush(p.bg), field: CreateSolidBrush(p.field) });
            for b in [old.bg, old.field] {
                if !b.is_null() {
                    DeleteObject(b as HGDIOBJ);
                }
            }
            let dark = self.dark.get();
            SendMessageW(c.list, LVM_SETBKCOLOR, 0, p.field as isize);
            self.grid_invalidate();
            SendMessageW(c.list, LVM_SETTEXTCOLOR, 0, p.fg as isize);
            SendMessageW(c.list, LVM_SETTEXTBKCOLOR, 0, p.field as isize);
            SetWindowTheme(c.list, w(if dark { "DarkMode_Explorer" } else { "Explorer" }).as_ptr(), null());
            SetWindowTheme(c.header, w("").as_ptr(), w("").as_ptr()); // the header is drawn by header_draw()
            // the category box and its drop-down list follow the theme too
            SetWindowTheme(c.combo, if dark { w("DarkMode_CFD").as_ptr() } else { null() }, null());
            let mut info: COMBOBOXINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<COMBOBOXINFO>() as u32;
            if SendMessageW(c.combo, CB_GETCOMBOBOXINFO, 0, &mut info as *mut COMBOBOXINFO as isize) != 0 && !info.hwndList.is_null() {
                SetWindowTheme(info.hwndList, if dark { w("DarkMode_Explorer").as_ptr() } else { null() }, null());
            }
            self.set_titlebar(self.hwnd.get(), dark);
            self.apply_row_height();
            self.refresh_list_layout();
            RedrawWindow(self.hwnd.get(), null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME);
        }
    }

    /// Neon rows are tall and airy. A list view takes its row height from its image list, so an empty
    /// image list of the wanted height does the job; other themes keep the normal height.
    unsafe fn apply_row_height(&self) {
        let c = self.ctl.get();
        if c.list.is_null() {
            return;
        }
        let old = self.row_il.get();
        // taller rows in Neon, and whenever pictures are shown
        let new = if self.neon.get() || self.thumbs_on() { ImageList_Create(1, self.s(34), ILC_COLOR32, 1, 1) } else { 0 };
        SendMessageW(c.list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, new);
        self.row_il.set(new);
        if old != 0 {
            ImageList_Destroy(old);
        }
    }

    /// The list view only re-measures its header on a size change; nudge it after the header's
    /// font or theme changed, otherwise the first row can end up under the header.
    fn refresh_list_layout(&self) {
        unsafe {
            let c = self.ctl.get();
            if c.list.is_null() {
                return;
            }
            let mut rc: RECT = std::mem::zeroed();
            GetWindowRect(c.list, &mut rc);
            let mut pt = POINT { x: rc.left, y: rc.top };
            windows_sys::Win32::Graphics::Gdi::ScreenToClient(self.hwnd.get(), &mut pt);
            let (wd, ht) = (rc.right - rc.left, rc.bottom - rc.top);
            MoveWindow(c.list, pt.x, pt.y, wd + 1, ht, 1);
            MoveWindow(c.list, pt.x, pt.y, wd, ht, 1);
        }
    }

    pub fn set_titlebar(&self, hwnd: HWND, dark: bool) {
        unsafe {
            let v: i32 = dark as i32;
            for attr in [20u32, 19] {
                if DwmSetWindowAttribute(hwnd, attr as _, &v as *const i32 as *const c_void, 4) == 0 {
                    break;
                }
            }
            // Windows 11 lets the title bar take the window's colours; elsewhere this does nothing
            let p = self.pal();
            let (caption, border, text) = if p.neon { (p.bg, p.accent, p.fg) } else { (0xFFFF_FFFF, 0xFFFF_FFFF, 0xFFFF_FFFF) }; // DWMWA_COLOR_DEFAULT
            for (attr, color) in [(35u32, caption), (34, border), (36, text)] {
                DwmSetWindowAttribute(hwnd, attr as _, &color as *const u32 as *const c_void, 4);
            }
        }
    }

    /// The theme after the current one: Light, Dark, Neon, and round again.
    fn next_theme(&self) -> &'static str {
        if self.neon.get() {
            "light"
        } else if self.dark.get() {
            "neon"
        } else {
            "dark"
        }
    }

    fn toggle_theme(&self) {
        let next = self.next_theme();
        self.dark.set(next != "light");
        self.neon.set(next == "neon");
        self.data.borrow_mut().settings.theme = next.into();
        self.persist();
        self.apply_theme();
        self.update_headings();
        self.set_status(match next {
            "neon" => t("Neon mode"),
            "dark" => t("Dark mode"),
            _ => t("Light mode"),
        });
    }

    // ------------------------------------------------------------------ layout
    fn button_width(&self, hdc: HDC, text: &str) -> i32 {
        if text.is_empty() {
            return self.s(36);
        }
        self.s(12 + 16 + 6 + 12) + self.text_width(hdc, text)
    }

    fn text_width(&self, hdc: HDC, text: &str) -> i32 {
        unsafe {
            let old = SelectObject(hdc, self.fonts.get().ui as HGDIOBJ);
            let t = w(text);
            let mut sz = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(hdc, t.as_ptr(), (t.len() - 1) as i32, &mut sz);
            SelectObject(hdc, old);
            sz.cx
        }
    }

    /// (left toolbar buttons, right toolbar buttons) as (id, width), plus the total width needed.
    fn toolbar_plan(&self) -> (Vec<(i32, i32)>, Vec<(i32, i32)>, i32) {
        unsafe {
            let hdc = GetDC(self.hwnd.get());
            let width = |id: i32| -> i32 {
                self.button_width(hdc, button_label(id))
            };
            let left: Vec<(i32, i32)> = [ID_CHECK, ID_SEEN, ID_SEEN_ALL, ID_OPEN, ID_REMOVE, ID_SYSTEM, ID_SEARCH].iter().map(|&i| (i, width(i))).collect();
            let right: Vec<(i32, i32)> = [ID_SETTINGS, ID_EXPORT, ID_IMPORT].iter().map(|&i| (i, width(i))).collect();
            ReleaseDC(self.hwnd.get(), hdc);
            let gap = self.s(8);
            let total = left.iter().chain(right.iter()).map(|b| b.1).sum::<i32>() + gap * 8 + gap * 2 + self.s(20);
            (left, right, total)
        }
    }

    fn layout(&self) {
        unsafe {
            let hwnd = self.hwnd.get();
            if hwnd.is_null() || self.ctl.get().list.is_null() {
                return;
            }
            let c = self.ctl.get();
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            let (cw, ch) = (rc.right, rc.bottom);
            let (m, gap, row_h, btn_h) = (self.s(10), self.s(8), self.s(28), self.s(30));
            let hdc = GetDC(hwnd);
            let label_w = self.text_width(hdc, t("Project (repo URL or owner/repo):")) + self.s(4);
            let add_w = self.button_width(hdc, t("Add project"));
            ReleaseDC(hwnd, hdc);
            // One batched move for every control: a single repaint pass instead of one per control.
            let mut batch = BeginDeferWindowPos(16);
            let mut mv = |h: HWND, x: i32, y: i32, w: i32, hh: i32| {
                if !batch.is_null() {
                    batch = DeferWindowPos(batch, h, null_mut(), x, y, w.max(1), hh.max(1), SWP_NOZORDER | SWP_NOACTIVATE);
                }
            };
            mv(c.label, m, m, label_w, row_h);
            let add = GetDlgItem(hwnd, ID_ADD);
            mv(add, cw - m - add_w, m, add_w, row_h);
            // the category box sits between the repo box and the Add button; its window height also
            // sets how tall the drop-down list may grow
            let combo_w = self.s(170);
            mv(c.combo, cw - m - add_w - gap - combo_w, m, combo_w, row_h + self.s(220));
            // The repo box is a rounded frame drawn by the window (see WM_ERASEBKGND); the real edit
            // control sits inside it, borderless, and takes the same field colour.
            let fr = RECT { left: m + label_w + gap, top: m, right: cw - m - add_w - gap - combo_w - gap, bottom: m + row_h };
            self.entry_frame.set(fr);
            let th = self.s(18).min(row_h - 2);
            mv(c.entry, fr.left + self.s(8), fr.top + (row_h - th) / 2, fr.right - fr.left - 2 * self.s(8), th);
            let y2 = m + row_h + self.s(6);
            let (left, right, _) = self.toolbar_plan();
            let mut x = m;
            for (id, bw) in left {
                mv(GetDlgItem(hwnd, id), x, y2, bw, btn_h);
                x += bw + gap;
            }
            let mut x = cw - m;
            for (id, bw) in right {
                x -= bw;
                mv(GetDlgItem(hwnd, id), x, y2, bw, btn_h);
                x -= gap;
            }
            let status_h = self.s(28);
            // the tab strip exists only while there are categories
            let y3 = y2 + btn_h + self.s(8);
            let tabs_h = if self.categories().is_empty() { 0 } else { self.s(32) };
            ShowWindow(c.tabs, if tabs_h > 0 { SW_SHOWNA } else { SW_HIDE });
            if tabs_h > 0 {
                mv(c.tabs, m, y3, cw - 2 * m, tabs_h);
            }
            let top = y3 + if tabs_h > 0 { tabs_h + self.s(4) } else { 0 };
            mv(c.list, m, top, cw - 2 * m, ch - top - status_h - self.s(2));
            mv(c.grid, m, top, cw - 2 * m, ch - top - status_h - self.s(2));
            let tsz = self.s(28);
            mv(GetDlgItem(hwnd, ID_THEME), cw - m - tsz, ch - status_h + (status_h - tsz) / 2, tsz, tsz);
            let lang_w = self.s(44);
            mv(GetDlgItem(hwnd, ID_LANG), cw - m - tsz - gap - lang_w, ch - status_h + (status_h - tsz) / 2, lang_w, tsz);
            mv(GetDlgItem(hwnd, ID_VIEW), cw - m - tsz - gap - lang_w - gap - tsz, ch - status_h + (status_h - tsz) / 2, tsz, tsz);
            mv(c.status, m, ch - status_h, cw - 2 * m - tsz - gap - lang_w - gap - tsz - gap, status_h);
            if !batch.is_null() {
                EndDeferWindowPos(batch);
            }
            // Neon: the list is a rounded panel; the ring around it is painted by WM_ERASEBKGND
            let (lw, lh) = (cw - 2 * m, ch - top - status_h - self.s(2));
            self.list_rect.set(RECT { left: m, top, right: m + lw, bottom: top + lh });
            if self.neon.get() && lw > 0 && lh > 0 {
                let e = 2 * self.s(11);
                SetWindowRgn(c.list, CreateRoundRectRgn(0, 0, lw + 1, lh + 1, e, e), 1);
                SetWindowRgn(c.grid, CreateRoundRectRgn(0, 0, lw + 1, lh + 1, e, e), 1);
            } else {
                SetWindowRgn(c.list, null_mut(), 1);
                SetWindowRgn(c.grid, null_mut(), 1);
            }
            let g = self.s(10);
            InvalidateRect(hwnd, &RECT { left: m - g, top: top - g, right: m + lw + g, bottom: top + lh + g }, 1);
            // The rounded repo frame is painted by this window, so the old frame (a different width)
            // must be erased explicitly or stale white pieces stay behind while resizing.
            let strip = RECT { left: 0, top: 0, right: cw, bottom: y2 + btn_h + self.s(4) };
            RedrawWindow(hwnd, &strip, null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
            // A STATIC with an ellipsis only repaints the newly exposed part when it grows, which
            // garbles the text; repaint the whole control (and its background) every time.
            RedrawWindow(c.status, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE);
            self.apply_columns();
        }
    }

    fn min_track(&self) -> (i32, i32) {
        unsafe {
            let (_, _, tb) = self.toolbar_plan();
            let mut rc = RECT { left: 0, top: 0, right: tb.max(self.s(700)), bottom: self.s(340) };
            AdjustWindowRectExForDpi(&mut rc, WS_OVERLAPPEDWINDOW, 0, 0, self.dpi.get());
            (rc.right - rc.left, rc.bottom - rc.top)
        }
    }

    /// Resize every column in proportion to the window (same idea as the Python version).
    fn apply_columns(&self) {
        unsafe {
            let c = self.ctl.get();
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(c.list, &mut rc);
            let base: Vec<i32> = self.col_base.borrow().iter().map(|&v| self.s(v)).collect();
            let low: Vec<i32> = COL_MIN.iter().map(|&v| self.s(v)).collect();
            let widths = layout_columns(&base, &low, rc.right);
            let changed: Vec<(usize, i32)> = widths
                .iter()
                .enumerate()
                .filter(|(i, wd)| SendMessageW(c.list, LVM_GETCOLUMNWIDTH, *i, 0) as i32 != **wd)
                .map(|(i, wd)| (i, *wd))
                .collect();
            if changed.is_empty() {
                return; // e.g. only the height changed
            }
            SendMessageW(c.list, WM_SETREDRAW, 0, 0);
            for (i, wd) in changed {
                SendMessageW(c.list, LVM_SETCOLUMNWIDTH, i, wd as isize);
            }
            SendMessageW(c.list, WM_SETREDRAW, 1, 0);
            RedrawWindow(c.list, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN); // paint once, later
        }
    }

    /// The user dragged a column border: the new widths become the preferred ones, and the freed
    /// space goes to the last column so no empty strip is left on the right.
    fn after_track(&self) {
        unsafe {
            let c = self.ctl.get();
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(c.list, &mut rc);
            let low: Vec<i32> = COL_MIN.iter().map(|&v| self.s(v)).collect();
            let mut cur: Vec<i32> = (0..COLS.len()).map(|i| (SendMessageW(c.list, LVM_GETCOLUMNWIDTH, i, 0) as i32).max(low[i])).collect();
            let slack = rc.right - cur.iter().sum::<i32>();
            if slack > 0 {
                *cur.last_mut().unwrap() += slack;
            }
            *self.col_base.borrow_mut() = cur.iter().map(|&v| v * 96 / self.dpi.get() as i32).collect();
            for (i, wd) in cur.iter().enumerate() {
                SendMessageW(c.list, LVM_SETCOLUMNWIDTH, i, *wd as isize);
            }
            InvalidateRect(c.list, null(), 1);
        }
    }

    // ------------------------------------------------------------------ list
    fn selected_keys(&self) -> Vec<String> {
        let c = self.ctl.get();
        let (data, view) = (self.data.borrow(), self.view.borrow());
        let mut out = Vec::new();
        let mut i = -1isize;
        unsafe {
            loop {
                i = SendMessageW(c.list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
                if i < 0 {
                    break;
                }
                if let Some(p) = view.get(i as usize).and_then(|&ix| data.projects.get(ix)) {
                    out.push(project_key(p));
                }
            }
        }
        out
    }

    fn with_selected<R>(&self, f: impl FnOnce(&mut Vec<&mut Project>) -> R) -> R {
        let keys = self.selected_keys();
        let mut data = self.data.borrow_mut();
        let mut sel: Vec<&mut Project> = data.projects.iter_mut().filter(|p| keys.contains(&project_key(p))).collect();
        f(&mut sel)
    }

    /// Call after projects were removed or the whole list was replaced: the old row numbers no
    /// longer match the data, so nothing may be re-selected from them.
    fn forget_view(&self) {
        self.view.borrow_mut().clear();
    }

    pub fn render(&self) {
        unsafe {
            let c = self.ctl.get();
            let keep = self.selected_keys();
            self.suppress.set(true);
            {
                let data = self.data.borrow();
                let order = sort_order(&data.projects, &self.sort_col.borrow(), self.sort_asc.get());
                *self.view.borrow_mut() = filter_order(&data.projects, order, self.cat_filter.borrow().as_deref());
            }
            SendMessageW(c.list, LVM_SETITEMCOUNT, self.view.borrow().len(), LVSICF_NOSCROLL as isize);
            let mut st: LVITEMW = std::mem::zeroed();
            st.stateMask = LVIS_SELECTED;
            st.state = 0;
            SendMessageW(c.list, LVM_SETITEMSTATE, usize::MAX, &st as *const LVITEMW as isize);
            st.state = LVIS_SELECTED;
            {
                let (data, view) = (self.data.borrow(), self.view.borrow());
                for (row, &ix) in view.iter().enumerate() {
                    if keep.contains(&project_key(&data.projects[ix])) {
                        SendMessageW(c.list, LVM_SETITEMSTATE, row, &st as *const LVITEMW as isize);
                    }
                }
            }
            InvalidateRect(c.list, null(), 1);
            InvalidateRect(c.tabs, null(), 1); // the badges follow the data
            self.suppress.set(false);
            self.apply_columns();
            self.grid_update_scroll();
        }
    }

    fn cell_text(&self, row: usize, col: usize) -> String {
        let (data, view) = (self.data.borrow(), self.view.borrow());
        let p = match view.get(row).and_then(|&i| data.projects.get(i)) {
            Some(p) => p,
            None => return String::new(),
        };
        match col {
            0 => display_name(p),
            1 => repo_label(p),
            2 => release_label(p),
            3 => published_label(p),
            4 => status_text(p),
            _ => checked_label(p),
        }
    }

    fn update_headings(&self) {
        unsafe {
            let c = self.ctl.get();
            let col = self.sort_col.borrow().clone();
            for (i, (id, _)) in COLS.iter().enumerate() {
                let mut item: HDITEMW = std::mem::zeroed();
                item.mask = HDI_FORMAT;
                SendMessageW(c.header, HDM_GETITEMW, i, &mut item as *mut HDITEMW as isize);
                item.fmt &= !(HDF_SORTUP | HDF_SORTDOWN);
                item.fmt |= HDF_LEFT;
                if *id == col {
                    item.fmt |= if self.sort_asc.get() { HDF_SORTUP } else { HDF_SORTDOWN };
                }
                SendMessageW(c.header, HDM_SETITEMW, i, &item as *const HDITEMW as isize);
            }
        }
    }

    fn sort_by(&self, col: usize) {
        let id = COLS[col].0;
        if !SORTABLE.contains(&id) {
            return;
        }
        if *self.sort_col.borrow() == id {
            self.sort_asc.set(!self.sort_asc.get());
        } else {
            *self.sort_col.borrow_mut() = id.to_string();
            self.sort_asc.set(id != "published"); // A-Z for names, newest first for dates
        }
        {
            let mut d = self.data.borrow_mut();
            d.settings.sort_col = id.to_string();
            d.settings.sort_asc = self.sort_asc.get();
        }
        self.persist();
        self.update_headings();
        self.render();
    }

    // ------------------------------------------------------------------ status / persistence
    pub fn set_status(&self, text: &str) {
        *self.status_text.borrow_mut() = text.to_string();
        unsafe {
            SetWindowTextW(self.ctl.get().status, w(text).as_ptr());
        }
    }

    pub fn persist(&self) {
        let text = data_to_json(&self.data.borrow());
        if let Err(e) = write_atomic(&self.data_path, &text) {
            message_box(self.hwnd.get(), &tr!("Could not save projects.json:\n{}", e), MB_OK | MB_ICONERROR);
        }
    }

    fn token(&self) -> String {
        self.data.borrow().settings.token.trim().to_string()
    }

    fn on_select(&self) {
        if self.suppress.get() {
            return;
        }
        let keys = self.selected_keys();
        if keys.len() == 1 {
            let text = {
                let d = self.data.borrow();
                d.projects.iter().find(|p| project_key(p) == keys[0]).map(|p| match &p.error {
                    Some(e) => e.clone(),
                    None if p.description.is_empty() => t("No description, website, or topics provided.").to_string(),
                    None => p.description.clone(),
                })
            };
            if let Some(t) = text {
                self.set_status(&t);
            }
        }
    }

    fn set_busy(&self, busy: bool, text: Option<&str>) {
        self.busy.set(busy);
        unsafe {
            for id in [ID_ADD, ID_CHECK, ID_SEARCH] {
                EnableWindow(GetDlgItem(self.hwnd.get(), id), (!busy) as i32);
            }
        }
        if let Some(t) = text {
            self.set_status(t);
        }
    }

    // ------------------------------------------------------------------ actions
    fn add_project(&self) {
        if self.busy.get() {
            return;
        }
        let hwnd = self.hwnd.get();
        let text = unsafe {
            let e = self.ctl.get().entry;
            let n = GetWindowTextLengthW(e) as usize;
            let mut buf = vec![0u16; n + 2];
            GetWindowTextW(e, buf.as_mut_ptr(), buf.len() as i32);
            from_wide_buf(&buf)
        };
        let pref = match parse_project_ref(&text) {
            Some(x) => x,
            None => {
                message_box(
                    hwnd,
                    t("Enter a project URL such as\nhttps://github.com/owner/repo,\nhttps://codeberg.org/owner/repo or https://gitlab.com/group/project\n(any GitLab, Gitea or Forgejo server works), or just owner/repo for GitHub."),
                    MB_OK | MB_ICONERROR,
                );
                return;
            }
        };
        let (owner, repo) = split_path(&pref.segs);
        let shown = if pref.host.is_empty() { format!("{}/{}", owner, repo) } else { format!("{}/{}/{}", host_label(&pref.host), owner, repo) };
        if self.data.borrow().projects.iter().any(|p| project_key(p) == shown.to_lowercase()) {
            message_box(hwnd, &tr!("{} is already in the list.", shown), MB_OK | MB_ICONINFORMATION);
            return;
        }
        let token = self.token();
        let category = self.combo_text(); // read now: the box may change while the thread works
        self.set_busy(true, Some(&tr!("Adding {} ...", shown)));
        let net = self.net.clone();
        let target = hwnd as usize;
        std::thread::spawn(move || {
            if !pref.host.is_empty() {
                // another host: public repositories only, official releases only; no README here, the
                // description is the only text to take a name from
                let result = resolve_project(&*net, &pref.host, pref.kind.as_deref(), &pref.segs, true).map_err(|e| e.to_string());
                let added = result.map(|(info, latest)| {
                    let name = suggest_name(&info.repo, &info.title, &info.description, "");
                    Added { info, latest: Some(latest), name, category }
                });
                post_job(target, Job::Added(added));
                return;
            }
            let result = (|| {
                let latest = get_latest(&*net, &owner, &repo, &token, true).map_err(|e| e.to_string());
                let info = match fetch_repo_info(&*net, &owner, &repo, &token) {
                    Ok(i) => i,
                    Err(GitHubError::NotFound(m)) => return Err(m),
                    // API unavailable (e.g. rate-limited): the release feed is enough.
                    Err(_) => RepoInfo { owner: owner.clone(), repo: repo.clone(), title: repo.clone(), description: String::new(), html_url: format!("https://github.com/{}/{}", owner, repo), host: None, kind: None },
                };
                Ok((info, latest?))
            })();
            let added = result.map(|(info, latest)| {
                // the README is optional: any problem just means no name hint
                let readme = fetch_readme(&*net, &info.owner, &info.repo, &token).unwrap_or_default();
                let name = suggest_name(&info.repo, &info.title, &info.description, &readme);
                Added { info, latest, name, category }
            });
            post_job(target, Job::Added(added));
        });
    }

    fn check_updates(&self) {
        if self.busy.get() {
            return;
        }
        let snapshot: Vec<(String, Option<String>, String, String, bool, String)> = self
            .data
            .borrow()
            .projects
            .iter()
            .map(|p| (p.host.clone().unwrap_or_default(), p.kind.clone(), p.owner.clone(), p.repo.clone(), p.include_prereleases, project_key(p)))
            .collect();
        if snapshot.is_empty() {
            self.set_status(t("Nothing to check - add a project first."));
            return;
        }
        let token = self.token();
        self.set_busy(true, Some(&tr!("Checking {} ...", count(snapshot.len(), t("project"), t("projects")))));
        let net = self.net.clone();
        let target = self.hwnd.get() as usize;
        std::thread::spawn(move || {
            // A few workers take projects from a shared counter, so slow servers do not hold up the rest.
            // A rate limit stops everyone: there is no point continuing.
            use std::sync::atomic::AtomicBool;
            use std::sync::atomic::AtomicUsize;
            use std::sync::Mutex;
            let snapshot = Arc::new(snapshot);
            let next = Arc::new(AtomicUsize::new(0));
            let stop = Arc::new(AtomicBool::new(false));
            let done = Arc::new(Mutex::new(Vec::new()));
            let token = Arc::new(token);
            let workers = snapshot.len().min(6);
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    let (snapshot, next, stop, done, token, net) = (snapshot.clone(), next.clone(), stop.clone(), done.clone(), token.clone(), net.clone());
                    std::thread::spawn(move || loop {
                        if stop.load(Ordering::SeqCst) {
                            break;
                        }
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        let Some((host, kind, owner, repo, inc, key)) = snapshot.get(i) else { break };
                        let entry = match fetch_latest_for(&*net, host, kind.as_deref(), owner, repo, &token, *inc) {
                            Ok(r) => (key.clone(), r, None),
                            Err(GitHubError::RateLimit(m)) => {
                                stop.store(true, Ordering::SeqCst);
                                (key.clone(), None, Some(m))
                            }
                            Err(e) => (key.clone(), None, Some(e.to_string())),
                        };
                        if let Ok(mut v) = done.lock() {
                            v.push((i, entry));
                        }
                    })
                })
                .collect();
            for h in handles {
                let _ = h.join();
            }
            let mut all = done.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
            all.sort_by_key(|(i, _)| *i); // the order of the list, whatever finished first
            let results: Vec<_> = all.into_iter().map(|(_, e)| e).collect();
            post_job(target, Job::Checked { results, rate: net.rate_remaining() });
        });
    }

    /// Keep a copy of the README and the latest release info of the selected projects, one folder each
    /// (named as in the list) in a `notes` folder next to projects.json.
    fn save_notes_of_selected(&self) {
        if self.notes_busy.get() {
            return;
        }
        let projects = self.selected_projects();
        if projects.is_empty() {
            self.set_status(t("Select one or more projects first."));
            return;
        }
        self.notes_busy.set(true);
        self.set_status(&tr!("Saving README and release info for {} ...", count(projects.len(), t("project"), t("projects"))));
        let dir = self.data_path.parent().map(|p| p.join("notes")).unwrap_or_else(|| PathBuf::from("notes"));
        let (net, token, target) = (self.net.clone(), self.token(), self.hwnd.get() as usize);
        std::thread::spawn(move || {
            let (mut readmes, mut done, mut error, mut folder) = (0, 0, None, None);
            for p in &projects {
                match save_notes(&*net, &dir, p, &token) {
                    Ok(s) => {
                        done += 1;
                        readmes += s.readme as usize;
                        folder = Some(if projects.len() == 1 { s.folder } else { dir.clone() });
                    }
                    Err(e) => {
                        error.get_or_insert(e);
                    }
                }
            }
            post_job(target, Job::Notes { projects: done, readmes, folder, error });
        });
    }

    fn on_notes(&self, projects: usize, readmes: usize, folder: Option<PathBuf>, error: Option<String>) {
        self.notes_busy.set(false);
        if let Some(e) = error {
            self.set_status(t("Could not save everything."));
            message_box(self.hwnd.get(), &e, MB_OK | MB_ICONERROR);
        } else {
            self.set_status(&tr!("Saved {}, {} with a README.", count(projects, t("project"), t("projects")), readmes));
        }
        if let Some(f) = folder {
            shell_open(&f.to_string_lossy());
        }
    }

    /// Once a day at most, quietly look whether a newer version of this app is out.
    fn app_update_check(&self) {
        let today = today_ymd();
        {
            let mut d = self.data.borrow_mut();
            if d.settings.no_app_update_check || d.settings.app_update_checked == today {
                return;
            }
            d.settings.app_update_checked = today;
        }
        self.persist();
        let net = self.net.clone();
        let target = self.hwnd.get() as usize;
        std::thread::spawn(move || {
            let found = newer_app_release(&*net, APP_VERSION).ok().flatten();
            post_job(target, Job::AppUpdate(found));
        });
    }

    /// Tell about a newer version, once per version.
    fn on_app_update(&self, found: Option<Release>) {
        let Some(r) = found else { return };
        if self.data.borrow().settings.app_update_told == r.tag {
            return;
        }
        self.data.borrow_mut().settings.app_update_told = r.tag.clone();
        self.persist();
        let version = r.tag.trim_start_matches(['v', 'V']).to_string();
        if !self.busy.get() {
            self.set_status(&tr!("A new version of {} is out: {}.", APP_NAME, version));
        }
        let msg = tr!("A new version of {} is available: {} (you have {}).\n\nOpen the download page?", APP_NAME, version, APP_VERSION);
        if message_box(self.hwnd.get(), &msg, MB_YESNO | MB_ICONINFORMATION) == IDYES {
            let url = if r.url.starts_with("https://github.com/") { r.url.clone() } else { format!("{}/releases/latest", REPO_URL) };
            shell_open(&url);
        }
    }

    fn on_job(&self, job: Job) {
        // pictures arrive on their own, while other work may be going on: they must not end it
        let job = match job {
            Job::Thumb(key, pm) => {
                self.thumbs.borrow_mut().insert(key, pm);
                unsafe {
                    InvalidateRect(self.ctl.get().list, null(), 0);
                }
                return;
            }
            Job::ThumbsDone { ok, missing } => {
                if ok + missing > 0 && !self.busy.get() {
                    self.set_status(&tr!("Pictures: {} downloaded, {} without one.", ok, missing));
                }
                self.refresh_thumbs(); // projects added while this ran
                return;
            }
            Job::Covers(r) => {
                self.on_covers(r);
                return;
            }
            Job::AppUpdate(r) => {
                self.on_app_update(r);
                return;
            }
            Job::Notes { projects, readmes, folder, error } => {
                self.on_notes(projects, readmes, folder, error);
                return;
            }
            other => other,
        };
        self.set_busy(false, None);
        match job {
            Job::Thumb(..) | Job::ThumbsDone { .. } | Job::Covers(_) | Job::AppUpdate(_) | Job::Notes { .. } => {} // handled above
            Job::Search { query, hits, problems } => {
                if hits.is_empty() {
                    self.set_status(t("Nothing found."));
                    let mut msg = tr!("Nothing found for \"{}\".", query);
                    if !problems.is_empty() {
                        msg.push_str(&format!("\n\n{}", problems.join("\n")));
                    }
                    message_box(self.hwnd.get(), &msg, MB_OK | MB_ICONINFORMATION);
                } else {
                    let note = if problems.is_empty() { "" } else { t(" (one site did not answer)") };
                    self.set_status(&tr!("{} for \"{}\"{}.", count(hits.len(), t("result"), t("results")), query, note));
                    self.show_search_results(&hits, &problems);
                }
            }
            Job::Added(Err(e)) => {
                self.set_status(t("Could not add project."));
                message_box(self.hwnd.get(), &e, MB_OK | MB_ICONERROR);
            }
            Job::Added(Ok(Added { info, latest, name, category })) => {
                let custom_name = name.filter(|n| *n != info.title);
                let mut p = Project {
                    owner: info.owner, repo: info.repo, host: info.host, kind: info.kind, title: info.title, description: info.description, html_url: info.html_url,
                    include_prereleases: true, // "whatever is newest", as on the Releases page
                    fmt: Some(2),
                    // Baseline: the release that exists now counts as already seen.
                    seen_id: latest.as_ref().map(|l| l.id.clone()),
                    seen_tag: latest.as_ref().map(|l| l.tag.clone()),
                    latest,
                    last_checked: now_iso(),
                    error: None,
                    // The name found in the project's own text is shown instead of the repository name;
                    // "Reset name" brings the repository name back.
                    custom_name,
                    category: None,
                };
                // keep the same cleaning as imports (long titles etc.)
                if let Some(n) = normalize_project(&serde_json::to_value(&p).unwrap_or_default()) {
                    p = n;
                }
                if self.data.borrow().projects.iter().any(|x| project_key(x) == project_key(&p)) {
                    self.set_status(t("Already in the list."));
                    return;
                }
                let shown = match &p.custom_name {
                    Some(n) => format!("{} ({})", n, p.title),
                    None => p.title.clone(),
                };
                let msg = match &p.latest {
                    Some(l) => tr!("Added {} - current release {}.", shown, if l.tag.is_empty() { &l.name } else { &l.tag }),
                    None => tr!("Added {} - it has no published releases yet.", shown),
                };
                // the category: a new name becomes a new tab, a known one is reused as spelled
                let (cat, cat_error) = match register_category(&mut self.data.borrow_mut(), &category) {
                    Ok(c) => (c, None),
                    Err(e) => (None, Some(e)),
                };
                p.category = cat.clone();
                self.data.borrow_mut().projects.push(p);
                self.persist();
                unsafe { SetWindowTextW(self.ctl.get().entry, w("").as_ptr()) };
                // keep the new row in sight: leave the tab only if the project would not show in it
                let filter = self.cat_filter.borrow().clone();
                let leave_tab = filter.as_deref().is_some_and(|f| !cat.as_deref().is_some_and(|c| same_category(c, f)));
                if leave_tab {
                    *self.cat_filter.borrow_mut() = cat.clone();
                }
                self.refresh_categories();
                if leave_tab {
                    self.sync_combo_with_tab();
                }
                self.render();
                self.refresh_thumbs();
                self.set_status(&msg);
                if let Some(e) = cat_error {
                    message_box(self.hwnd.get(), &tr!("{}\nThe project was added without a category.", e), MB_OK | MB_ICONINFORMATION);
                }
            }
            Job::Checked { results, rate } => {
                let now = now_iso();
                let mut errors = 0;
                {
                    let mut data = self.data.borrow_mut();
                    for (key, latest, err) in &results {
                        if let Some(p) = data.projects.iter_mut().find(|p| project_key(p) == *key) {
                            if err.is_some() {
                                errors += 1;
                            }
                            apply_result(p, latest.clone(), err.clone(), &now);
                        }
                    }
                }
                self.persist();
                self.render();
                let updates = self.data.borrow().projects.iter().filter(|p| has_update(p)).count();
                let mut msg = tr!("Checked {}: {} available", count(results.len(), t("project"), t("projects")), count(updates, t("update"), t("updates")));
                if errors > 0 {
                    msg.push_str(&tr!(", {}", count(errors, t("error"), t("errors"))));
                }
                if let Some(r) = rate {
                    msg.push_str(&tr!(". API calls left this hour: {}", r));
                }
                self.set_status(&(msg + "."));
            }
        }
    }

    fn mark_seen(&self) {
        if self.selected_keys().is_empty() {
            self.set_status(t("Select one or more projects first."));
            return;
        }
        let n = self.with_selected(|sel| {
            let mut n = 0;
            for p in sel.iter_mut() {
                if has_update(p) {
                    if let Some(l) = p.latest.clone() {
                        p.seen_id = Some(l.id);
                        p.seen_tag = Some(l.tag);
                        n += 1;
                    }
                }
            }
            n
        });
        self.persist();
        self.render();
        self.set_status(&if n > 0 { tr!("Marked {} as seen.", count(n, t("project"), t("projects"))) } else { t("No updates to mark in the selection.").to_string() });
    }

    /// "Mark all as seen": every project with a release not seen yet, in every tab.
    fn mark_all_seen(&self) {
        let waiting = self.data.borrow().projects.iter().filter(|p| has_update(p) && p.latest.is_some()).count();
        if waiting > 0 {
            let msg = tr!("Mark {} as seen?\n\nTheir \"Update available\" marks will be cleared.", count(waiting, t("project"), t("projects")));
            if message_box(self.hwnd.get(), &msg, MB_YESNO | MB_ICONQUESTION) != IDYES {
                return;
            }
        }
        let n = {
            let mut d = self.data.borrow_mut();
            let mut n = 0;
            for p in d.projects.iter_mut() {
                if has_update(p) {
                    if let Some(l) = p.latest.clone() {
                        p.seen_id = Some(l.id);
                        p.seen_tag = Some(l.tag);
                        n += 1;
                    }
                }
            }
            n
        };
        if n > 0 {
            self.persist();
            self.render();
        }
        self.set_status(&if n > 0 { tr!("Marked {} as seen.", count(n, t("project"), t("projects"))) } else { t("No updates to mark.").to_string() });
    }

    // ------------------------------------------------------------------ language
    /// The flag of a language as pixels, made once per size.
    unsafe fn draw_flag(&self, hdc: HDC, x: i32, y: i32, w: i32, h: i32, l: Lang) {
        let key = format!("flag:{}:{}x{}", l.code(), w, h);
        let mut cache = self.fx_cache.borrow_mut();
        let flag = match l {
            Lang::En => Flag::Uk,
            Lang::It => Flag::Italy,
            Lang::Es => Flag::Spain,
            Lang::Pt => Flag::Brazil,
            Lang::Fr => Flag::France,
        };
        let pm = cache.entry(key).or_insert_with(|| render_flag(flag, w.max(1) as usize, h.max(1) as usize, self.s(3) as f32));
        blend_pixmap(hdc, x, y, pm);
    }

    /// The language button: only the flag in use and a small arrow, so it reads as a drop-down.
    unsafe fn draw_lang_button(&self, hdc: HDC, rc: RECT, arrow: u32) {
        let (fw, fh, aw) = (self.s(22), self.s(15), self.s(8));
        let gap = self.s(5);
        let total = fw + gap + aw;
        let x = rc.left + ((rc.right - rc.left) - total) / 2;
        let y = rc.top + ((rc.bottom - rc.top) - fh) / 2;
        self.draw_flag(hdc, x, y, fw, fh, lang());
        let (cx, cy, h) = (x + fw + gap + aw / 2, rc.top + (rc.bottom - rc.top) / 2, self.s(2));
        let pts = [POINT { x: cx - h - 1, y: cy - h / 2 }, POINT { x: cx + h + 1, y: cy - h / 2 }, POINT { x: cx, y: cy + h }];
        let (b, pen) = (CreateSolidBrush(arrow), CreatePen(PS_SOLID, 1, arrow));
        let (ob, op) = (SelectObject(hdc, b as HGDIOBJ), SelectObject(hdc, pen as HGDIOBJ));
        Polygon(hdc, pts.as_ptr(), 3);
        SelectObject(hdc, ob);
        SelectObject(hdc, op);
        DeleteObject(b as HGDIOBJ);
        DeleteObject(pen as HGDIOBJ);
    }

    /// The drop-down: one flag per language, nothing else. The items are drawn by `draw_menu_item`.
    fn show_language_menu(&self) {
        unsafe {
            let hwnd = self.hwnd.get();
            let menu = CreatePopupMenu();
            for (i, l) in LANGS.iter().enumerate() {
                let flags = MF_OWNERDRAW | if *l == lang() { MF_CHECKED } else { 0 };
                AppendMenuW(menu, flags, (M_LANG_BASE + i as u32) as usize, (i + 1) as *const u16);
            }
            let mut rc: RECT = std::mem::zeroed();
            GetWindowRect(GetDlgItem(hwnd, ID_LANG), &mut rc);
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_BOTTOMALIGN, rc.left, rc.top, 0, hwnd, null());
            DestroyMenu(menu);
            if let Some(l) = (cmd as u32).checked_sub(M_LANG_BASE).and_then(|i| LANGS.get(i as usize)) {
                self.set_language(*l);
            }
        }
    }

    unsafe fn measure_menu_item(&self, mi: &mut MEASUREITEMSTRUCT) {
        mi.itemWidth = self.s(40) as u32;
        mi.itemHeight = self.s(28) as u32;
    }

    unsafe fn draw_menu_item(&self, dis: &DRAWITEMSTRUCT) {
        let p = self.pal();
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let selected = dis.itemState & ODS_SELECTED != 0;
        let br = CreateSolidBrush(if selected { p.sel_bg } else { p.field });
        FillRect(hdc, &rc, br);
        DeleteObject(br as HGDIOBJ);
        let l = LANGS.get((dis.itemData as usize).wrapping_sub(1)).copied().unwrap_or(Lang::En);
        let (fw, fh) = (self.s(22), self.s(15));
        let x = rc.left + ((rc.right - rc.left) - fw) / 2;
        let y = rc.top + ((rc.bottom - rc.top) - fh) / 2;
        self.draw_flag(hdc, x, y, fw, fh, l);
        if l == lang() {
            // a thin line under the flag in use
            let mark = CreateSolidBrush(if p.neon { p.accent } else { p.fg });
            FillRect(hdc, &RECT { left: x, top: y + fh + self.s(2), right: x + fw, bottom: y + fh + self.s(2) + self.s(2).max(2) }, mark);
            DeleteObject(mark as HGDIOBJ);
        }
    }

    /// Switch the language now: every text on the window follows, and the choice is kept.
    fn set_language(&self, l: Lang) {
        if l == lang() {
            return;
        }
        set_lang(l);
        self.data.borrow_mut().settings.language = l.code().to_string();
        self.persist();
        self.apply_language();
        self.set_status(&tr!("Language: {}", l.native_name()));
    }

    fn apply_language(&self) {
        unsafe {
            let hwnd = self.hwnd.get();
            let c = self.ctl.get();
            SetWindowTextW(c.label, w(t("Project (repo URL or owner/repo):")).as_ptr());
            SendMessageW(c.combo, CB_SETCUEBANNER, 0, w(t("Category (optional)")).as_ptr() as isize);
            for (id, _) in BUTTONS {
                SetWindowTextW(GetDlgItem(hwnd, id), w(button_label(id)).as_ptr());
            }
            for i in 0..COLS.len() {
                let mut text = w(col_title(i));
                let mut col: LVCOLUMNW = std::mem::zeroed();
                col.mask = LVCF_TEXT;
                col.pszText = text.as_mut_ptr();
                SendMessageW(c.list, LVM_SETCOLUMNW, i, &col as *const LVCOLUMNW as isize);
            }
            self.layout();
            InvalidateRect(c.tabs, null(), 1);
            InvalidateRect(c.list, null(), 1);
            InvalidateRect(c.header, null(), 1);
            self.grid_invalidate();
            InvalidateRect(hwnd, null(), 1);
        }
    }

    // ------------------------------------------------------------------ thumbnails
    fn thumbs_on(&self) -> bool {
        self.data.borrow().settings.thumbnails
    }

    fn thumb_dir(&self) -> PathBuf {
        self.data_path.parent().map(|p| p.join("thumbs")).unwrap_or_else(|| PathBuf::from("thumbs"))
    }

    /// Side of the square a picture is drawn in: the row, less a small margin.
    fn thumb_side(&self) -> i32 {
        self.s(34) - self.s(8)
    }

    /// Load the pictures already kept on disk and download the missing ones in the background (a few at
    /// a time). Each project is tried once per run; a picture that is not found is just left out.
    pub fn refresh_thumbs(&self) {
        if !self.thumbs_on() {
            return;
        }
        let dir = self.thumb_dir();
        let mut todo: Vec<Project> = Vec::new();
        {
            let data = self.data.borrow();
            let mut loaded = self.thumbs.borrow_mut();
            let mut tried = self.thumbs_tried.borrow_mut();
            for p in &data.projects {
                let key = project_key(p);
                if loaded.contains_key(&key) {
                    continue;
                }
                if let Some(pm) = std::fs::read(dir.join(cache_name(&key))).ok().and_then(|b| from_cache(&b)) {
                    loaded.insert(key, pm);
                } else if tried.insert(key) {
                    todo.push(p.clone());
                }
            }
        }
        unsafe {
            InvalidateRect(self.ctl.get().list, null(), 0);
        }
        if todo.is_empty() {
            return;
        }
        let net = self.net.clone();
        let target = self.hwnd.get() as usize;
        std::thread::spawn(move || {
            use std::sync::atomic::AtomicUsize;
            use std::sync::Arc;
            let todo = Arc::new(todo);
            let next = Arc::new(AtomicUsize::new(0));
            let ok = Arc::new(AtomicUsize::new(0));
            let workers: Vec<_> = (0..todo.len().min(4))
                .map(|_| {
                    let (todo, next, ok, net, dir) = (todo.clone(), next.clone(), ok.clone(), net.clone(), dir.clone());
                    std::thread::spawn(move || loop {
                        let i = next.fetch_add(1, Ordering::SeqCst);
                        let Some(p) = todo.get(i) else { break };
                        if let Ok(pm) = fetch_thumb(&*net, p) {
                            let key = project_key(p);
                            let _ = std::fs::create_dir_all(&dir);
                            let _ = std::fs::write(dir.join(cache_name(&key)), to_cache(&pm));
                            ok.fetch_add(1, Ordering::SeqCst);
                            post_job(target, Job::Thumb(key, pm));
                        }
                    })
                })
                .collect();
            for w in workers {
                let _ = w.join();
            }
            let done = ok.load(Ordering::SeqCst);
            post_job(target, Job::ThumbsDone { ok: done, missing: todo.len() - done });
        });
    }

    /// The setting was changed in the dialog: row height, pictures and layout follow.
    pub fn thumbs_setting_changed(&self) {
        unsafe {
            self.apply_row_height();
            self.refresh_thumbs();
            let c = self.ctl.get();
            InvalidateRect(c.list, null(), 1);
            self.layout();
        }
    }

    /// The picture of a row (or an empty rounded square while it is not there).
    unsafe fn draw_thumb(&self, hdc: HDC, row: isize, left: i32, top: i32, side: i32) {
        let key = {
            let (d, v) = (self.data.borrow(), self.view.borrow());
            v.get(row as usize).and_then(|&i| d.projects.get(i)).map(project_key)
        };
        let Some(key) = key else { return };
        let loaded = self.thumbs.borrow();
        if let Some(src) = loaded.get(&key) {
            let mut cache = self.fx_cache.borrow_mut();
            if cache.len() > 400 {
                cache.clear();
            }
            let pm = cache.entry(format!("thumb:{}:{}", key, side)).or_insert_with(|| fit_square(src, side as usize));
            blend_pixmap(hdc, left, top, pm);
        } else {
            let p = self.pal();
            let st = Style { fill: Some((rgb(p.sub_fg), 0.14)), ..Default::default() };
            self.neon_box(hdc, RECT { left, top, right: left + side, bottom: top + side }, 0, side * 16 / 100, &st);
        }
    }

    fn first_selected(&self) -> Option<Project> {
        let keys = self.selected_keys();
        let first = keys.first()?.clone();
        self.data.borrow().projects.iter().find(|p| project_key(p) == first).cloned()
    }

    fn open_release(&self) {
        match self.first_selected() {
            None => self.set_status(t("Select a project first.")),
            Some(p) => {
                shell_open(&safe_url(p.latest.as_ref().map(|l| l.url.as_str()), &project_base(&p), &release_page(&p)));
            }
        }
    }

    fn open_repo(&self) {
        if let Some(p) = self.first_selected() {
            shell_open(&safe_url(Some(&p.html_url), &project_base(&p), &repo_page(&p)));
        }
    }

    fn toggle_prerelease(&self) {
        let include = self.with_selected(|sel| {
            let new = !sel.first().is_none_or(|p| p.include_prereleases);
            for p in sel.iter_mut() {
                p.include_prereleases = new;
            }
            new
        });
        self.persist();
        self.set_status(if include {
            t("Pre-releases included (uses the free release feed). Click \"Check for updates\" to apply.")
        } else {
            t("Stable-only mode uses the GitHub API, which is rate-limited without a token. Click \"Check for updates\" to apply.")
        });
    }

    fn remove_selected(&self) {
        let keys = self.selected_keys();
        if keys.is_empty() {
            self.set_status(t("Select a project first."));
            return;
        }
        let names = {
            let d = self.data.borrow();
            let list: Vec<String> = d.projects.iter().filter(|p| keys.contains(&project_key(p))).map(display_name).collect();
            list.iter().take(3).cloned().collect::<Vec<_>>().join(", ") + if list.len() > 3 { "..." } else { "" }
        };
        if message_box(self.hwnd.get(), &tr!("Remove {}?\n{}", count(keys.len(), t("project"), t("projects")), names), MB_YESNO | MB_ICONQUESTION) != IDYES {
            return;
        }
        self.data.borrow_mut().projects.retain(|p| !keys.contains(&project_key(p)));
        self.forget_view();
        self.persist();
        self.refresh_categories();
        self.render();
        self.set_status(&tr!("Removed: {}.", count(keys.len(), t("project"), t("projects"))));
    }

    fn rename_selected(&self) {
        if self.grid_mode.get() {
            // no inline editor in the grid: a small window asks for the name
            let keys = self.selected_keys();
            if keys.len() != 1 {
                self.set_status(t("Select one project to rename."));
                return;
            }
            let current = self.data.borrow().projects.iter().find(|p| project_key(p) == keys[0]).map(display_name).unwrap_or_default();
            if let Some(text) = dialogs::show_name_prompt(self, t("Rename"), t("New name"), &current) {
                *self.pending_rename.borrow_mut() = Some((keys[0].clone(), text));
                self.apply_pending_rename();
            }
            return;
        }
        unsafe {
            let c = self.ctl.get();
            let i = SendMessageW(c.list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
            if self.selected_keys().len() != 1 || i < 0 {
                self.set_status(t("Select one project to rename."));
                return;
            }
            self.hide_pencil();
            SetFocus(c.list);
            SendMessageW(c.list, LVM_EDITLABELW, i as usize, 0);
        }
    }

    fn reset_names(&self) {
        let n = self.with_selected(|sel| {
            let mut n = 0;
            for p in sel.iter_mut() {
                if p.custom_name.take().is_some() {
                    n += 1;
                }
            }
            n
        });
        if n == 0 {
            self.set_status(t("Nothing to reset: the selection has no custom name."));
            return;
        }
        self.persist();
        self.render();
        self.set_status(&tr!("Reset to the GitHub name: {}.", count(n, t("name"), t("names"))));
    }

    fn import_json(&self) {
        let hwnd = self.hwnd.get();
        let path = match open_file_dialog(hwnd) {
            Some(p) => p,
            None => return,
        };
        let raw: serde_json::Value = match std::fs::metadata(&path) {
            Ok(m) if m.len() > MAX_IMPORT_BYTES => {
                message_box(hwnd, t("Could not read that file as JSON:\nThe file is larger than 5 MB."), MB_OK | MB_ICONERROR);
                return;
            }
            Err(e) => {
                message_box(hwnd, &tr!("Could not read that file as JSON:\n{}", e), MB_OK | MB_ICONERROR);
                return;
            }
            Ok(_) => match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())) {
                Ok(v) => v,
                Err(e) => {
                    message_box(hwnd, &tr!("Could not read that file as JSON:\n{}", e), MB_OK | MB_ICONERROR);
                    return;
                }
            },
        };
        let (projects, skipped) = match parse_import(&raw) {
            None => {
                message_box(hwnd, t("This file has no project list."), MB_OK | MB_ICONERROR);
                return;
            }
            Some((p, _)) if p.is_empty() => {
                message_box(hwnd, t("No valid projects found in this file."), MB_OK | MB_ICONERROR);
                return;
            }
            Some(x) => x,
        };
        let note = if skipped > 0 { tr!(" ({} skipped as invalid or duplicate)", count(skipped, t("entry"), t("entries"))) } else { String::new() };
        let choice = message_box(
            hwnd,
            &tr!(
                "Found {}{}.\n\nYes = Merge: keep your current list and add the new ones\nNo = Replace: discard your current list and use this file\nCancel = do nothing",
                count(projects.len(), t("project"), t("projects")), note
            ),
            MB_YESNOCANCEL | MB_ICONQUESTION,
        );
        let msg = match choice {
            IDYES => {
                let total = projects.len();
                let added = merge_projects(&mut self.data.borrow_mut().projects, projects);
                tr!("Imported: {} added, {} already in the list.", count(added, t("new project"), t("new projects")), total - added)
            }
            IDNO => {
                let n = projects.len();
                self.data.borrow_mut().projects = projects;
                self.forget_view();
                tr!("Imported: list replaced with {}.", count(n, t("project"), t("projects")))
            }
            _ => return,
        };
        self.persist();
        self.refresh_categories();
        self.render();
        self.refresh_thumbs();
        self.set_status(&tr!("{} Click \"Check for updates\" to refresh them.", msg));
    }

    fn export_json(&self) {
        let hwnd = self.hwnd.get();
        if self.data.borrow().projects.is_empty() {
            message_box(hwnd, t("There are no projects to export yet."), MB_OK | MB_ICONINFORMATION);
            return;
        }
        let path = match save_file_dialog(hwnd, &format!("kz_release_tracker_{}.json", today_ymd())) {
            Some(p) => p,
            None => return,
        };
        let payload = build_export(&self.data.borrow().projects, &now_iso());
        let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
        match write_atomic(std::path::Path::new(&path), &text) {
            Ok(()) => self.set_status(&tr!("Exported {} to {} (token not included).", count(self.data.borrow().projects.len(), t("project"), t("projects")), path)),
            Err(e) => {
                message_box(hwnd, &tr!("Could not write the file:\n{}", e), MB_OK | MB_ICONERROR);
            }
        }
    }

    fn popup_menu(&self, x: i32, y: i32) {
        unsafe {
            let sel = self.with_selected(|s| s.iter().map(|p| (p.include_prereleases, p.custom_name.is_some())).collect::<Vec<_>>());
            if sel.is_empty() {
                return;
            }
            let sel_cat: Vec<Option<String>> = self.with_selected(|s| s.iter().map(|p| p.category.clone()).collect());
            let menu = CreatePopupMenu();
            let add = |id: u32, text: &str, flags: u32| {
                AppendMenuW(menu, MF_STRING | flags, id as usize, w(text).as_ptr());
            };
            add(M_OPEN, t("Open release page"), 0);
            add(M_REPO, t("Open repository"), 0);
            add(M_SEEN, t("Mark as seen"), 0);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            add(M_RENAME, t("Rename...\tF2"), if sel.len() == 1 { 0 } else { MF_GRAYED });
            add(M_RESET, t("Reset name"), if sel.iter().any(|s| s.1) { 0 } else { MF_GRAYED });
            let has_cover = sel.len() == 1 && self.first_selected().is_some_and(|p| self.cover_path(&project_key(&p)).is_file());
            add(M_COVER, t("Set cover..."), if sel.len() == 1 { 0 } else { MF_GRAYED });
            add(M_COVER_CLEAR, t("Remove cover"), if has_cover { 0 } else { MF_GRAYED });
            add(M_COVER_FIND, t("Find covers online"), if self.cover_busy.get() { MF_GRAYED } else { 0 });
            add(M_NOTES, t("Save README and release info"), if self.notes_busy.get() { MF_GRAYED } else { 0 });
            add(M_PRE, t("Include pre-releases"), if sel[0].0 { MF_CHECKED } else { 0 });
            // Category > every known category, "No category", "New category..."
            let cats = self.categories();
            let sub = CreatePopupMenu();
            let all_in = |c: &str| sel_cat.iter().all(|x| x.as_deref().is_some_and(|x| same_category(x, c)));
            for (i, c) in cats.iter().enumerate() {
                AppendMenuW(sub, MF_STRING | if all_in(c) { MF_CHECKED } else { 0 }, (M_CAT_BASE + i as u32) as usize, w(&c.replace('&', "&&")).as_ptr());
            }
            if !cats.is_empty() {
                AppendMenuW(sub, MF_SEPARATOR, 0, null());
            }
            AppendMenuW(sub, MF_STRING | if sel_cat.iter().all(|c| c.is_none()) { MF_CHECKED } else { 0 }, M_CAT_NONE as usize, w(t("No category")).as_ptr());
            AppendMenuW(sub, MF_STRING, M_CAT_PROMPT as usize, w(t("New category...")).as_ptr());
            AppendMenuW(menu, MF_POPUP, sub as usize, w(t("Category")).as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            add(M_REMOVE, t("Remove"), 0);
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, self.hwnd.get(), null());
            DestroyMenu(menu);
            self.run_menu_command(cmd as u32);
        }
    }

    fn run_menu_command(&self, cmd: u32) {
        match cmd {
            M_OPEN => self.open_release(),
            M_REPO => self.open_repo(),
            M_SEEN => self.mark_seen(),
            M_RENAME => self.rename_selected(),
            M_RESET => self.reset_names(),
            M_COVER => self.set_cover(),
            M_COVER_CLEAR => self.clear_cover(),
            M_COVER_FIND => self.find_covers(),
            M_NOTES => self.save_notes_of_selected(),
            M_PRE => self.toggle_prerelease(),
            M_REMOVE => self.remove_selected(),
            M_CAT_NONE => self.set_category_of_selected(""),
            M_CAT_PROMPT => {
                if let Some(name) = dialogs::show_category_prompt(self) {
                    self.set_category_of_selected(&name);
                }
            }
            c if c >= M_CAT_BASE => {
                if let Some(cat) = self.categories().get((c - M_CAT_BASE) as usize).cloned() {
                    self.set_category_of_selected(&cat);
                }
            }
            M_COPY => {
                copy_to_clipboard(self.hwnd.get(), &self.status_text.borrow());
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------ drawing
    unsafe fn draw_button(&self, dis: &DRAWITEMSTRUCT) {
        let p = self.pal();
        let id = dis.CtlID as i32;
        if id == ID_PENCIL {
            let (bg, fg) = self.row_colors(self.pencil_row.get());
            let br = CreateSolidBrush(bg);
            FillRect(dis.hDC, &dis.rcItem, br);
            DeleteObject(br as HGDIOBJ);
            SetBkMode(dis.hDC, TRANSPARENT as i32);
            SetTextColor(dis.hDC, fg);
            let old = SelectObject(dis.hDC, self.fonts.get().icon as HGDIOBJ);
            let g = [G_EDIT, 0u16];
            let mut r = dis.rcItem;
            DrawTextW(dis.hDC, g.as_ptr(), 1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dis.hDC, old);
            return;
        }
        let (_, glyph) = match BUTTONS.iter().find(|b| b.0 == id) {
            Some(b) => *b,
            None => return,
        };
        let text = button_label(id);
        // the theme button shows the theme a click leads to: Light -> moon, Dark -> bolt, Neon -> sun
        let glyph = if id == ID_THEME {
            match self.next_theme() {
                "neon" => G_NEON,
                "dark" => G_MOON,
                _ => G_SUN,
            }
        } else if id == ID_VIEW {
            if self.grid_mode.get() { G_LIST } else { G_GRID }
        } else {
            glyph
        };
        let disabled = dis.itemState & ODS_DISABLED != 0;
        let pressed = dis.itemState & ODS_SELECTED != 0;
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let flat = id == ID_THEME || id == ID_LANG || id == ID_VIEW; // icon only, no box
        // corners first get the window background, then the rounded box (Windows 11 look)
        let back = CreateSolidBrush(p.bg);
        FillRect(hdc, &rc, back);
        DeleteObject(back as HGDIOBJ);
        // Neon: the box is drawn smooth, with a glow inside the button's own rectangle
        let (mut icon_color, mut text_color) = (p.fg, p.fg);
        if p.neon && !flat {
            let m = self.s(3);
            let focus = dis.itemState & ODS_FOCUS != 0;
            let hot = (id == ID_CHECK || id == ID_SEARCH) && !disabled;
            let edge = if id == ID_SEARCH { p.accent2 } else if hot || focus { p.accent } else { p.border };
            let st = if id == ID_ADD {
                Style { fill: Some((rgb(p.accent2), 1.0)), fill_to: Some(Rgb(138, 91, 255)), glow: Some((rgb(p.accent2), self.s(4) as f32, if pressed { 0.9 } else { 0.55 })), ..Default::default() }
            } else {
                Style {
                    fill: Some((rgb(if pressed { p.btn_active } else { p.btn_bg }), 1.0)),
                    border: Some((rgb(edge), if hot || focus { 1.5 } else { 1.0 })),
                    glow: if hot || (focus && !disabled) { Some((rgb(edge), self.s(3) as f32, if pressed { 0.9 } else { 0.5 })) } else { None },
                    ..Default::default()
                }
            };
            self.neon_box(hdc, RECT { left: rc.left + m, top: rc.top + m, right: rc.right - m, bottom: rc.bottom - m }, m, self.s(10), &st);
            icon_color = if id == ID_ADD { 0x00FF_FFFF } else if id == ID_CHECK { p.accent } else if id == ID_SEARCH { p.accent2 } else { p.sub_fg };
            text_color = if id == ID_ADD { 0x00FF_FFFF } else { p.fg };
        } else if flat {
            if pressed {
                let fill = CreateSolidBrush(p.btn_active);
                let (ob, op) = (SelectObject(hdc, fill as HGDIOBJ), SelectObject(hdc, GetStockObject(NULL_PEN)));
                let e = self.s(8);
                RoundRect(hdc, rc.left, rc.top, rc.right + 1, rc.bottom + 1, e, e);
                SelectObject(hdc, ob);
                SelectObject(hdc, op);
                DeleteObject(fill as HGDIOBJ);
            }
        } else if !p.neon {
            let fill = CreateSolidBrush(if pressed { p.btn_active } else { p.btn_bg });
            let pen = CreatePen(PS_SOLID, 1, if dis.itemState & ODS_FOCUS != 0 { p.sel_bg } else { p.border });
            let (ob, op) = (SelectObject(hdc, fill as HGDIOBJ), SelectObject(hdc, pen as HGDIOBJ));
            let e = self.s(8);
            RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, e, e);
            SelectObject(hdc, ob);
            SelectObject(hdc, op);
            DeleteObject(fill as HGDIOBJ);
            DeleteObject(pen as HGDIOBJ);
        }
        SetBkMode(hdc, TRANSPARENT as i32);
        if id == ID_LANG {
            self.draw_lang_button(hdc, rc, if p.neon { p.accent } else { p.fg });
            return;
        }
        if flat && p.neon {
            icon_color = p.accent;
        }
        let f = self.fonts.get();
        let icon_w = self.s(16);
        let gap = if text.is_empty() { 0 } else { self.s(6) };
        let old = SelectObject(hdc, f.ui as HGDIOBJ);
        let tw = if text.is_empty() { 0 } else { self.text_width(hdc, text) };
        let total = icon_w + gap + tw;
        let x0 = rc.left + ((rc.right - rc.left) - total) / 2;
        let mut ir = RECT { left: x0, top: rc.top, right: x0 + icon_w, bottom: rc.bottom };
        SelectObject(hdc, f.icon as HGDIOBJ);
        let g = [glyph, 0u16];
        SetTextColor(hdc, if disabled { p.none_fg } else { icon_color });
        DrawTextW(hdc, g.as_ptr(), 1, &mut ir, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SetTextColor(hdc, if disabled { p.none_fg } else { text_color });
        if !text.is_empty() {
            SelectObject(hdc, f.ui as HGDIOBJ);
            let mut tr = RECT { left: x0 + icon_w + gap, top: rc.top, right: rc.right, bottom: rc.bottom };
            let t = w(text);
            DrawTextW(hdc, t.as_ptr(), -1, &mut tr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }
        SelectObject(hdc, old);
    }

    fn row_kind(&self, row: isize) -> RowKind {
        let (data, view) = (self.data.borrow(), self.view.borrow());
        match view.get(row as usize).and_then(|&i| data.projects.get(i)) {
            Some(p) if p.error.is_some() => RowKind::Error,
            Some(p) if has_update(p) => RowKind::Update,
            Some(p) if p.latest.is_none() => RowKind::NoRelease,
            Some(_) => RowKind::UpToDate,
            None => RowKind::Plain,
        }
    }

    /// (background, text) colours of a list row, selection included.
    fn row_colors(&self, row: isize) -> (u32, u32) {
        let p = self.pal();
        let c = self.ctl.get();
        if row < 0 {
            return (p.field, p.fg);
        }
        unsafe {
            if SendMessageW(c.list, LVM_GETITEMSTATE, row as usize, LVIS_SELECTED as isize) as u32 & LVIS_SELECTED != 0 {
                return (p.sel_bg, p.sel_fg);
            }
        }
        let (data, view) = (self.data.borrow(), self.view.borrow());
        match view.get(row as usize).and_then(|&i| data.projects.get(i)) {
            Some(pr) if pr.error.is_some() => (p.field, p.error_fg),
            Some(pr) if has_update(pr) => (p.update_bg, p.update_fg),
            Some(pr) if pr.latest.is_none() => (p.field, p.none_fg),
            _ if p.neon && row % 2 == 1 => (hex(0x10142b), p.fg), // every other row a shade lighter
            _ => (p.field, p.fg),
        }
    }

    /// One header cell, drawn by us so dark and light mode get the right colours.
    unsafe fn header_item(&self, hdc: HDC, rc: RECT, i: usize, hot: bool) {
        let p = self.pal();
        let c = self.ctl.get();
        let br = CreateSolidBrush(if hot { p.btn_bg } else { p.head_bg });
        FillRect(hdc, &rc, br);
        DeleteObject(br as HGDIOBJ);
        if !p.neon {
            let ln = CreateSolidBrush(p.line);
            FillRect(hdc, &RECT { left: rc.right - 1, top: rc.top + 2, right: rc.right, bottom: rc.bottom - 2 }, ln);
            FillRect(hdc, &RECT { left: rc.left, top: rc.bottom - 1, right: rc.right, bottom: rc.bottom }, ln);
            DeleteObject(ln as HGDIOBJ);
        }
        let mut buf = [0u16; 64];
        let mut item: HDITEMW = std::mem::zeroed();
        item.mask = HDI_TEXT;
        item.pszText = buf.as_mut_ptr();
        item.cchTextMax = 63;
        SendMessageW(c.header, HDM_GETITEMW, i, &mut item as *mut HDITEMW as isize);
        let sorted = COLS.get(i).is_some_and(|col| *self.sort_col.borrow() == col.0);
        let old = SelectObject(hdc, self.fonts.get().bold as HGDIOBJ);
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, if p.neon { if sorted { p.accent } else { p.sub_fg } } else { p.fg });
        let mut tr = RECT { left: rc.left + self.s(6), top: rc.top, right: rc.right - self.s(if sorted { 20 } else { 6 }), bottom: rc.bottom };
        if p.neon {
            // small capitals, like a console readout
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let up = w(&String::from_utf16_lossy(&buf[..len]).to_uppercase());
            DrawTextW(hdc, up.as_ptr(), -1, &mut tr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
        } else {
            DrawTextW(hdc, buf.as_ptr(), -1, &mut tr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
        }
        SelectObject(hdc, old);
        if sorted {
            let (cx, cy, h) = (rc.right - self.s(12), (rc.top + rc.bottom) / 2, self.s(3));
            let pts = if self.sort_asc.get() {
                [POINT { x: cx - h - 1, y: cy + h / 2 + 1 }, POINT { x: cx + h + 1, y: cy + h / 2 + 1 }, POINT { x: cx, y: cy - h }]
            } else {
                [POINT { x: cx - h - 1, y: cy - h / 2 - 1 }, POINT { x: cx + h + 1, y: cy - h / 2 - 1 }, POINT { x: cx, y: cy + h }]
            };
            let arrow = if p.neon { p.accent } else { p.fg };
            let ab = CreateSolidBrush(arrow);
            let ap = CreatePen(PS_SOLID, 1, arrow);
            let (ob, op) = (SelectObject(hdc, ab as HGDIOBJ), SelectObject(hdc, ap as HGDIOBJ));
            Polygon(hdc, pts.as_ptr(), 3);
            SelectObject(hdc, ob);
            SelectObject(hdc, op);
            DeleteObject(ab as HGDIOBJ);
            DeleteObject(ap as HGDIOBJ);
        }
    }

    /// WM_PAINT of the header (called from its subclass): the whole header is painted here, so the
    /// system never draws its own white/black version.
    unsafe fn header_paint(&self, hwnd: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut cr);
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, cr.right.max(1), cr.bottom.max(1));
        let old_bmp = SelectObject(mem, bmp as HGDIOBJ);
        let bg = CreateSolidBrush(self.pal().head_bg);
        FillRect(mem, &cr, bg);
        DeleteObject(bg as HGDIOBJ);
        let mut pt: POINT = std::mem::zeroed();
        GetCursorPos(&mut pt);
        ScreenToClient(hwnd, &mut pt);
        let mut hti: HDHITTESTINFO = std::mem::zeroed();
        hti.pt = pt;
        let hot = SendMessageW(hwnd, HDM_HITTEST, 0, &mut hti as *mut HDHITTESTINFO as isize);
        let hot = if hti.flags & HHT_ONHEADER != 0 { hot } else { -1 };
        let n = SendMessageW(hwnd, HDM_GETITEMCOUNT, 0, 0).max(0) as usize;
        for i in 0..n {
            let mut r: RECT = std::mem::zeroed();
            if SendMessageW(hwnd, HDM_GETITEMRECT, i, &mut r as *mut RECT as isize) != 0 {
                self.header_item(mem, r, i, hot == i as isize);
            }
        }
        let p = self.pal();
        if p.neon {
            // a line of light under the whole header
            let st = Style { fill: Some((rgb(p.accent), 0.9)), fill_to: Some(rgb(p.accent2)), ..Default::default() };
            self.neon_box(mem, RECT { left: 0, top: cr.bottom - self.s(2), right: cr.right, bottom: cr.bottom }, 0, 0, &st);
        }
        BitBlt(hdc, 0, 0, cr.right, cr.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old_bmp);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
    }

    // ------------------------------------------------------------------ categories and tabs
    /// The text in the category box, as the user left it.
    fn combo_text(&self) -> String {
        unsafe {
            let h = self.ctl.get().combo;
            let n = GetWindowTextLengthW(h).max(0) as usize;
            let mut buf = vec![0u16; n + 2];
            let got = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
            String::from_utf16_lossy(&buf[..got.min(buf.len())])
        }
    }

    fn set_combo_text(&self, text: &str) {
        unsafe {
            SetWindowTextW(self.ctl.get().combo, w(text).as_ptr());
        }
    }

    fn categories(&self) -> Vec<String> {
        let d = self.data.borrow();
        all_categories(&d.settings.categories, &d.projects)
    }

    /// Fill the drop-down with the known categories, forget a selected tab that no longer exists, and
    /// show or hide the tab strip. What the user typed in the box stays.
    fn refresh_categories(&self) {
        let c = self.ctl.get();
        if c.combo.is_null() {
            return;
        }
        let cats = self.categories();
        unsafe {
            let typed = self.combo_text();
            SendMessageW(c.combo, CB_RESETCONTENT, 0, 0);
            for cat in &cats {
                SendMessageW(c.combo, CB_ADDSTRING, 0, w(cat).as_ptr() as isize);
            }
            self.set_combo_text(&typed);
        }
        let filter = self.cat_filter.borrow().clone();
        if let Some(f) = filter {
            if !cats.iter().any(|c| same_category(c, &f)) {
                *self.cat_filter.borrow_mut() = None;
            }
        }
        self.layout();
        self.scroll_tabs_to_selected();
        unsafe {
            InvalidateRect(c.tabs, null(), 1);
        }
    }

    /// The category box follows the tab, so the next project added lands in the tab being looked at.
    fn sync_combo_with_tab(&self) {
        let f = self.cat_filter.borrow().clone().unwrap_or_default();
        self.set_combo_text(&f);
    }

    /// Tabs as (label, filter): "All" first, then one per category.
    fn tab_items(&self) -> Vec<(String, Option<String>)> {
        let mut v = vec![(t("All").to_string(), None)];
        v.extend(self.categories().into_iter().map(|c| (c.clone(), Some(c))));
        v
    }

    fn selected_tab(&self, items: &[(String, Option<String>)]) -> usize {
        match self.cat_filter.borrow().as_deref() {
            None => 0,
            Some(f) => items.iter().position(|(_, c)| c.as_deref().is_some_and(|c| same_category(c, f))).unwrap_or(0),
        }
    }

    /// Number on each tab's badge: projects with a release not marked as seen yet.
    fn tab_counts(&self, items: &[(String, Option<String>)]) -> Vec<usize> {
        let d = self.data.borrow();
        items.iter().map(|(_, f)| update_count(&d.projects, f.as_deref())).collect()
    }

    /// Number of projects in each tab, for the small square next to its name.
    fn tab_totals(&self, items: &[(String, Option<String>)]) -> Vec<usize> {
        let d = self.data.borrow();
        items.iter().map(|(_, f)| project_count(&d.projects, f.as_deref())).collect()
    }

    /// Width of the small square showing `n` projects.
    unsafe fn count_width(&self, hdc: HDC, n: usize) -> i32 {
        let old = SelectObject(hdc, self.fonts.get().badge as HGDIOBJ);
        let t = w(&n.to_string());
        let mut sz = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(hdc, t.as_ptr(), (t.len() - 1) as i32, &mut sz);
        SelectObject(hdc, old);
        (sz.cx + self.s(10)).max(self.s(18))
    }

    /// Width of the red badge for `n` updates (0 = no badge): a circle for one digit, a pill for more.
    unsafe fn badge_width(&self, hdc: HDC, n: usize) -> i32 {
        if n == 0 {
            return 0;
        }
        let old = SelectObject(hdc, self.fonts.get().badge as HGDIOBJ);
        let t = w(&badge_text(n));
        let mut sz = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(hdc, t.as_ptr(), (t.len() - 1) as i32, &mut sz);
        SelectObject(hdc, old);
        (sz.cx + self.s(10)).max(self.s(17))
    }

    /// (left, right) of every tab in the strip's own coordinates, scrolling applied. A tab with a
    /// badge is wider by the badge.
    unsafe fn tab_spans(&self, hdc: HDC, items: &[(String, Option<String>)]) -> Vec<(i32, i32)> {
        let counts = self.tab_counts(items);
        let totals = self.tab_totals(items);
        let (pad, gap) = (self.s(14), self.s(4));
        let mut widths = Vec::new();
        for (((label, _), &n), &total) in items.iter().zip(counts.iter()).zip(totals.iter()) {
            let count = self.count_width(hdc, total) + self.s(6);
            let old = SelectObject(hdc, self.fonts.get().bold as HGDIOBJ);
            let t = w(label);
            let mut sz = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(hdc, t.as_ptr(), (t.len() - 1) as i32, &mut sz);
            let badge = if n > 0 { self.badge_width(hdc, n) + self.s(6) } else { 0 };
            SelectObject(hdc, old);
            widths.push((sz.cx + 2 * pad).min(self.s(240)) + badge + count);
        }
        // When the tabs do not fit, an arrow is reserved at each end and the tabs scroll between them.
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(self.ctl.get().tabs, &mut rc);
        let total: i32 = widths.iter().sum::<i32>() + gap * widths.len().saturating_sub(1) as i32 + self.s(4);
        let gutter = if rc.right > 0 && total > rc.right { self.s(30) } else { 0 };
        self.tab_gutter.set(gutter);
        let mut x = self.s(2) + gutter - self.tab_scroll.get();
        let mut out = Vec::new();
        for width in widths {
            out.push((x, x + width));
            x += width + gap;
        }
        out
    }

    /// Spans, visible width, and the furthest the strip can scroll.
    unsafe fn tabs_metrics(&self, hwnd: HWND) -> (Vec<(i32, i32)>, i32, i32) {
        let items = self.tab_items();
        let hdc = GetDC(hwnd);
        let spans = self.tab_spans(hdc, &items);
        ReleaseDC(hwnd, hdc);
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let g = self.tab_gutter.get();
        let content = spans.last().map_or(0, |s| s.1) + self.tab_scroll.get() - g + self.s(2);
        (spans, rc.right - g, (content - (rc.right - 2 * g)).max(0))
    }

    /// Scroll the strip just enough to show the selected tab.
    fn scroll_tabs_to_selected(&self) {
        unsafe {
            let tabs = self.ctl.get().tabs;
            if tabs.is_null() {
                return;
            }
            let (spans, view, max) = self.tabs_metrics(tabs);
            if view <= 0 {
                return;
            }
            let mut scroll = self.tab_scroll.get();
            if let Some(&(l, r)) = spans.get(self.selected_tab(&self.tab_items())) {
                if r > view {
                    scroll += r - view + self.s(8);
                } else if l < self.tab_gutter.get() {
                    scroll += l - self.tab_gutter.get() - self.s(8);
                }
            }
            let _ = max;
            self.tab_scroll.set(scroll.max(0));
            let (_, _, max) = self.tabs_metrics(tabs);
            self.tab_scroll.set(self.tab_scroll.get().clamp(0, max));
        }
    }

    fn select_tab(&self, index: usize) {
        let items = self.tab_items();
        let Some((_, filter)) = items.get(index) else { return };
        if *self.cat_filter.borrow() == *filter {
            return;
        }
        *self.cat_filter.borrow_mut() = filter.clone();
        self.sync_combo_with_tab();
        self.hide_pencil();
        self.scroll_tabs_to_selected();
        unsafe {
            InvalidateRect(self.ctl.get().tabs, null(), 1);
        }
        self.render();
    }

    /// WM_PAINT of the category box in the Neon theme: a rounded box with a chevron, in the same
    /// style as the address box. The edit field inside paints itself and is left alone.
    unsafe fn combo_paint(&self, hwnd: HWND) {
        let p = self.pal();
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut info: COMBOBOXINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<COMBOBOXINFO>() as u32;
        if SendMessageW(hwnd, CB_GETCOMBOBOXINFO, 0, &mut info as *mut COMBOBOXINFO as isize) != 0 {
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut cr);
            let box_h = (info.rcButton.bottom + self.s(2)).min(cr.bottom).max(self.s(20));
            let focus = GetFocus();
            let active = focus == hwnd || (!focus.is_null() && GetParent(focus) == hwnd);
            ExcludeClipRect(hdc, info.rcItem.left, info.rcItem.top, info.rcItem.right, info.rcItem.bottom);
            let back = CreateSolidBrush(p.bg);
            FillRect(hdc, &RECT { left: 0, top: 0, right: cr.right, bottom: box_h }, back);
            DeleteObject(back as HGDIOBJ);
            let m = self.s(3);
            let st = Style {
                fill: Some((rgb(p.field), 1.0)),
                border: Some((rgb(if active { p.accent } else { p.border }), if active { 1.5 } else { 1.0 })),
                glow: if active { Some((rgb(p.accent), self.s(3) as f32, 0.5)) } else { None },
                ..Default::default()
            };
            self.neon_box(hdc, RECT { left: m, top: m, right: cr.right - m, bottom: box_h - m }, m, self.s(9), &st);
            let (cx, cy, h) = (cr.right - self.s(16), box_h / 2, self.s(3));
            let pen = CreatePen(PS_SOLID, self.s(2).max(1), if active { p.accent } else { p.sub_fg });
            let old = SelectObject(hdc, pen as HGDIOBJ);
            MoveToEx(hdc, cx - h - 1, cy - h / 2, null_mut());
            LineTo(hdc, cx, cy + h / 2 + 1);
            LineTo(hdc, cx + h + 2, cy - h / 2 - 1);
            SelectObject(hdc, old);
            DeleteObject(pen as HGDIOBJ);
        }
        EndPaint(hwnd, &ps);
    }

    /// WM_PAINT of the tab strip (called from its subclass).
    unsafe fn tabs_paint(&self, hwnd: HWND) {
        let p = self.pal();
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut cr);
        let mem = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, cr.right.max(1), cr.bottom.max(1));
        let old_bmp = SelectObject(mem, bmp as HGDIOBJ);
        let bg = CreateSolidBrush(p.bg);
        FillRect(mem, &cr, bg);
        DeleteObject(bg as HGDIOBJ);
        let line = CreateSolidBrush(p.line);
        FillRect(mem, &RECT { left: 0, top: cr.bottom - 1, right: cr.right, bottom: cr.bottom }, line);
        DeleteObject(line as HGDIOBJ);
        let items = self.tab_items();
        let spans = self.tab_spans(mem, &items);
        let counts = self.tab_counts(&items);
        let totals = self.tab_totals(&items);
        let selected = self.selected_tab(&items);
        let hot = self.tab_hot.get();
        let f = self.fonts.get();
        SetBkMode(mem, TRANSPARENT as i32);
        let e = if p.neon { self.s(14) } else { self.s(8) };
        for (i, ((label, _), &(l, r))) in items.iter().zip(spans.iter()).enumerate() {
            if r < 0 || l > cr.right {
                continue;
            }
            let badge_w = self.badge_width(mem, counts[i]);
            let is_sel = i == selected;
            let brand = if i > 0 { system_brand(label) } else { None };
            let cnt_w = self.count_width(mem, totals[i]);
            // Neon: a tab takes its brand's colour (the selected one outlines itself in it)
            let (ta, tb) = match brand {
                Some(b) if p.neon => (b.rgb(), b.rgb()),
                _ => (rgb(p.accent), rgb(p.accent2)),
            };
            if p.neon && (is_sel || i as isize == hot) {
                // a soft cyan-to-magenta wash for the selected tab, plain for the one under the mouse
                let st = if is_sel {
                    Style {
                        fill: Some((ta, 0.16)), fill_to: Some(tb),
                        border: Some((ta, 1.0)), border_to: Some(tb),
                        glow: Some((ta, self.s(4) as f32, 0.22)), ..Default::default()
                    }
                } else {
                    Style { fill: Some((rgb(p.btn_bg), 1.0)), border: Some((rgb(p.border), 1.0)), ..Default::default() }
                };
                self.neon_box(mem, RECT { left: l, top: self.s(3), right: r + 1, bottom: cr.bottom + e }, self.s(4), e, &st);
            } else if is_sel || i as isize == hot {
                // rounded on top only: the bottom corners are pushed below the strip and clipped
                let fill = CreateSolidBrush(if is_sel { p.field } else { p.btn_bg });
                let (ob, op) = (SelectObject(mem, fill as HGDIOBJ), SelectObject(mem, GetStockObject(NULL_PEN)));
                RoundRect(mem, l, self.s(3), r + 1, cr.bottom + e, e, e);
                SelectObject(mem, ob);
                SelectObject(mem, op);
                DeleteObject(fill as HGDIOBJ);
            }
            let text_color = if !p.neon {
                if is_sel { p.fg } else { p.sub_fg }
            } else if is_sel {
                colorref_of(ta)
            } else if let Some(b) = brand {
                mix_colorref(b.rgb(), rgb_from_colorref(p.sub_fg), 0.3) // the brand colour, a little muted
            } else {
                p.sub_fg
            };
            SetTextColor(mem, text_color);
            let old = SelectObject(mem, if is_sel { f.bold } else { f.ui } as HGDIOBJ);
            let t = w(label);
            let badge_space = if badge_w > 0 { badge_w + self.s(6) } else { 0 };
            let cnt_right = r - self.s(8) - badge_space;
            let label_right = cnt_right - cnt_w - self.s(4);
            let mut tr = RECT { left: l + self.s(6), top: self.s(3), right: label_right, bottom: cr.bottom - 1 };
            DrawTextW(mem, t.as_ptr(), -1, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
            SelectObject(mem, old);
            {
                // the number of projects in the tab, in a small quiet square
                let bh = self.s(17);
                let top = (self.s(3) + cr.bottom - 1 - bh) / 2;
                let st = Style { fill: Some((rgb(p.bg), 1.0)), border: Some((rgb(if is_sel && p.neon { colorref_of(ta) } else { p.border }), 1.0)), ..Default::default() };
                self.neon_box(mem, RECT { left: cnt_right - cnt_w, top, right: cnt_right, bottom: top + bh }, 0, self.s(4), &st);
                SetTextColor(mem, if is_sel { p.fg } else { p.sub_fg });
                let oldf = SelectObject(mem, f.badge as HGDIOBJ);
                let ct = w(&totals[i].to_string());
                let mut cr2 = RECT { left: cnt_right - cnt_w, top, right: cnt_right, bottom: top + bh };
                DrawTextW(mem, ct.as_ptr(), -1, &mut cr2, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(mem, oldf);
            }
            if badge_w > 0 {
                // iOS-style badge: red pill with the number, at the right end of the tab
                let bh = self.s(17);
                let top = (self.s(3) + cr.bottom - 1 - bh) / 2;
                let right = r - self.s(8);
                // smooth pill (a circle for one digit)
                let st = Style { fill: Some((rgb(BADGE_RED), 1.0)), ..Default::default() };
                self.neon_box(mem, RECT { left: right - badge_w, top, right: right + 1, bottom: top + bh + 1 }, 0, bh / 2, &st);
                SetTextColor(mem, 0x00FF_FFFF);
                let oldf = SelectObject(mem, f.badge as HGDIOBJ);
                let bt = w(&badge_text(counts[i]));
                let mut br = RECT { left: right - badge_w, top, right: right + 1, bottom: top + bh + 1 };
                DrawTextW(mem, bt.as_ptr(), -1, &mut br, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(mem, oldf);
            }
            if is_sel && p.neon {
                // glowing underline, cyan fading into magenta
                let st = Style { fill: Some((ta, 1.0)), fill_to: Some(tb), glow: Some((ta, self.s(5) as f32, 0.8)), ..Default::default() };
                self.neon_box(mem, RECT { left: l + self.s(6), top: cr.bottom - self.s(3), right: r - self.s(6), bottom: cr.bottom - 1 }, self.s(8), 0, &st);
            } else if is_sel {
                let accent = CreateSolidBrush(p.sel_bg);
                FillRect(mem, &RECT { left: l + self.s(6), top: cr.bottom - self.s(3), right: r - self.s(6), bottom: cr.bottom - 1 }, accent);
                DeleteObject(accent as HGDIOBJ);
            }
        }
        // scroll arrows: the tabs run under nothing at the ends, the arrows sit on a plain strip
        let g = self.tab_gutter.get();
        if g > 0 {
            let (_, _, max) = self.tabs_metrics(hwnd);
            let scroll = self.tab_scroll.get();
            let back = CreateSolidBrush(p.bg);
            let line = CreateSolidBrush(p.line);
            for (x0, x1) in [(0, g), (cr.right - g, cr.right)] {
                FillRect(mem, &RECT { left: x0, top: 0, right: x1, bottom: cr.bottom }, back);
                FillRect(mem, &RECT { left: x0, top: cr.bottom - 1, right: x1, bottom: cr.bottom }, line);
            }
            DeleteObject(back as HGDIOBJ);
            DeleteObject(line as HGDIOBJ);
            for (left, on) in [(true, scroll > 0), (false, scroll < max)] {
                let m = self.s(3);
                let (x0, x1) = if left { (self.s(2), g - self.s(3)) } else { (cr.right - g + self.s(3), cr.right - self.s(2)) };
                let tone = if on { if p.neon { p.accent } else { p.fg } } else { p.none_fg };
                let st = Style {
                    fill: Some((rgb(p.btn_bg), 1.0)),
                    border: Some((rgb(if on && p.neon { p.accent } else { p.border }), 1.0)),
                    glow: if on && p.neon { Some((rgb(p.accent), self.s(3) as f32, 0.35)) } else { None },
                    ..Default::default()
                };
                let (top, bottom) = (self.s(5), cr.bottom - self.s(4));
                self.neon_box(mem, RECT { left: x0, top, right: x1, bottom }, m, (bottom - top) / 2, &st);
                let (cx, cy, h) = ((x0 + x1) / 2, (top + bottom) / 2, self.s(4));
                let pen = CreatePen(PS_SOLID, self.s(2).max(1), tone);
                let oldp = SelectObject(mem, pen as HGDIOBJ);
                let dir = if left { -1 } else { 1 };
                MoveToEx(mem, cx + dir * (-h / 2), cy - h, null_mut());
                LineTo(mem, cx + dir * (h / 2 + 1), cy);
                LineTo(mem, cx + dir * (-h / 2), cy + h + 1);
                SelectObject(mem, oldp);
                DeleteObject(pen as HGDIOBJ);
            }
        }
        BitBlt(hdc, 0, 0, cr.right, cr.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old_bmp);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
    }

    /// Mouse messages of the tab strip: hover, click to select, wheel to scroll, right click on a
    /// category for its menu.
    unsafe fn tabs_mouse(&self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
        let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
        let hit = |app: &App| -> Option<usize> {
            let (spans, view, _) = app.tabs_metrics(hwnd);
            if app.tab_gutter.get() > 0 && (x < app.tab_gutter.get() || x >= view) {
                return None; // on a scroll arrow
            }
            spans.iter().position(|&(l, r)| x >= l && x < r)
        };
        match msg {
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                let now = hit(self).map_or(-1, |i| i as isize);
                if now != self.tab_hot.get() {
                    self.tab_hot.set(now);
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            WM_MOUSELEAVE => {
                self.tab_hot.set(-1);
                InvalidateRect(hwnd, null(), 0);
            }
            WM_LBUTTONDOWN => {
                let g = self.tab_gutter.get();
                let (_, view, max) = self.tabs_metrics(hwnd);
                if g > 0 && (x < g || x >= view) {
                    // an arrow: a step of about three tabs
                    let step = self.s(200);
                    let to = if x < g { self.tab_scroll.get() - step } else { self.tab_scroll.get() + step };
                    self.tab_scroll.set(to.clamp(0, max));
                    InvalidateRect(hwnd, null(), 0);
                } else if let Some(i) = hit(self) {
                    self.select_tab(i);
                }
            }
            WM_RBUTTONUP => {
                let items = self.tab_items();
                if let Some(i) = hit(self).filter(|&i| i > 0 && i < items.len()) {
                    let name = items[i].0.clone();
                    let mut pt = POINT { x, y };
                    ClientToScreen(hwnd, &mut pt);
                    let menu = CreatePopupMenu();
                    AppendMenuW(menu, MF_STRING, M_TAB_DELETE as usize, w(t("Delete this category")).as_ptr());
                    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, self.hwnd.get(), null());
                    DestroyMenu(menu);
                    if cmd as u32 == M_TAB_DELETE {
                        self.delete_category(&name);
                    }
                }
            }
            WM_MOUSEWHEEL => {
                let delta = ((wp >> 16) & 0xFFFF) as i16 as i32;
                let (_, _, max) = self.tabs_metrics(hwnd);
                self.tab_scroll.set((self.tab_scroll.get() - delta * self.s(60) / 120).clamp(0, max));
                InvalidateRect(hwnd, null(), 0);
            }
            _ => {}
        }
    }

    /// Delete a category after asking; its projects stay in the list, without a category.
    fn delete_category(&self, name: &str) {
        let n = self.data.borrow().projects.iter().filter(|p| p.category.as_deref().is_some_and(|c| same_category(c, name))).count();
        let text = if n > 0 {
            tr!("Delete the category \"{}\"?\n\nIts {} stay in the list, without a category.", name, count(n, t("project"), t("projects")))
        } else {
            tr!("Delete the empty category \"{}\"?", name)
        };
        if message_box(self.hwnd.get(), &text, MB_YESNO | MB_ICONQUESTION) != IDYES {
            return;
        }
        remove_category(&mut self.data.borrow_mut(), name);
        self.persist();
        let on_it = self.cat_filter.borrow().as_deref().is_some_and(|f| same_category(f, name));
        if on_it {
            *self.cat_filter.borrow_mut() = None;
        }
        self.refresh_categories();
        self.render();
        self.set_status(&tr!("Category \"{}\" deleted.", name));
    }

    /// "Search": look for the words in the repository box on GitHub and GitLab and offer what was
    /// found. Choosing a result runs the normal "Add project" with its address.
    fn search_projects(&self) {
        if self.busy.get() {
            return;
        }
        let hwnd = self.hwnd.get();
        let text = unsafe {
            let e = self.ctl.get().entry;
            let n = GetWindowTextLengthW(e).max(0) as usize;
            let mut buf = vec![0u16; n + 2];
            GetWindowTextW(e, buf.as_mut_ptr(), buf.len() as i32);
            from_wide_buf(&buf)
        };
        let Some(query) = clean_query(&text) else {
            message_box(hwnd, t("Type a few words in the repository box first (for example: nier recomp), then press Search."), MB_OK | MB_ICONINFORMATION);
            return;
        };
        if parse_project_ref(&query).is_some() {
            message_box(hwnd, t("That is the address of a project: press \"Add project\" to add it. Search is for words, such as: nier recomp"), MB_OK | MB_ICONINFORMATION);
            return;
        }
        let token = self.token();
        self.set_busy(true, Some(&tr!("Searching for \"{}\" ...", query)));
        let net = self.net.clone();
        let target = hwnd as usize;
        std::thread::spawn(move || {
            let (hits, problems) = search_projects(&*net, &query, &token);
            post_job(target, Job::Search { query, hits, problems });
        });
    }

    /// The search results as a menu under the Search button; the chosen one is added.
    fn show_search_results(&self, hits: &[SearchHit], problems: &[String]) {
        unsafe {
            let hwnd = self.hwnd.get();
            let menu = CreatePopupMenu();
            let mut last_host = "";
            for (i, h) in hits.iter().enumerate() {
                if h.host != last_host {
                    if !last_host.is_empty() {
                        AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    }
                    let site = if h.host == "github.com" { "GitHub" } else { "GitLab" };
                    let count = hits.iter().filter(|x| x.host == h.host).count();
                    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w(&format!("{} ({})", site, count)).as_ptr());
                    last_host = h.host;
                }
                let mut text = format!("{}   \u{2605}{}", h.name, h.stars);
                if !h.updated.is_empty() {
                    text.push_str(&format!("   {}", h.updated));
                }
                if !h.description.is_empty() {
                    text.push_str(&format!("   -   {}", h.description.chars().take(70).collect::<String>()));
                }
                AppendMenuW(menu, MF_STRING, (M_SEARCH_BASE + i as u32) as usize, w(&text.replace('&', "&&")).as_ptr());
            }
            if !problems.is_empty() {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                for pr in problems {
                    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w(&pr.chars().take(90).collect::<String>().replace('&', "&&")).as_ptr());
                }
            }
            let mut rc: RECT = std::mem::zeroed();
            GetWindowRect(GetDlgItem(hwnd, ID_SEARCH), &mut rc);
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN, rc.left, rc.bottom, 0, hwnd, null());
            DestroyMenu(menu);
            if let Some(h) = (cmd as u32).checked_sub(M_SEARCH_BASE).and_then(|i| hits.get(i as usize)) {
                SetWindowTextW(self.ctl.get().entry, w(&h.url).as_ptr());
                self.add_project();
            }
        }
    }

    /// "Sort by system": file every project that has no category yet under the system written in
    /// its name, e.g. "(PS4)". Shows what will happen and asks first; categories chosen by hand are
    /// never touched.
    fn sort_by_system(&self) {
        let plan = plan_by_system(&self.data.borrow());
        let hwnd = self.hwnd.get();
        if plan.groups.is_empty() {
            let why = if plan.already_filed > 0 && plan.no_system == 0 {
                t("Every project already has a category.")
            } else {
                t("No project without a category has a system in its name (for example \"Game (PS4)\" or \"Game (X360)\").")
            };
            message_box(hwnd, why, MB_OK | MB_ICONINFORMATION);
            return;
        }
        let total: usize = plan.groups.iter().map(|g| g.1.len()).sum();
        let n = plan.groups.len();
        let mut text = tr!("{} have a system in their name. They will be filed under {}:\n\n", count(total, t("project"), t("projects")), count(n, t("category"), t("categories")));
        for (cat, keys) in plan.groups.iter().take(12) {
            text.push_str(&format!("    {}  ({})\n", cat, keys.len()));
        }
        if n > 12 {
            text.push_str(&tr!("    ... and {} more\n", n - 12));
        }
        text.push('\n');
        if plan.no_system > 0 {
            text.push_str(&tr!("{} without a system in their name stay as they are.\n", count(plan.no_system, t("project"), t("projects"))));
        }
        if plan.already_filed > 0 {
            text.push_str(&tr!("{} that already have a category are not touched.\n", count(plan.already_filed, t("project"), t("projects"))));
        }
        text.push_str(t("\nYou can still change any project afterwards: right-click > Category.\n\nContinue?"));
        if message_box(hwnd, &text, MB_YESNO | MB_ICONQUESTION) != IDYES {
            return;
        }
        let (done, left_out) = apply_system_plan(&mut self.data.borrow_mut(), &plan);
        self.persist();
        self.refresh_categories();
        self.render();
        let mut msg = tr!("Filed {} by system.", count(done, t("project"), t("projects")));
        if left_out > 0 {
            msg.push_str(&tr!(" {} left out: there can be at most {} categories.", left_out, MAX_CATEGORIES));
        }
        self.set_status(&msg);
    }

    /// File the selected projects under `typed` (blank = no category).
    fn set_category_of_selected(&self, typed: &str) {
        let keys = self.selected_keys();
        if keys.is_empty() {
            return;
        }
        let res = assign_category(&mut self.data.borrow_mut(), &keys, typed);
        match res {
            Err(e) => {
                message_box(self.hwnd.get(), &e, MB_OK | MB_ICONINFORMATION);
            }
            Ok(cat) => {
                self.persist();
                self.refresh_categories();
                self.render();
                self.set_status(&match cat {
                    Some(c) => tr!("Moved {} to {}.", count(keys.len(), t("project"), t("projects")), c),
                    None => tr!("Removed the category of {}.", count(keys.len(), t("project"), t("projects"))),
                });
            }
        }
    }

    // ---- covers ----
    fn cover_dir(&self) -> PathBuf {
        self.data_path.parent().map(|p| p.join("covers")).unwrap_or_else(|| PathBuf::from("covers"))
    }

    fn cover_path(&self, key: &str) -> PathBuf {
        self.cover_dir().join(cover_name(key))
    }

    /// The cover of a project, read from disk once (`None`: it has none).
    fn cover_of(&self, key: &str) -> Option<Pixmap> {
        let mut m = self.covers.borrow_mut();
        m.entry(key.to_string()).or_insert_with(|| std::fs::read(self.cover_path(key)).ok().and_then(|b| read_cover(&b))).clone()
    }

    fn set_cover(&self) {
        let Some(p) = self.first_selected() else {
            self.set_status(t("Select a project first."));
            return;
        };
        let hwnd = self.hwnd.get();
        let Some(path) = open_image_dialog(hwnd) else { return };
        let key = project_key(&p);
        let made = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| prepare_cover(&b));
        match made {
            Ok(jpg) => {
                let _ = std::fs::create_dir_all(self.cover_dir());
                if let Err(e) = std::fs::write(self.cover_path(&key), &jpg) {
                    message_box(hwnd, &tr!("Could not write the file:\n{}", e), MB_OK | MB_ICONERROR);
                    return;
                }
                self.covers.borrow_mut().remove(&key);
                self.fx_cache.borrow_mut().clear();
                self.grid_invalidate();
                self.hide_cover();
                self.set_status(t("Cover set."));
            }
            Err(_) => {
                message_box(hwnd, t("The picture could not be read."), MB_OK | MB_ICONERROR);
            }
        }
    }

    fn clear_cover(&self) {
        let Some(p) = self.first_selected() else { return };
        let key = project_key(&p);
        let _ = std::fs::remove_file(self.cover_path(&key));
        self.covers.borrow_mut().insert(key, None);
        self.fx_cache.borrow_mut().clear();
        self.grid_invalidate();
        self.hide_cover();
        self.set_status(t("Cover removed."));
    }

    /// The projects selected in the list.
    fn selected_projects(&self) -> Vec<Project> {
        let keys = self.selected_keys();
        let d = self.data.borrow();
        keys.iter().filter_map(|k| d.projects.iter().find(|p| &project_key(p) == k).cloned()).collect()
    }

    /// Look for the covers of the selected projects in the Libretro archive. One project: its versions
    /// (regions) are offered to choose from. Several: sure matches only, and a cover already there stays.
    fn find_covers(&self) {
        if self.cover_busy.get() {
            return;
        }
        let projects = self.selected_projects();
        if projects.is_empty() {
            self.set_status(t("Select one or more projects first."));
            return;
        }
        let single = projects.len() == 1;
        let jobs: Vec<CoverJob> = projects.iter().map(|p| CoverJob::of(p, self.cover_path(&project_key(p)).is_file())).collect();
        self.cover_busy.set(true);
        self.set_status(t("Looking for covers ..."));
        let (net, dir, target) = (self.net.clone(), self.cover_dir(), self.hwnd.get() as usize);
        let key = self.data.borrow().settings.steamgriddb_key.clone();
        std::thread::spawn(move || {
            let report = run_cover_search(&*net, &dir, jobs, single, &key);
            post_job(target, Job::Covers(report));
        });
    }

    /// A search is over: new covers are picked up, then the result is told (or the versions offered).
    fn on_covers(&self, r: CoverReport) {
        self.cover_busy.set(false);
        {
            let mut m = self.covers.borrow_mut();
            for k in &r.found {
                m.remove(k);
            }
        }
        self.fx_cache.borrow_mut().clear();
        self.grid_invalidate();
        self.hide_cover();
        if let Some((key, name, options)) = r.choose {
            self.pick_cover_version(key, name, options);
            return;
        }
        let err = r.first_error.clone().unwrap_or_default();
        let msg = match &r.single {
            Some(name) if !r.found.is_empty() => tr!("Cover found for {}.", name),
            Some(name) if r.no_system > 0 => tr!("{} has no known system. Write it in the name, like (PS1), or file the project in a category named after it.", name),
            Some(_) if r.failed > 0 => tr!("Could not get the covers: {}", err),
            Some(name) => tr!("No cover found for {}.", name),
            None => tr!("Covers: {} found, {} already had one, {} not found, {} without a known system, {} failed.", r.found.len(), r.already, r.not_found, r.no_system, r.failed),
        };
        self.set_status(&msg);
        if r.single.is_none() && r.failed > 0 && !err.is_empty() {
            message_box(self.hwnd.get(), &tr!("Could not get the covers: {}", err), MB_OK | MB_ICONINFORMATION);
        }
    }

    /// A menu of the versions the archive has for one game; the one chosen is downloaded.
    fn pick_cover_version(&self, key: String, name: String, options: Vec<(String, CoverSource)>) {
        unsafe {
            let menu = CreatePopupMenu();
            for (i, (label, _)) in options.iter().enumerate() {
                AppendMenuW(menu, MF_STRING, (M_COVER_PICK_BASE + i as u32) as usize, w(&label.replace('&', "&&")).as_ptr());
            }
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd.get());
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, self.hwnd.get(), null());
            DestroyMenu(menu);
            let Some(source) = (cmd as u32).checked_sub(M_COVER_PICK_BASE).and_then(|i| options.get(i as usize)).map(|o| o.1.clone()) else {
                self.set_status("");
                return;
            };
            self.cover_busy.set(true);
            self.set_status(t("Looking for covers ..."));
            let (net, dir, target) = (self.net.clone(), self.cover_dir(), self.hwnd.get() as usize);
            let sgdb = self.data.borrow().settings.steamgriddb_key.clone();
            std::thread::spawn(move || {
                let mut r = CoverReport { single: Some(name), ..Default::default() };
                match fetch_source(&*net, &sgdb, &source).and_then(|jpg| save_cover(&dir, &key, &jpg).map_err(GitHubError::Other)) {
                    Ok(()) => r.found.push(key),
                    Err(e) => {
                        r.failed = 1;
                        r.first_error = Some(e.to_string());
                    }
                }
                post_job(target, Job::Covers(r));
            });
        }
    }

    pub(crate) fn hide_cover(&self) {
        unsafe {
            let cw = self.cover_wnd.get();
            if !cw.is_null() && IsWindowVisible(cw) != 0 {
                ShowWindow(cw, SW_HIDE);
            }
            self.cover_row.set(-1);
            self.cover_shown.set(false);
            KillTimer(self.hwnd.get(), TIMER_COVER);
        }
    }

    /// The mouse moved over the list: a new row starts the wait before its cover appears.
    unsafe fn cover_mouse(&self, x: i32, y: i32) {
        if self.data.borrow().settings.no_cover_popup {
            return;
        }
        let c = self.ctl.get();
        let mut hti: LVHITTESTINFO = std::mem::zeroed();
        hti.pt = POINT { x, y };
        let row = SendMessageW(c.list, LVM_HITTEST, 0, &mut hti as *mut LVHITTESTINFO as isize);
        if row == self.cover_row.get() {
            return;
        }
        self.hide_cover();
        if row >= 0 {
            self.cover_row.set(row);
            self.cover_since.set(Some(std::time::Instant::now()));
            SetTimer(self.hwnd.get(), TIMER_COVER, 100, None);
        }
    }

    fn cover_tick(&self) {
        unsafe {
            let row = self.cover_row.get();
            if row < 0 {
                KillTimer(self.hwnd.get(), TIMER_COVER);
                return;
            }
            let c = self.ctl.get();
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            if WindowFromPoint(pt) != c.list {
                self.hide_cover();
                return;
            }
            let mut cp = pt;
            ScreenToClient(c.list, &mut cp);
            let mut hti: LVHITTESTINFO = std::mem::zeroed();
            hti.pt = cp;
            if SendMessageW(c.list, LVM_HITTEST, 0, &mut hti as *mut LVHITTESTINFO as isize) != row {
                self.hide_cover();
                return;
            }
            if !self.cover_shown.get() && self.cover_since.get().is_some_and(|t0| t0.elapsed().as_millis() >= COVER_DELAY_MS) {
                self.show_cover(row, pt);
            }
        }
    }

    unsafe fn ensure_cover_window(&self) -> HWND {
        if self.cover_wnd.get().is_null() {
            let class = w("KZ_CoverPopup");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(cover_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: self.hinst,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
                hIconSm: null_mut(),
            };
            RegisterClassExW(&wc);
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
                class.as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, self.hwnd.get(), null_mut(), self.hinst, null(),
            );
            self.cover_wnd.set(h);
        }
        self.cover_wnd.get()
    }

    /// Show the cover of a row next to the mouse, inside the screen it is on. A project without a cover
    /// shows a card with its name.
    unsafe fn show_cover(&self, row: isize, pt: POINT) {
        self.cover_shown.set(true);
        let project = {
            let (d, v) = (self.data.borrow(), self.view.borrow());
            usize::try_from(row).ok().and_then(|r| v.get(r)).and_then(|&i| d.projects.get(i)).cloned()
        };
        let Some(project) = project else { return };
        let key = project_key(&project);
        let hw = self.ensure_cover_window();
        if hw.is_null() {
            return;
        }
        let b = self.s(2);
        let (pw, ph) = if let Some(src) = self.cover_of(&key) {
            // as big as it was stored (up to 256 px at 100% scale), never enlarged
            let side = (src.w.max(src.h) as i32 * self.dpi.get() as i32 / 96).min(self.s(COVER_SIDE as i32)).max(2);
            let ck = format!("cover:{}:{}", key, side);
            let mut cache = self.fx_cache.borrow_mut();
            let pm = cache.entry(ck.clone()).or_insert_with(|| fit_inside(&src, side as usize));
            *self.cover_cache_key.borrow_mut() = ck;
            *self.cover_card.borrow_mut() = None;
            (pm.w as i32, pm.h as i32)
        } else {
            let name = display_name(&project);
            let system = system_tag(&name).or_else(|| project.category.clone().filter(|c| system_brand(c).is_some())).unwrap_or_default();
            let col = system_brand(&system).map(|b| b.rgb()).unwrap_or_else(|| rgb(self.pal().accent));
            *self.cover_card.borrow_mut() = Some((name, system, col));
            self.cover_cache_key.borrow_mut().clear();
            (self.s(216), self.s(216))
        };
        let (ww, wh) = (pw + 2 * b, ph + 2 * b);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let wa = mi.rcWork;
        let gap = self.s(24);
        let mut x = pt.x + gap;
        if x + ww > wa.right {
            x = pt.x - gap - ww;
        }
        let y = (pt.y - wh / 2).min(wa.bottom - wh).max(wa.top);
        SetWindowPos(hw, HWND_TOPMOST, x.max(wa.left), y, ww, wh, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        InvalidateRect(hw, null(), 0);
    }

    /// The card of a game without a cover: its name, large, with its system, in the colour of the system.
    unsafe fn paint_card(&self, hdc: HDC, rc: RECT, name: &str, system: &str, col: Rgb) {
        let p = self.pal();
        let br = CreateSolidBrush(p.bg);
        FillRect(hdc, &rc, br);
        DeleteObject(br as HGDIOBJ);
        let dark = |c: u8, k: f32| (c as f32 * k) as u8;
        let st = Style {
            fill: Some((Rgb(dark(col.0, 0.30), dark(col.1, 0.30), dark(col.2, 0.30)), 1.0)),
            fill_to: Some(Rgb(dark(col.0, 0.12), dark(col.1, 0.12), dark(col.2, 0.12))),
            border: Some((col, (self.dpi.get() as f32 / 96.0 * 1.6).max(1.0))),
            glow: Some((col, self.s(7) as f32, 0.45)),
            ..Default::default()
        };
        let inner = RECT { left: rc.left + self.s(6), top: rc.top + self.s(6), right: rc.right - self.s(6), bottom: rc.bottom - self.s(6) };
        self.neon_box(hdc, inner, 0, self.s(14), &st);
        SetBkMode(hdc, TRANSPARENT as i32);
        let pad = self.s(16);
        let text_rc = RECT { left: inner.left + pad, top: inner.top + self.s(34), right: inner.right - pad, bottom: inner.bottom - self.s(18) };
        let wide = w(name);
        // the biggest size that fits, so a short name is large and a long one still shows whole
        for size in [30, 26, 22, 19, 16, 13] {
            let font = CreateFontW(-self.s(size), 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, w("Segoe UI").as_ptr());
            let old = SelectObject(hdc, font as HGDIOBJ);
            let mut calc = text_rc;
            DrawTextW(hdc, wide.as_ptr(), -1, &mut calc, DT_CALCRECT | DT_WORDBREAK | DT_CENTER | DT_NOPREFIX);
            let (th, avail) = (calc.bottom - calc.top, text_rc.bottom - text_rc.top);
            if th <= avail || size == 13 {
                let mut at = text_rc;
                at.top += ((avail - th) / 2).max(0);
                SetTextColor(hdc, p.fg);
                DrawTextW(hdc, wide.as_ptr(), -1, &mut at, DT_WORDBREAK | DT_CENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
                SelectObject(hdc, old);
                DeleteObject(font as HGDIOBJ);
                break;
            }
            SelectObject(hdc, old);
            DeleteObject(font as HGDIOBJ);
        }
        if !system.is_empty() {
            let font = CreateFontW(-self.s(15), 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, w("Segoe UI").as_ptr());
            let old = SelectObject(hdc, font as HGDIOBJ);
            SetTextColor(hdc, col.0 as u32 | (col.1 as u32) << 8 | (col.2 as u32) << 16);
            let mut at = RECT { left: inner.left + pad, top: inner.top + self.s(10), right: inner.right - pad, bottom: inner.top + self.s(32) };
            DrawTextW(hdc, w(system).as_ptr(), -1, &mut at, DT_CENTER | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(hdc, old);
            DeleteObject(font as HGDIOBJ);
        }
    }

    unsafe fn cover_paint(&self, hwnd: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let p = self.pal();
        let card = self.cover_card.borrow().clone();
        if let Some((name, system, col)) = card {
            self.paint_card(hdc, rc, &name, &system, col);
            EndPaint(hwnd, &ps);
            return;
        }
        let edge = if p.neon { p.accent } else { p.border };
        let br = CreateSolidBrush(edge);
        FillRect(hdc, &rc, br);
        DeleteObject(br as HGDIOBJ);
        let b = self.s(2);
        if let Some(pm) = self.fx_cache.borrow().get(self.cover_cache_key.borrow().as_str()) {
            blend_pixmap(hdc, b, b, pm);
        }
        EndPaint(hwnd, &ps);
    }

    // ---- hover pencil ----
    fn hide_pencil(&self) {
        unsafe {
            let pc = self.pencil.get();
            if !pc.is_null() && IsWindowVisible(pc) != 0 {
                ShowWindow(pc, SW_HIDE);
            }
            self.pencil_row.set(-1);
            KillTimer(self.hwnd.get(), TIMER_PENCIL);
        }
    }

    /// Mouse moved over the list (called from the list's subclass).
    unsafe fn list_mouse_move(&self, x: i32, y: i32) {
        let c = self.ctl.get();
        if GetFocus() != c.list && !GetFocus().is_null() && GetParent(GetFocus()) == c.list {
            return; // a rename box is open
        }
        let mut hti: LVHITTESTINFO = std::mem::zeroed();
        hti.pt = POINT { x, y };
        let row = SendMessageW(c.list, LVM_HITTEST, 0, &mut hti as *mut LVHITTESTINFO as isize);
        if row < 0 || row as usize >= self.view.borrow().len() {
            return; // the timer hides the pencil once the mouse is really gone
        }
        if row == self.pencil_row.get() && IsWindowVisible(self.pencil.get()) != 0 {
            return;
        }
        let mut r: RECT = std::mem::zeroed();
        r.left = LVIR_BOUNDS as i32;
        r.top = 0;
        SendMessageW(c.list, LVM_GETSUBITEMRECT, row as usize, &mut r as *mut RECT as isize);
        let col_right = SendMessageW(c.list, LVM_GETCOLUMNWIDTH, 0, 0) as i32 - GetScrollPos(c.list, SB_HORZ);
        let size = self.s(20);
        let mut hr: RECT = std::mem::zeroed();
        GetWindowRect(c.header, &mut hr);
        if r.top < hr.bottom - hr.top {
            return; // under the header
        }
        let mut pt = POINT { x: (col_right - size - self.s(4)).max(0), y: r.top + ((r.bottom - r.top) - size) / 2 };
        MapWindowPoints(c.list, self.hwnd.get(), &mut pt, 1);
        self.pencil_row.set(row);
        SetWindowPos(self.pencil.get(), HWND_TOP, pt.x, pt.y, size, size, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        RedrawWindow(self.pencil.get(), null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
        SetTimer(self.hwnd.get(), TIMER_PENCIL, 120, None);
    }

    fn pencil_tick(&self) {
        unsafe {
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            let (c, pc) = (self.ctl.get(), self.pencil.get());
            let mut lr: RECT = std::mem::zeroed();
            let mut pr: RECT = std::mem::zeroed();
            GetWindowRect(c.list, &mut lr);
            GetWindowRect(pc, &mut pr);
            let inside = |r: &RECT| pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom;
            if !(inside(&lr) || inside(&pr)) || WindowFromPoint(pt).is_null() {
                self.hide_pencil();
            }
        }
    }

    fn pencil_clicked(&self) {
        let row = self.pencil_row.get();
        self.hide_pencil();
        self.rename_row(row);
    }

    /// Select just this row and open the inline name editor on it.
    fn rename_row(&self, row: isize) {
        if row >= 0 {
            unsafe {
                let c = self.ctl.get();
                let mut one: LVITEMW = std::mem::zeroed();
                one.stateMask = LVIS_SELECTED;
                SendMessageW(c.list, LVM_SETITEMSTATE, usize::MAX, &one as *const LVITEMW as isize);
                one.state = LVIS_SELECTED | LVIS_FOCUSED;
                one.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
                SendMessageW(c.list, LVM_SETITEMSTATE, row as usize, &one as *const LVITEMW as isize);
                SetFocus(c.list);
                SendMessageW(c.list, LVM_EDITLABELW, row as usize, 0);
            }
        }
    }

    unsafe fn custom_draw(&self, cd: *mut NMLVCUSTOMDRAW) -> isize {
        let cd = &mut *cd;
        let p = self.pal();
        let c = self.ctl.get();
        match cd.nmcd.dwDrawStage {
            CDDS_PREPAINT => (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize,
            CDDS_ITEMPREPAINT => {
                // Each row is drawn completely here (background, selection, text), so the colours
                // are exactly ours, the selection turns blue at once and no theme animation or
                // pale theme colour can get in the way.
                let row = cd.nmcd.dwItemSpec;
                let (bg, fg) = self.row_colors(row as isize);
                let hdc = cd.nmcd.hdc;
                let mut ir: RECT = std::mem::zeroed();
                ir.left = LVIR_BOUNDS as i32;
                if SendMessageW(c.list, LVM_GETITEMRECT, row, &mut ir as *mut RECT as isize) == 0 {
                    return CDRF_DODEFAULT as isize;
                }
                let mut cr: RECT = std::mem::zeroed();
                GetClientRect(c.list, &mut cr);
                let br = CreateSolidBrush(bg);
                FillRect(hdc, &RECT { left: 0, top: ir.top, right: cr.right, bottom: ir.bottom }, br);
                DeleteObject(br as HGDIOBJ);
                let f = self.fonts.get();
                let (font, font_bold) = if p.neon { (f.row, f.row_bold) } else { (f.ui, f.bold) };
                let old = SelectObject(hdc, font as HGDIOBJ);
                SetBkMode(hdc, TRANSPARENT as i32);
                SetTextColor(hdc, fg);
                let pad = self.s(6);
                let kind = if p.neon { self.row_kind(row as isize) } else { RowKind::Plain };
                let news = kind == RowKind::Update;
                let selected = SendMessageW(c.list, LVM_GETITEMSTATE, row, LVIS_SELECTED as isize) as u32 & LVIS_SELECTED != 0;
                let mid = (ir.top + ir.bottom) / 2;
                if p.neon {
                    if selected {
                        let bar = Style { fill: Some((rgb(p.accent2), 1.0)), glow: Some((rgb(p.accent2), self.s(3) as f32, 0.8)), ..Default::default() };
                        self.neon_box(hdc, RECT { left: 0, top: ir.top + self.s(5), right: self.s(3), bottom: ir.bottom - self.s(5) }, self.s(4), 0, &bar);
                    }
                    if news {
                        let d = self.s(8);
                        let dot = Style { fill: Some((rgb(p.accent2), 1.0)), glow: Some((rgb(p.accent2), self.s(4) as f32, 0.9)), ..Default::default() };
                        self.neon_box(hdc, RECT { left: self.s(10), top: mid - d / 2, right: self.s(10) + d, bottom: mid - d / 2 + d }, self.s(5), d / 2, &dot);
                    }
                }
                let mut x = -GetScrollPos(c.list, SB_HORZ);
                for col in 0..COLS.len() {
                    let wd = SendMessageW(c.list, LVM_GETCOLUMNWIDTH, col, 0) as i32;
                    if x + wd > 0 && x < cr.right {
                        let text = self.cell_text(row, col);
                        let t = w(&text);
                        let mut tr = RECT { left: x + pad, top: ir.top, right: x + wd - pad, bottom: ir.bottom };
                        let (mut color, mut bold) = (fg, false);
                        if p.neon {
                            let plain = !selected && kind != RowKind::Error && kind != RowKind::NoRelease;
                            match col {
                                0 => {
                                    tr.left += self.s(18);
                                    bold = news;
                                }
                                1 | 3 | 5 if plain => color = p.sub_fg,
                                2 if kind != RowKind::Error && kind != RowKind::NoRelease => {
                                    color = if news { p.update_fg } else { p.accent };
                                    bold = true;
                                }
                                _ => {}
                            }
                        }
                        if col == 0 && self.thumbs_on() {
                            let side = self.thumb_side();
                            let left = x + if p.neon { self.s(22) } else { self.s(6) };
                            self.draw_thumb(hdc, row as isize, left, mid - side / 2, side);
                            tr.left = left + side + self.s(8);
                        }
                        if p.neon && col == 4 && news {
                            let (label, detail) = match text.split_once(": ") {
                                Some((a, b)) => (a.to_string(), b.to_string()),
                                None => (text.clone(), String::new()),
                            };
                            let lt = w(&label);
                            SelectObject(hdc, font_bold as HGDIOBJ);
                            let mut calc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                            DrawTextW(hdc, lt.as_ptr(), -1, &mut calc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
                            let ph = (ir.bottom - ir.top - self.s(10)).max(self.s(14));
                            let pill_left = x + self.s(4);
                            let pill_right = (pill_left + (calc.right - calc.left) + self.s(22)).min(x + wd - self.s(2));
                            let st = Style { fill: Some((rgb(p.accent2), 0.6)), border: Some((rgb(p.accent2), 1.2)), glow: Some((rgb(p.accent2), self.s(4) as f32, 0.5)), ..Default::default() };
                            self.neon_box(hdc, RECT { left: pill_left, top: mid - ph / 2, right: pill_right, bottom: mid - ph / 2 + ph }, self.s(5), ph / 2, &st);
                            SetTextColor(hdc, 0x00FF_FFFF); // white on the glowing pill: readable at a glance
                            let mut lr = RECT { left: pill_left, top: ir.top, right: pill_right, bottom: ir.bottom };
                            DrawTextW(hdc, lt.as_ptr(), -1, &mut lr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                            if !detail.is_empty() && pill_right + self.s(8) < x + wd - pad {
                                SelectObject(hdc, font as HGDIOBJ);
                                SetTextColor(hdc, p.sub_fg);
                                let dt = w(&detail);
                                let mut dr = RECT { left: pill_right + self.s(8), top: ir.top, right: x + wd - pad, bottom: ir.bottom };
                                DrawTextW(hdc, dt.as_ptr(), -1, &mut dr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                            }
                            SelectObject(hdc, font as HGDIOBJ);
                            SetTextColor(hdc, fg);
                        } else {
                            if p.neon && col == 4 && kind == RowKind::UpToDate {
                                let d = self.s(7);
                                let dot = Style { fill: Some((rgb(OK_GREEN), 1.0)), glow: Some((rgb(OK_GREEN), self.s(3) as f32, 0.6)), ..Default::default() };
                                self.neon_box(hdc, RECT { left: x + self.s(8), top: mid - d / 2, right: x + self.s(8) + d, bottom: mid - d / 2 + d }, self.s(4), d / 2, &dot);
                                tr.left = x + self.s(22);
                                color = if selected { fg } else { p.sub_fg };
                            }
                            SelectObject(hdc, if bold { font_bold } else { font } as HGDIOBJ);
                            SetTextColor(hdc, color);
                            DrawTextW(hdc, t.as_ptr(), -1, &mut tr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                        }
                    }
                    x += wd;
                }
                SelectObject(hdc, old);
                CDRF_SKIPDEFAULT as isize
            }
            x if x == (CDDS_ITEMPREPAINT | CDDS_SUBITEM) => {
                let (bg, fg) = self.row_colors(cd.nmcd.dwItemSpec as isize);
                cd.clrTextBk = bg;
                cd.clrText = fg;
                cd.nmcd.uItemState &= !(CDIS_SELECTED | CDIS_FOCUS);
                CDRF_NEWFONT as isize
            }
            CDDS_POSTPAINT => {
                // thin lines between the columns, from under the header to the last row
                let mut cr: RECT = std::mem::zeroed();
                GetClientRect(c.list, &mut cr);
                let mut hr: RECT = std::mem::zeroed();
                GetWindowRect(c.header, &mut hr);
                let head_h = hr.bottom - hr.top;
                let scroll = GetScrollPos(c.list, SB_HORZ);
                let line = CreateSolidBrush(p.line);
                // thin line under every row (drawn here, once, after all rows)
                let top = SendMessageW(c.list, LVM_GETTOPINDEX, 0, 0).max(0) as usize;
                let per_page = SendMessageW(c.list, LVM_GETCOUNTPERPAGE, 0, 0).max(0) as usize + 1;
                let total = self.view.borrow().len();
                let mut rows_bottom = head_h; // column lines stop at the last row; empty space below stays plain
                for row in top..(top + per_page).min(total) {
                    let mut ir: RECT = std::mem::zeroed();
                    ir.left = LVIR_BOUNDS as i32;
                    if SendMessageW(c.list, LVM_GETITEMRECT, row, &mut ir as *mut RECT as isize) != 0 && ir.bottom > head_h {
                        FillRect(cd.nmcd.hdc, &RECT { left: 0, top: ir.bottom - 1, right: cr.right, bottom: ir.bottom }, line);
                        rows_bottom = rows_bottom.max(ir.bottom);
                    }
                }
                // plain background below the last row, whatever was painted there before
                if rows_bottom < cr.bottom {
                    let bgb = CreateSolidBrush(p.field);
                    FillRect(cd.nmcd.hdc, &RECT { left: 0, top: rows_bottom, right: cr.right, bottom: cr.bottom }, bgb);
                    DeleteObject(bgb as HGDIOBJ);
                }
                let mut x = -scroll;
                for i in 0..COLS.len() - 1 {
                    x += SendMessageW(c.list, LVM_GETCOLUMNWIDTH, i, 0) as i32;
                    if !p.neon && x > 0 && x - 1 < cr.right {
                        let r = RECT { left: x - 1, top: head_h, right: x, bottom: rows_bottom.min(cr.bottom) };
                        FillRect(cd.nmcd.hdc, &r, line);
                    }
                }
                DeleteObject(line as HGDIOBJ);
                CDRF_DODEFAULT as isize
            }
            _ => CDRF_DODEFAULT as isize,
        }
    }

    // ------------------------------------------------------------------ messages
    unsafe fn on_notify(&self, nm: *const NMHDR) -> isize {
        let c = self.ctl.get();
        let h = &*nm;
        if h.hwndFrom == c.tip && h.code == TTN_GETDISPINFOW {
            let di = &mut *(nm as *mut NMTTDISPINFOW);
            let from = di.hdr.idFrom;
            let button = |id: i32| GetDlgItem(self.hwnd.get(), id) as usize;
            let fixed = if from == button(ID_LANG) {
                Some(lang().native_name())
            } else if from == button(ID_EXPORT) {
                Some(t("Export"))
            } else if from == button(ID_IMPORT) {
                Some(t("Import"))
            } else if from == button(ID_VIEW) {
                Some(if self.grid_mode.get() { t("List view") } else { t("Grid view") })
            } else {
                None
            };
            if let Some(text) = fixed {
                *self.tip_text.borrow_mut() = w(text);
                di.lpszText = self.tip_text.borrow().as_ptr() as *mut u16;
                return 0;
            }
            let next = match self.next_theme() {
                "neon" => t("Neon"),
                "dark" => t("Dark"),
                _ => t("Light"),
            };
            let text = tr!("Switch to {} mode", next);
            *self.tip_text.borrow_mut() = w(&text);
            di.lpszText = self.tip_text.borrow().as_ptr() as *mut u16;
            return 0;
        }
        if h.hwndFrom == c.header {
            if h.code == HDN_ENDTRACKW || h.code == HDN_DIVIDERDBLCLICKW {
                PostMessageW(self.hwnd.get(), WM_TRACKED, 0, 0);
            }
            return 0;
        }
        if h.hwndFrom != c.list {
            return 0;
        }
        match h.code {
            NM_CUSTOMDRAW => self.custom_draw(nm as *mut NMLVCUSTOMDRAW),
            LVN_GETDISPINFOW => {
                let di = &mut *(nm as *mut NMLVDISPINFOW);
                if di.item.mask & LVIF_TEXT != 0 && !di.item.pszText.is_null() && di.item.cchTextMax > 0 {
                    let text: Vec<u16> = self.cell_text(di.item.iItem as usize, di.item.iSubItem as usize).encode_utf16().collect();
                    let n = text.len().min(di.item.cchTextMax as usize - 1);
                    std::ptr::copy_nonoverlapping(text.as_ptr(), di.item.pszText, n);
                    *di.item.pszText.add(n) = 0;
                }
                0
            }
            LVN_ITEMCHANGED => {
                let n = &*(nm as *const NMLISTVIEW);
                if n.uChanged & LVIF_STATE != 0 && (n.uNewState ^ n.uOldState) & LVIS_SELECTED != 0 {
                    self.on_select();
                }
                0
            }
            LVN_COLUMNCLICK => {
                let n = &*(nm as *const NMLISTVIEW);
                self.sort_by(n.iSubItem as usize);
                0
            }
            NM_DBLCLK => {
                let n = &*(nm as *const NMITEMACTIVATE);
                if n.iItem >= 0 {
                    // which column was double-clicked?
                    let mut hti: LVHITTESTINFO = std::mem::zeroed();
                    hti.pt = n.ptAction;
                    let row = SendMessageW(c.list, LVM_SUBITEMHITTEST, 0, &mut hti as *mut LVHITTESTINFO as isize);
                    if row >= 0 && hti.iSubItem == 0 {
                        self.hide_pencil();
                        self.rename_row(row); // Project column: rename, same as the pencil
                    } else {
                        self.open_release();
                    }
                }
                0
            }
            NM_RCLICK => {
                let n = &*(nm as *const NMITEMACTIVATE);
                if n.iItem >= 0 {
                    let st = SendMessageW(c.list, LVM_GETITEMSTATE, n.iItem as usize, LVIS_SELECTED as isize) as u32;
                    if st & LVIS_SELECTED == 0 {
                        let mut off: LVITEMW = std::mem::zeroed();
                        off.stateMask = LVIS_SELECTED;
                        SendMessageW(c.list, LVM_SETITEMSTATE, usize::MAX, &off as *const LVITEMW as isize);
                        off.state = LVIS_SELECTED | LVIS_FOCUSED;
                        off.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
                        SendMessageW(c.list, LVM_SETITEMSTATE, n.iItem as usize, &off as *const LVITEMW as isize);
                    }
                    let mut pt: POINT = std::mem::zeroed();
                    GetCursorPos(&mut pt);
                    self.popup_menu(pt.x, pt.y);
                }
                0
            }
            LVN_KEYDOWN => {
                let k = &*(nm as *const NMLVKEYDOWN);
                if k.wVKey == VK_DELETE {
                    self.remove_selected();
                } else if k.wVKey == VK_F2 {
                    self.rename_selected();
                }
                0
            }
            LVN_BEGINLABELEDIT => {
                let di = &*(nm as *const NMLVDISPINFOW);
                let edit = SendMessageW(c.list, LVM_GETEDITCONTROL, 0, 0) as HWND;
                if !edit.is_null() {
                    SendMessageW(edit, EM_SETLIMIT, MAX_CUSTOM_NAME * 2, 0);
                    SendMessageW(edit, EM_SETSEL, 0, -1);
                }
                let _ = di;
                0
            }
            LVN_ENDLABELEDIT => {
                let di = &*(nm as *const NMLVDISPINFOW);
                if !di.item.pszText.is_null() {
                    let text = from_wide_ptr(di.item.pszText);
                    let key = self.view.borrow().get(di.item.iItem as usize).map(|&i| project_key(&self.data.borrow().projects[i]));
                    if let Some(k) = key {
                        *self.pending_rename.borrow_mut() = Some((k, text));
                        PostMessageW(self.hwnd.get(), WM_RENAMED, 0, 0); // applied after the edit box is gone
                    }
                }
                0
            }
            _ => 0,
        }
    }

    unsafe fn on_command(&self, id: i32, notify: u32, from: HWND) {
        let _ = from;
        match id {
            ID_ADD => self.add_project(),
            ID_CHECK => self.check_updates(),
            ID_SEEN => self.mark_seen(),
            ID_SEEN_ALL => self.mark_all_seen(),
            ID_LANG => self.show_language_menu(),
            ID_VIEW => self.toggle_view(),
            ID_OPEN => self.open_release(),
            ID_REMOVE => self.remove_selected(),
            ID_SYSTEM => self.sort_by_system(),
            ID_SEARCH => self.search_projects(),
            ID_SETTINGS => dialogs::show_settings(self),
            ID_THEME => self.toggle_theme(),
            ID_PENCIL => self.pencil_clicked(),
            ID_CATEGORY => {
                if notify == CBN_SETFOCUS || notify == CBN_KILLFOCUS || notify == CBN_DROPDOWN || notify == CBN_CLOSEUP {
                    InvalidateRect(self.ctl.get().combo, null(), 0);
                }
            }
            ID_ENTRY => {
                if notify == EN_SETFOCUS || notify == EN_KILLFOCUS {
                    let mut fr = self.entry_frame.get();
                    let g = self.s(10); // the glow of the Neon theme reaches this far
                    fr = RECT { left: fr.left - g, top: fr.top - g, right: fr.right + g, bottom: fr.bottom + g };
                    InvalidateRect(self.hwnd.get(), &fr, 1);
                }
            }
            ID_EXPORT => self.export_json(),
            ID_IMPORT => self.import_json(),
            1 /* IDOK: Enter */ => {
                let focus = GetFocus();
                if focus == self.ctl.get().entry || (!focus.is_null() && GetParent(focus) == self.ctl.get().combo) {
                    self.add_project();
                }
            }
            _ => {
                let _ = notify;
            }
        }
    }

    fn apply_pending_rename(&self) {
        let pending = self.pending_rename.borrow_mut().take();
        if let Some((key, text)) = pending {
            let msg = {
                let mut d = self.data.borrow_mut();
                d.projects.iter_mut().find(|p| project_key(p) == key).and_then(|p| apply_rename(p, &text))
            };
            if let Some(m) = msg {
                self.persist();
                self.render();
                self.set_status(&m);
            }
        }
    }

    unsafe fn on_dpi_changed(&self, new_dpi: u32, rect: *const RECT) {
        self.dpi.set(new_dpi);
        let r = &*rect;
        SetWindowPos(self.hwnd.get(), null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        self.make_fonts();
        self.apply_fonts();
        self.layout();
    }
}

fn post_job(target: usize, job: Job) {
    let raw = Box::into_raw(Box::new(job));
    unsafe {
        if PostMessageW(target as HWND, WM_JOB, 0, raw as isize) == 0 {
            drop(Box::from_raw(raw));
        }
    }
}

const BUTTONS: [(i32, u16); 14] = [
    (ID_ADD, G_PLUS),
    (ID_CHECK, G_REFRESH),
    (ID_SEEN, G_EYE),
    (ID_SEEN_ALL, G_CHECKLIST),
    (ID_OPEN, G_OPEN),
    (ID_REMOVE, G_TRASH),
    (ID_SYSTEM, G_TAG),
    (ID_SEARCH, G_SEARCH),
    (ID_SETTINGS, G_GEAR),
    (ID_THEME, G_MOON),
    (ID_EXPORT, G_EXPORT),
    (ID_IMPORT, G_IMPORT),
    (ID_LANG, G_MOON),
    (ID_VIEW, G_GRID),
];

/// The text on a toolbar button, in the language in use (empty for the icon-only ones).
fn button_label(id: i32) -> &'static str {
    match id {
        ID_ADD => t("Add project"),
        ID_CHECK => t("Check for updates"),
        ID_SEEN => t("Mark as seen"),
        ID_SEEN_ALL => t("Mark all as seen"),
        ID_OPEN => t("Open release page"),
        ID_REMOVE => t("Remove"),
        ID_SYSTEM => t("Sort by system"),
        ID_SEARCH => t("Search"),
        ID_SETTINGS => t("Settings"),
        _ => "", // the icon-only buttons (theme, language, export, import) have a tooltip instead
    }
}

/// The title of a list column, in the language in use.
fn col_title(i: usize) -> &'static str {
    match i {
        0 => t("Project"),
        1 => t("Repository"),
        2 => t("Current release"),
        3 => t("Published"),
        4 => t("Status"),
        _ => t("Last checked"),
    }
}

fn json_filter() -> Vec<u16> {
    format!("{} (*.json)\0*.json\0{} (*.*)\0*.*\0\0", t("JSON files"), t("All files")).encode_utf16().collect()
}

fn open_file_dialog(owner: HWND) -> Option<String> {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let filter = json_filter();
        let title = w(t("Import projects (.json)"));
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;
        if GetOpenFileNameW(&mut ofn) != 0 { Some(from_wide_buf(&buf)) } else { None }
    }
}

fn open_image_dialog(owner: HWND) -> Option<String> {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let filter: Vec<u16> = format!("{} (*.png, *.jpg)\0*.png;*.jpg;*.jpeg\0{} (*.*)\0*.*\0\0", t("Pictures (PNG, JPEG)"), t("All files")).encode_utf16().collect();
        let title = w(t("Choose a cover picture"));
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;
        if GetOpenFileNameW(&mut ofn) != 0 { Some(from_wide_buf(&buf)) } else { None }
    }
}

fn save_file_dialog(owner: HWND, initial: &str) -> Option<String> {
    unsafe {
        let mut buf = vec![0u16; 1024];
        for (i, c) in initial.encode_utf16().take(1000).enumerate() {
            buf[i] = c;
        }
        let filter = json_filter();
        let title = w(t("Export projects (.json)"));
        let ext = w("json");
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrDefExt = ext.as_ptr();
        ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY;
        if GetSaveFileNameW(&mut ofn) != 0 { Some(from_wide_buf(&buf)) } else { None }
    }
}

#[allow(dead_code)]
fn file_exists(p: &str) -> bool {
    unsafe { GetFileAttributesW(w(p).as_ptr()) != u32::MAX }
}

pub unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ap = APP.load(Ordering::SeqCst);
    if ap.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let app = &*ap;
    if app.hwnd.get().is_null() && msg != WM_NCCREATE && msg != WM_CREATE && msg != WM_GETMINMAXINFO && msg != WM_NCCALCSIZE {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    match msg {
        WM_CREATE => {
            app.on_create(hwnd);
            0
        }
        WM_SIZE => {
            app.hide_pencil();
            if wp != SIZE_MINIMIZED as usize {
                app.layout();
            }
            0
        }
        WM_GETMINMAXINFO => {
            if !app.hwnd.get().is_null() {
                let mm = &mut *(lp as *mut MINMAXINFO);
                let (mw, mh) = app.min_track();
                mm.ptMinTrackSize.x = mw;
                mm.ptMinTrackSize.y = mh;
            }
            0
        }
        WM_ERASEBKGND => {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            FillRect(wp as HDC, &rc, app.brushes.get().bg);
            let lr = app.list_rect.get();
            if app.neon.get() && lr.right > lr.left {
                // the ring of the rounded list panel
                let p = app.pal();
                let st = Style { border: Some((rgb(p.border), 1.5)), glow: Some((rgb(p.accent), app.s(5) as f32, 0.16)), ..Default::default() };
                app.neon_box(wp as HDC, RECT { left: lr.left - 2, top: lr.top - 2, right: lr.right + 2, bottom: lr.bottom + 2 }, app.s(7), app.s(13), &st);
            }
            let fr = app.entry_frame.get();
            if fr.right > fr.left {
                let p = app.pal();
                let focused = GetFocus() == app.ctl.get().entry;
                if p.neon {
                    // glowing cyan frame while the box has the focus
                    let st = Style {
                        fill: Some((rgb(p.field), 1.0)),
                        border: Some((rgb(if focused { p.accent } else { p.border }), if focused { 1.5 } else { 1.0 })),
                        glow: if focused { Some((rgb(p.accent), app.s(7) as f32, 0.55)) } else { None },
                        ..Default::default()
                    };
                    app.neon_box(wp as HDC, fr, app.s(10), app.s(11), &st);
                    return 1;
                }
                let fill = CreateSolidBrush(p.field);
                let pen = CreatePen(PS_SOLID, 1, if focused { p.sel_bg } else { p.border });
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
            // a click in the frame but outside the edit still focuses the edit
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            let fr = app.entry_frame.get();
            if x >= fr.left && x < fr.right && y >= fr.top && y < fr.bottom {
                SetFocus(app.ctl.get().entry);
            }
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let p = app.pal();
            SetTextColor(wp as HDC, p.fg);
            SetBkColor(wp as HDC, p.bg);
            app.brushes.get().bg as LRESULT
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let p = app.pal();
            SetTextColor(wp as HDC, p.fg);
            SetBkColor(wp as HDC, p.field);
            app.brushes.get().field as LRESULT
        }
        WM_DRAWITEM => {
            let dis = &*(lp as *const DRAWITEMSTRUCT);
            if dis.CtlType == ODT_MENU {
                app.draw_menu_item(dis);
            } else {
                app.draw_button(dis);
            }
            1
        }
        WM_MEASUREITEM => {
            let mi = &mut *(lp as *mut MEASUREITEMSTRUCT);
            if mi.CtlType == ODT_MENU {
                app.measure_menu_item(mi);
                1
            } else {
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
        WM_NOTIFY => app.on_notify(lp as *const NMHDR),
        WM_COMMAND => {
            app.on_command(loword(wp) as i32, hiword(wp), lp as HWND);
            0
        }
        WM_CONTEXTMENU => {
            if wp as HWND == app.ctl.get().status {
                let (mut x, mut y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
                if lp == -1 {
                    let mut pt: POINT = std::mem::zeroed();
                    GetCursorPos(&mut pt);
                    x = pt.x;
                    y = pt.y;
                }
                let menu = CreatePopupMenu();
                AppendMenuW(menu, MF_STRING, M_COPY as usize, w(t("Copy")).as_ptr());
                let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, hwnd, null());
                DestroyMenu(menu);
                app.run_menu_command(cmd as u32);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SETCURSOR => {
            // hand cursor over the rename pencil, like a link
            let pc = app.pencil.get();
            if (!pc.is_null() && wp as HWND == pc) || wp as HWND == GetDlgItem(hwnd, ID_THEME) || wp as HWND == GetDlgItem(hwnd, ID_VIEW) {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_DPICHANGED => {
            app.on_dpi_changed(hiword(wp), lp as *const RECT);
            0
        }
        WM_JOB => {
            let job = Box::from_raw(lp as *mut Job);
            app.on_job(*job);
            0
        }
        WM_RELAYOUT => {
            app.apply_columns();
            0
        }
        WM_TIMER if wp == TIMER_PENCIL => {
            app.pencil_tick();
            0
        }
        WM_TIMER if wp == TIMER_COVER => {
            app.cover_tick();
            0
        }
        WM_TRACKED => {
            app.after_track();
            0
        }
        WM_RENAMED => {
            app.apply_pending_rename();
            0
        }
        WM_STARTUP => {
            if app.data.borrow().settings.check_on_launch && !app.data.borrow().projects.is_empty() {
                app.check_updates();
            }
            app.thumbs_setting_changed();
            app.app_update_check();
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn save_cover(dir: &std::path::Path, key: &str, jpg: &[u8]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(cover_name(key)), jpg).map_err(|e| e.to_string())
}

/// The work of a search for covers, on its own thread: the lists of the Libretro archives needed (once
/// each), a decision per project, SteamGridDB for what Libretro lacks (when a key is set), then the
/// downloads, four at a time.
fn run_cover_search(net: &WinHttpNet, dir: &std::path::Path, jobs: Vec<CoverJob>, single: bool, sgdb: &str) -> CoverReport {
    use std::collections::HashMap;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Mutex;
    let have_key = !sgdb.trim().is_empty();
    let mut lists: HashMap<&'static str, Result<Vec<String>, String>> = HashMap::new();
    for j in jobs.iter().filter(|j| single || !j.has_cover) {
        if let Some(sys) = j.system {
            lists.entry(sys).or_insert_with(|| load_list(net, dir, sys).map_err(|e| e.to_string()));
        }
    }
    let decisions: Vec<Decision> = jobs.iter().map(|j| decide(j, j.system.and_then(|s| lists.get(s)), single)).collect();
    let mut rep = CoverReport { single: single.then(|| jobs[0].name.clone()), ..Default::default() };

    // what to fetch for each project (the index in `jobs`), and what is left for SteamGridDB
    let mut tasks: Vec<(usize, CoverSource)> = Vec::new();
    let mut for_grid: Vec<usize> = Vec::new();
    let mut settled: Vec<Option<Decision>> = Vec::new();
    for (i, d) in decisions.into_iter().enumerate() {
        match d {
            Decision::Download(f) => {
                tasks.push((i, CoverSource::Libretro(jobs[i].system.unwrap_or(""), f)));
                settled.push(None);
            }
            Decision::NoSystem | Decision::NotFound if have_key && (single || !jobs[i].has_cover) => {
                for_grid.push(i);
                settled.push(Some(d));
            }
            d => settled.push(Some(d)),
        }
    }
    // SteamGridDB: the exact game when its name is the same; with one project, a choice when it is not
    let mut grid_errors: Vec<(usize, String)> = Vec::new();
    for i in for_grid {
        match search_games(net, sgdb, &jobs[i].title) {
            Err(e) => grid_errors.push((i, e.to_string())),
            Ok(games) => {
                if let Some(g) = exact_game(&jobs[i].title, &games) {
                    tasks.push((i, CoverSource::Grid(g.id)));
                    settled[i] = None;
                } else if single && !games.is_empty() {
                    let options = games.iter().take(8).map(|g| (g.name.clone(), CoverSource::Grid(g.id))).collect();
                    rep.choose = Some((jobs[i].key.clone(), jobs[i].name.clone(), options));
                    settled[i] = None;
                }
            }
        }
    }
    let results: Mutex<HashMap<usize, Result<(), String>>> = Mutex::new(HashMap::new());
    let next = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..tasks.len().min(4) {
            sc.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::SeqCst);
                let Some((i, src)) = tasks.get(n) else { break };
                let r = fetch_source(net, sgdb, src).map_err(|e| e.to_string()).and_then(|jpg| save_cover(dir, &jobs[*i].key, &jpg));
                results.lock().unwrap().insert(*i, r);
            });
        }
    });
    let results = results.into_inner().unwrap();
    for (i, d) in settled.into_iter().enumerate() {
        match d {
            None => {
                if let Some(r) = results.get(&i) {
                    match r {
                        Ok(()) => rep.found.push(jobs[i].key.clone()),
                        Err(e) => {
                            rep.failed += 1;
                            rep.first_error.get_or_insert_with(|| e.clone());
                        }
                    }
                }
            }
            Some(Decision::Choose(files)) => {
                if let Some(sys) = jobs[i].system {
                    let options = files.into_iter().map(|f| (f.clone(), CoverSource::Libretro(sys, f))).collect();
                    rep.choose = Some((jobs[i].key.clone(), jobs[i].name.clone(), options));
                }
            }
            Some(Decision::AlreadyHad) => rep.already += 1,
            Some(Decision::NoSystem) => rep.no_system += 1,
            Some(Decision::NotFound) => rep.not_found += 1,
            Some(Decision::ListFailed(e)) => {
                rep.failed += 1;
                if !e.is_empty() {
                    rep.first_error.get_or_insert(e);
                }
            }
            Some(Decision::Download(_)) => {}
        }
    }
    for (_, e) in grid_errors {
        // SteamGridDB did not answer: the project keeps its first verdict, and the reason is told
        rep.failed += 1;
        rep.first_error.get_or_insert(e);
    }
    rep
}

/// The window that shows a cover: it only paints, and the mouse goes through it.
unsafe extern "system" fn cover_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let ap = APP.load(Ordering::SeqCst);
            if ap.is_null() {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
            } else {
                (*ap).cover_paint(hwnd);
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Subclass of the list view: tells the app where the mouse is (hover pencil) and hides the pencil
/// while the list scrolls.
unsafe extern "system" fn list_sub(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let ap = APP.load(Ordering::SeqCst);
    if !ap.is_null() {
        let app = &*ap;
        match msg {
            WM_MOUSEMOVE => {
                let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
                app.list_mouse_move(x, y);
                app.cover_mouse(x, y);
            }
            WM_MOUSEWHEEL | WM_VSCROLL | WM_HSCROLL | WM_KEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_CONTEXTMENU => {
                app.hide_pencil();
                app.hide_cover();
            }
            _ => {}
        }
    }
    windows_sys::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wp, lp)
}

/// Subclass of the list's header: we paint it ourselves (dark / light colours, bold text, sort arrow).
unsafe extern "system" fn header_sub(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let ap = APP.load(Ordering::SeqCst);
    if !ap.is_null() {
        let app = &*ap;
        match msg {
            WM_PAINT => {
                app.header_paint(hwnd);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                InvalidateRect(hwnd, null(), 0);
            }
            WM_MOUSELEAVE | WM_LBUTTONUP => {
                InvalidateRect(hwnd, null(), 0);
            }
            _ => {}
        }
    }
    windows_sys::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wp, lp)
}

/// Subclass of the tab strip: it is painted and handled by the app (theme colours, scrolling).
unsafe extern "system" fn tabs_sub(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let ap = APP.load(Ordering::SeqCst);
    if !ap.is_null() {
        let app = &*ap;
        match msg {
            WM_PAINT => {
                app.tabs_paint(hwnd);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_SIZE => app.scroll_tabs_to_selected(),
            WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_RBUTTONUP | WM_MOUSEWHEEL => app.tabs_mouse(hwnd, msg, wp, lp),
            _ => {}
        }
    }
    windows_sys::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wp, lp)
}

/// Subclass of the category box: in the Neon theme it is painted by the app, like the address box.
unsafe extern "system" fn combo_sub(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let ap = APP.load(Ordering::SeqCst);
    if !ap.is_null() {
        let app = &*ap;
        if app.neon.get() {
            match msg {
                WM_PAINT => {
                    app.combo_paint(hwnd);
                    return 0;
                }
                WM_ERASEBKGND => return 1,
                _ => {}
            }
        }
    }
    windows_sys::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wp, lp)
}
