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

/// Ce que la capture d'écran prend.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Target {
    /// Tous les écrans (bureau virtuel complet).
    #[default]
    All,
    /// Un seul écran, repéré par son nom de périphérique (\\.\DISPLAY1…).
    Monitor { device: String, label: String },
    /// Une fenêtre d'application, même cachée derrière d'autres.
    Window { hwnd: isize, label: String },
}

impl Target {
    pub fn label(&self) -> &str {
        match self {
            Target::All => tr!("Tous les écrans", "All screens", "Todas as telas"),
            Target::Monitor { label, .. } | Target::Window { label, .. } => label,
        }
    }
}

/// Écrans branchés, dans l'ordre de Windows.
pub fn monitors() -> Vec<Target> {
    imp::monitors()
}

/// Fenêtres d'application visibles dans la barre des tâches (sauf celle-ci).
pub fn windows() -> Vec<Target> {
    imp::windows()
}

/// Capture simple (pour l'onglet Image) : tous les écrans, un écran ou une fenêtre.
pub fn start_capture(ctx: egui::Context, hide: bool, target: Target) -> Receiver<Pick> {
    let (tx, rx) = channel();
    let me = imp::foreground();
    std::thread::spawn(move || {
        let r = imp::run_capture(me, hide, &target);
        let _ = tx.send(r);
        ctx.request_repaint();
    });
    rx
}

#[cfg(not(windows))]
mod imp {
    use super::{Pick, Target};
    pub fn foreground() -> isize {
        0
    }
    pub fn run(_: isize, _: bool, _: Option<bool>) -> Pick {
        Pick::Cancel
    }
    pub fn run_capture(_: isize, _: bool, _: &Target) -> Pick {
        Pick::Cancel
    }
    pub fn monitors() -> Vec<Target> {
        vec![]
    }
    pub fn windows() -> Vec<Target> {
        vec![]
    }
}

#[cfg(windows)]
mod imp {
    use super::{Pick, Target};
    use crate::extract::Img;
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Dwm::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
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

