//! Pipette d'écran façon EmberGen : on fige l'écran (tous les moniteurs),
//! on affiche la capture dans une fenêtre plein écran par-dessus tout, puis
//! on appuie au début et on relâche à la fin. Deux modes : ligne droite, ou
//! lasso qui suit exactement la souris (touche L pour basculer). Un trait
//! montre le tracé pris. Un simple clic prend une seule couleur.

use crate::color::Rgb;
use crate::extract::Img;
use std::sync::mpsc::{channel, Receiver};

pub enum Pick {
    /// Capture complète + tracé (coordonnées en pixels de la capture).
    /// Ligne droite : 2 points ; lasso : tous les points suivis.
    Line { shot: Img, path: Vec<[f32; 2]> },
    /// Capture d'écran simple.
    Capture(Img),
    Point(Rgb),
    Cancel,
}

/// Lance la pipette dans un fil à part. `hide` : réduire la fenêtre de l'appli d'abord.
pub fn start_pick(ctx: egui::Context, hide: bool, lasso: bool) -> Receiver<Pick> {
    let (tx, rx) = channel();
    let me = imp::foreground();
    std::thread::spawn(move || {
        let r = imp::run(me, hide, Some(lasso));
        let _ = tx.send(r);
        ctx.request_repaint();
    });
    rx
}

/// Capture simple de tout l'écran (pour l'onglet Image).
pub fn start_capture(ctx: egui::Context, hide: bool) -> Receiver<Pick> {
    let (tx, rx) = channel();
    let me = imp::foreground();
    std::thread::spawn(move || {
        let r = imp::run(me, hide, None);
        let _ = tx.send(r);
        ctx.request_repaint();
    });
    rx
}

#[cfg(not(windows))]
mod imp {
    use super::Pick;
    pub fn foreground() -> isize {
        0
    }
    pub fn run(_: isize, _: bool, _: Option<bool>) -> Pick {
        Pick::Cancel
    }
}

#[cfg(windows)]
mod imp {
    use super::Pick;
    use crate::extract::Img;
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub fn foreground() -> isize {
        unsafe { GetForegroundWindow() as isize }
    }

    struct Shot {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        dc: HDC,
        bmp: HBITMAP,
        old: HGDIOBJ,
        bgra: Vec<u8>,
    }

