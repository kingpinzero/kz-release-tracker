//! The grid view: the same projects as the list, as tiles with a cover.
//!
//! Each tile shows the cover (or a card in the colour of the system when there is none), then three lines:
//! the name, the release (with a pill when there is an update) and the author. The list control stays
//! alive, hidden: it keeps the rows and the selection, so everything that works on "the selected
//! projects" (menu, buttons, rename, remove) works the same in both views. This file only draws the
//! tiles and turns the mouse and the keyboard into selection.

use super::*;

/// Where the tiles are, for one width of the window.
pub(super) struct Gm {
    pub side: i32,
    pub pad: i32,
    pub tile_w: i32,
    pub tile_h: i32,
    pub gap: i32,
    pub cols: usize,
    pub x0: i32,
    pub top: i32,
    pub line_h: i32,
}

/// The cover box at 96 DPI: never more than the covers kept on disk (256).
pub(super) const DEFAULT_SIDE: i32 = 200;
const MIN_SIDE: i32 = 112;
const MAX_SIDE: i32 = COVER_SIDE as i32;

impl App {
    /// The cover box the person chose (Ctrl + wheel), at 96 DPI.
    fn grid_side96(&self) -> i32 {
        match self.data.borrow().settings.grid_size {
            0 => DEFAULT_SIDE,
            n => (n as i32).clamp(MIN_SIDE, MAX_SIDE),
        }
    }

    pub(super) fn grid_metrics(&self, cw: i32) -> Gm {
        let side = self.s(self.grid_side96());
        let (pad, gap, margin, line_h) = (self.s(8), self.s(6), self.s(10), self.s(19));
        let tile_w = side + 2 * pad;
        let tile_h = pad + side + self.s(6) + 3 * line_h + pad;
        let cols = (((cw - 2 * margin + gap) / (tile_w + gap)).max(1)) as usize;
        let used = cols as i32 * tile_w + (cols as i32 - 1) * gap;
        Gm { side, pad, tile_w, tile_h, gap, cols, x0: ((cw - used) / 2).max(margin.min(cw / 2)), top: margin, line_h }
    }

    fn grid_len(&self) -> usize {
        self.view.borrow().len()
    }

    fn grid_content_height(&self, gm: &Gm) -> i32 {
        let rows = self.grid_len().div_ceil(gm.cols) as i32;
        if rows == 0 {
            return 0;
        }
        2 * gm.top + rows * (gm.tile_h + gm.gap) - gm.gap
    }

    fn grid_tile_rect(&self, i: usize, gm: &Gm) -> RECT {
        let (row, col) = ((i / gm.cols) as i32, (i % gm.cols) as i32);
        let x = gm.x0 + col * (gm.tile_w + gm.gap);
        let y = gm.top + row * (gm.tile_h + gm.gap) - self.grid_scroll.get();
        RECT { left: x, top: y, right: x + gm.tile_w, bottom: y + gm.tile_h }
    }

    /// Scroll bar and position follow the number of tiles and the size of the window.
    pub(super) fn grid_update_scroll(&self) {
        unsafe {
            let g = self.ctl.get().grid;
            if g.is_null() {
                return;
            }
            let mut cr: RECT = std::mem::zeroed();
            for _ in 0..2 {
                // showing or hiding the bar changes the width, and so the columns: settle in two passes
                GetClientRect(g, &mut cr);
                let gm = self.grid_metrics(cr.right);
                let content = self.grid_content_height(&gm);
                let max_scroll = (content - cr.bottom).max(0);
                self.grid_scroll.set(self.grid_scroll.get().clamp(0, max_scroll));
                let si = SCROLLINFO {
                    cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
                    nMin: 0,
                    nMax: (content - 1).max(0),
                    nPage: cr.bottom.max(0) as u32,
                    nPos: self.grid_scroll.get(),
                    nTrackPos: 0,
                };
                SetScrollInfo(g, SB_VERT, &si, 1);
                let mut after: RECT = std::mem::zeroed();
                GetClientRect(g, &mut after);
                if after.right == cr.right {
                    break;
                }
            }
            InvalidateRect(g, null(), 0);
        }
    }