    impl Shot {
        /// Image entièrement noire : PrintWindow n'a pas su dessiner la fenêtre.
        fn is_black(&self) -> bool {
            self.bgra.chunks_exact(4).all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0)
        }
    }

    /// Tout le bureau virtuel (tous les écrans).
    unsafe fn capture() -> Option<Shot> {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        capture_rect(x, y, w, h)
    }

    /// Une zone de l'écran, en coordonnées du bureau virtuel (pixels physiques).
    unsafe fn capture_rect(x: i32, y: i32, w: i32, h: i32) -> Option<Shot> {
        let screen = GetDC(null_mut());
        let s = grab(screen, x, y, w, h, x, y, SRCCOPY | CAPTUREBLT);
        ReleaseDC(null_mut(), screen);
        s
    }

    /// Copie la zone (sx, sy, w, h) de `src` dans une nouvelle capture placée en (x, y) à l'écran.
    #[allow(clippy::too_many_arguments)]
    unsafe fn grab(src: HDC, sx: i32, sy: i32, w: i32, h: i32, x: i32, y: i32, rop: ROP_CODE) -> Option<Shot> {
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        ReleaseDC(null_mut(), screen);
        let old = SelectObject(dc, bmp);
        BitBlt(dc, 0, 0, w, h, src, sx, sy, rop);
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
        Some(Shot { x, y, w, h, dc, bmp, old, bgra })
    }

    // ------------------------------------------------------------ écrans

    struct Mon {
        device: String,
        rect: RECT,
        primary: bool,
    }

    unsafe extern "system" fn mon_cb(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let v = &mut *(l as *mut Vec<Mon>);
        let mut mi: MONITORINFOEXW = std::mem::zeroed();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(h, &mut mi as *mut MONITORINFOEXW as *mut MONITORINFO) != 0 {
            v.push(Mon {
                device: wstr(&mi.szDevice),
                rect: mi.monitorInfo.rcMonitor,
                primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        1
    }

    /// Écrans triés de gauche à droite, puis de haut en bas.
    unsafe fn list_monitors() -> Vec<Mon> {
        let mut v: Vec<Mon> = vec![];
        EnumDisplayMonitors(null_mut(), null(), Some(mon_cb), &mut v as *mut Vec<Mon> as LPARAM);
        v.sort_by_key(|m| (m.rect.left, m.rect.top));
        v
    }

    fn wstr(s: &[u16]) -> String {
        let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        String::from_utf16_lossy(&s[..n])
    }

    /// Exécute `f` en coordonnées physiques (sensible au DPI de chaque écran).
    unsafe fn physical<T>(f: impl FnOnce() -> T) -> T {
        let old = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let r = f();
        if !old.is_null() {
            SetThreadDpiAwarenessContext(old);
        }
        r
    }

    pub fn monitors() -> Vec<Target> {
        unsafe {
            physical(|| {
                list_monitors()
                    .into_iter()
                    .enumerate()
                    .map(|(i, m)| {
                        let (w, h) = (m.rect.right - m.rect.left, m.rect.bottom - m.rect.top);
                        let main = if m.primary { tr!("  (principal)", "  (main)", "  (principal)") } else { "" };
                        let label = tr!("Écran {} · {}×{}{}", "Screen {} · {}×{}{}", "Tela {} · {}×{}{}"; i + 1, w, h, main);
                        Target::Monitor { label, device: m.device }
                    })
                    .collect()
            })
        }
    }

    // ------------------------------------------------------------ fenêtres

    unsafe extern "system" fn win_cb(h: HWND, l: LPARAM) -> BOOL {
        (*(l as *mut Vec<HWND>)).push(h);
        1
    }

    unsafe fn cloaked(h: HWND) -> bool {
        let mut c: u32 = 0;
        DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut c as *mut u32 as _, 4) == 0 && c != 0
    }

    unsafe fn process_name(pid: u32) -> Option<String> {
        let hp = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if hp.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(hp, 0, buf.as_mut_ptr(), &mut n) != 0;
        CloseHandle(hp);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..n as usize]);
        std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned())
    }

    pub fn windows() -> Vec<Target> {
        unsafe {
            physical(|| {
                let mut hs: Vec<HWND> = vec![];
                EnumWindows(Some(win_cb), &mut hs as *mut Vec<HWND> as LPARAM);
                let me = GetCurrentProcessId();
                let mut out = vec![];
                for h in hs {
                    // Fenêtres « de la barre des tâches » : visibles, sans propriétaire, pas d'outil.
                    if IsWindowVisible(h) == 0 || !GetWindow(h, GW_OWNER).is_null() || cloaked(h) {
                        continue;
                    }
                    if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0 {
                        continue;
                    }
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(h, &mut pid);
                    if pid == me {
                        continue;
                    }
                    let mut cls = [0u16; 64];
                    GetClassNameW(h, cls.as_mut_ptr(), cls.len() as i32);
                    if matches!(wstr(&cls).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
                        continue;
                    }
                    let mut t = [0u16; 512];
                    GetWindowTextW(h, t.as_mut_ptr(), t.len() as i32);
                    let title = wstr(&t);
                    let title = title.trim();
                    if title.is_empty() {
                        continue;
                    }
                    let mut label: String = title.chars().take(48).collect();
                    if title.chars().count() > 48 {
                        label.push('…');
                    }
                    if let Some(exe) = process_name(pid) {
                        label += &format!("  ·  {exe}");
                    }
                    if IsIconic(h) != 0 {
                        label += tr!("  (réduite)", "  (minimized)", "  (minimizada)");
                    }
                    out.push(Target::Window { hwnd: h as isize, label });
                }
                out
            })
        }
    }

    /// Dessine la fenêtre avec PrintWindow : marche même si elle est cachée par d'autres.
    unsafe fn print_window(hwnd: HWND) -> Option<Shot> {
        // Rectangles physiques (le fil est déjà en mode DPI par écran).
        let mut wr: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut wr);
        let mut fr = wr;
        DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut fr as *mut RECT as _, std::mem::size_of::<RECT>() as u32);
        // PrintWindow dessine à la taille que voit la fenêtre elle-même : pour une
        // application non adaptée au DPI, c'est la taille avant l'agrandissement de Windows.
        let old = SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd));
        let mut wl: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut wl);
        let (lw, lh) = (wl.right - wl.left, wl.bottom - wl.top);
        let (pw, ph) = (wr.right - wr.left, wr.bottom - wr.top);
        if lw <= 0 || lh <= 0 || pw <= 0 || ph <= 0 {
            SetThreadDpiAwarenessContext(old);
            return None;
        }
        let screen = GetDC(null_mut());
        let tmp = CreateCompatibleDC(screen);
        let tb = CreateCompatibleBitmap(screen, lw, lh);
        ReleaseDC(null_mut(), screen);
        let to = SelectObject(tmp, tb);
        let ok = PrintWindow(hwnd, tmp, PW_RENDERFULLCONTENT) != 0;
        SetThreadDpiAwarenessContext(old);

        // On retire les bordures invisibles (ombre) autour de la fenêtre.
        let (kx, ky) = (lw as f32 / pw as f32, lh as f32 / ph as f32);
        let cx = (((fr.left - wr.left) as f32 * kx).round() as i32).clamp(0, lw - 1);
        let cy = (((fr.top - wr.top) as f32 * ky).round() as i32).clamp(0, lh - 1);
        let cw = (((fr.right - fr.left) as f32 * kx).round() as i32).min(lw - cx);
        let ch = (((fr.bottom - fr.top) as f32 * ky).round() as i32).min(lh - cy);
        let shot = if ok { grab(tmp, cx, cy, cw, ch, fr.left, fr.top, SRCCOPY) } else { None };
        SelectObject(tmp, to);
        DeleteObject(tb);
        DeleteDC(tmp);
        shot
    }

    /// Plan B : met la fenêtre au premier plan et copie l'écran à sa place.
    unsafe fn screen_window(hwnd: HWND) -> Option<Shot> {
        let mut fr: RECT = std::mem::zeroed();
        if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut fr as *mut RECT as _, std::mem::size_of::<RECT>() as u32) != 0 {
            GetWindowRect(hwnd, &mut fr);
        }
        SetForegroundWindow(hwnd);
        std::thread::sleep(std::time::Duration::from_millis(350));
        // Limité au bureau virtuel.
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vr = vx + GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vb = vy + GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let (l, t) = (fr.left.max(vx), fr.top.max(vy));
        let (r, b) = (fr.right.min(vr), fr.bottom.min(vb));
        capture_rect(l, t, r - l, b - t)
    }

    unsafe fn capture_window(hwnd: HWND) -> Option<Shot> {
        if IsWindow(hwnd) == 0 {
            return None;
        }
        // Une fenêtre réduite n'a rien à dessiner : on la rouvre le temps de la capture.
        let iconic = IsIconic(hwnd) != 0;
        if iconic {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
        // Certaines applis (OpenGL, vidéo protégée…) rendent du noir avec PrintWindow.
        let shot = print_window(hwnd).filter(|s| !s.is_black()).or_else(|| screen_window(hwnd));
        if iconic {
            ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
        }
        shot
    }

    pub fn run_capture(me: isize, hide: bool, target: &Target) -> Pick {
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let me = me as HWND;
            let window = matches!(target, Target::Window { .. });
            // Une fenêtre se capture même cachée : inutile de réduire l'appli.
            let hide = hide && !window && !me.is_null();
            if hide {
                ShowWindow(me, SW_MINIMIZE);
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            let shot = match target {
                Target::All => capture(),
                Target::Monitor { device, .. } => match list_monitors().into_iter().find(|m| &m.device == device) {
                    Some(m) => capture_rect(m.rect.left, m.rect.top, m.rect.right - m.rect.left, m.rect.bottom - m.rect.top),
                    None => capture(), // écran débranché depuis : on prend tout
                },
                Target::Window { hwnd, .. } => capture_window(*hwnd as HWND),
            };
            if hide {
                ShowWindow(me, SW_RESTORE);
            }
            if (hide || window) && !me.is_null() {
                SetForegroundWindow(me);
            }
            shot.map_or(Pick::Cancel, |s| Pick::Capture(s.to_img()))
        }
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
            text(
                dc,
                lx,
                gy + 28,
                if ov.lasso {
                    tr!("Lasso  (L : ligne droite)", "Lasso  (L: straight line)", "Laço  (L: linha reta)")
                } else {
                    tr!("Ligne droite  (L : lasso)", "Straight line  (L: lasso)", "Linha reta  (L: laço)")
                },
            );
        } else {
            SetTextColor(dc, TEAL);
            text(
                dc,
                lx,
                gy,
                if ov.lasso {
                    tr!("Mode : lasso", "Mode: lasso", "Modo: laço")
                } else {
                    tr!("Mode : ligne droite", "Mode: straight line", "Modo: linha reta")
                },
            );
            SetTextColor(dc, 0x9A9A9A);
            text(dc, lx, gy + 15, tr!("Glisser : dégradé  ·  L : mode", "Drag: gradient  ·  L: mode", "Arrastar: degradê  ·  L: modo"));
            text(dc, lx, gy + 30, tr!("Clic : une couleur", "Click: one color", "Clique: uma cor"));
            text(dc, lx, gy + 45, tr!("Échap / clic droit : annuler", "Esc / right-click: cancel", "Esc / clique direito: cancelar"));
        }
    }
}