    impl Drop for Shot {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.dc, self.old);
                DeleteObject(self.bmp);
                DeleteDC(self.dc);
            }
        }
    }

    impl Shot {
        fn px(&self, x: i32, y: i32) -> [u8; 3] {
            let x = x.clamp(0, self.w - 1);
            let y = y.clamp(0, self.h - 1);
            let i = ((y * self.w + x) * 4) as usize;
            [self.bgra[i + 2], self.bgra[i + 1], self.bgra[i]]
        }

        fn to_img(&self) -> Img {
            let mut rgb = Vec::with_capacity((self.w * self.h * 3) as usize);
            for p in self.bgra.chunks_exact(4) {
                rgb.extend_from_slice(&[p[2], p[1], p[0]]);
            }
            Img { w: self.w as u32, h: self.h as u32, rgb }
        }
    }

    unsafe fn capture() -> Option<Shot> {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp);
        BitBlt(dc, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h; // de haut en bas
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        // GetDIBits demande que le bitmap ne soit pas sélectionné.
        SelectObject(dc, old);
        GetDIBits(dc, bmp, 0, h as u32, bgra.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
        let old = SelectObject(dc, bmp);
        ReleaseDC(null_mut(), screen);
        Some(Shot { x, y, w, h, dc, bmp, old, bgra })
    }

    struct Ov {
        shot: Shot,
        back: HDC,
        back_bmp: HBITMAP,
        back_old: HGDIOBJ,
        /// Points suivis depuis l'appui (vide = bouton relâché).
        path: Vec<(i32, i32)>,
        cur: (i32, i32),
        lasso: bool,
        result: Option<Result<Vec<(i32, i32)>, ()>>,
    }

    impl Ov {
        /// Tracé effectif jusqu'au curseur, selon le mode.
        fn trace(&self) -> Vec<(i32, i32)> {
            let Some(&first) = self.path.first() else { return vec![] };
            if self.lasso {
                let mut v = self.path.clone();
                if v.last() != Some(&self.cur) {
                    v.push(self.cur);
                }
                v
            } else {
                vec![first, self.cur]
            }
        }
    }

    thread_local! {
        static OV: RefCell<Option<Ov>> = const { RefCell::new(None) };
    }

    pub fn run(me: isize, hide: bool, pick: Option<bool>) -> Pick {
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let me = me as HWND;
            if hide && !me.is_null() {
                ShowWindow(me, SW_MINIMIZE);
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            let res = match (capture(), pick) {
                (None, _) => Pick::Cancel,
                (Some(shot), None) => Pick::Capture(shot.to_img()),
                (Some(shot), Some(lasso)) => overlay(shot, lasso),
            };
            if hide && !me.is_null() {
                ShowWindow(me, SW_RESTORE);
                SetForegroundWindow(me);
            }
            res
        }
    }

    unsafe fn overlay(shot: Shot, lasso: bool) -> Pick {
        let inst = GetModuleHandleW(null());
        let class: Vec<u16> = "ResolumePalettesPipette\0".encode_utf16().collect();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc); // échoue sans gravité si déjà enregistrée

        let (x, y, w, h) = (shot.x, shot.y, shot.w, shot.h);
        let screen = GetDC(null_mut());
        let back = CreateCompatibleDC(screen);
        let back_bmp = CreateCompatibleBitmap(screen, w, h);
        let back_old = SelectObject(back, back_bmp);
        ReleaseDC(null_mut(), screen);
        let mut cur = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cur);
        OV.with(|o| {
            *o.borrow_mut() = Some(Ov {
                shot,
                back,
                back_bmp,
                back_old,
                path: vec![],
                cur: (cur.x - x, cur.y - y),
                lasso,
                result: None,
            })
        });

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            WS_POPUP | WS_VISIBLE,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if hwnd.is_null() {
            OV.with(|o| o.borrow_mut().take());
            return Pick::Cancel;
        }
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let ov = OV.with(|o| o.borrow_mut().take()).unwrap();
        SelectObject(ov.back, ov.back_old);
        DeleteObject(ov.back_bmp);
        DeleteDC(ov.back);
        match ov.result {
            Some(Ok(trace)) if !trace.is_empty() => {
                let path: Vec<[f32; 2]> = trace.iter().map(|p| [p.0 as f32 + 0.5, p.1 as f32 + 0.5]).collect();
                if crate::extract::path_len(&path) < 4.0 {
                    let b = trace[trace.len() - 1];
                    Pick::Point(ov.shot.px(b.0, b.1))
                } else {
                    Pick::Line { shot: ov.shot.to_img(), path }
                }
            }
            _ => Pick::Cancel,
        }
    }

    fn lp(l: LPARAM) -> (i32, i32) {
        ((l & 0xFFFF) as u16 as i16 as i32, ((l >> 16) & 0xFFFF) as u16 as i16 as i32)
    }

    fn rgb(c: [u8; 3]) -> u32 {
        c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16
    }

    unsafe fn finish(hwnd: HWND, r: Result<Vec<(i32, i32)>, ()>) {
        OV.with(|o| {
            if let Some(ov) = o.borrow_mut().as_mut() {
                ov.result = Some(r);
            }
        });
        ReleaseCapture();
        DestroyWindow(hwnd);
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                OV.with(|o| {
                    if let Some(ov) = o.borrow().as_ref() {
                        paint(ov);
                        BitBlt(hdc, 0, 0, ov.shot.w, ov.shot.h, ov.back, 0, 0, SRCCOPY);
                    }
                });
                EndPaint(hwnd, &ps);
                0
            }
            WM_MOUSEMOVE => {
                OV.with(|o| {
                    if let Some(ov) = o.borrow_mut().as_mut() {
                        ov.cur = lp(l);
                        // On garde chaque position : le lasso suit exactement la souris.
                        if !ov.path.is_empty() && ov.path.last() != Some(&ov.cur) {
                            ov.path.push(ov.cur);
                        }
                    }
                });
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_LBUTTONDOWN => {
                OV.with(|o| {
                    if let Some(ov) = o.borrow_mut().as_mut() {
                        ov.cur = lp(l);
                        ov.path = vec![ov.cur];
                    }
                });
                SetCapture(hwnd);
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_LBUTTONUP => {
                let r = OV.with(|o| {
                    o.borrow_mut().as_mut().and_then(|ov| {
                        ov.cur = lp(l);
                        (!ov.path.is_empty()).then(|| ov.trace())
                    })
                });
                if let Some(r) = r {
                    finish(hwnd, Ok(r));
                }
                0
            }
            // L ou Tab : bascule ligne droite / lasso, même pendant le tracé.
            WM_KEYDOWN if wp == b'L' as usize || wp == VK_TAB as usize => {
                OV.with(|o| {
                    if let Some(ov) = o.borrow_mut().as_mut() {
                        ov.lasso = !ov.lasso;
                    }
                });
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_RBUTTONUP => {
                finish(hwnd, Err(()));
                0
            }
            WM_KEYDOWN if wp == VK_ESCAPE as usize => {
                finish(hwnd, Err(()));
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, l),
        }
    }

    unsafe fn text(dc: HDC, x: i32, y: i32, s: &str) {
        let w: Vec<u16> = s.encode_utf16().collect();
        TextOutW(dc, x, y, w.as_ptr(), w.len() as i32);
    }

    unsafe fn poly(dc: HDC, pts: &[(i32, i32)], width: i32, color: u32) {
        let v: Vec<POINT> = pts.iter().map(|p| POINT { x: p.0, y: p.1 }).collect();
        let pen = CreatePen(PS_SOLID, width, color);
        let old = SelectObject(dc, pen);
        Polyline(dc, v.as_ptr(), v.len() as i32);
        SelectObject(dc, old);
        DeleteObject(pen);
    }

    unsafe fn ring(dc: HDC, c: (i32, i32), r: i32, width: i32, color: u32) {
        let pen = CreatePen(PS_SOLID, width, color);
        let old = SelectObject(dc, pen);
        let ob = SelectObject(dc, GetStockObject(NULL_BRUSH));
        Ellipse(dc, c.0 - r, c.1 - r, c.0 + r + 1, c.1 + r + 1);
        SelectObject(dc, ob);
        SelectObject(dc, old);
        DeleteObject(pen);
    }

    unsafe fn fill(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let br = CreateSolidBrush(color);
        let r = RECT { left: x, top: y, right: x + w, bottom: y + h };
        FillRect(dc, &r, br);
        DeleteObject(br);
    }

    unsafe fn frame(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let br = CreateSolidBrush(color);
        let r = RECT { left: x, top: y, right: x + w, bottom: y + h };
        FrameRect(dc, &r, br);
        DeleteObject(br);
    }

    const TEAL: u32 = 0xC3D240; // RGB(64, 210, 195) en COLORREF (0x00BBGGRR)

    unsafe fn paint(ov: &Ov) {
        let dc = ov.back;
        let s = &ov.shot;
        BitBlt(dc, 0, 0, s.w, s.h, s.dc, 0, 0, SRCCOPY);
        let cur = ov.cur;

        // Trait du tracé en cours (contour sombre + trait blanc), comme EmberGen.
        let trace = ov.trace();
        if let Some(&a) = trace.first() {
            poly(dc, &trace, 6, 0x000000);
            poly(dc, &trace, 2, 0xFFFFFF);
            ring(dc, a, 7, 4, 0x000000);
            ring(dc, a, 7, 2, 0xFFFFFF);
            ring(dc, cur, 7, 4, 0x000000);
            ring(dc, cur, 7, 2, TEAL);
        }

        // Loupe près du curseur.
        const Z: i32 = 9; // pixels lus de chaque côté
        const L: i32 = 152; // taille de la loupe
        const PANEL_H: i32 = L + 96;
        SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
        let mut lx = cur.0 + 28;
        let mut ly = cur.1 + 28;
        if lx + L + 4 > s.w {
            lx = cur.0 - 28 - L;
        }
        if ly + PANEL_H > s.h {
            ly = cur.1 - 28 - PANEL_H;
        }
        fill(dc, lx - 3, ly - 3, L + 6, PANEL_H + 6, 0x1A1A1A);
        SetStretchBltMode(dc, COLORONCOLOR);
        StretchBlt(dc, lx, ly, L, L, s.dc, cur.0 - Z, cur.1 - Z, 2 * Z + 1, 2 * Z + 1, SRCCOPY);
        let cell = L as f32 / (2 * Z + 1) as f32;
        let c0 = lx + (Z as f32 * cell) as i32;
        let c1 = ly + (Z as f32 * cell) as i32;
        frame(dc, c0 - 1, c1 - 1, cell as i32 + 2, cell as i32 + 2, 0x000000);
        frame(dc, c0, c1, cell as i32, cell as i32, 0xFFFFFF);
        frame(dc, lx - 1, ly - 1, L + 2, L + 2, 0x505050);

        // Couleur sous le curseur.
        let c = s.px(cur.0, cur.1);
        fill(dc, lx, ly + L + 6, 30, 22, rgb(c));
        frame(dc, lx, ly + L + 6, 30, 22, 0x707070);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0xE0E0E0);
        text(dc, lx + 38, ly + L + 9, &format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]));

        // Aperçu du dégradé le long du tracé, ou l'aide.
        let gy = ly + L + 34;
        if !trace.is_empty() {
            const N: usize = 64;
            let f: Vec<[f32; 2]> = trace.iter().map(|p| [p.0 as f32, p.1 as f32]).collect();
            for (i, q) in crate::extract::path_points(&f, N).iter().enumerate() {
                let c = s.px(q[0].round() as i32, q[1].round() as i32);
                let x0 = lx + i as i32 * L / N as i32;
                fill(dc, x0, gy, L / N as i32 + 2, 22, rgb(c));
            }
            frame(dc, lx, gy, L, 22, 0x707070);
            SetTextColor(dc, 0x9A9A9A);
            text(dc, lx, gy + 28, if ov.lasso { "Lasso  (L : ligne droite)" } else { "Ligne droite  (L : lasso)" });
        } else {
            SetTextColor(dc, TEAL);
            text(dc, lx, gy, if ov.lasso { "Mode : lasso" } else { "Mode : ligne droite" });
            SetTextColor(dc, 0x9A9A9A);
            text(dc, lx, gy + 15, "Glisser : dégradé  ·  L : mode");
            text(dc, lx, gy + 30, "Clic : une couleur");
            text(dc, lx, gy + 45, "Échap / clic droit : annuler");
        }
    }
}
