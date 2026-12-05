#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod color;
mod icon;
mod naming;
mod pngexport;
mod extract;
mod resolume;
mod screen;
mod theme;
mod wheel;

use color::{hex, Rgb, Space};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, TextureHandle, Ui};
use extract::{Extracted, Img, Method, Sort};
use resolume::PaletteFile;
use screen::Pick;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

const MAX_COLORS: usize = 256;
/// Nombre d'échantillons pris le long d'une ligne (ré-échantillonnés ensuite).
const LINE_SAMPLES: usize = 512;

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Palettes Resolume")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([980.0, 640.0])
            .with_icon(std::sync::Arc::new(egui::IconData { rgba: icon::render(64), width: 64, height: 64 })),
        ..Default::default()
    };
    eframe::run_native("Palettes Resolume", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Wheel,
    Image,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum Source {
    Manual,
    Wheel,
    ImageAuto,
    Line,
    File,
}

impl Source {
    fn label(self) -> &'static str {
        match self {
            Source::Manual => "édition manuelle",
            Source::Wheel => "roue chromatique",
            Source::ImageAuto => "extraction automatique",
            Source::Line => "ligne (pipette)",
            Source::File => "palette Resolume",
        }
    }
}

struct ImgState {
    img: Arc<Img>,
    tex: TextureHandle,
    name: String,
    gen: u64,
    /// Tracé de la pipette sur l'image (vide = aucun) : 2 points en ligne droite, plus en lasso.
    path: Vec<[f32; 2]>,
    dragging: bool,
    markers: Vec<([f32; 2], Rgb)>,
    /// Zoom relatif à « ajusté à la fenêtre » (1 = image entière visible).
    zoom: f32,
    /// Point de l'image (en pixels) affiché au centre de la vue.
    center: [f32; 2],
    /// Échelle affichée à la dernière image (pixels écran par pixel d'image).
    scale: f32,
}

/// Zoom maximal : un pixel de l'image occupe au plus ce nombre de pixels écran.
const MAX_PIXEL_ZOOM: f32 = 48.0;

type ExtractKey = (usize, Method, Sort, u64);

struct App {
    n: usize,
    space: Space,
    steps: bool,
    keys: Vec<Rgb>,
    source: Source,
    name: String,

    tab: Tab,
    wheel: wheel::Wheel,

    image: Option<ImgState>,
    img_gen: u64,
    method: Method,
    sort: Sort,
    show_markers: bool,
    job: Option<(ExtractKey, Receiver<Extracted>)>,
    extracted_for: Option<ExtractKey>,

    pick: Option<(Receiver<Pick>, bool)>,
    hide: bool,
    /// Ce que prend « Capture d'écran » : tous les écrans, un écran ou une fenêtre.
    cap_target: screen::Target,
    /// Écrans et fenêtres proposés (rafraîchis à l'ouverture de la liste).
    cap_list: Vec<screen::Target>,
    /// Pipette en lasso (suit la souris) plutôt qu'en ligne droite.
    lasso: bool,

    dir: PathBuf,
    lib: Vec<PaletteFile>,
    filter: String,
    lib_sel: Option<PathBuf>,

    sel: Option<usize>,
    hex_edit: String,
    status: String,
    overwrite: Option<PathBuf>,
    paste: Option<String>,
    /// Nom choisi automatiquement d'après la palette (faux dès que l'utilisateur tape un nom).
    name_auto: bool,
    name_salt: u64,
    name_sig: u64,
    name_lang: naming::Lang,
    /// Fenêtre d'export PNG ouverte.
    png: Option<pngexport::Opts>,
    png_last: pngexport::Opts,
}