    pub(super) fn grid_invalidate(&self) {
        unsafe {
            let g = self.ctl.get().grid;
            if !g.is_null() {
                InvalidateRect(g, null(), 0);
            }
        }
    }

    /// Switch between the list and the grid.
    pub(super) fn toggle_view(&self) {
        self.grid_mode.set(!self.grid_mode.get());
        self.data.borrow_mut().settings.grid_view = self.grid_mode.get();
        self.persist();
        self.apply_view(true);
        self.set_status(&if self.grid_mode.get() { t("Grid view") } else { t("List view") }.to_string());
    }

    /// Show the one that is on, hide the other.
    pub(super) fn apply_view(&self, focus: bool) {
        unsafe {
            let c = self.ctl.get();
            if c.grid.is_null() {
                return;
            }
            let grid = self.grid_mode.get();
            self.hide_pencil();
            self.hide_cover();
            ShowWindow(c.list, if grid { SW_HIDE } else { SW_SHOWNA });
            ShowWindow(c.grid, if grid { SW_SHOWNA } else { SW_HIDE });
            self.layout();
            self.grid_update_scroll();
            InvalidateRect(GetDlgItem(self.hwnd.get(), ID_VIEW), null(), 1);
            if focus {
                SetFocus(if grid { c.grid } else { c.list });
            }
        }
    }

