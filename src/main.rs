#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod alphatrace;
mod color;
mod icon;
mod naming;
mod pngexport;
mod extract;
mod resolume;
mod screen;
mod theme;
mod update;
mod wheel;

use color::{hex, hex_a, opaque, rgb, Rgb, Rgba, Space};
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
    i18n::init();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Resolume Palette Generator")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([980.0, 640.0])
            .with_icon(std::sync::Arc::new(egui::IconData { rgba: icon::render(64), width: 64, height: 64 })),
        ..Default::default()
    };
    eframe::run_native("Resolume Palette Generator", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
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
            Source::Manual => tr!("édition manuelle", "manual edit", "edição manual"),
            Source::Wheel => tr!("roue chromatique", "color wheel", "roda de cores"),
            Source::ImageAuto => tr!("extraction automatique", "auto extraction", "extração automática"),
            Source::Line => tr!("ligne (pipette)", "line (eyedropper)", "linha (conta-gotas)"),
            Source::File => tr!("palette Resolume", "Resolume palette", "paleta do Resolume"),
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
    /// Couleurs clés avec leur opacité (l'alpha suit la couleur quand on la déplace ou la trie).
    keys: Vec<Rgba>,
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
    /// Case de la palette en cours de glisser-déposer.
    drag_from: Option<usize>,
    /// Mode « Alpha click » : un clic rend une couleur transparente, un glisser trace un dégradé d'alpha.
    alpha_mode: bool,
    /// Case alpha transparente en cours de glisser depuis son bouton.
    alpha_drag: bool,
    /// Dernier tracé du mode Alpha click (encore réglable).
    trace: Option<alphatrace::Trace>,
    alpha_sens: alphatrace::Sens,
    /// Intensité du dégradé : 1 = le point le plus transparent est à alpha 0.
    alpha_int: f32,
    alpha_courbe: alphatrace::Courbe,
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

    /// Mises à jour : préférences, vérification en cours (vrai = demandée à la main),
    /// nouvelle version trouvée (bandeau affiché tant qu'elle est là).
    upd_prefs: update::Prefs,
    upd_job: Option<(Receiver<update::Outcome>, bool)>,
    upd_found: Option<update::Release>,
    upd_notes: bool,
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
        let keys = wheel.colors().into_iter().map(opaque).collect();
        let mut app = App {
            n: 5,
            space: Space::Oklab,
            steps: false,
            keys,
            source: Source::Wheel,
            name: tr!("Ma palette", "My palette", "Minha paleta").into(),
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
            drag_from: None,
            alpha_mode: false,
            alpha_drag: false,
            trace: None,
            alpha_sens: alphatrace::Sens::Debut,
            alpha_int: 1.0,
            alpha_courbe: alphatrace::Courbe::Lineaire,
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
            name_lang: if i18n::lang() == i18n::Ui::Fr { naming::Lang::Mix } else { naming::Lang::En },
            png: None,
            png_last: pngexport::Opts::default(),
            upd_prefs: update::Prefs::load(),
            upd_job: None,
            upd_found: None,
            upd_notes: false,
        };
        if app.upd_prefs.auto {
            app.check_updates(&cc.egui_ctx, false);
        }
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
        let k: Vec<Rgb> = self.keys.iter().map(|&c| rgb(c)).collect();
        color::resample(&k, self.n, self.space, self.steps)
    }

    /// Opacité de chaque couleur de la palette (interpolée comme les couleurs).
    fn palette_alpha(&self) -> Vec<u8> {
        let a: Vec<u8> = self.keys.iter().map(|c| c[3]).collect();
        color::resample_alpha(&a, self.n, self.steps)
    }

    fn palette_rgba(&self) -> Vec<Rgba> {
        self.palette().into_iter().zip(self.palette_alpha()).map(|(c, a)| [c[0], c[1], c[2], a]).collect()
    }

    /// Fige la palette affichée en couleurs modifiables une à une.
    fn materialize(&mut self) {
        self.keys = self.palette_rgba();
        self.source = Source::Manual;
    }

    /// Nouvelles couleurs clés, opaques.
    fn set_keys(&mut self, keys: Vec<Rgb>, src: Source) {
        self.set_keys_rgba(keys.into_iter().map(opaque).collect(), src);
    }

    fn set_keys_rgba(&mut self, keys: Vec<Rgba>, src: Source) {
        if !keys.is_empty() {
            self.keys = keys;
            self.source = src;
        }
    }

    fn refresh_lib(&mut self) {
        self.lib = resolume::list(&self.dir);
    }

    fn load_file(&mut self, f: &PaletteFile) {
        self.keys = f.rgba();
        self.n = f.colors.len().clamp(1, MAX_COLORS);
        self.name = f.name.clone();
        self.name_auto = false;
        self.source = Source::File;
        self.lib_sel = Some(f.path.clone());
        self.sel = None;
        self.status = tr!("Palette « {} » chargée ({} couleurs).", "Palette \"{}\" loaded ({} colors).", "Paleta \"{}\" carregada ({} cores)."; f.name, f.colors.len());
    }

    fn import_xml(&mut self, path: &Path) {
        match resolume::read(path) {
            Some(f) if !f.colors.is_empty() => self.load_file(&f),
            _ => self.status = tr!("{} n'est pas une palette Resolume.", "{} is not a Resolume palette.", "{} não é uma paleta do Resolume."; path.display()),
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
                self.status = tr!("Image chargée ({}×{}) : extraction automatique.", "Image loaded ({}×{}): auto extraction.", "Imagem carregada ({}×{}): extração automática."; w, h);
            }
            Err(e) => self.status = tr!("Impossible d'ouvrir l'image : {}", "Cannot open the image: {}", "Não foi possível abrir a imagem: {}"; e),
        }
    }

    fn open_image_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter(tr!("Images", "Images", "Imagens"), &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"])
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
                    self.status = tr!("{} couleurs extraites de « {} ».", "{} colors extracted from \"{}\".", "{} cores extraídas de \"{}\"."; k, name);
                    if k < self.n {
                        self.status += &tr!(" L'image n'a que {} couleurs distinctes : le reste est interpolé.", " The image only has {} distinct colors: the rest is interpolated.", " A imagem só tem {} cores distintas: o resto é interpolado."; k);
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
            Pick::Cancel if was_pick => self.status = tr!("Pipette annulée.", "Eyedropper canceled.", "Conta-gotas cancelado.").into(),
            Pick::Cancel => {
                self.status = tr!("Capture impossible ({}) : la fenêtre a peut-être été fermée.", "Capture failed ({}): the window may have been closed.", "Falha na captura ({}): a janela pode ter sido fechada."; self.cap_target.label())
            }
            Pick::Point(c) => {
                if self.tab == Tab::Wheel {
                    self.wheel.set_color(self.wheel.sel, c);
                    self.set_keys(self.wheel.colors(), Source::Wheel);
                } else {
                    self.materialize();
                    if self.keys.len() < MAX_COLORS {
                        self.keys.push(opaque(c));
                        self.n = self.keys.len();
                        self.sel = Some(self.n - 1);
                    }
                }
                self.status = tr!("Couleur prise : {}", "Color picked: {}", "Cor capturada: {}"; hex(c));
            }
            Pick::Line { shot, path } => {
                let keys = shot.sample_path(&path, LINE_SAMPLES);
                let lasso = path.len() > 2;
                self.set_image(shot, tr!("Capture écran", "Screenshot", "Captura de tela").into());
                if let Some(im) = &mut self.image {
                    im.path = path;
                }
                self.set_keys(keys, Source::Line);
                self.status = if lasso {
                    tr!(
                        "Dégradé pris le long du lasso. Glissez sur la capture pour refaire le tracé.",
                        "Gradient taken along the lasso. Drag on the capture to redraw it.",
                        "Degradê capturado ao longo do laço. Arraste na captura para refazer o traço."
                    )
                } else {
                    tr!(
                        "Dégradé pris le long de la ligne. Glissez sur la capture pour refaire le tracé.",
                        "Gradient taken along the line. Drag on the capture to redraw it.",
                        "Degradê capturado ao longo da linha. Arraste na captura para refazer o traço."
                    )
                }
                .into();
            }
            Pick::Capture(shot) => {
                let name = match &self.cap_target {
                    screen::Target::All => tr!("Capture écran", "Screenshot", "Captura de tela").to_string(),
                    t => format!("Capture · {}", t.label()),
                };
                self.set_image(shot, name);
                self.source = Source::ImageAuto;
                self.extracted_for = None;
                self.status = tr!("Capture d'écran prise : extraction automatique.", "Screenshot taken: auto extraction.", "Captura de tela feita: extração automática.").into();
            }
        }
    }

    // ---------------------------------------------------------------- mises à jour

    /// Lance la vérification en arrière-plan (`manual` : demandée par l'utilisateur).
    fn check_updates(&mut self, ctx: &egui::Context, manual: bool) {
        if self.upd_job.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(update::check());
            c.request_repaint();
        });
        self.upd_job = Some((rx, manual));
        if manual {
            self.status = tr!("Recherche de mises à jour…", "Checking for updates…", "Procurando atualizações…").into();
        }
    }

    fn drive_update(&mut self) {
        let Some((rx, manual)) = &self.upd_job else { return };
        let manual = *manual;
        let Ok(res) = rx.try_recv() else { return };
        self.upd_job = None;
        match res {
            Ok(Some(r)) => {
                // Une version ignorée ne revient pas au démarrage, mais oui si on demande.
                if manual || r.version != self.upd_prefs.ignored {
                    self.status = tr!("Version {} disponible.", "Version {} available.", "Versão {} disponível."; r.version);
                    self.upd_notes = false;
                    self.upd_found = Some(r);
                }
            }
            Ok(None) if manual => {
                self.status = tr!(
                    "Vous avez la dernière version ({}).",
                    "You have the latest version ({}).",
                    "Você tem a versão mais recente ({})."; update::current()
                )
            }
            Err(e) if manual => {
                self.status = tr!(
                    "Impossible de vérifier les mises à jour : {}",
                    "Could not check for updates: {}",
                    "Não foi possível verificar as atualizações: {}"; e
                )
            }
            _ => {}
        }
    }

    /// Bandeau « nouvelle version disponible ».
    fn update_banner(&mut self, ui: &mut Ui) {
        let Some(r) = self.upd_found.clone() else { return };
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("⬆").color(theme::ACCENT).strong());
            ui.label(
                RichText::new(tr!(
                    "Nouvelle version {} disponible (vous avez la {}).",
                    "New version {} available (you have {}).",
                    "Nova versão {} disponível (você tem a {})."; r.version, update::current()
                ))
                .strong(),
            );
            if theme::accent_button(ui, tr!("Télécharger", "Download", "Baixar"))
                .on_hover_text(&r.url)
                .clicked()
            {
                update::open_url(&r.url);
            }
            if !r.notes.trim().is_empty()
                && ui.selectable_label(self.upd_notes, tr!("Nouveautés", "What's new", "Novidades")).clicked()
            {
                self.upd_notes = !self.upd_notes;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("✕").on_hover_text(tr!("Plus tard (rappel au prochain lancement)", "Later (reminder at next launch)", "Mais tarde (lembrete no próximo início)")).clicked() {
                    close = true;
                }
                if ui
                    .button(tr!("Ignorer cette version", "Skip this version", "Ignorar esta versão"))
                    .on_hover_text(tr!(
                        "Ne plus prévenir pour cette version (la suivante sera signalée)",
                        "Don't remind me about this version (the next one will be shown)",
                        "Não avisar mais sobre esta versão (a próxima será mostrada)"
                    ))
                    .clicked()
                {
                    self.upd_prefs.ignored = r.version.clone();
                    self.upd_prefs.save();
                    close = true;
                }
            });
        });
        if self.upd_notes {
            egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                ui.label(RichText::new(r.notes.trim()).color(theme::TEXT));
            });
        }
        if close {
            self.upd_found = None;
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
        let name = if self.name.trim().is_empty() { tr!("Sans titre", "Untitled", "Sem título").to_string() } else { self.name.trim().to_string() };
        match resolume::write(&path, &name, &self.palette_rgba()) {
            Ok(()) => {
                self.status = tr!("Enregistrée : {}", "Saved: {}", "Salva: {}"; path.display());
                self.refresh_lib();
                self.lib_sel = Some(path);
            }
            Err(e) => self.status = tr!("Échec de l'enregistrement : {}", "Save failed: {}", "Falha ao salvar: {}"; e),
        }
    }

    fn export_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name(resolume::file_name(&self.name))
            .add_filter(tr!("Palette Resolume", "Resolume palette", "Paleta do Resolume"), &["xml"])
            .save_file()
        {
            match resolume::write(&p, self.name.trim(), &self.palette_rgba()) {
                Ok(()) => self.status = tr!("Exportée : {}", "Exported: {}", "Exportada: {}"; p.display()),
                Err(e) => self.status = tr!("Échec de l'export : {}", "Export failed: {}", "Falha na exportação: {}"; e),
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

fn c32a(c: Rgb, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

/// Damier gris sous une couleur transparente.
fn paint_checker(p: &egui::Painter, rect: Rect, sq: f32) {
    let sq = sq.max(2.0);
    p.rect_filled(rect, 0.0, Color32::from_gray(150));
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    let (nx, ny) = ((rect.width() / sq).ceil() as usize, (rect.height() / sq).ceil() as usize);
    for y in 0..ny {
        for x in (y % 2..nx).step_by(2) {
            let q = rect.min + vec2(x as f32 * sq, y as f32 * sq);
            p.rect_filled(Rect::from_min_size(q, vec2(sq, sq)), 0.0, Color32::from_gray(95));
        }
    }
}

/// Bande de couleurs : dégradé lissé ou cases franches. `alphas` vide = opaque.
fn paint_strip(p: &egui::Painter, rect: Rect, cols: &[Rgb], alphas: &[u8], smooth: bool) {
    if cols.is_empty() {
        return;
    }
    let al = |i: usize| alphas.get(i).copied().unwrap_or(255);
    if alphas.iter().any(|&a| a < 255) {
        paint_checker(p, rect, (rect.height() / 2.0).clamp(3.0, 8.0));
    }
    let n = cols.len();
    if smooth && n > 1 {
        let mut m = egui::Mesh::default();
        for (i, c) in cols.iter().enumerate() {
            let x = rect.left() + rect.width() * i as f32 / (n - 1) as f32;
            m.colored_vertex(pos2(x, rect.top()), c32a(*c, al(i)));
            m.colored_vertex(pos2(x, rect.bottom()), c32a(*c, al(i)));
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
            // Pas de recouvrement entre cases transparentes (il doublerait l'opacité).
            let pad = if al(i) == 255 { 0.6 } else { 0.0 };
            p.rect_filled(Rect::from_min_max(pos2(x0, rect.top()), pos2(x0 + w + pad, rect.bottom())), 0.0, c32a(*c, al(i)));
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
        self.drive_update();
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
        if self.upd_found.is_some() {
            egui::TopBottomPanel::top("maj")
                .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(10, 6)).stroke(Stroke::new(1.0_f32, theme::ACCENT)))
                .show(ctx, |ui| self.update_banner(ui));
        }
        egui::TopBottomPanel::bottom("status")
            .exact_height(22.0)
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(8, 3)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.status).color(theme::TEXT_DIM).small());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(tr!("{} couleurs · source : {}", "{} colors · source: {}", "{} cores · origem: {}"; self.n, self.source.label()))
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
        // Case alpha lâchée hors de la palette : on l'oublie.
        if self.alpha_drag && !ctx.input(|i| i.pointer.primary_down()) {
            self.alpha_drag = false;
        }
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
                        self.set_keys_rgba(cols[..k].to_vec(), Source::Manual);
                        self.n = k;
                        self.status = tr!("{} couleurs collées.", "{} colors pasted.", "{} cores coladas."; k);
                    }
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => match key {
                    egui::Key::S if modifiers.command => self.save(false),
                    egui::Key::O if modifiers.command => self.open_image_dialog(),
                    egui::Key::E if modifiers.command => self.start_pick(ctx),
                    egui::Key::Delete => self.delete_sel(),
                    egui::Key::Escape if self.alpha_mode => {
                        self.alpha_mode = false;
                        self.trace = None;
                    }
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
            ui.label(RichText::new("RESOLUME PALETTE GENERATOR").color(theme::ACCENT).strong());
            ui.add_space(8.0);
            ui.menu_button(tr!("Fichier", "File", "Arquivo"), |ui| {
                if ui.button(tr!("Nouvelle palette", "New palette", "Nova paleta")).clicked() {
                    self.wheel = wheel::Wheel::default();
                    self.keys = self.wheel.colors().into_iter().map(opaque).collect();
                    self.n = 5;
                    self.source = Source::Wheel;
                    self.name_auto = true;
                    self.name_sig = 0;
                    self.tab = Tab::Wheel;
                    self.lib_sel = None;
                    ui.close();
                }
                ui.separator();
                if ui.button(tr!("Ouvrir une image…    Ctrl+O", "Open an image…    Ctrl+O", "Abrir uma imagem…    Ctrl+O")).clicked() {
                    ui.close();
                    self.open_image_dialog();
                }
                if ui.button(tr!("Importer une palette .xml…", "Import an .xml palette…", "Importar uma paleta .xml…")).clicked() {
                    ui.close();
                    if let Some(p) = rfd::FileDialog::new().add_filter(tr!("Palette Resolume", "Resolume palette", "Paleta do Resolume"), &["xml"]).pick_file() {
                        self.import_xml(&p);
                    }
                }
                if ui.button(tr!("Coller des codes hex…", "Paste hex codes…", "Colar códigos hex…")).clicked() {
                    ui.close();
                    self.paste = Some(String::new());
                }
                ui.separator();
                if ui.button(tr!("Enregistrer dans Resolume    Ctrl+S", "Save to Resolume    Ctrl+S", "Salvar no Resolume    Ctrl+S")).clicked() {
                    ui.close();
                    self.save(false);
                }
                if ui.button(tr!("Exporter en .xml…", "Export as .xml…", "Exportar como .xml…")).clicked() {
                    ui.close();
                    self.export_dialog();
                }
                if ui.button(tr!("Exporter en PNG…", "Export as PNG…", "Exportar como PNG…")).clicked() {
                    ui.close();
                    self.png = Some(self.png_last);
                }
                ui.separator();
                if ui.button(tr!("Ouvrir le dossier des palettes", "Open the palettes folder", "Abrir a pasta das paletas")).clicked() {
                    ui.close();
                    let _ = std::process::Command::new("explorer").arg(&self.dir).spawn();
                }
                if ui.button(tr!("Changer de dossier…", "Change folder…", "Mudar de pasta…")).clicked() {
                    ui.close();
                    self.choose_dir();
                }
            });
            ui.menu_button(tr!("Outils", "Tools", "Ferramentas"), |ui| {
                if ui.button(tr!("Pipette écran    Ctrl+E", "Screen eyedropper    Ctrl+E", "Conta-gotas de tela    Ctrl+E")).clicked() {
                    ui.close();
                    self.start_pick(ctx);
                }
                if ui.button(tr!("Capture d'écran → image", "Screenshot → image", "Captura de tela → imagem")).clicked() {
                    ui.close();
                    self.start_capture(ctx);
                }
                ui.checkbox(
                    &mut self.hide,
                    tr!("Réduire la fenêtre pendant la pipette", "Minimize the window while picking", "Minimizar a janela durante o conta-gotas"),
                );
            });
            ui.menu_button(tr!("Langue", "Language", "Idioma"), |ui| {
                for l in i18n::Ui::ALL {
                    if ui.radio(i18n::lang() == l, l.native()).clicked() {
                        i18n::set(l);
                        ui.close();
                    }
                }
            });
            ui.menu_button(tr!("Aide", "Help", "Ajuda"), |ui| {
                ui.label(RichText::new(tr!("Version {}", "Version {}", "Versão {}"; update::current())).color(theme::TEXT_DIM));
                ui.separator();
                let busy = self.upd_job.is_some();
                if ui
                    .add_enabled(!busy, egui::Button::new(tr!("Vérifier les mises à jour", "Check for updates", "Verificar atualizações")))
                    .clicked()
                {
                    ui.close();
                    self.check_updates(ctx, true);
                }
                if ui
                    .checkbox(&mut self.upd_prefs.auto, tr!("Vérifier au démarrage", "Check at startup", "Verificar ao iniciar"))
                    .on_hover_text(tr!(
                        "Demande à GitHub s'il existe une version plus récente (rien d'autre n'est envoyé)",
                        "Asks GitHub whether a newer version exists (nothing else is sent)",
                        "Pergunta ao GitHub se existe uma versão mais recente (nada mais é enviado)"
                    ))
                    .changed()
                {
                    self.upd_prefs.save();
                }
                if ui.button(tr!("Toutes les versions (GitHub)", "All versions (GitHub)", "Todas as versões (GitHub)")).clicked() {
                    ui.close();
                    update::open_url(&update::releases_page());
                }
            });
        });
    }

    // ------------------------------------------------------------ bibliothèque

    fn library(&mut self, ui: &mut Ui) {
        let mut refresh = false;
        theme::header(ui, tr!("Palettes Resolume", "Resolume palettes", "Paletas do Resolume"), |ui| {
            if ui.small_button("⟳").on_hover_text(tr!("Relire le dossier", "Reload the folder", "Recarregar a pasta")).clicked() {
                refresh = true;
            }
        });
        if refresh {
            self.refresh_lib();
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr!("Rechercher…", "Search…", "Pesquisar…")).desired_width(f32::INFINITY));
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
                paint_strip(painter, strip, &p.colors, &p.alphas, false);
                if resp.clicked() {
                    load = Some(i);
                }
                resp.context_menu(|ui| {
                    if ui.button(tr!("Charger", "Load", "Carregar")).clicked() {
                        load = Some(i);
                        ui.close();
                    }
                    if ui.button(tr!("Afficher dans l'Explorateur", "Show in Explorer", "Mostrar no Explorador")).clicked() {
                        reveal = Some(p.path.clone());
                        ui.close();
                    }
                });
            }
            if self.lib.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new(tr!("Aucune palette dans ce dossier.", "No palettes in this folder.", "Nenhuma paleta nesta pasta.")).color(theme::TEXT_DIM));
            }
        });
        if let Some(i) = load {
            let l = &self.lib[i];
            let f = PaletteFile { name: l.name.clone(), path: l.path.clone(), colors: l.colors.clone(), alphas: l.alphas.clone() };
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
        for (t, label) in [(Tab::Wheel, tr!("Roue chromatique", "Color wheel", "Roda de cores")), (Tab::Image, tr!("Image", "Image", "Imagem"))] {
            let w = 150.0;
            let r = Rect::from_min_size(pos2(x, bar.top() + 4.0), vec2(w, bar.height() - 4.0));
            let resp = ui.interact(r, ui.id().with(t as u8), Sense::click());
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
            egui::Button::new(RichText::new(if busy { tr!("Pipette en cours…", "Picking…", "Capturando…") } else { tr!("Pipette écran", "Screen eyedropper", "Conta-gotas de tela") }).color(Color32::BLACK).strong())
                .fill(theme::ACCENT),
        );
        if pipette
            .on_hover_text(tr!(
                "Appuyez au début, relâchez à la fin : les couleurs sont prises le long du trait, sur n'importe quel écran ou logiciel.\nUn simple clic prend une couleur. L : changer de mode. Échap ou clic droit pour annuler.  (Ctrl+E)",
                "Press at the start, release at the end: colors are taken along the stroke, on any screen or app.\nA single click picks one color. L: switch mode. Esc or right-click to cancel.  (Ctrl+E)",
                "Pressione no início, solte no fim: as cores são capturadas ao longo do traço, em qualquer tela ou aplicativo.\nUm clique simples captura uma cor. L: mudar de modo. Esc ou clique direito para cancelar.  (Ctrl+E)"
            ))
            .clicked()
        {
            self.start_pick(ctx);
        }
        // Mode de tracé : ligne droite ou lasso (sert aussi sur l'image).
        let mr = Rect::from_min_max(pos2(pr.left() - 150.0, pr.top()), pos2(pr.left() - 8.0, pr.bottom()));
        let mut mode_ui = ui.new_child(egui::UiBuilder::new().max_rect(mr).layout(egui::Layout::left_to_right(egui::Align::Center)));
        mode_ui.spacing_mut().item_spacing.x = 2.0;
        if theme::toggle(&mut mode_ui, !self.lasso, tr!("Ligne droite", "Straight line", "Linha reta"))
            .on_hover_text(tr!("Le dégradé suit une ligne droite du début à la fin", "The gradient follows a straight line from start to end", "O degradê segue uma linha reta do início ao fim")).clicked() {
            self.lasso = false;
        }
        if theme::toggle(&mut mode_ui, self.lasso, tr!("Lasso", "Lasso", "Laço"))
            .on_hover_text(tr!("Le dégradé suit exactement le chemin de la souris", "The gradient follows the exact mouse path", "O degradê segue exatamente o caminho do mouse")).clicked() {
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
                ui.label(RichText::new(tr!("Harmonie : {}", "Harmony: {}", "Harmonia: {}"; self.wheel.rule.label())).strong().color(Color32::WHITE));
                ui.add_space(4.0);
                changed |= self.wheel.rules_ui(ui);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(tr!("Couleurs de la roue", "Wheel colors", "Cores da roda"));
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
                            p.text(r.center_top() + vec2(0.0, 6.0), Align2::CENTER_TOP, tr!("base", "base", "base"), FontId::proportional(10.0), txt);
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
                    ui.label(tr!("Couleur", "Color", "Cor"));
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
                    ui.label(tr!("Teinte", "Hue", "Matiz"));
                    if ui.add(egui::Slider::new(&mut hsv[0], 0.0..=359.9).suffix("°")).changed() {
                        self.wheel.set_color(i, color::from_hsv(hsv[0], pt.s.max(0.001), pt.v));
                        changed = true;
                    }
                    ui.end_row();
                    ui.label(tr!("Saturation", "Saturation", "Saturação"));
                    let mut s = pt.s;
                    if ui.add(egui::Slider::new(&mut s, 0.0..=1.0)).changed() {
                        self.wheel.pts[i].s = s;
                        self.wheel.apply(false);
                        changed = true;
                    }
                    ui.end_row();
                    ui.label(tr!("Luminosité", "Brightness", "Brilho"));
                    let mut v = pt.v;
                    if ui.add(egui::Slider::new(&mut v, 0.0..=1.0)).changed() {
                        self.wheel.pts[i].v = v;
                        self.wheel.apply(false);
                        changed = true;
                    }
                    ui.end_row();
                });
                ui.add_space(10.0);
                if self.source != Source::Wheel && ui.button(tr!("Utiliser les couleurs de la roue", "Use the wheel colors", "Usar as cores da roda")).clicked() {
                    changed = true;
                }
                ui.label(
                    RichText::new(tr!(
                        "La palette ({} couleurs) est un dégradé qui passe par les {} couleurs de la roue.",
                        "The palette ({} colors) is a gradient through the {} wheel colors.",
                        "A paleta ({} cores) é um degradê que passa pelas {} cores da roda.";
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
            ui.label(RichText::new(tr!("Fenêtres (capturées même cachées)", "Windows (captured even when hidden)", "Janelas (capturadas mesmo ocultas)")).color(theme::TEXT_DIM).small());
            if wins.is_empty() {
                ui.label(RichText::new(tr!("Aucune fenêtre trouvée", "No window found", "Nenhuma janela encontrada")).color(theme::TEXT_DIM));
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
        r.response.on_hover_text(tr!(
            "Source de la capture : tous les écrans, un seul écran, ou une application précise",
            "Capture source: all screens, a single screen, or a specific app",
            "Origem da captura: todas as telas, uma única tela ou um aplicativo específico"
        ));
    }

    fn image_tab(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            if ui.button(tr!("Ouvrir une image…", "Open an image…", "Abrir uma imagem…")).clicked() {
                self.open_image_dialog();
            }
            let busy = self.pick.is_some();
            if ui
                .add_enabled(!busy, egui::Button::new(tr!("Capture d'écran", "Screenshot", "Captura de tela")))
                .on_hover_text(tr!("Capture la source choisie à droite et l'utilise comme image", "Captures the source chosen on the right and uses it as the image", "Captura a origem escolhida à direita e a usa como imagem"))
                .clicked()
            {
                self.start_capture(ctx);
            }
            self.capture_target_combo(ui);
            ui.separator();
            ui.label(tr!("Extraction", "Extraction", "Extração"));
            egui::ComboBox::from_id_salt("method").selected_text(self.method.label()).width(110.0).show_ui(ui, |ui| {
                for m in Method::ALL {
                    ui.selectable_value(&mut self.method, m, m.label());
                }
            });
            ui.label(tr!("Tri", "Sort", "Ordem"));
            egui::ComboBox::from_id_salt("sort").selected_text(self.sort.label()).width(100.0).show_ui(ui, |ui| {
                for s in Sort::ALL {
                    ui.selectable_value(&mut self.sort, s, s.label());
                }
            });
            let auto = self.source == Source::ImageAuto;
            if theme::toggle(ui, auto, tr!("Extraction auto", "Auto extraction", "Extração automática"))
                .on_hover_text(tr!(
                    "Extrait automatiquement les couleurs de l'image (refait quand le nombre de couleurs change)",
                    "Automatically extracts the image colors (redone when the color count changes)",
                    "Extrai automaticamente as cores da imagem (refeito quando o número de cores muda)"
                ))
                .clicked()
                && self.image.is_some()
            {
                self.source = Source::ImageAuto;
                self.extracted_for = None;
                if let Some(im) = &mut self.image {
                    im.path.clear();
                }
            }
            ui.checkbox(&mut self.show_markers, tr!("Repères", "Markers", "Marcadores"));
            if self.job.is_some() {
                ui.spinner();
            }
            if let Some(im) = &mut self.image {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(im.zoom > 1.0, egui::Button::new(tr!("Ajuster", "Fit", "Ajustar")))
                        .on_hover_text(tr!("Revenir à l'image entière (double-clic du milieu, ou touche 0)", "Back to the whole image (middle double-click, or the 0 key)", "Voltar à imagem inteira (duplo clique do meio, ou tecla 0)"))
                        .clicked()
                    {
                        im.zoom = 1.0;
                    }
                    ui.label(RichText::new(format!("{:.0} %", im.scale * 100.0)).color(theme::TEXT_DIM).monospace())
                        .on_hover_text(tr!("Taille d'affichage : 100 % = un pixel de l'image par pixel d'écran", "Display size: 100 % = one image pixel per screen pixel", "Tamanho de exibição: 100 % = um pixel da imagem por pixel da tela"));
                });
            }
        });
        ui.label(
            RichText::new(tr!(
                "Glissez sur l'image pour prendre un dégradé (ligne droite ou lasso, choix en haut à droite). Molette : zoom · clic droit ou du milieu glissé : déplacer. Vous pouvez aussi déposer une image ou un .xml sur la fenêtre.",
                "Drag on the image to take a gradient (straight line or lasso, choose at the top right). Wheel: zoom · right or middle drag: pan. You can also drop an image or an .xml on the window.",
                "Arraste na imagem para capturar um degradê (linha reta ou laço, escolha no canto superior direito). Roda do mouse: zoom · arrastar com botão direito ou do meio: mover. Você também pode soltar uma imagem ou um .xml na janela."
            ))
                .color(theme::TEXT_DIM)
                .small(),
        );
        ui.add_space(4.0);

        let area = ui.available_rect_before_wrap();
        let Some(im) = &mut self.image else {
            let resp = ui.allocate_rect(area, Sense::click());
            let p = ui.painter();
            p.rect_stroke(area.shrink(2.0), 4.0, Stroke::new(1.0_f32, theme::HOVER), egui::StrokeKind::Inside);
            p.text(area.center(), Align2::CENTER_CENTER, tr!("Déposez une image ici, ou cliquez pour en ouvrir une", "Drop an image here, or click to open one", "Solte uma imagem aqui, ou clique para abrir uma"), FontId::proportional(15.0), theme::TEXT_DIM);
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
                self.keys.push(opaque(c));
                self.n = self.keys.len();
                self.sel = Some(self.n - 1);
                self.status = tr!("Couleur ajoutée : {}", "Color added: {}", "Cor adicionada: {}"; hex(c));
            }
        }
    }

    // ------------------------------------------------------------ palette

    fn palette_panel(&mut self, ui: &mut Ui) {
        // Palette modifiée autrement (autre couleur, tri, nombre…) : le tracé alpha n'est plus réglable.
        if self.trace.as_ref().is_some_and(|t| t.applied != self.keys || self.keys.len() != self.n) {
            self.trace = None;
        }
        let pal = self.palette();
        let alphas = self.palette_alpha();
        let sel_valid = self.sel.filter(|&i| i < pal.len());
        theme::header(ui, tr!("Palette", "Palette", "Paleta"), |ui| {
            ui.label(RichText::new(self.source.label()).color(theme::TEXT_DIM).small());
        });

        egui::SidePanel::right("edit")
            .resizable(false)
            .exact_width(250.0)
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(10))
            .show_inside(ui, |ui| self.color_editor(ui, &pal, &alphas, sel_valid));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(10))
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr!("Nom", "Name", "Nome"));
                    if ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(200.0)).changed() {
                        self.name_auto = false;
                    }
                    if theme::toggle(ui, self.name_auto, tr!("Autre nom", "Another name", "Outro nome"))
                        .on_hover_text(tr!(
                            "Tire un nouveau nom inspiré des couleurs.\nAllumé : le nom suit la palette tant que vous n'en tapez pas un vous-même.",
                            "Draws a new name inspired by the colors.\nOn: the name follows the palette until you type your own.",
                            "Sorteia um novo nome inspirado nas cores.\nLigado: o nome acompanha a paleta até você digitar um."
                        ))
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
                        .on_hover_text(tr!("Langue des noms automatiques", "Language of automatic names", "Idioma dos nomes automáticos"));
                    if self.name_lang != before {
                        self.name_auto = true;
                    }
                    ui.add_space(10.0);
                    ui.label(tr!("Couleurs", "Colors", "Cores"));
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
                    ui.label(tr!("Interpolation", "Interpolation", "Interpolação"));
                    egui::ComboBox::from_id_salt("space").selected_text(self.space.label()).width(140.0).show_ui(ui, |ui| {
                        for s in Space::ALL {
                            ui.selectable_value(&mut self.space, s, s.label());
                        }
                    });
                    if theme::toggle(ui, !self.steps, tr!("Dégradé", "Gradient", "Degradê")).clicked() {
                        self.steps = false;
                    }
                    if theme::toggle(ui, self.steps, tr!("Paliers", "Steps", "Degraus")).clicked() {
                        self.steps = true;
                    }
                    ui.separator();
                    ui.label(tr!("Trier", "Sort", "Ordenar"));
                    if ui.button(tr!("Teinte", "Hue", "Matiz")).clicked() {
                        self.materialize();
                        extract::sort_hue(&mut self.keys, |c| rgb(*c));
                    }
                    if ui.button(tr!("Luminosité", "Brightness", "Brilho")).clicked() {
                        self.materialize();
                        self.keys.sort_by(|a, b| color::luma(rgb(*a)).total_cmp(&color::luma(rgb(*b))));
                    }
                    if ui.button(tr!("Inverser", "Reverse", "Inverter")).clicked() {
                        let src = self.source;
                        self.keys.reverse();
                        if src == Source::ImageAuto {
                            self.source = Source::Manual;
                        }
                    }
                    ui.separator();
                    if ui
                        .button(tr!("Copier hex", "Copy hex", "Copiar hex"))
                        .on_hover_text(tr!(
                            "Copie les codes #RRGGBB, un par ligne (#RRGGBBAA pour les couleurs transparentes)",
                            "Copies the #RRGGBB codes, one per line (#RRGGBBAA for transparent colors)",
                            "Copia os códigos #RRGGBB, um por linha (#RRGGBBAA para as cores transparentes)"
                        ))
                        .clicked()
                    {
                        let s: Vec<String> = pal.iter().zip(&alphas).map(|(c, a)| hex_a(*c, *a)).collect();
                        ui.ctx().copy_text(s.join("\n"));
                        self.status = tr!("{} codes hex copiés.", "{} hex codes copied.", "{} códigos hex copiados."; pal.len());
                    }
                    if ui.button(tr!("Coller hex…", "Paste hex…", "Colar hex…")).clicked() {
                        self.paste = Some(String::new());
                    }
                });
                self.alpha_tools(ui, pal.len());
                ui.add_space(4.0);

                // Dégradé d'aperçu.
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                paint_strip(ui.painter(), bar, &pal, &alphas, !self.steps);
                ui.painter().rect_stroke(bar, 0.0, Stroke::new(1.0_f32, theme::BG), egui::StrokeKind::Outside);
                ui.add_space(6.0);

                // Bas : boutons d'enregistrement.
                let save_h = 34.0;
                let grid = Rect::from_min_max(
                    ui.cursor().min,
                    pos2(ui.max_rect().right(), ui.max_rect().bottom() - save_h),
                );
                self.swatch_grid(ui, grid, &pal, &alphas);
                let row = Rect::from_min_max(pos2(grid.left(), grid.bottom() + 6.0), ui.max_rect().right_bottom());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
                let ui = &mut child;
                if theme::accent_button(ui, tr!("  Enregistrer dans Resolume  ", "  Save to Resolume  ", "  Salvar no Resolume  ")).on_hover_text(self.target_path().display().to_string()).clicked() {
                    self.save(false);
                }
                if ui.button(tr!("Exporter .xml…", "Export .xml…", "Exportar .xml…")).clicked() {
                    self.export_dialog();
                }
                if ui.button(tr!("Exporter PNG…", "Export PNG…", "Exportar PNG…")).clicked() {
                    self.png = Some(self.png_last);
                }
                ui.label(RichText::new(tr!("Fichier : {}", "File: {}", "Arquivo: {}"; self.target_path().display())).color(theme::TEXT_DIM).small());
            });
    }

    fn swatch_grid(&mut self, ui: &mut Ui, area: Rect, pal: &[Rgb], alphas: &[u8]) {
        let resp = ui.allocate_rect(area, Sense::click_and_drag());
        let (cols, cell) = grid_cell(pal.len(), area.width(), area.height());
        let p = ui.painter_at(area);
        let gap = if cell >= 10.0 { 1.0 } else { 0.0 };
        let cell_rect = |i: usize| {
            let (cx, cy) = ((i % cols) as f32, (i / cols) as f32);
            Rect::from_min_size(area.min + vec2(cx * cell, cy * cell), vec2(cell, cell))
        };
        let al = |i: usize| alphas.get(i).copied().unwrap_or(255);
        for (i, c) in pal.iter().enumerate() {
            let r = cell_rect(i).shrink(gap);
            if al(i) < 255 {
                paint_checker(&p, r, (cell / 4.0).clamp(2.0, 8.0));
            }
            p.rect_filled(r, if cell >= 16.0 && al(i) == 255 { 2.0 } else { 0.0 }, c32a(*c, al(i)));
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
        if self.alpha_mode {
            self.alpha_trace_input(ui, &resp, area, cell, &hit);
            if !self.trace.as_ref().is_some_and(|t| t.dessin) {
                if let Some(i) = resp.hover_pos().and_then(hit) {
                    p.rect_stroke(cell_rect(i), 0.0, Stroke::new(1.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
                    resp.clone().on_hover_text(tr!(
                        "{}  ·  n° {}\nClic : rendre transparente\nClic maintenu en glissant : dégradé d'alpha",
                        "{}  ·  #{}\nClick: make transparent\nClick and drag: alpha gradient",
                        "{}  ·  n.º {}\nClique: tornar transparente\nClique e arraste: degradê de alfa";
                        hex_a(pal[i], al(i)),
                        i + 1
                    ));
                }
            }
            if resp.hovered() || resp.is_pointer_button_down_on() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
        } else if !self.alpha_drag {
            // Glisser-déposer : on attrape une case et on la lâche à sa nouvelle place.
            if resp.drag_started_by(egui::PointerButton::Primary) {
                self.drag_from = ui.input(|i| i.pointer.press_origin()).and_then(hit);
            }
            if let Some(from) = self.drag_from.filter(|&f| f < pal.len()) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                let target = resp.interact_pointer_pos().and_then(hit);
                // Case d'origine estompée, place d'arrivée encadrée, couleur qui suit la souris.
                p.rect_filled(cell_rect(from).shrink(gap), 0.0, Color32::from_black_alpha(170));
                if let Some(t) = target.filter(|&t| t != from) {
                    let r = cell_rect(t);
                    let edge = if t < from { r.left() } else { r.right() };
                    p.line_segment([pos2(edge, r.top()), pos2(edge, r.bottom())], Stroke::new(3.0_f32, Color32::WHITE));
                    p.rect_stroke(r, 0.0, Stroke::new(1.5_f32, theme::ACCENT), egui::StrokeKind::Inside);
                }
                if let Some(m) = resp.interact_pointer_pos() {
                    let s = cell.clamp(18.0, 40.0);
                    let g = Rect::from_center_size(m, vec2(s, s));
                    let top = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("drag_swatch")));
                    top.rect_filled(g.expand(2.0), 3.0, Color32::BLACK);
                    top.rect_filled(g, 2.0, c32(pal[from]));
                }
                if resp.drag_stopped() {
                    self.drag_from = None;
                    if let Some(t) = target.filter(|&t| t != from) {
                        self.materialize();
                        let c = self.keys.remove(from);
                        self.keys.insert(t, c);
                        self.sel = Some(t);
                        self.hex_edit = hex_a(rgb(c), c[3]);
                        self.status = tr!("Couleur n° {} déplacée en n° {}.", "Color #{} moved to #{}.", "Cor n.º {} movida para n.º {}."; from + 1, t + 1);
                    }
                }
            } else if let Some(i) = resp.hover_pos().and_then(hit) {
                let r = cell_rect(i);
                p.rect_stroke(r, 0.0, Stroke::new(1.0_f32, theme::ACCENT), egui::StrokeKind::Inside);
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                resp.clone().on_hover_text(tr!(
                    "{}  ·  n° {}
    Glisser pour déplacer",
                    "{}  ·  #{}
    Drag to move",
                    "{}  ·  n.º {}
    Arraste para mover";
                    hex_a(pal[i], al(i)),
                    i + 1
                ));
            }
            if resp.drag_stopped() {
                self.drag_from = None;
            }
            if resp.clicked() {
                self.sel = resp.interact_pointer_pos().and_then(hit);
                if let Some(i) = self.sel {
                    self.hex_edit = hex_a(pal[i], al(i));
                }
            }
        }

        // Case alpha glissée depuis son bouton : barre d'insertion, puis insertion au lâcher.
        if self.alpha_drag && !pal.is_empty() {
            let m = ui.input(|i| i.pointer.latest_pos());
            let target = m.filter(|q| area.contains(*q)).map(|q| match hit(q) {
                Some(i) if q.x < cell_rect(i).center().x => i,
                Some(i) => i + 1,
                None => pal.len(),
            });
            if let Some(t) = target {
                let (x, r) = if t < pal.len() { (cell_rect(t).left(), cell_rect(t)) } else { (cell_rect(t - 1).right(), cell_rect(t - 1)) };
                p.line_segment([pos2(x, r.top() - 2.0), pos2(x, r.bottom() + 2.0)], Stroke::new(5.0_f32, Color32::BLACK));
                p.line_segment([pos2(x, r.top() - 2.0), pos2(x, r.bottom() + 2.0)], Stroke::new(3.0_f32, Color32::WHITE));
            }
            if let Some(m) = m {
                let s = cell.clamp(18.0, 40.0);
                let g = Rect::from_center_size(m, vec2(s, s));
                let top = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("drag_alpha")));
                top.rect_filled(g.expand(2.0), 3.0, Color32::BLACK);
                paint_checker(&top, g, s / 4.0);
            }
            if ui.input(|i| i.pointer.any_released()) {
                self.alpha_drag = false;
                if let Some(t) = target {
                    self.insert_alpha(t);
                }
            }
        }

        // Tracé alpha : cases encadrées, ligne dans l'ordre de passage, point de départ et flèche.
        if self.alpha_mode {
            if let Some(t) = &self.trace {
                let cells: Vec<usize> = t.cells.iter().copied().filter(|&c| c < pal.len()).collect();
                for &c in &cells {
                    p.rect_stroke(cell_rect(c), 0.0, Stroke::new(1.5_f32, theme::ACCENT), egui::StrokeKind::Inside);
                }
                let pts: Vec<egui::Pos2> = cells.iter().map(|&c| cell_rect(c).center()).collect();
                if pts.len() >= 2 {
                    p.add(egui::Shape::line(pts.clone(), Stroke::new(4.5_f32, Color32::from_black_alpha(200))));
                    p.add(egui::Shape::line(pts.clone(), Stroke::new(2.0_f32, theme::ACCENT)));
                    let (a, b) = (pts[pts.len() - 2], pts[pts.len() - 1]);
                    let dir = (b - a).normalized();
                    let s = (cell * 0.32).clamp(6.0, 13.0);
                    let tri = vec![b + dir * s * 0.5, b - dir * s * 0.5 + dir.rot90() * s * 0.6, b - dir * s * 0.5 - dir.rot90() * s * 0.6];
                    p.add(egui::Shape::convex_polygon(tri, theme::ACCENT, Stroke::new(1.0_f32, Color32::BLACK)));
                }
                if let Some(&s0) = pts.first() {
                    let r = (cell * 0.14).clamp(3.0, 7.0);
                    p.circle(s0, r, Color32::WHITE, Stroke::new(1.5_f32, Color32::BLACK));
                }
                if cell >= 30.0 {
                    for &c in &cells {
                        let a = self.keys.get(c).map_or(255, |k| k[3]);
                        let r = cell_rect(c);
                        let txt = format!("{:.0}%", a as f32 / 2.55);
                        let at = pos2(r.center().x, r.bottom() - 7.0);
                        let g = p.layout_no_wrap(txt, FontId::proportional(10.0), Color32::WHITE);
                        let bg = Rect::from_center_size(at, g.size() + vec2(4.0, 0.0));
                        p.rect_filled(bg, 2.0, Color32::from_black_alpha(190));
                        p.galley(bg.min + vec2(2.0, 0.0), g, Color32::WHITE);
                    }
                }
            }
        }
    }

    /// Souris en mode Alpha click : clic = une case transparente, glisser = tracé du dégradé.
    fn alpha_trace_input(&mut self, ui: &Ui, resp: &egui::Response, _area: Rect, cell: f32, hit: &dyn Fn(egui::Pos2) -> Option<usize>) {
        if resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down()) {
            if !self.trace.as_ref().is_some_and(|t| t.dessin) {
                self.materialize();
                self.trace = Some(alphatrace::Trace::new(&self.keys));
                self.sel = None;
            }
            let m = ui.input(|i| i.pointer.interact_pos());
            if let (Some(t), Some(m)) = (self.trace.as_mut(), m) {
                // On échantillonne le trajet depuis la dernière image pour ne sauter aucune case.
                let from = t.last_pos.unwrap_or(m);
                let steps = ((m - from).length() / (cell * 0.25).max(1.0)).ceil().max(1.0) as usize;
                for s in 0..=steps {
                    if let Some(i) = hit(from + (m - from) * (s as f32 / steps as f32)) {
                        t.push(i);
                    }
                }
                t.last_pos = Some(m);
            }
            self.apply_trace();
        } else if self.trace.as_ref().is_some_and(|t| t.dessin) {
            let n = self.trace.as_ref().map_or(0, |t| t.cells.len());
            if n == 0 {
                self.trace = None;
            } else if let Some(t) = self.trace.as_mut() {
                t.dessin = false;
                t.last_pos = None;
                self.status = if n == 1 {
                    tr!("Couleur rendue transparente.", "Color made transparent.", "Cor tornada transparente.").to_string()
                } else {
                    tr!(
                        "Dégradé d'alpha sur {} couleurs : réglez l'intensité et la longueur au-dessus de la palette.",
                        "Alpha gradient over {} colors: adjust strength and length above the palette.",
                        "Degradê de alfa em {} cores: ajuste a intensidade e o comprimento acima da paleta.";
                        n
                    )
                };
            }
        }
    }

    /// Recalcule les alphas du tracé avec les réglages actuels.
    fn apply_trace(&mut self) {
        if let Some(t) = &mut self.trace {
            if t.orig.len() == self.keys.len() {
                t.appliquer(&mut self.keys, self.alpha_sens, self.alpha_int, self.alpha_courbe);
            }
        }
    }

    /// Insère une case 100 % transparente (teinte de sa voisine, pour un fondu propre dans Resolume).
    fn insert_alpha(&mut self, at: usize) {
        if self.n >= MAX_COLORS {
            self.status = tr!("Palette pleine ({} couleurs).", "Palette full ({} colors).", "Paleta cheia ({} cores)."; MAX_COLORS);
            return;
        }
        self.materialize();
        let at = at.min(self.keys.len());
        let near = if at > 0 { self.keys[at - 1] } else { self.keys.first().copied().unwrap_or([255; 4]) };
        let c = [near[0], near[1], near[2], 0];
        self.keys.insert(at, c);
        self.n = self.keys.len();
        self.sel = Some(at);
        self.hex_edit = hex_a(rgb(c), 0);
        self.status = tr!("Case transparente ajoutée en n° {}.", "Transparent cell added at #{}.", "Casa transparente adicionada na n.º {}."; at + 1);
    }

    /// Bouton de la case alpha, mode Alpha click et réglages du dégradé.
    fn alpha_tools(&mut self, ui: &mut Ui, len: usize) {
        use alphatrace::{Courbe, Sens};
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(86.0, 22.0), Sense::click_and_drag());
            let p = ui.painter();
            p.rect_filled(r, 3.0, if resp.hovered() || self.alpha_drag { theme::HOVER } else { theme::WIDGET });
            let sw = Rect::from_min_size(r.min + vec2(5.0, 4.0), vec2(14.0, 14.0));
            paint_checker(p, sw, 3.5);
            p.rect_stroke(sw, 0.0, Stroke::new(1.0_f32, Color32::BLACK), egui::StrokeKind::Outside);
            p.text(pos2(sw.right() + 7.0, r.center().y), Align2::LEFT_CENTER, tr!("+ Alpha", "+ Alpha", "+ Alfa"), FontId::proportional(13.0), theme::TEXT);
            if resp.drag_started() {
                self.alpha_drag = true;
            }
            if self.alpha_drag {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if resp.clicked() {
                self.insert_alpha(len);
            }
            resp.on_hover_text(tr!(
                "Case 100 % transparente : glissez-la dans la palette à l'endroit voulu (clic = à la fin)",
                "100 % transparent cell: drag it into the palette where you want it (click = at the end)",
                "Casa 100 % transparente: arraste-a para a paleta onde quiser (clique = no fim)"
            ));
            if theme::toggle(ui, self.alpha_mode, tr!("Alpha click", "Alpha click", "Alpha click"))
                .on_hover_text(tr!(
                    "Clic sur une couleur : elle devient transparente.\nClic maintenu en passant sur plusieurs couleurs : dégradé d'alpha le long du tracé.\nÉchap pour quitter.",
                    "Click a color: it becomes transparent.\nClick and drag over several colors: alpha gradient along the trace.\nEsc to leave.",
                    "Clique numa cor: ela fica transparente.\nClique e arraste sobre várias cores: degradê de alfa ao longo do traçado.\nEsc para sair."
                ))
                .clicked()
            {
                self.alpha_mode = !self.alpha_mode;
                self.trace = None;
            }
            if self.alpha_mode {
                ui.separator();
                for s in Sens::ALL {
                    if theme::toggle(ui, self.alpha_sens == s, s.label()).on_hover_text(s.tip()).clicked() {
                        self.alpha_sens = s;
                        changed = true;
                    }
                }
            }
        });
        if self.alpha_mode {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().slider_width = 110.0;
                ui.label(tr!("Intensité", "Strength", "Intensidade"));
                let mut v = self.alpha_int * 100.0;
                if ui
                    .add(egui::Slider::new(&mut v, 0.0..=100.0).suffix(" %").fixed_decimals(0))
                    .on_hover_text(tr!(
                        "100 % : le point le plus transparent est invisible. 50 % : il garde la moitié de son opacité.",
                        "100 %: the most transparent point is invisible. 50 %: it keeps half its opacity.",
                        "100 %: o ponto mais transparente fica invisível. 50 %: ele guarda metade da opacidade."
                    ))
                    .changed()
                {
                    self.alpha_int = v / 100.0;
                    changed = true;
                }
                ui.separator();
                ui.label(tr!("Longueur", "Length", "Comprimento"));
                let sens = self.alpha_sens;
                match self.trace.as_mut().filter(|t| !t.cells.is_empty()) {
                    Some(t) => {
                        let auto = t.longueur.is_none();
                        let mut l = t.longueur(sens);
                        let max = (t.cells.len() as f32).max(2.0);
                        if ui
                            .add(egui::Slider::new(&mut l, 0.5..=max).step_by(0.5).suffix(tr!(" cases", " cells", " casas")))
                            .on_hover_text(tr!(
                                "Nombre de cases sur lequel l'alpha remonte. Plus court : opaque plus tôt. Plus long : ne remonte pas jusqu'au bout.",
                                "How many cells the alpha takes to rise. Shorter: opaque sooner. Longer: never fully back.",
                                "Quantas casas o alfa leva para subir. Mais curto: opaco mais cedo. Mais longo: não volta totalmente."
                            ))
                            .changed()
                        {
                            t.longueur = Some(l);
                            changed = true;
                        }
                        if theme::toggle(ui, auto, tr!("Auto", "Auto", "Auto"))
                            .on_hover_text(tr!("Le dégradé finit pile au bout du tracé", "The gradient ends exactly at the end of the trace", "O degradê termina exatamente no fim do traçado"))
                            .clicked()
                        {
                            t.longueur = None;
                            changed = true;
                        }
                    }
                    None => {
                        ui.label(RichText::new(tr!("(faites un tracé)", "(draw a trace)", "(faça um traçado)")).color(theme::TEXT_DIM).small());
                    }
                }
                ui.separator();
                ui.label(tr!("Courbe", "Curve", "Curva"));
                for c in Courbe::ALL {
                    if theme::toggle(ui, self.alpha_courbe == c, c.label()).on_hover_text(c.tip()).clicked() {
                        self.alpha_courbe = c;
                        changed = true;
                    }
                }
                if let Some(t) = &self.trace {
                    ui.separator();
                    if ui.button(tr!("Annuler le tracé", "Undo trace", "Desfazer traçado")).clicked() {
                        let orig = t.orig.clone();
                        for (k, a) in self.keys.iter_mut().zip(orig) {
                            k[3] = a;
                        }
                        self.trace = None;
                    }
                }
            });
        }
        if changed {
            self.apply_trace();
        }
    }

    fn color_editor(&mut self, ui: &mut Ui, pal: &[Rgb], alphas: &[u8], sel: Option<usize>) {
        ui.label(RichText::new(tr!("COULEUR", "COLOR", "COR")).small().color(theme::TEXT_DIM));
        let Some(i) = sel else {
            ui.add_space(6.0);
            ui.label(RichText::new(tr!("Cliquez sur une couleur de la palette pour la modifier.", "Click a palette color to edit it.", "Clique numa cor da paleta para editá-la.")).color(theme::TEXT_DIM));
            ui.add_space(10.0);
            if ui.button(tr!("+ Ajouter une couleur", "+ Add a color", "+ Adicionar uma cor")).clicked() && self.n < MAX_COLORS {
                self.materialize();
                let last = *self.keys.last().unwrap_or(&[255, 255, 255, 255]);
                self.keys.push(last);
                self.n = self.keys.len();
                self.sel = Some(self.n - 1);
                self.hex_edit = hex_a(rgb(last), last[3]);
            }
            return;
        };
        let alpha = alphas.get(i).copied().unwrap_or(255);
        let mut c32v = c32(pal[i]);
        ui.spacing_mut().slider_width = 200.0;
        let before = c32v;
        egui::color_picker::color_picker_color32(ui, &mut c32v, egui::color_picker::Alpha::Opaque);
        let mut newc: Option<Rgba> = None;
        if c32v != before {
            newc = Some([c32v.r(), c32v.g(), c32v.b(), alpha]);
        }
        ui.horizontal(|ui| {
            ui.label(tr!("n° {}", "#{}", "n.º {}"; i + 1));
            if ui
                .add(egui::TextEdit::singleline(&mut self.hex_edit).desired_width(90.0))
                .on_hover_text(tr!(
                    "#RRGGBB, ou #RRGGBBAA pour donner aussi l'alpha",
                    "#RRGGBB, or #RRGGBBAA to set the alpha too",
                    "#RRGGBB, ou #RRGGBBAA para definir também o alfa"
                ))
                .changed()
            {
                if let Some(c) = color::parse_hex_rgba(&self.hex_edit) {
                    newc = Some(c);
                }
            }
        });
        // Opacité de la couleur (enregistrée dans la palette Resolume).
        let mut a = alpha;
        let mut all = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = 120.0;
            ui.label(tr!("Alpha", "Alpha", "Alfa"));
            ui.add(egui::Slider::new(&mut a, 0..=255).show_value(true))
                .on_hover_text(tr!("0 = transparent, 255 = opaque", "0 = transparent, 255 = opaque", "0 = transparente, 255 = opaca"));
            ui.label(RichText::new(format!("{:.0} %", a as f32 / 2.55)).color(theme::TEXT_DIM).small());
        });
        ui.horizontal(|ui| {
            for (v, label) in [(0u8, "0 %"), (64, "25 %"), (128, "50 %"), (191, "75 %"), (255, "100 %")] {
                if theme::toggle(ui, a == v, label).clicked() {
                    a = v;
                }
            }
        });
        if ui
            .button(tr!("Appliquer cet alpha à toutes", "Apply this alpha to all", "Aplicar este alfa a todas"))
            .on_hover_text(tr!("Donne la même opacité à toutes les couleurs de la palette", "Gives every palette color the same opacity", "Dá a mesma opacidade a todas as cores da paleta"))
            .clicked()
        {
            all = true;
        }
        if a != alpha && newc.is_none() {
            newc = Some([pal[i][0], pal[i][1], pal[i][2], a]);
        }
        if let Some(c) = newc {
            self.materialize();
            self.keys[i] = c;
            if !ui.ctx().wants_keyboard_input() {
                self.hex_edit = hex_a(rgb(c), c[3]);
            }
        }
        if all {
            self.materialize();
            for k in &mut self.keys {
                k[3] = a;
            }
            self.hex_edit = hex_a(pal[i], a);
            self.status = tr!("Alpha {} appliqué aux {} couleurs.", "Alpha {} applied to the {} colors.", "Alfa {} aplicado às {} cores."; a, self.keys.len());
        }
        ui.horizontal(|ui| {
            if ui.button("<").on_hover_text(tr!("Déplacer à gauche", "Move left", "Mover para a esquerda")).clicked() && i > 0 {
                self.materialize();
                self.keys.swap(i, i - 1);
                self.sel = Some(i - 1);
            }
            if ui.button(">").on_hover_text(tr!("Déplacer à droite", "Move right", "Mover para a direita")).clicked() && i + 1 < self.n {
                self.materialize();
                self.keys.swap(i, i + 1);
                self.sel = Some(i + 1);
            }
            if ui.button(tr!("Dupliquer", "Duplicate", "Duplicar")).clicked() && self.n < MAX_COLORS {
                self.materialize();
                self.keys.insert(i + 1, self.keys[i]);
                self.n = self.keys.len();
                self.sel = Some(i + 1);
            }
            if ui.button(tr!("Supprimer", "Delete", "Excluir")).clicked() {
                self.delete_sel();
            }
        });
    }

    fn png_dialog(&mut self, ctx: &egui::Context) {
        use pngexport::Kind;
        let Some(mut o) = self.png else { return };
        let pal = self.palette();
        let alphas = self.palette_alpha();
        let mut keep = true;
        egui::Window::new(tr!("Exporter en PNG", "Export as PNG", "Exportar como PNG")).id(egui::Id::new("png_win"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Grid::new("png").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(tr!("Format", "Format", "Formato"));
                    egui::ComboBox::from_id_salt("pngkind").selected_text(o.kind.label()).width(220.0).show_ui(ui, |ui| {
                        for k in Kind::ALL {
                            ui.selectable_value(&mut o.kind, k, k.label());
                        }
                    });
                    ui.end_row();
                    match o.kind {
                        Kind::Swatches => {
                            ui.label(tr!("Taille d'une case", "Swatch size", "Tamanho de uma amostra"));
                            ui.add(egui::DragValue::new(&mut o.cell).range(1..=512).suffix(" px"));
                            ui.end_row();
                            ui.label(tr!("Colonnes", "Columns", "Colunas"));
                            ui.add(egui::DragValue::new(&mut o.cols).range(1..=256));
                            ui.end_row();
                        }
                        Kind::Strip => {
                            ui.label(tr!("Hauteur", "Height", "Altura"));
                            ui.add(egui::DragValue::new(&mut o.height).range(1..=4096).suffix(" px"));
                            ui.end_row();
                        }
                        Kind::Gradient => {
                            ui.label(tr!("Largeur", "Width", "Largura"));
                            ui.add(egui::DragValue::new(&mut o.width).range(2..=16384).suffix(" px"));
                            ui.end_row();
                            ui.label(tr!("Hauteur", "Height", "Altura"));
                            ui.add(egui::DragValue::new(&mut o.height).range(1..=4096).suffix(" px"));
                            ui.end_row();
                        }
                    }
                });
                let (w, h) = o.size(pal.len());
                ui.label(RichText::new(tr!("Image : {} × {} px, {} couleurs", "Image: {} × {} px, {} colors", "Imagem: {} × {} px, {} cores"; w, h, pal.len())).color(theme::TEXT_DIM));
                // Aperçu à l'échelle.
                let k = (380.0 / w as f32).min(160.0 / h as f32);
                let (r, _) = ui.allocate_exact_size(vec2((w as f32 * k).max(2.0), (h as f32 * k).max(2.0)), Sense::hover());
                match o.kind {
                    Kind::Swatches => {
                        let cols = o.cols.clamp(1, pal.len().max(1) as u32) as usize;
                        let c = o.cell as f32 * k;
                        for (i, col) in pal.iter().enumerate() {
                            let q = r.min + vec2((i % cols) as f32 * c, (i / cols) as f32 * c);
                            let a = alphas.get(i).copied().unwrap_or(255);
                            let cell = Rect::from_min_size(q, vec2(c + 0.5, c + 0.5));
                            if a < 255 {
                                paint_checker(ui.painter(), cell, (c / 4.0).clamp(2.0, 8.0));
                            }
                            ui.painter().rect_filled(cell, 0.0, c32a(*col, a));
                        }
                    }
                    Kind::Strip => paint_strip(ui.painter(), r, &pal, &alphas, false),
                    Kind::Gradient => paint_strip(ui.painter(), r, &pal, &alphas, true),
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if theme::accent_button(ui, tr!("Enregistrer le PNG…", "Save the PNG…", "Salvar o PNG…")).clicked() {
                        let name = resolume::file_name(&self.name).trim_end_matches(".xml").to_string() + ".png";
                        if let Some(p) = rfd::FileDialog::new().set_file_name(name).add_filter(tr!("Image PNG", "PNG image", "Imagem PNG"), &["png"]).save_file() {
                            match pngexport::render(&pal, &alphas, &o, self.space).save(&p) {
                                Ok(()) => {
                                    self.status = tr!("PNG exporté : {}", "PNG exported: {}", "PNG exportado: {}"; p.display());
                                    keep = false;
                                }
                                Err(e) => self.status = tr!("Échec de l'export PNG : {}", "PNG export failed: {}", "Falha na exportação do PNG: {}"; e),
                            }
                        }
                    }
                    if ui.button(tr!("Annuler", "Cancel", "Cancelar")).clicked() {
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
            egui::Window::new(tr!("Remplacer la palette ?", "Replace the palette?", "Substituir a paleta?")).id(egui::Id::new("overwrite_win"))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(tr!("« {} » existe déjà.", "\"{}\" already exists.", "\"{}\" já existe."; path.file_name().unwrap_or_default().to_string_lossy()));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if theme::accent_button(ui, tr!("Remplacer", "Replace", "Substituir")).clicked() {
                            self.save(true);
                            close = true;
                        }
                        if ui.button(tr!("Annuler", "Cancel", "Cancelar")).clicked() {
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
            egui::Window::new(tr!("Coller des codes hex", "Paste hex codes", "Colar códigos hex")).id(egui::Id::new("paste_win"))
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(tr!("Un code par ligne ou séparés par des espaces : #FF0000, 0x00ff00ff, 0000FF…", "One code per line or separated by spaces: #FF0000, 0x00ff00ff, 0000FF…", "Um código por linha ou separados por espaços: #FF0000, 0x00ff00ff, 0000FF…"));
                    ui.add(egui::TextEdit::multiline(&mut text).desired_rows(10).desired_width(380.0));
                    let cols = color::parse_hex_list(&text);
                    let (r, _) = ui.allocate_exact_size(vec2(380.0, 18.0), Sense::hover());
                    let rgbs: Vec<Rgb> = cols.iter().map(|&c| rgb(c)).collect();
                    let als: Vec<u8> = cols.iter().map(|c| c[3]).collect();
                    paint_strip(ui.painter(), r, &rgbs, &als, false);
                    ui.horizontal(|ui| {
                        if theme::accent_button(ui, &tr!("Importer {} couleurs", "Import {} colors", "Importar {} cores"; cols.len().min(MAX_COLORS))).clicked() && !cols.is_empty() {
                            let k = cols.len().min(MAX_COLORS);
                            self.set_keys_rgba(cols[..k].to_vec(), Source::Manual);
                            self.n = k;
                            keep = false;
                        }
                        if ui.button(tr!("Annuler", "Cancel", "Cancelar")).clicked() {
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