fn config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("resolume-palettes").join("dossier.txt"))
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        theme::apply(&cc.egui_ctx);
        let dir = config_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| PathBuf::from(s.trim()))
            .filter(|p| p.is_dir())
            .unwrap_or_else(resolume::default_dir);
        let wheel = wheel::Wheel::default();
        let keys = wheel.colors();
        let mut app = App {
            n: 5,
            space: Space::Oklab,
            steps: false,
            keys,
            source: Source::Wheel,
            name: "Ma palette".into(),
            tab: Tab::Wheel,
            wheel,
            image: None,
            img_gen: 0,
            method: Method::Dominant,
            sort: Sort::Luminance,
            show_markers: true,
            job: None,
            extracted_for: None,
            pick: None,
            hide: true,
            cap_target: screen::Target::All,
            cap_list: vec![],
            lasso: false,
            dir,
            lib: vec![],
            filter: String::new(),
            lib_sel: None,
            sel: None,
            hex_edit: String::new(),
            status: String::new(),
            overwrite: None,
            paste: None,
            name_auto: true,
            name_salt: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(1),
            name_sig: 0,
            name_lang: naming::Lang::Mix,
            png: None,
            png_last: pngexport::Opts::default(),
        };
        app.refresh_lib();
        CTX.with(|c| *c.borrow_mut() = Some(cc.egui_ctx.clone()));
        // « Ouvrir avec » : une image ou une palette .xml passée en argument.
        if let Some(p) = std::env::args_os().nth(1).map(PathBuf::from) {
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")) {
                app.import_xml(&p);
            } else {
                app.open_image_path(&p);
            }
        }
        app
    }

    fn palette(&self) -> Vec<Rgb> {
        color::resample(&self.keys, self.n, self.space, self.steps)
    }

    /// Fige la palette affichée en couleurs modifiables une à une.
    fn materialize(&mut self) {
        let p = self.palette();
        self.keys = p;
        self.source = Source::Manual;
    }

    fn set_keys(&mut self, keys: Vec<Rgb>, src: Source) {
        if !keys.is_empty() {
            self.keys = keys;
            self.source = src;
        }
    }

    fn refresh_lib(&mut self) {
        self.lib = resolume::list(&self.dir);
    }

    fn load_file(&mut self, f: &PaletteFile) {
        self.keys = f.colors.clone();
        self.n = f.colors.len().clamp(1, MAX_COLORS);
        self.name = f.name.clone();
        self.name_auto = false;
        self.source = Source::File;
        self.lib_sel = Some(f.path.clone());
        self.sel = None;
        self.status = format!("Palette « {} » chargée ({} couleurs).", f.name, f.colors.len());
    }

    fn import_xml(&mut self, path: &Path) {
        match resolume::read(path) {
            Some(f) if !f.colors.is_empty() => self.load_file(&f),
            _ => self.status = format!("{} n'est pas une palette Resolume.", path.display()),
        }
    }

    // ---------------------------------------------------------------- images

    fn set_image(&mut self, img: Img, name: String) {
        // Texture d'affichage limitée (8192 px, ou moins si la carte graphique l'exige) ;
        // l'image entière sert aux mesures.
        let (w, h) = (img.w, img.h);
        let max = w.max(h);
        let side = self.tex_ctx().input(|i| i.max_texture_side).clamp(2048, 8192) as u32;
        let color = if max > side {
            let buf = image::RgbImage::from_raw(w, h, img.rgb.clone()).unwrap();
            let k = side as f32 / max as f32;
            let small = image::imageops::resize(
                &buf,
                ((w as f32 * k) as u32).max(1),
                ((h as f32 * k) as u32).max(1),
                image::imageops::FilterType::Triangle,
            );
            egui::ColorImage::from_rgb([small.width() as usize, small.height() as usize], small.as_raw())
        } else {
            egui::ColorImage::from_rgb([w as usize, h as usize], &img.rgb)
        };
        self.img_gen += 1;
        // Pixels nets quand on zoome, lissés quand l'image est réduite.
        let opts = egui::TextureOptions { magnification: egui::TextureFilter::Nearest, ..egui::TextureOptions::LINEAR };
        let tex = self.tex_ctx().load_texture("image", color, opts);
        self.image = Some(ImgState {
            img: Arc::new(img),
            tex,
            name,
            gen: self.img_gen,
            path: vec![],
            dragging: false,
            markers: vec![],
            zoom: 1.0,
            center: [w as f32 / 2.0, h as f32 / 2.0],
            scale: 1.0,
        });
        self.tab = Tab::Image;
    }

    fn tex_ctx(&self) -> egui::Context {
        CTX.with(|c| c.borrow().clone().expect("contexte egui"))
    }

    fn open_image_path(&mut self, path: &Path) {
        match image::open(path) {
            Ok(i) => {
                let i = i.to_rgb8();
                let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let (w, h) = (i.width(), i.height());
                self.set_image(Img { w, h, rgb: i.into_raw() }, name.clone());
                self.source = Source::ImageAuto;
                self.extracted_for = None;
                self.name_auto = true;
                self.name_sig = 0;
                self.status = format!("Image chargée ({w}×{h}) : extraction automatique.");
            }
            Err(e) => self.status = format!("Impossible d'ouvrir l'image : {e}"),
        }
    }

    fn open_image_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"])
            .pick_file()
        {
            self.open_image_path(&p);
        }
    }

    fn start_pick(&mut self, ctx: &egui::Context) {
        if self.pick.is_none() {
            self.pick = Some((screen::start_pick(ctx.clone(), self.hide, self.lasso), true));
        }
    }

    fn start_capture(&mut self, ctx: &egui::Context) {
        if self.pick.is_none() {
            self.pick = Some((screen::start_capture(ctx.clone(), self.hide, self.cap_target.clone()), false));
        }
    }

    /// Lance l'extraction automatique si les réglages ont changé.
    fn drive_extraction(&mut self, ctx: &egui::Context) {
        if let Some((key, rx)) = &self.job {
            if let Ok(res) = rx.try_recv() {
                let key = *key;
                self.job = None;
                if self.source == Source::ImageAuto && self.image.as_ref().is_some_and(|i| i.gen == key.3) {
                    let im = self.image.as_mut().unwrap();
                    im.markers = res.pos.iter().copied().zip(res.colors.iter().copied()).collect();
                    let k = res.colors.len();
                    let name = im.name.clone();
                    self.set_keys(res.colors, Source::ImageAuto);
                    self.extracted_for = Some(key);
                    self.status = format!("{k} couleurs extraites de « {name} ».");
                    if k < self.n {
                        self.status += &format!(" L'image n'a que {k} couleurs distinctes : le reste est interpolé.");
                    }
                }
            }
        }
        if self.source != Source::ImageAuto {
            return;
        }
        let Some(im) = &self.image else { return };
        let key = (self.n, self.method, self.sort, im.gen);
        // Une seule extraction à la fois : la suivante part avec les derniers réglages.
        if self.extracted_for == Some(key) || self.job.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let img = im.img.clone();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let r = extract::extract(&img, key.0, key.1, key.2);
            let _ = tx.send(r);
            c.request_repaint();
        });
        self.job = Some((key, rx));
    }

    fn drive_pick(&mut self) {
        let Some((rx, was_pick)) = &self.pick else { return };
        let was_pick = *was_pick;
        let Ok(res) = rx.try_recv() else { return };
        self.pick = None;
        match res {
            Pick::Cancel if was_pick => self.status = "Pipette annulée.".into(),
            Pick::Cancel => {
                self.status = format!("Capture impossible ({}) : la fenêtre a peut-être été fermée.", self.cap_target.label())
            }
            Pick::Point(c) => {
                if self.tab == Tab::Wheel {
                    self.wheel.set_color(self.wheel.sel, c);
                    self.set_keys(self.wheel.colors(), Source::Wheel);
                } else {
                    self.materialize();
                    if self.keys.len() < MAX_COLORS {
                        self.keys.push(c);
                        self.n = self.keys.len();
                        self.sel = Some(self.n - 1);
                    }
                }
                self.status = format!("Couleur prise : {}", hex(c));
            }
            Pick::Line { shot, path } => {
                let keys = shot.sample_path(&path, LINE_SAMPLES);
                let lasso = path.len() > 2;
                self.set_image(shot, "Capture écran".into());
                if let Some(im) = &mut self.image {
                    im.path = path;
                }
                self.set_keys(keys, Source::Line);
                self.status = format!(
                    "Dégradé pris le long {}. Glissez sur la capture pour refaire le tracé.",
                    if lasso { "du lasso" } else { "de la ligne" }
                );
            }
            Pick::Capture(shot) => {
                let name = match &self.cap_target {
                    screen::Target::All => "Capture écran".to_string(),
                    t => format!("Capture · {}", t.label()),
                };
                self.set_image(shot, name);
                self.source = Source::ImageAuto;
                self.extracted_for = None;
                self.status = "Capture d'écran prise : extraction automatique.".into();
            }
        }
    }

    // ---------------------------------------------------------------- enregistrement

    fn target_path(&self) -> PathBuf {
        self.dir.join(resolume::file_name(&self.name))
    }

    fn save(&mut self, force: bool) {
        let path = self.target_path();
        if path.exists() && !force {
            self.overwrite = Some(path);
            return;
        }
        let name = if self.name.trim().is_empty() { "Sans titre".to_string() } else { self.name.trim().to_string() };
        match resolume::write(&path, &name, &self.palette()) {
            Ok(()) => {
                self.status = format!("Enregistrée : {}", path.display());
                self.refresh_lib();
                self.lib_sel = Some(path);
            }
            Err(e) => self.status = format!("Échec de l'enregistrement : {e}"),
        }
    }

    fn export_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(resolume::file_name(&self.name))
            .add_filter("Palette Resolume", &["xml"])
            .save_file()
        {
            match resolume::write(&p, self.name.trim(), &self.palette()) {
                Ok(()) => self.status = format!("Exportée : {}", p.display()),
                Err(e) => self.status = format!("Échec de l'export : {e}"),
            }
        }
    }

    fn choose_dir(&mut self) {
        if let Some(d) = rfd::FileDialog::new().set_directory(&self.dir).pick_folder() {
            self.dir = d;
            if let Some(p) = config_path() {
                let _ = std::fs::create_dir_all(p.parent().unwrap());
                let _ = std::fs::write(p, self.dir.to_string_lossy().as_bytes());
            }
            self.refresh_lib();
        }
    }
}

thread_local! {
    static CTX: std::cell::RefCell<Option<egui::Context>> = const { std::cell::RefCell::new(None) };
}

// ===================================================================== dessin