    // ---- selection (kept in the hidden list) ----
    fn grid_selected_rows(&self) -> Vec<usize> {
        let c = self.ctl.get();
        let mut out = Vec::new();
        let mut i = -1isize;
        unsafe {
            loop {
                i = SendMessageW(c.list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
                if i < 0 {
                    break;
                }
                out.push(i as usize);
            }
        }
        out
    }

    fn grid_is_selected(&self, row: usize) -> bool {
        unsafe { SendMessageW(self.ctl.get().list, LVM_GETITEMSTATE, row, LVIS_SELECTED as isize) as u32 & LVIS_SELECTED != 0 }
    }

    fn grid_select(&self, rows: &[usize], focus: isize) {
        unsafe {
            let c = self.ctl.get();
            let mut st: LVITEMW = std::mem::zeroed();
            st.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
            st.state = 0;
            SendMessageW(c.list, LVM_SETITEMSTATE, usize::MAX, &st as *const LVITEMW as isize);
            for &r in rows {
                st.state = LVIS_SELECTED | if r as isize == focus { LVIS_FOCUSED } else { 0 };
                SendMessageW(c.list, LVM_SETITEMSTATE, r, &st as *const LVITEMW as isize);
            }
            self.grid_focus.set(focus);
            self.grid_invalidate();
        }
    }

    fn grid_hit(&self, x: i32, y: i32) -> isize {
        unsafe {
            let g = self.ctl.get().grid;
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(g, &mut cr);
            let gm = self.grid_metrics(cr.right);
            let (px, py) = (x - gm.x0, y + self.grid_scroll.get() - gm.top);
            if px < 0 || py < 0 {
                return -1;
            }
            let (col, row) = (px / (gm.tile_w + gm.gap), py / (gm.tile_h + gm.gap));
            if px % (gm.tile_w + gm.gap) >= gm.tile_w || py % (gm.tile_h + gm.gap) >= gm.tile_h || col as usize >= gm.cols {
                return -1;
            }
            let i = row as usize * gm.cols + col as usize;
            if i < self.grid_len() { i as isize } else { -1 }
        }
    }

    fn grid_ensure_visible(&self, i: usize) {
        unsafe {
            let g = self.ctl.get().grid;
            let mut cr: RECT = std::mem::zeroed();
            GetClientRect(g, &mut cr);
            let gm = self.grid_metrics(cr.right);
            let r = self.grid_tile_rect(i, &gm);
            let mut s = self.grid_scroll.get();
            if r.top < gm.top {
                s -= gm.top - r.top;
            } else if r.bottom > cr.bottom - gm.top {
                s += r.bottom - (cr.bottom - gm.top);
            }
            self.grid_scroll.set(s.max(0));
            self.grid_update_scroll();
        }
    }

    fn grid_scroll_to(&self, pos: i32) {
        self.grid_scroll.set(pos.max(0));
        self.grid_update_scroll();
    }

    // ---- mouse and keyboard ----
    pub(super) unsafe fn grid_message(&self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
        let shift = GetKeyState(VK_SHIFT as i32) < 0;
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        match msg {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetFocus(hwnd);
                self.hide_cover();
                let i = self.grid_hit(x, y);
                if i < 0 {
                    if !ctrl && !shift {
                        self.grid_select(&[], -1);
                    }
                    return Some(0);
                }
                let i = i as usize;
                if shift && self.grid_anchor.get() >= 0 {
                    let a = self.grid_anchor.get() as usize;
                    let mut rows: Vec<usize> = if ctrl { self.grid_selected_rows() } else { Vec::new() };
                    rows.extend(a.min(i)..=a.max(i));
                    rows.dedup();
                    self.grid_select(&rows, i as isize);
                } else if ctrl {
                    let mut rows = self.grid_selected_rows();
                    if let Some(p) = rows.iter().position(|&r| r == i) {
                        rows.remove(p);
                    } else {
                        rows.push(i);
                    }
                    self.grid_select(&rows, i as isize);
                    self.grid_anchor.set(i as isize);
                } else {
                    self.grid_select(&[i], i as isize);
                    self.grid_anchor.set(i as isize);
                }
                if msg == WM_LBUTTONDBLCLK {
                    self.open_release();
                }
                Some(0)
            }
            WM_RBUTTONDOWN => {
                SetFocus(hwnd);
                let i = self.grid_hit(x, y);
                if i >= 0 && !self.grid_is_selected(i as usize) {
                    self.grid_select(&[i as usize], i);
                    self.grid_anchor.set(i);
                }
                Some(0)
            }
            WM_RBUTTONUP => {
                if self.grid_hit(x, y) >= 0 {
                    let mut pt = POINT { x, y };
                    ClientToScreen(hwnd, &mut pt);
                    self.popup_menu(pt.x, pt.y);
                }
                Some(0)
            }
            WM_CONTEXTMENU if lp == -1 => {
                // from the keyboard: at the focused tile
                let f = self.grid_focus.get();
                if f >= 0 {
                    let mut cr: RECT = std::mem::zeroed();
                    GetClientRect(hwnd, &mut cr);
                    let r = self.grid_tile_rect(f as usize, &self.grid_metrics(cr.right));
                    let mut pt = POINT { x: r.left + self.s(40), y: r.top + self.s(40) };
                    ClientToScreen(hwnd, &mut pt);
                    self.popup_menu(pt.x, pt.y);
                }
                Some(0)
            }
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
                let i = self.grid_hit(x, y);
                if i != self.grid_hot.get() {
                    self.grid_hot.set(i);
                    self.grid_invalidate();
                }
                Some(0)
            }
            WM_MOUSELEAVE => {
                self.grid_hot.set(-1);
                self.grid_invalidate();
                Some(0)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wp >> 16) & 0xFFFF) as i16 as i32;
                if ctrl {
                    // Ctrl + wheel: bigger or smaller tiles
                    let size = (self.grid_side96() + if delta > 0 { 16 } else { -16 }).clamp(MIN_SIDE, MAX_SIDE);
                    self.data.borrow_mut().settings.grid_size = size as u32;
                    self.persist();
                    self.fx_cache.borrow_mut().clear();
                    self.grid_update_scroll();
                } else {
                    self.grid_scroll_to(self.grid_scroll.get() - delta * self.s(90) / 120);
                }
                Some(0)
            }
            WM_VSCROLL => {
                let mut cr: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut cr);
                let gm = self.grid_metrics(cr.right);
                let step = gm.tile_h / 3;
                let cur = self.grid_scroll.get();
                let pos = match (wp & 0xFFFF) as i32 {
                    SB_LINEUP => cur - step,
                    SB_LINEDOWN => cur + step,
                    SB_PAGEUP => cur - cr.bottom,
                    SB_PAGEDOWN => cur + cr.bottom,
                    SB_TOP => 0,
                    SB_BOTTOM => i32::MAX / 2,
                    SB_THUMBTRACK | SB_THUMBPOSITION => {
                        let mut si: SCROLLINFO = std::mem::zeroed();
                        si.cbSize = std::mem::size_of::<SCROLLINFO>() as u32;
                        si.fMask = SIF_TRACKPOS;
                        GetScrollInfo(hwnd, SB_VERT, &mut si);
                        si.nTrackPos
                    }
                    _ => cur,
                };
                self.grid_scroll_to(pos);
                Some(0)
            }
            WM_SIZE => {
                self.grid_update_scroll();
                Some(0)
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                self.grid_invalidate();
                Some(0)
            }
            WM_GETDLGCODE => Some((DLGC_WANTARROWS | DLGC_WANTALLKEYS) as LRESULT),
            WM_KEYDOWN => {
                self.grid_key(hwnd, wp as u32, shift, ctrl);
                Some(0)
            }
            WM_ERASEBKGND => Some(1),
            WM_PAINT => {
                self.grid_paint(hwnd);
                Some(0)
            }
            _ => None,
        }
    }

    unsafe fn grid_key(&self, hwnd: HWND, vk: u32, shift: bool, ctrl: bool) {
        let n = self.grid_len();
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut cr);
        let gm = self.grid_metrics(cr.right);
        let cols = gm.cols as isize;
        let page = ((cr.bottom / (gm.tile_h + gm.gap)).max(1) as isize) * cols;
        match vk {
            v if v == VK_TAB as u32 => {
                let next = GetNextDlgTabItem(self.hwnd.get(), hwnd, if shift { 1 } else { 0 });
                if !next.is_null() {
                    SetFocus(next);
                }
                return;
            }
            v if v == VK_RETURN as u32 => return self.open_release(),
            v if v == VK_F2 as u32 => return self.rename_selected(),
            v if v == VK_DELETE as u32 => return self.remove_selected(),
            v if ctrl && v == b'A' as u32 => {
                let all: Vec<usize> = (0..n).collect();
                self.grid_select(&all, self.grid_focus.get().max(0));
                return;
            }
            _ => {}
        }
        if n == 0 {
            return;
        }
        let cur = if self.grid_focus.get() >= 0 { self.grid_focus.get() } else { self.grid_selected_rows().first().map_or(0, |&r| r as isize) };
        let to = match vk {
            v if v == VK_LEFT as u32 => cur - 1,
            v if v == VK_RIGHT as u32 => cur + 1,
            v if v == VK_UP as u32 => cur - cols,
            v if v == VK_DOWN as u32 => cur + cols,
            v if v == VK_PRIOR as u32 => cur - page,
            v if v == VK_NEXT as u32 => cur + page,
            v if v == VK_HOME as u32 => 0,
            v if v == VK_END as u32 => n as isize - 1,
            _ => return,
        }
        .clamp(0, n as isize - 1);
        if shift {
            let a = if self.grid_anchor.get() >= 0 { self.grid_anchor.get() } else { cur };
            let rows: Vec<usize> = (a.min(to) as usize..=a.max(to) as usize).collect();
            self.grid_select(&rows, to);
        } else {
            self.grid_select(&[to as usize], to);
            self.grid_anchor.set(to);
        }
        self.grid_ensure_visible(to as usize);
    }

    // ---- drawing ----
    pub(super) unsafe fn grid_paint(&self, hwnd: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut cr);
        let (cw, ch) = (cr.right.max(1), cr.bottom.max(1));
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, cw, ch);
        let old_bmp = SelectObject(mem, bmp as HGDIOBJ);
        let p = self.pal();
        let back = CreateSolidBrush(p.field);
        FillRect(mem, &cr, back);
        DeleteObject(back as HGDIOBJ);
        SetBkMode(mem, TRANSPARENT as i32);
        let gm = self.grid_metrics(cw);
        let n = self.grid_len();
        let first = ((self.grid_scroll.get() - gm.top).max(0) / (gm.tile_h + gm.gap)) as usize * gm.cols;
        let focused = GetFocus() == hwnd;
        for i in first..n {
            let rc = self.grid_tile_rect(i, &gm);
            if rc.top >= ch {
                break;
            }
            if rc.bottom > 0 {
                self.grid_tile(mem, i, rc, &gm, focused);
            }
        }
        BitBlt(dc, 0, 0, cw, ch, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old_bmp);
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
    }

    unsafe fn grid_tile(&self, hdc: HDC, i: usize, rc: RECT, gm: &Gm, focused: bool) {
        let p = self.pal();
        let project = {
            let (d, v) = (self.data.borrow(), self.view.borrow());
            match v.get(i).and_then(|&ix| d.projects.get(ix)) {
                Some(pr) => pr.clone(),
                None => return,
            }
        };
        let selected = self.grid_is_selected(i);
        let news = has_update(&project);
        let hot = self.grid_hot.get() == i as isize;
        let radius = self.s(12);
        // the tile's own box: selected, with news, under the mouse, or nothing
        let style = if selected {
            Some(Style { fill: Some((rgb(p.sel_bg), 1.0)), border: Some((rgb(p.accent), 1.5)), glow: Some((rgb(p.accent), self.s(4) as f32, 0.45)), ..Default::default() })
        } else if news {
            Some(Style { fill: Some((rgb(p.accent2), 0.14)), border: Some((rgb(p.accent2), 1.2)), glow: Some((rgb(p.accent2), self.s(4) as f32, 0.35)), ..Default::default() })
        } else if hot {
            Some(Style { fill: Some((rgb(p.btn_bg), 0.7)), border: Some((rgb(p.border), 1.0)), ..Default::default() })
        } else {
            None
        };
        if let Some(st) = style {
            self.neon_box(hdc, rc, self.s(4), radius, &st);
        }
        if focused && self.grid_focus.get() == i as isize {
            let ring = Style { border: Some((rgb(p.accent), 1.0)), ..Default::default() };
            self.neon_box(hdc, RECT { left: rc.left + 1, top: rc.top + 1, right: rc.right - 1, bottom: rc.bottom - 1 }, 0, radius, &ring);
        }
        // the cover, or a card
        let bx = RECT { left: rc.left + gm.pad, top: rc.top + gm.pad, right: rc.left + gm.pad + gm.side, bottom: rc.top + gm.pad + gm.side };
        let key = project_key(&project);
        let ck = format!("tile:{}:{}", key, gm.side);
        let have = {
            let mut cache = self.fx_cache.borrow_mut();
            if cache.len() > 400 {
                cache.clear();
            }
            if !cache.contains_key(&ck) {
                if let Some(src) = self.cover_of(&key) {
                    cache.insert(ck.clone(), fit_square(&src, gm.side as usize));
                }
            }
            cache.contains_key(&ck)
        };
        if have {
            if let Some(pm) = self.fx_cache.borrow().get(&ck) {
                blend_pixmap(hdc, bx.left, bx.top, pm);
            }
        } else {
            self.grid_card(hdc, bx, &project);
        }
        // the three lines
        let f = self.fonts.get();
        let (fg, sub) = if selected { (p.sel_fg, p.sel_fg) } else { (p.fg, p.sub_fg) };
        let text_left = rc.left + gm.pad;
        let text_right = rc.right - gm.pad;
        let mut y = bx.bottom + self.s(6);
        let line = |y: i32| RECT { left: text_left, top: y, right: text_right, bottom: y + gm.line_h };
        // 1: the name
        SelectObject(hdc, f.row_bold as HGDIOBJ);
        SetTextColor(hdc, fg);
        let name = w(&display_name(&project));
        let mut r1 = line(y);
        DrawTextW(hdc, name.as_ptr(), -1, &mut r1, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
        y += gm.line_h;
        // 2: the release, and a pill when there is an update
        SelectObject(hdc, f.ui as HGDIOBJ);
        let (label, color, bold) = if project.error.is_some() {
            (status_text(&project), if selected { p.sel_fg } else { p.error_fg }, false)
        } else if project.latest.is_none() {
            (t("No releases published").to_string(), if selected { p.sel_fg } else { p.none_fg }, false)
        } else {
            (release_label(&project), if selected { p.sel_fg } else if p.neon { p.accent } else { p.fg }, true)
        };
        let mut r2 = line(y);
        if news {
            SelectObject(hdc, f.badge as HGDIOBJ);
            let pill_text = w(t("Update"));
            let mut calc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            DrawTextW(hdc, pill_text.as_ptr(), -1, &mut calc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            let pill_w = (calc.right - calc.left) + self.s(16);
            SelectObject(hdc, f.ui as HGDIOBJ);
            let mut vc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            let lw = w(&label);
            DrawTextW(hdc, lw.as_ptr(), -1, &mut vc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            let gap = self.s(6);
            let avail = text_right - text_left;
            let ver_w = (vc.right - vc.left).min((avail - pill_w - gap).max(self.s(20)));
            let total = pill_w + gap + ver_w;
            let start = text_left + ((avail - total) / 2).max(0);
            let ph = gm.line_h - self.s(3);
            let pill = RECT { left: start, top: r2.top + (gm.line_h - ph) / 2, right: start + pill_w, bottom: r2.top + (gm.line_h - ph) / 2 + ph };
            let st = Style { fill: Some((rgb(p.accent2), 0.75)), border: Some((rgb(p.accent2), 1.0)), glow: Some((rgb(p.accent2), self.s(3) as f32, 0.5)), ..Default::default() };
            self.neon_box(hdc, pill, self.s(4), ph / 2, &st);
            SelectObject(hdc, f.badge as HGDIOBJ);
            SetTextColor(hdc, 0x00FF_FFFF);
            let mut pr = pill;
            DrawTextW(hdc, pill_text.as_ptr(), -1, &mut pr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(hdc, if bold { f.bold } else { f.ui } as HGDIOBJ);
            SetTextColor(hdc, color);
            r2.left = start + pill_w + gap;
            r2.right = (r2.left + ver_w).min(text_right);
            DrawTextW(hdc, lw.as_ptr(), -1, &mut r2, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
        } else {
            SelectObject(hdc, if bold { f.bold } else { f.ui } as HGDIOBJ);
            SetTextColor(hdc, color);
            let lw = w(&label);
            DrawTextW(hdc, lw.as_ptr(), -1, &mut r2, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
        }
        y += gm.line_h;
        // 3: the author
        SelectObject(hdc, f.ui as HGDIOBJ);
        SetTextColor(hdc, sub);
        let author = w(&project.owner);
        let mut r3 = line(y);
        DrawTextW(hdc, author.as_ptr(), -1, &mut r3, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
    }

    /// A game without a cover: a card in the colour of its system, with the system (or the initials).
    unsafe fn grid_card(&self, hdc: HDC, bx: RECT, project: &Project) {
        let p = self.pal();
        let name = display_name(project);
        let system = system_tag(&name).or_else(|| project.category.clone().filter(|c| system_brand(c).is_some())).unwrap_or_default();
        let col = system_brand(&system).map(|b| b.rgb()).unwrap_or_else(|| rgb(p.accent));
        let dark = |c: u8, k: f32| (c as f32 * k) as u8;
        let st = Style {
            fill: Some((Rgb(dark(col.0, 0.30), dark(col.1, 0.30), dark(col.2, 0.30)), 1.0)),
            fill_to: Some(Rgb(dark(col.0, 0.12), dark(col.1, 0.12), dark(col.2, 0.12))),
            border: Some((col, (self.dpi.get() as f32 / 96.0 * 1.4).max(1.0))),
            glow: Some((col, self.s(5) as f32, 0.35)),
            ..Default::default()
        };
        self.neon_box(hdc, bx, self.s(4), self.s(14), &st);
        let big: String = if system.is_empty() { initials(&name) } else { system };
        let side = bx.right - bx.left;
        let size = if big.chars().count() <= 3 { side / 3 } else { side / 5 };
        let font = CreateFontW(-size.max(self.s(12)), 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, w("Segoe UI").as_ptr());
        let old = SelectObject(hdc, font as HGDIOBJ);
        SetTextColor(hdc, colorref_of(col));
        let wide = w(&big);
        let mut r = RECT { left: bx.left + self.s(8), top: bx.top, right: bx.right - self.s(8), bottom: bx.bottom };
        DrawTextW(hdc, wide.as_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
        SelectObject(hdc, old);
        DeleteObject(font as HGDIOBJ);
    }
}

pub(super) unsafe extern "system" fn grid_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ap = APP.load(Ordering::SeqCst);
    if !ap.is_null() {
        if let Some(r) = (*ap).grid_message(hwnd, msg, wp, lp) {
            return r;
        }
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