fn c32(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Bande de couleurs : dégradé lissé ou cases franches.
fn paint_strip(p: &egui::Painter, rect: Rect, cols: &[Rgb], smooth: bool) {
    if cols.is_empty() {
        return;
    }
    let n = cols.len();
    if smooth && n > 1 {
        let mut m = egui::Mesh::default();
        for (i, c) in cols.iter().enumerate() {
            let x = rect.left() + rect.width() * i as f32 / (n - 1) as f32;
            m.colored_vertex(pos2(x, rect.top()), c32(*c));
            m.colored_vertex(pos2(x, rect.bottom()), c32(*c));
            if i > 0 {
                let k = (i * 2) as u32;
                m.add_triangle(k - 2, k - 1, k);
                m.add_triangle(k - 1, k, k + 1);
            }
        }
        p.add(egui::Shape::mesh(m));
    } else {
        let w = rect.width() / n as f32;
        for (i, c) in cols.iter().enumerate() {
            let x0 = rect.left() + w * i as f32;
            p.rect_filled(Rect::from_min_max(pos2(x0, rect.top()), pos2(x0 + w + 0.6, rect.bottom())), 0.0, c32(*c));
        }
    }
}

/// Taille des cases pour faire tenir `n` couleurs dans w×h.
fn grid_cell(n: usize, w: f32, h: f32) -> (usize, f32) {
    let mut c = 72.0f32;
    while c > 4.0 {
        let cols = ((w / c).floor() as usize).max(1);
        if n.div_ceil(cols) as f32 * c <= h {
            return (cols.min(n.max(1)), c);
        }
        c -= 1.0;
    }
    (((w / 4.0).floor() as usize).max(1), 4.0)
}

/// Trait du tracé façon EmberGen (contour sombre, trait blanc, extrémités).
/// Même écran ou même fenêtre, même si son titre a changé depuis.
fn same_target(a: &screen::Target, b: &screen::Target) -> bool {
    use screen::Target::*;
    match (a, b) {
        (Monitor { device: x, .. }, Monitor { device: y, .. }) => x == y,
        (Window { hwnd: x, .. }, Window { hwnd: y, .. }) => x == y,
        (All, All) => true,
        _ => false,
    }
}

fn paint_path(p: &egui::Painter, pts: &[egui::Pos2]) {
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(5.0_f32, Color32::from_black_alpha(200))));
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(2.0_f32, Color32::WHITE)));
    for (q, col) in [(a, Color32::WHITE), (b, theme::ACCENT)] {
        p.circle_stroke(q, 7.0, Stroke::new(4.0_f32, Color32::from_black_alpha(200)));
        p.circle_stroke(q, 7.0, Stroke::new(2.0_f32, col));
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        CTX.with(|c| *c.borrow_mut() = Some(ctx.clone()));
        // Test : lance la pipette au démarrage (sans réduire la fenêtre).
        if ctx.cumulative_frame_nr() == 2 && std::env::var_os("RP_AUTOPICK").is_some() {
            self.hide = false;
            self.start_pick(ctx);
        }
        if ctx.cumulative_frame_nr() == 2 && std::env::var_os("RP_PNG").is_some() {
            self.png = Some(self.png_last);
        }
        self.drive_pick();
        self.drive_extraction(ctx);
        // Nom automatique : refait seulement quand l'humeur de la palette change.
        if self.name_auto {
            let pal = self.palette();
            let sig = naming::signature(&pal) ^ self.name_salt ^ (self.name_lang as u64).wrapping_mul(0x9E37_79B9);
            if sig != self.name_sig {
                self.name = naming::generate(&pal, self.name_salt, self.name_lang);
                self.name_sig = sig;
            }
        }
        self.handle_input(ctx);

        egui::TopBottomPanel::top("menu").exact_height(26.0).show(ctx, |ui| self.menu(ui, ctx));
        egui::TopBottomPanel::bottom("status")
            .exact_height(22.0)
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(8, 3)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.status).color(theme::TEXT_DIM).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} couleurs · source : {}", self.n, self.source.label()))
                                .color(theme::TEXT_DIM)
                                .small(),
                        );
                    });
                });
            });
        egui::SidePanel::left("lib")
            .resizable(true)
            .default_width(250.0)
            .width_range(180.0..=420.0)
            .frame(egui::Frame::new().fill(theme::PANEL))
            .show(ctx, |ui| self.library(ui));
        egui::TopBottomPanel::bottom("palette")
            .resizable(true)
            .default_height(330.0)
            .height_range(220.0..=600.0)
            .frame(egui::Frame::new().fill(theme::PANEL))
            .show(ctx, |ui| self.palette_panel(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG))
            .show(ctx, |ui| self.center(ui, ctx));

        self.dialogs(ctx);
        if self.job.is_some() || self.pick.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
}

impl App {
    fn handle_input(&mut self, ctx: &egui::Context) {
        // Attention : pas d'appel au Context à l'intérieur de ctx.input (verrou non réentrant).
        let (dropped, events) = ctx.input(|i| (i.raw.dropped_files.clone(), i.events.clone()));
        let typing = ctx.wants_keyboard_input();
        for f in dropped {
            if let Some(p) = f.path {
                let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                if ext == "xml" {
                    self.import_xml(&p);
                } else {
                    self.open_image_path(&p);
                }
            }
        }
        if typing {
            return;
        }
        for e in events {
            match e {
                egui::Event::Paste(t) => {
                    let cols = color::parse_hex_list(&t);
                    if !cols.is_empty() {
                        let k = cols.len().min(MAX_COLORS);
                        self.set_keys(cols[..k].to_vec(), Source::Manual);
                        self.n = k;
                        self.status = format!("{k} couleurs collées.");
                    }
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => match key {
                    egui::Key::S if modifiers.command => self.save(false),
                    egui::Key::O if modifiers.command => self.open_image_dialog(),
                    egui::Key::E if modifiers.command => self.start_pick(ctx),
                    egui::Key::Delete => self.delete_sel(),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn delete_sel(&mut self) {
        if let Some(i) = self.sel {
            if self.n > 1 && i < self.n {
                self.materialize();
                self.keys.remove(i);
                self.n = self.keys.len();
                self.sel = Some(i.min(self.n - 1));
            }
        }
    }

    fn menu(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.label(RichText::new("PALETTES").color(theme::ACCENT).strong());
            ui.add_space(8.0);
            ui.menu_button("Fichier", |ui| {
                if ui.button("Nouvelle palette").clicked() {
                    self.wheel = wheel::Wheel::default();
                    self.keys = self.wheel.colors();
                    self.n = 5;
                    self.source = Source::Wheel;
                    self.name_auto = true;
                    self.name_sig = 0;
                    self.tab = Tab::Wheel;
                    self.lib_sel = None;
                    ui.close();
                }
                ui.separator();
                if ui.button("Ouvrir une image…    Ctrl+O").clicked() {
                    ui.close();
                    self.open_image_dialog();
                }
                if ui.button("Importer une palette .xml…").clicked() {
                    ui.close();
                    if let Some(p) = rfd::FileDialog::new().add_filter("Palette Resolume", &["xml"]).pick_file() {
                        self.import_xml(&p);
                    }
                }
                if ui.button("Coller des codes hex…").clicked() {
                    ui.close();
                    self.paste = Some(String::new());
                }
                ui.separator();
                if ui.button("Enregistrer dans Resolume    Ctrl+S").clicked() {
                    ui.close();
                    self.save(false);
                }
                if ui.button("Exporter en .xml…").clicked() {
                    ui.close();
                    self.export_dialog();
                }
                if ui.button("Exporter en PNG…").clicked() {
                    ui.close();
                    self.png = Some(self.png_last);
                }
                ui.separator();
                if ui.button("Ouvrir le dossier des palettes").clicked() {
                    ui.close();
                    let _ = std::process::Command::new("explorer").arg(&self.dir).spawn();
                }
                if ui.button("Changer de dossier…").clicked() {
                    ui.close();
                    self.choose_dir();
                }
            });
            ui.menu_button("Outils", |ui| {
                if ui.button("Pipette écran    Ctrl+E").clicked() {
                    ui.close();
                    self.start_pick(ctx);
                }
                if ui.button("Capture d'écran → image").clicked() {
                    ui.close();
                    self.start_capture(ctx);
                }
                ui.checkbox(&mut self.hide, "Réduire la fenêtre pendant la pipette");
            });
        });
    }

    // ------------------------------------------------------------ bibliothèque

    fn library(&mut self, ui: &mut Ui) {
        let mut refresh = false;
        theme::header(ui, "Palettes Resolume", |ui| {
            if ui.small_button("⟳").on_hover_text("Relire le dossier").clicked() {
                refresh = true;
            }
        });
        if refresh {
            self.refresh_lib();
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Rechercher…").desired_width(f32::INFINITY));
        });
        ui.add_space(2.0);
        let mut load: Option<usize> = None;
        let mut reveal: Option<PathBuf> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let f = self.filter.to_lowercase();
            for (i, p) in self.lib.iter().enumerate() {
                if !f.is_empty() && !p.name.to_lowercase().contains(&f) {
                    continue;
                }
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                let selected = self.lib_sel.as_ref() == Some(&p.path);
                let painter = ui.painter();
                let bg = if selected {
                    theme::ACCENT_DIM
                } else if resp.hovered() {
                    theme::HOVER
                } else {
                    theme::PANEL
                };
                painter.rect_filled(rect, 0.0, bg);
                if selected {
                    painter.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, theme::ACCENT);
                }
                painter.text(
                    rect.left_top() + vec2(10.0, 4.0),
                    Align2::LEFT_TOP,
                    &p.name,
                    FontId::proportional(12.0),
                    if selected { Color32::WHITE } else { theme::TEXT },
                );
                painter.text(
                    rect.right_top() + vec2(-8.0, 5.0),
                    Align2::RIGHT_TOP,
                    p.colors.len().to_string(),
                    FontId::proportional(10.0),
                    theme::TEXT_DIM,
                );
                let strip = Rect::from_min_max(rect.left_top() + vec2(10.0, 21.0), rect.right_bottom() - vec2(8.0, 6.0));
                paint_strip(painter, strip, &p.colors, false);
                if resp.clicked() {
                    load = Some(i);
                }
                resp.context_menu(|ui| {
                    if ui.button("Charger").clicked() {
                        load = Some(i);
                        ui.close();
                    }
                    if ui.button("Afficher dans l'Explorateur").clicked() {
                        reveal = Some(p.path.clone());
                        ui.close();
                    }
                });
            }
            if self.lib.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new("Aucune palette dans ce dossier.").color(theme::TEXT_DIM));
            }
        });
        if let Some(i) = load {
            let f = PaletteFile { name: self.lib[i].name.clone(), path: self.lib[i].path.clone(), colors: self.lib[i].colors.clone() };
            self.load_file(&f);
        }
        if let Some(p) = reveal {
            let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
        }
    }

    // ------------------------------------------------------------ zone centrale

    fn center(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        // Barre d'onglets.
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        ui.painter().rect_filled(bar, 0.0, theme::HEADER);
        let mut x = bar.left() + 4.0;
        for (t, label) in [(Tab::Wheel, "Roue chromatique"), (Tab::Image, "Image")] {
            let w = 150.0;
            let r = Rect::from_min_size(pos2(x, bar.top() + 4.0), vec2(w, bar.height() - 4.0));
            let resp = ui.interact(r, ui.id().with(label), Sense::click());
            let on = self.tab == t;
            let p = ui.painter();
            p.rect_filled(r, egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, if on { theme::BG } else if resp.hovered() { theme::HOVER } else { theme::WIDGET });
            if on {
                p.rect_filled(Rect::from_min_size(r.min, vec2(w, 2.0)), 0.0, theme::ACCENT);
            }
            p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.5), if on { Color32::WHITE } else { theme::TEXT });
            if resp.clicked() {
                self.tab = t;
            }
            x += w + 3.0;
        }
        // Pipette toujours accessible.
        let pr = Rect::from_min_max(pos2(bar.right() - 170.0, bar.top() + 3.0), pos2(bar.right() - 6.0, bar.bottom() - 3.0));
        let busy = self.pick.is_some();
        let pipette = ui.put(
            pr,
            egui::Button::new(RichText::new(if busy { "Pipette en cours…" } else { "Pipette écran" }).color(Color32::BLACK).strong())
                .fill(theme::ACCENT),
        );
        if pipette
            .on_hover_text("Appuyez au début, relâchez à la fin : les couleurs sont prises le long du trait, sur n'importe quel écran ou logiciel.\nUn simple clic prend une couleur. L : changer de mode. Échap ou clic droit pour annuler.  (Ctrl+E)")
            .clicked()
        {
            self.start_pick(ctx);
        }
        // Mode de tracé : ligne droite ou lasso (sert aussi sur l'image).
        let mr = Rect::from_min_max(pos2(pr.left() - 150.0, pr.top()), pos2(pr.left() - 8.0, pr.bottom()));
        let mut mode_ui = ui.new_child(egui::UiBuilder::new().max_rect(mr).layout(egui::Layout::left_to_right(egui::Align::Center)));
        mode_ui.spacing_mut().item_spacing.x = 2.0;
        if theme::toggle(&mut mode_ui, !self.lasso, "Ligne droite").on_hover_text("Le dégradé suit une ligne droite du début à la fin").clicked() {
            self.lasso = false;
        }
        if theme::toggle(&mut mode_ui, self.lasso, "Lasso").on_hover_text("Le dégradé suit exactement le chemin de la souris").clicked() {
            self.lasso = true;
        }

        let inner = ui.available_rect_before_wrap().shrink(12.0);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        match self.tab {
            Tab::Wheel => self.wheel_tab(&mut child),
            Tab::Image => self.image_tab(&mut child, ctx),
        }
    }

    fn wheel_tab(&mut self, ui: &mut Ui) {
        let avail = ui.available_size();
        let size = (avail.y - 10.0).min(avail.x * 0.5).clamp(200.0, 520.0);
        let mut changed = false;
        ui.horizontal_top(|ui| {
            changed |= self.wheel.wheel_ui(ui, size);
            ui.add_space(20.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(format!("Harmonie : {}", self.wheel.rule.label())).strong().color(Color32::WHITE));
                ui.add_space(4.0);
                changed |= self.wheel.rules_ui(ui);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Couleurs de la roue");
                    let mut k = self.wheel.pts.len();
                    if ui.add(egui::Slider::new(&mut k, 2..=12)).changed() {
                        self.wheel.set_count(k);
                        changed = true;
                    }
                });
                ui.add_space(8.0);

                // Cases de la roue, comme les grandes bandes d'Adobe.
                let k = self.wheel.pts.len();
                let w = ((ui.available_width() - 4.0 * k as f32) / k as f32).clamp(30.0, 90.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for i in 0..k {
                        let (r, resp) = ui.allocate_exact_size(vec2(w, 110.0), Sense::click());
                        let c = self.wheel.color(i);
                        let p = ui.painter();
                        p.rect_filled(r, 3.0, c32(c));
                        let txt = if color::luma(c) > 0.6 { Color32::BLACK } else { Color32::WHITE };
                        p.text(r.center_bottom() - vec2(0.0, 6.0), Align2::CENTER_BOTTOM, hex(c), FontId::proportional(10.5), txt);
                        if i == 0 {
                            p.text(r.center_top() + vec2(0.0, 6.0), Align2::CENTER_TOP, "base", FontId::proportional(10.0), txt);
                        }
                        if i == self.wheel.sel {
                            p.rect_stroke(r, 3.0, Stroke::new(2.0_f32, theme::ACCENT), egui::StrokeKind::Outside);
                        }
                        if resp.clicked() {
                            self.wheel.sel = i;
                        }
                    }
                });
                ui.add_space(8.0);

                // Réglages de la couleur choisie.
                let i = self.wheel.sel;
                let mut c = self.wheel.color(i);
                let pt = self.wheel.pts[i];
                let mut hsv = color::to_hsv(c);
                egui::Grid::new("sel").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Couleur");
                    ui.horizontal(|ui| {
                        if egui::color_picker::color_edit_button_srgb(ui, &mut c).changed() {
                            self.wheel.set_color(i, c);
                            changed = true;
                        }
                        let mut h = hex(c);
                        if ui.add(egui::TextEdit::singleline(&mut h).desired_width(80.0)).changed() {
                            if let Some(c) = color::parse_hex(&h) {
                                self.wheel.set_color(i, c);
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Teinte");
                    if ui.add(egui::Slider::new(&mut hsv[0], 0.0..=359.9).suffix("°")).changed() {
                        self.wheel.set_color(i, color::from_hsv(hsv[0], pt.s.max(0.001), pt.v));
                        changed = true;
                    }
                    ui.end_row();
                    ui.label("Saturation");
                    let mut s = pt.s;
                    if ui.add(egui::Slider::new(&mut s, 0.0..=1.0)).changed() {
                        self.wheel.pts[i].s = s;
                        self.wheel.apply(false);
                        changed = true;
                    }
                    ui.end_row();
                    ui.label("Luminosité");
                    let mut v = pt.v;
                    if ui.add(egui::Slider::new(&mut v, 0.0..=1.0)).changed() {
                        self.wheel.pts[i].v = v;
                        self.wheel.apply(false);
                        changed = true;
                    }
                    ui.end_row();
                });
                ui.add_space(10.0);
                if self.source != Source::Wheel && ui.button("Utiliser les couleurs de la roue").clicked() {
                    changed = true;
                }
                ui.label(
                    RichText::new(format!(
                        "La palette ({} couleurs) est un dégradé qui passe par les {} couleurs de la roue.",
                        self.n, k
                    ))
                    .color(theme::TEXT_DIM)
                    .small(),
                );
            });
        });
        if changed {
            let n_was_wheel = self.source == Source::Wheel;
            self.set_keys(self.wheel.colors(), Source::Wheel);
            if !n_was_wheel && self.n < self.keys.len() {
                self.n = self.keys.len();
            }
            self.sel = None;
        }
    }

    /// Choix de ce que prend la capture : tous les écrans, un écran, ou une fenêtre d'application.
    fn capture_target_combo(&mut self, ui: &mut Ui) {
        let text: String = self.cap_target.label().chars().take(34).collect();
        let r = egui::ComboBox::from_id_salt("cap_target").selected_text(text).width(230.0).height(420.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut self.cap_target, screen::Target::All, screen::Target::All.label());
            let (mons, wins): (Vec<_>, Vec<_>) =
                self.cap_list.iter().cloned().partition(|t| matches!(t, screen::Target::Monitor { .. }));
            for t in mons {
                let l = t.label().to_string();
                ui.selectable_value(&mut self.cap_target, t, l);
            }
            ui.separator();
            ui.label(RichText::new("Fenêtres (capturées même cachées)").color(theme::TEXT_DIM).small());
            if wins.is_empty() {
                ui.label(RichText::new("Aucune fenêtre trouvée").color(theme::TEXT_DIM));
            }
            for t in wins {
                let l = t.label().to_string();
                ui.selectable_value(&mut self.cap_target, t, l);
            }
        });
        // Liste refaite à chaque ouverture : les fenêtres vont et viennent.
        if r.response.clicked() || self.cap_list.is_empty() {
            self.cap_list = screen::monitors();
            self.cap_list.extend(screen::windows());
            // Titre à jour pour la source choisie ; si elle a disparu, retour à tous les écrans.
            self.cap_target = self
                .cap_list
                .iter()
                .find(|t| same_target(t, &self.cap_target))
                .cloned()
                .unwrap_or_default();
        }
        r.response.on_hover_text("Source de la capture : tous les écrans, un seul écran, ou une application précise");
    }

    fn image_tab(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            if ui.button("Ouvrir une image…").clicked() {
                self.open_image_dialog();
            }
            let busy = self.pick.is_some();
            if ui
                .add_enabled(!busy, egui::Button::new("Capture d'écran"))
                .on_hover_text("Capture la source choisie à droite et l'utilise comme image")
                .clicked()
            {
                self.start_capture(ctx);
            }
            self.capture_target_combo(ui);
            ui.separator();
            ui.label("Extraction");
            egui::ComboBox::from_id_salt("method").selected_text(self.method.label()).width(110.0).show_ui(ui, |ui| {
                for m in Method::ALL {
                    ui.selectable_value(&mut self.method, m, m.label());
                }
            });
            ui.label("Tri");
            egui::ComboBox::from_id_salt("sort").selected_text(self.sort.label()).width(100.0).show_ui(ui, |ui| {
                for s in Sort::ALL {
                    ui.selectable_value(&mut self.sort, s, s.label());
                }
            });
            let auto = self.source == Source::ImageAuto;
            if theme::toggle(ui, auto, "Extraction auto")
                .on_hover_text("Extrait automatiquement les couleurs de l'image (refait quand le nombre de couleurs change)")
                .clicked()
                && self.image.is_some()
            {
                self.source = Source::ImageAuto;
                self.extracted_for = None;
                if let Some(im) = &mut self.image {
                    im.path.clear();
                }
            }
            ui.checkbox(&mut self.show_markers, "Repères");
            if self.job.is_some() {
                ui.spinner();
            }
            if let Some(im) = &mut self.image {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(im.zoom > 1.0, egui::Button::new("Ajuster"))
                        .on_hover_text("Revenir à l'image entière (double-clic du milieu, ou touche 0)")
                        .clicked()
                    {
                        im.zoom = 1.0;
                    }
                    ui.label(RichText::new(format!("{:.0} %", im.scale * 100.0)).color(theme::TEXT_DIM).monospace())
                        .on_hover_text("Taille d'affichage : 100 % = un pixel de l'image par pixel d'écran");
                });
            }
        });
        ui.label(
            RichText::new("Glissez sur l'image pour prendre un dégradé (ligne droite ou lasso, choix en haut à droite). Molette : zoom · clic droit ou du milieu glissé : déplacer. Vous pouvez aussi déposer une image ou un .xml sur la fenêtre.")
                .color(theme::TEXT_DIM)
                .small(),
        );
        ui.add_space(4.0);

        let area = ui.available_rect_before_wrap();
        let Some(im) = &mut self.image else {
            let resp = ui.allocate_rect(area, Sense::click());
            let p = ui.painter();
            p.rect_stroke(area.shrink(2.0), 4.0, Stroke::new(1.0_f32, theme::HOVER), egui::StrokeKind::Inside);
            p.text(area.center(), Align2::CENTER_CENTER, "Déposez une image ici, ou cliquez pour en ouvrir une", FontId::proportional(15.0), theme::TEXT_DIM);
            if resp.clicked() {
                self.open_image_dialog();
            }
            return;
        };
        let (w, h) = (im.img.w as f32, im.img.h as f32);
        let fit = (area.width() / w).min(area.height() / h);
        let max_zoom = (MAX_PIXEL_ZOOM / fit).max(1.0);
        let resp = ui.allocate_rect(area, Sense::click_and_drag());

        // Zoom (molette ou pincement) autour du curseur, déplacement au clic droit / du milieu.
        let (scroll, pinch, key0) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.key_pressed(egui::Key::Num0)));
        if let Some(hp) = resp.hover_pos() {
            let factor = (scroll * 0.0025).exp() * pinch;
            if (factor - 1.0).abs() > 1e-4 {
                let k_old = fit * im.zoom;
                // Point de l'image sous le curseur avant le zoom…
                let a = [im.center[0] + (hp.x - area.center().x) / k_old, im.center[1] + (hp.y - area.center().y) / k_old];
                im.zoom = (im.zoom * factor).clamp(1.0, max_zoom);
                let k_new = fit * im.zoom;
                // …qui doit y rester après.
                im.center = [a[0] - (hp.x - area.center().x) / k_new, a[1] - (hp.y - area.center().y) / k_new];
            }
        }
        if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) {
            let d = resp.drag_delta() / (fit * im.zoom);
            im.center = [im.center[0] - d.x, im.center[1] - d.y];
        }
        if resp.double_clicked_by(egui::PointerButton::Middle) || (key0 && resp.hovered() && !ui.ctx().wants_keyboard_input()) {
            im.zoom = 1.0;
        }
        im.zoom = im.zoom.clamp(1.0, max_zoom);
        let k = fit * im.zoom;
        // Centre limité : l'image reste centrée si elle est plus petite que la vue, sinon ses bords ne quittent pas la vue.
        let keep = |c: f32, size: f32, view: f32| {
            let half = view / (2.0 * k);
            if size <= 2.0 * half { size / 2.0 } else { c.clamp(half, size - half) }
        };
        im.center = [keep(im.center[0], w, area.width()), keep(im.center[1], h, area.height())];
        im.scale = k;
        let rect = Rect::from_min_size(area.center() - vec2(im.center[0] * k, im.center[1] * k), vec2(w * k, h * k));
        let on_image = |q: egui::Pos2| rect.contains(q);
        let p = ui.painter_at(area);
        p.image(im.tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        p.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, theme::HOVER), egui::StrokeKind::Outside);
        let to_img = |q: egui::Pos2| -> [f32; 2] {
            [((q.x - rect.left()) / k).clamp(0.0, w), ((q.y - rect.top()) / k).clamp(0.0, h)]
        };
        let to_scr = |a: [f32; 2]| pos2(rect.left() + a[0] * k, rect.top() + a[1] * k);

        let mut new_keys = None;
        if resp.drag_started_by(egui::PointerButton::Primary) {
            // Départ au point d'appui, pas là où le glissé a été reconnu.
            let origin = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
            if let Some(o) = origin.filter(|o| on_image(*o)) {
                im.path = vec![to_img(o)];
                im.dragging = true;
            }
        }
        if let (true, Some(m)) = (im.dragging, resp.interact_pointer_pos()) {
            if resp.dragged_by(egui::PointerButton::Primary) || resp.drag_stopped_by(egui::PointerButton::Primary) {
                let b = to_img(m);
                let a = im.path[0];
                if self.lasso {
                    let last = *im.path.last().unwrap();
                    if (last[0] - b[0]).hypot(last[1] - b[1]) * k >= 1.0 {
                        im.path.push(b);
                    }
                } else {
                    im.path = vec![a, b];
                }
                if extract::path_len(&im.path) * k > 3.0 {
                    new_keys = Some(im.img.sample_path(&im.path, LINE_SAMPLES));
                }
            }
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) {
            im.dragging = false;
        }
        // Clic simple : ajoute la couleur du pixel.
        let mut click_color = None;
        if resp.clicked() {
            if let Some(m) = resp.interact_pointer_pos().filter(|m| on_image(*m)) {
                let a = to_img(m);
                click_color = Some(im.img.sample(a[0], a[1]));
            }
        }

        if self.source == Source::ImageAuto && self.show_markers && im.markers.len() <= 64 {
            for (q, c) in &im.markers {
                let s = to_scr(*q);
                p.circle_filled(s, 8.0, Color32::from_black_alpha(150));
                p.circle_filled(s, 6.0, c32(*c));
                p.circle_stroke(s, 6.0, Stroke::new(1.5_f32, Color32::WHITE));
            }
        }
        if (self.source == Source::Line || im.dragging) && im.path.len() >= 2 {
            let pts: Vec<egui::Pos2> = im.path.iter().map(|q| to_scr(*q)).collect();
            paint_path(&p, &pts);
        }
        // Loupe de la couleur survolée.
        if let Some(hp) = resp.hover_pos().filter(|q| on_image(*q)) {
            let a = to_img(hp);
            let c = im.img.sample(a[0], a[1]);
            let r = Rect::from_min_size(hp + vec2(16.0, 16.0), vec2(80.0, 20.0));
            p.rect_filled(r, 2.0, Color32::from_black_alpha(200));
            p.rect_filled(Rect::from_min_size(r.min + vec2(3.0, 3.0), vec2(14.0, 14.0)), 1.0, c32(c));
            p.text(r.min + vec2(22.0, 10.0), Align2::LEFT_CENTER, hex(c), FontId::proportional(10.5), Color32::WHITE);
        }
        if let Some(k) = new_keys {
            self.set_keys(k, Source::Line);
        }
        if let Some(c) = click_color {
            self.materialize();
            if self.keys.len() < MAX_COLORS {
                self.keys.push(c);
                self.n = self.keys.len();
                self.sel = Some(self.n - 1);
                self.status = format!("Couleur ajoutée : {}", hex(c));
            }
        }
    }

    // ------------------------------------------------------------ palette

    fn palette_panel(&mut self, ui: &mut Ui) {
        let pal = self.palette();
        let sel_valid = self.sel.filter(|&i| i < pal.len());
        theme::header(ui, "Palette", |ui| {
            ui.label(RichText::new(self.source.label()).color(theme::TEXT_DIM).small());
        });

        egui::SidePanel::right("edit")
            .resizable(false)
            .exact_width(250.0)
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(10))
            .show_inside(ui, |ui| self.color_editor(ui, &pal, sel_valid));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(10))
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Nom");
                    if ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(200.0)).changed() {
                        self.name_auto = false;
                    }
                    if theme::toggle(ui, self.name_auto, "Autre nom")
                        .on_hover_text("Tire un nouveau nom inspiré des couleurs.\nAllumé : le nom suit la palette tant que vous n'en tapez pas un vous-même.")
                        .clicked()
                    {
                        self.name_auto = true;
                        self.name_salt = self.name_salt.wrapping_add(1);
                        self.name_sig = 0;
                    }
                    let before = self.name_lang;
                    egui::ComboBox::from_id_salt("lang")
                        .selected_text(self.name_lang.label())
                        .width(80.0)
                        .show_ui(ui, |ui| {
                            for l in naming::Lang::ALL {
                                ui.selectable_value(&mut self.name_lang, l, l.label());
                            }
                        })
                        .response
                        .on_hover_text("Langue des noms automatiques");
                    if self.name_lang != before {
                        self.name_auto = true;
                    }
                    ui.add_space(10.0);
                    ui.label("Couleurs");
                    let mut n = self.n;
                    ui.add(egui::DragValue::new(&mut n).range(1..=MAX_COLORS).speed(0.3));
                    ui.add(egui::Slider::new(&mut n, 1..=MAX_COLORS).logarithmic(true).show_value(false));
                    for q in [4, 8, 16, 32, 64, 128, 256] {
                        if theme::toggle(ui, self.n == q, &q.to_string()).clicked() {
                            n = q;
                        }
                    }
                    if n != self.n {
                        self.n = n;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Interpolation");
                    egui::ComboBox::from_id_salt("space").selected_text(self.space.label()).width(140.0).show_ui(ui, |ui| {
                        for s in Space::ALL {
                            ui.selectable_value(&mut self.space, s, s.label());
                        }
                    });
                    if theme::toggle(ui, !self.steps, "Dégradé").clicked() {
                        self.steps = false;
                    }
                    if theme::toggle(ui, self.steps, "Paliers").clicked() {
                        self.steps = true;
                    }
                    ui.separator();
                    ui.label("Trier");
                    if ui.button("Teinte").clicked() {
                        self.materialize();
                        extract::sort_hue(&mut self.keys, |c| *c);
                    }
                    if ui.button("Luminosité").clicked() {
                        self.materialize();
                        self.keys.sort_by(|a, b| color::luma(*a).total_cmp(&color::luma(*b)));
                    }
                    if ui.button("Inverser").clicked() {
                        let src = self.source;
                        self.keys.reverse();
                        if src == Source::ImageAuto {
                            self.source = Source::Manual;
                        }
                    }
                    ui.separator();
                    if ui.button("Copier hex").on_hover_text("Copie les codes #RRGGBB, un par ligne").clicked() {
                        let s: Vec<String> = pal.iter().map(|c| hex(*c)).collect();
                        ui.ctx().copy_text(s.join("\n"));
                        self.status = format!("{} codes hex copiés.", pal.len());
                    }
                    if ui.button("Coller hex…").clicked() {
                        self.paste = Some(String::new());
                    }
                });
                ui.add_space(4.0);

                // Dégradé d'aperçu.
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                paint_strip(ui.painter(), bar, &pal, !self.steps);
                ui.painter().rect_stroke(bar, 0.0, Stroke::new(1.0_f32, theme::BG), egui::StrokeKind::Outside);
                ui.add_space(6.0);

                // Bas : boutons d'enregistrement.
                let save_h = 34.0;
                let grid = Rect::from_min_max(
                    ui.cursor().min,
                    pos2(ui.max_rect().right(), ui.max_rect().bottom() - save_h),
                );
                self.swatch_grid(ui, grid, &pal);
                let row = Rect::from_min_max(pos2(grid.left(), grid.bottom() + 6.0), ui.max_rect().right_bottom());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
                let ui = &mut child;
                if theme::accent_button(ui, "  Enregistrer dans Resolume  ").on_hover_text(self.target_path().display().to_string()).clicked() {
                    self.save(false);
                }
                if ui.button("Exporter .xml…").clicked() {
                    self.export_dialog();
                }
                if ui.button("Exporter PNG…").clicked() {
                    self.png = Some(self.png_last);
                }
                ui.label(RichText::new(format!("Fichier : {}", self.target_path().display())).color(theme::TEXT_DIM).small());
            });
    }

    fn swatch_grid(&mut self, ui: &mut Ui, area: Rect, pal: &[Rgb]) {
        let resp = ui.allocate_rect(area, Sense::click());
        let (cols, cell) = grid_cell(pal.len(), area.width(), area.height());
        let p = ui.painter_at(area);
        let gap = if cell >= 10.0 { 1.0 } else { 0.0 };
        let cell_rect = |i: usize| {
            let (cx, cy) = ((i % cols) as f32, (i / cols) as f32);
            Rect::from_min_size(area.min + vec2(cx * cell, cy * cell), vec2(cell, cell))
        };
        for (i, c) in pal.iter().enumerate() {
            p.rect_filled(cell_rect(i).shrink(gap), if cell >= 16.0 { 2.0 } else { 0.0 }, c32(*c));
        }
        let hit = |q: egui::Pos2| -> Option<usize> {
            if !area.contains(q) {
                return None;
            }
            let cx = ((q.x - area.left()) / cell) as usize;
            let cy = ((q.y - area.top()) / cell) as usize;
            let i = cy * cols + cx;
            (cx < cols && i < pal.len()).then_some(i)
        };
        if let Some(i) = self.sel.filter(|&i| i < pal.len()) {
            let r = cell_rect(i);
            p.rect_stroke(r.expand(1.0), 2.0, Stroke::new(3.0_f32, Color32::BLACK), egui::StrokeKind::Inside);
            p.rect_stroke(r.expand(1.0), 2.0, Stroke::new(1.5_f32, Color32::WHITE), egui::StrokeKind::Inside);
        }
        if let Some(i) = resp.hover_pos().and_then(hit) {
            let r = cell_rect(i);
            p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
            resp.clone().on_hover_text(format!("{}  ·  n° {}", hex(pal[i]), i + 1));
        }
        if resp.clicked() {
            self.sel = resp.interact_pointer_pos().and_then(hit);
            if let Some(i) = self.sel {
                self.hex_edit = hex(pal[i]);
            }
        }
    }

    fn color_editor(&mut self, ui: &mut Ui, pal: &[Rgb], sel: Option<usize>) {
        ui.label(RichText::new("COULEUR").small().color(theme::TEXT_DIM));
        let Some(i) = sel else {
            ui.add_space(6.0);
            ui.label(RichText::new("Cliquez sur une couleur de la palette pour la modifier.").color(theme::TEXT_DIM));
            ui.add_space(10.0);
            if ui.button("+ Ajouter une couleur").clicked() && self.n < MAX_COLORS {
                self.materialize();
                let last = *self.keys.last().unwrap_or(&[255, 255, 255]);
                self.keys.push(last);
                self.n = self.keys.len();
                self.sel = Some(self.n - 1);
                self.hex_edit = hex(last);
            }
            return;
        };
        let mut c32v = c32(pal[i]);
        ui.spacing_mut().slider_width = 200.0;
        let before = c32v;
        egui::color_picker::color_picker_color32(ui, &mut c32v, egui::color_picker::Alpha::Opaque);
        let mut newc = None;
        if c32v != before {
            newc = Some([c32v.r(), c32v.g(), c32v.b()]);
        }
        ui.horizontal(|ui| {
            ui.label(format!("n° {}", i + 1));
            if ui.add(egui::TextEdit::singleline(&mut self.hex_edit).desired_width(80.0)).changed() {
                if let Some(c) = color::parse_hex(&self.hex_edit) {
                    newc = Some(c);
                }
            }
        });
        if let Some(c) = newc {
            self.materialize();
            self.keys[i] = c;
            if !ui.ctx().wants_keyboard_input() {
                self.hex_edit = hex(c);
            }
        }
        ui.horizontal(|ui| {
            if ui.button("<").on_hover_text("Déplacer à gauche").clicked() && i > 0 {
                self.materialize();
                self.keys.swap(i, i - 1);
                self.sel = Some(i - 1);
            }
            if ui.button(">").on_hover_text("Déplacer à droite").clicked() && i + 1 < self.n {
                self.materialize();
                self.keys.swap(i, i + 1);
                self.sel = Some(i + 1);
            }
            if ui.button("Dupliquer").clicked() && self.n < MAX_COLORS {
                self.materialize();
                self.keys.insert(i + 1, self.keys[i]);
                self.n = self.keys.len();
                self.sel = Some(i + 1);
            }
            if ui.button("Supprimer").clicked() {
                self.delete_sel();
            }
        });
    }

    fn png_dialog(&mut self, ctx: &egui::Context) {
        use pngexport::Kind;
        let Some(mut o) = self.png else { return };
        let pal = self.palette();
        let mut keep = true;
        egui::Window::new("Exporter en PNG")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Grid::new("png").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Format");
                    egui::ComboBox::from_id_salt("pngkind").selected_text(o.kind.label()).width(220.0).show_ui(ui, |ui| {
                        for k in Kind::ALL {
                            ui.selectable_value(&mut o.kind, k, k.label());
                        }
                    });
                    ui.end_row();
                    match o.kind {
                        Kind::Swatches => {
                            ui.label("Taille d'une case");
                            ui.add(egui::DragValue::new(&mut o.cell).range(1..=512).suffix(" px"));
                            ui.end_row();
                            ui.label("Colonnes");
                            ui.add(egui::DragValue::new(&mut o.cols).range(1..=256));
                            ui.end_row();
                        }
                        Kind::Strip => {
                            ui.label("Hauteur");
                            ui.add(egui::DragValue::new(&mut o.height).range(1..=4096).suffix(" px"));
                            ui.end_row();
                        }
                        Kind::Gradient => {
                            ui.label("Largeur");
                            ui.add(egui::DragValue::new(&mut o.width).range(2..=16384).suffix(" px"));
                            ui.end_row();
                            ui.label("Hauteur");
                            ui.add(egui::DragValue::new(&mut o.height).range(1..=4096).suffix(" px"));
                            ui.end_row();
                        }
                    }
                });
                let (w, h) = o.size(pal.len());
                ui.label(RichText::new(format!("Image : {w} × {h} px, {} couleurs", pal.len())).color(theme::TEXT_DIM));
                // Aperçu à l'échelle.
                let k = (380.0 / w as f32).min(160.0 / h as f32);
                let (r, _) = ui.allocate_exact_size(vec2((w as f32 * k).max(2.0), (h as f32 * k).max(2.0)), Sense::hover());
                match o.kind {
                    Kind::Swatches => {
                        let cols = o.cols.clamp(1, pal.len().max(1) as u32) as usize;
                        let c = o.cell as f32 * k;
                        for (i, col) in pal.iter().enumerate() {
                            let q = r.min + vec2((i % cols) as f32 * c, (i / cols) as f32 * c);
                            ui.painter().rect_filled(Rect::from_min_size(q, vec2(c + 0.5, c + 0.5)), 0.0, c32(*col));
                        }
                    }
                    Kind::Strip => paint_strip(ui.painter(), r, &pal, false),
                    Kind::Gradient => paint_strip(ui.painter(), r, &pal, true),
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if theme::accent_button(ui, "Enregistrer le PNG…").clicked() {
                        let name = resolume::file_name(&self.name).trim_end_matches(".xml").to_string() + ".png";
                        if let Some(p) = rfd::FileDialog::new().set_file_name(name).add_filter("Image PNG", &["png"]).save_file() {
                            match pngexport::render(&pal, &o, self.space).save(&p) {
                                Ok(()) => {
                                    self.status = format!("PNG exporté : {}", p.display());
                                    keep = false;
                                }
                                Err(e) => self.status = format!("Échec de l'export PNG : {e}"),
                            }
                        }
                    }
                    if ui.button("Annuler").clicked() {
                        keep = false;
                    }
                });
            });
        self.png_last = o;
        self.png = keep.then_some(o);
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        self.png_dialog(ctx);
        if let Some(path) = self.overwrite.clone() {
            let mut close = false;
            egui::Window::new("Remplacer la palette ?")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("« {} » existe déjà.", path.file_name().unwrap_or_default().to_string_lossy()));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if theme::accent_button(ui, "Remplacer").clicked() {
                            self.save(true);
                            close = true;
                        }
                        if ui.button("Annuler").clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.overwrite = None;
            }
        }
        if let Some(mut text) = self.paste.take() {
            let mut keep = true;
            egui::Window::new("Coller des codes hex")
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("Un code par ligne ou séparés par des espaces : #FF0000, 0x00ff00ff, 0000FF…");
                    ui.add(egui::TextEdit::multiline(&mut text).desired_rows(10).desired_width(380.0));
                    let cols = color::parse_hex_list(&text);
                    let (r, _) = ui.allocate_exact_size(vec2(380.0, 18.0), Sense::hover());
                    paint_strip(ui.painter(), r, &cols, false);
                    ui.horizontal(|ui| {
                        if theme::accent_button(ui, &format!("Importer {} couleurs", cols.len().min(MAX_COLORS))).clicked() && !cols.is_empty() {
                            let k = cols.len().min(MAX_COLORS);
                            self.set_keys(cols[..k].to_vec(), Source::Manual);
                            self.n = k;
                            keep = false;
                        }
                        if ui.button("Annuler").clicked() {
                            keep = false;
                        }
                    });
                });
            if keep {
                self.paste = Some(text);
            }
        }
    }
}
