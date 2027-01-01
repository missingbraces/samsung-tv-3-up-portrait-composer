use crate::settings::{DefaultsFile, LayoutSettings};
use crate::{
    border::BorderStyle,
    catalog::{FileStamp, PhotoSort},
    history::History,
    layout::{Background, HEIGHT, LayoutMode, WIDTH},
    model::{Crop, MAX_MB, MIN_MB, Selection},
    worker::{Event, ImageJob, PhotoInfo, Workers},
};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2, vec2,
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    time::Duration,
};

pub const APP_TITLE: &str = "Samsung TV 3-Up Portrait Composer";

const BG: Color32 = Color32::from_rgb(17, 20, 25);
const PANEL: Color32 = Color32::from_rgb(23, 27, 33);
const CARD: Color32 = Color32::from_rgb(31, 36, 43);
const LINE: Color32 = Color32::from_rgb(48, 55, 65);
const TEXT: Color32 = Color32::from_rgb(235, 240, 244);
const MUTED: Color32 = Color32::from_rgb(151, 163, 177);
const ACCENT: Color32 = Color32::from_rgb(113, 226, 194);
const ERROR: Color32 = Color32::from_rgb(255, 158, 147);

#[derive(Default)]
pub struct LaunchOptions {
    pub folder: Option<PathBuf>,
    pub data_dir: Option<PathBuf>,
    pub demo: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum CanvasMode {
    Arrange,
    Crop,
}
#[derive(Clone, Copy, PartialEq)]
enum LibraryFilter {
    All,
    Available,
    Generated,
}

struct TextureCache {
    items: HashMap<PathBuf, TextureHandle>,
    order: VecDeque<PathBuf>,
    capacity: usize,
}
impl TextureCache {
    fn new(capacity: usize) -> Self {
        Self {
            items: HashMap::new(),
            order: VecDeque::new(),
            capacity,
        }
    }
    fn insert(&mut self, path: PathBuf, texture: TextureHandle) {
        self.order.retain(|p| p != &path);
        self.order.push_back(path.clone());
        self.items.insert(path, texture);
        while self.order.len() > self.capacity {
            if let Some(path) = self.order.pop_front() {
                self.items.remove(&path);
            }
        }
    }
    fn get(&self, path: &PathBuf) -> Option<&TextureHandle> {
        self.items.get(path)
    }
}

pub struct Studio {
    workers: Workers,
    history: History,
    history_path: Option<PathBuf>,
    history_error: Option<String>,
    defaults_path: Option<PathBuf>,
    defaults: DefaultsFile,
    defaults_error: Option<String>,
    folder: Option<PathBuf>,
    photos: Vec<PhotoInfo>,
    selection: Selection,
    thumbs: TextureCache,
    previews: TextureCache,
    pending: HashSet<(PathBuf, bool)>,
    image_errors: HashMap<PathBuf, String>,
    scan_epoch: u64,
    scanning: bool,
    scan_total: usize,
    scan_errors: Vec<String>,
    filter: LibraryFilter,
    search: String,
    show_history: bool,
    mode: CanvasMode,
    dragging: Option<usize>,
    crop_start: Option<Crop>,
    exporting: bool,
    status: String,
    status_error: bool,
    max_mb: f32,
    background: Background,
    border_color: [u8; 3],
    border_style: BorderStyle,
    border_width: u32,
    layout_mode: LayoutMode,
    separation: u32,
    vertical_margin: u32,
    sort_order: PhotoSort,
    sort_descending: bool,
    demo_pending: bool,
    last_export: Option<PathBuf>,
}

impl Studio {
    pub fn new(cc: &eframe::CreationContext<'_>, options: LaunchOptions) -> Self {
        Self::with_context(&cc.egui_ctx, options)
    }

    fn with_context(ctx: &egui::Context, options: LaunchOptions) -> Self {
        configure(ctx);
        let defaults_path = options
            .data_dir
            .as_ref()
            .map(|p| p.join(crate::settings::FILE_NAME))
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|p| crate::settings::path_beside_executable(&p).ok())
            });
        let data_dir = options.data_dir.or_else(|| {
            directories::ProjectDirs::from("com", "LocalStudio", "TriptychStudio")
                .map(|d| d.data_local_dir().to_path_buf())
        });
        let history_path = data_dir.map(|p| p.join("history.json"));
        let (mut history, history_error) = match history_path.as_ref() {
            Some(path) => match History::load(path) {
                Ok(history) => (history, None),
                Err(error) => (History::default(), Some(format!("{error:#}"))),
            },
            None => (
                History::default(),
                Some("Cannot locate the local app data folder".into()),
            ),
        };
        let (defaults, defaults_error) = match defaults_path.as_ref() {
            Some(path) => match DefaultsFile::load(path) {
                Ok(value) => (value, None),
                Err(error) => (DefaultsFile::default(), Some(format!("{error:#}"))),
            },
            None => (
                DefaultsFile::default(),
                Some("Cannot locate the app folder".into()),
            ),
        };
        if let Some(settings) = defaults.get(defaults.startup_layout) {
            history.layout_mode = defaults.startup_layout;
            settings.apply(&mut history);
        }
        let folder = options
            .folder
            .or_else(|| history.last_folder.clone())
            .filter(|p| p.is_dir());
        let max_mb = history.max_mb;
        let background = history.background;
        let border_color = history.border_color;
        let border_style = history.border_style;
        let border_width = history.border_width;
        let layout_mode = history.layout_mode;
        let separation = history.separation;
        let vertical_margin = history.vertical_margin;
        let sort_order = history.sort_order;
        let sort_descending = history.sort_descending;
        let mut app = Self {
            workers: Workers::new(ctx),
            history,
            history_path,
            history_error,
            defaults_path,
            defaults,
            defaults_error,
            folder: None,
            photos: vec![],
            selection: Selection::default(),
            thumbs: TextureCache::new(192),
            previews: TextureCache::new(6),
            pending: HashSet::new(),
            image_errors: HashMap::new(),
            scan_epoch: 0,
            scanning: false,
            scan_total: 0,
            scan_errors: vec![],
            filter: LibraryFilter::All,
            search: String::new(),
            show_history: false,
            mode: CanvasMode::Arrange,
            dragging: None,
            crop_start: None,
            exporting: false,
            status: "Choose a folder to begin".into(),
            status_error: false,
            max_mb,
            background,
            border_color,
            border_style,
            border_width,
            layout_mode,
            separation,
            vertical_margin,
            sort_order,
            sort_descending,
            demo_pending: options.demo,
            last_export: None,
        };
        if let Some(folder) = folder {
            app.open_folder(folder, ctx);
        }
        app
    }

    fn persist(&mut self) {
        if self.history_error.is_some() {
            return;
        }
        self.history.max_mb = self.max_mb;
        self.history.background = self.background;
        self.history.border_color = self.border_color;
        self.history.border_style = self.border_style;
        self.history.border_width = self.border_width;
        self.history.layout_mode = self.layout_mode;
        self.history.separation = self.separation;
        self.history.vertical_margin = self.vertical_margin;
        self.history.sort_order = self.sort_order;
        self.history.sort_descending = self.sort_descending;
        if let Some(path) = &self.history_path
            && let Err(error) = self.history.save(path)
        {
            self.history_error = Some(format!("Cannot save history: {error:#}"));
        }
    }

    fn open_folder(&mut self, folder: PathBuf, ctx: &egui::Context) {
        self.selection = Selection::default();
        self.photos.clear();
        self.thumbs = TextureCache::new(192);
        self.previews = TextureCache::new(6);
        self.pending.clear();
        self.image_errors.clear();
        self.scan_errors.clear();
        self.search.clear();
        self.scanning = true;
        self.scan_total = 0;
        self.scan_epoch = self.workers.scan(folder.clone(), ctx.clone());
        self.history.last_folder = Some(folder.clone());
        self.folder = Some(folder);
        self.status = "Reading your photo folder...".into();
        self.status_error = false;
        self.persist();
    }

    fn pick_folder(&mut self, ctx: &egui::Context) {
        let mut dialog = rfd::FileDialog::new().set_title("Choose your portrait photo folder");
        if let Some(folder) = &self.folder {
            dialog = dialog.set_directory(folder);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.open_folder(folder, ctx);
        }
    }

    fn request_image(&mut self, stamp: &FileStamp, preview: bool) {
        let key = (stamp.path.clone(), preview);
        let exists = if preview {
            self.previews.get(&stamp.path).is_some()
        } else {
            self.thumbs.get(&stamp.path).is_some()
        };
        if exists || self.pending.contains(&key) || self.image_errors.contains_key(&stamp.path) {
            return;
        }
        if self
            .workers
            .images
            .try_send(ImageJob {
                stamp: stamp.clone(),
                preview,
            })
            .is_ok()
        {
            self.pending.insert(key);
        }
    }

    fn sort_photos(&mut self) {
        self.photos.sort_by(|a, b| {
            self.sort_order.compare(
                &a.stamp,
                if self.sort_order == PhotoSort::DateTaken {
                    a.date_taken
                } else {
                    a.created_ns
                },
                &b.stamp,
                if self.sort_order == PhotoSort::DateTaken {
                    b.date_taken
                } else {
                    b.created_ns
                },
                self.sort_descending,
            )
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let mut added_photos = false;
        for _ in 0..24 {
            let Ok(event) = self.workers.events.try_recv() else {
                break;
            };
            match event {
                Event::ScanStart(epoch, total) if epoch == self.scan_epoch => {
                    self.scan_total = total
                }
                Event::Photo(epoch, photo) if epoch == self.scan_epoch => {
                    self.photos.push(photo);
                    added_photos = true;
                }
                Event::ScanDone(epoch, errors) if epoch == self.scan_epoch => {
                    self.scanning = false;
                    self.scan_errors = errors;
                    let portraits = self
                        .photos
                        .iter()
                        .filter(|p| p.dimensions[1] > p.dimensions[0])
                        .count();
                    self.status = format!(
                        "{portraits} portraits ready. Select portraits to create your composition."
                    );
                    if self.demo_pending {
                        self.demo_pending = false;
                        let names = ["PB282625.JPG", "PB282596.JPG", "PB282592.JPG"];
                        let mut stamps: Vec<_> = names
                            .iter()
                            .filter_map(|name| {
                                self.photos
                                    .iter()
                                    .find(|p| p.stamp.name() == *name)
                                    .map(|p| p.stamp.clone())
                            })
                            .collect();
                        if stamps.len() != 3 {
                            stamps = self
                                .photos
                                .iter()
                                .filter(|p| p.dimensions[1] > p.dimensions[0])
                                .take(self.layout_mode.count())
                                .map(|p| p.stamp.clone())
                                .collect();
                        }
                        for stamp in stamps {
                            self.toggle(&stamp);
                        }
                        self.selection.active = 0;
                    }
                }
                Event::ScanError(epoch, error) if epoch == self.scan_epoch => {
                    self.scanning = false;
                    self.fail(error);
                }
                Event::Image {
                    stamp,
                    preview,
                    result,
                } => {
                    // Ignore results from a folder that was closed or a file revision that changed.
                    if !self.photos.iter().any(|p| p.stamp == stamp) {
                        continue;
                    }
                    self.pending.remove(&(stamp.path.clone(), preview));
                    match result {
                        Ok(image) => {
                            let texture = ctx.load_texture(
                                format!("{}-{preview}", stamp.path.display()),
                                image,
                                TextureOptions::LINEAR,
                            );
                            if preview {
                                self.previews.insert(stamp.path, texture);
                            } else {
                                self.thumbs.insert(stamp.path, texture);
                            }
                        }
                        Err(error) => {
                            self.image_errors.insert(stamp.path, error.clone());
                            self.fail(error);
                        }
                    }
                }
                Event::Exported {
                    composition,
                    result,
                } => {
                    self.exporting = false;
                    match result {
                        Ok(summary) => {
                            self.status = format!(
                                "Saved {}  •  {:.2} MB  •  quality {}",
                                summary
                                    .path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy(),
                                summary.bytes as f64 / 1_000_000.0,
                                summary.quality
                            );
                            self.status_error = false;
                            self.last_export = Some(summary.path.clone());
                            self.history.record(composition, summary);
                            self.persist();
                        }
                        Err(error) => self.fail(error),
                    }
                }
                _ => {}
            }
        }
        if added_photos {
            self.sort_photos();
        }
        let selected: Vec<_> = self
            .selection
            .slots
            .iter()
            .flatten()
            .map(|p| p.file.clone())
            .collect();
        for stamp in selected {
            self.request_image(&stamp, true);
        }
        if self.scanning || self.exporting || !self.pending.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }

    fn fail(&mut self, error: String) {
        self.status = error;
        self.status_error = true;
    }

    fn toggle(&mut self, stamp: &FileStamp) {
        if self.selection.count() == self.layout_mode.count()
            && self.selection.position(stamp).is_none()
        {
            self.status =
                "All layout slots are filled. Remove a photo first, or clear the selection.".into();
            self.status_error = false;
            return;
        }
        if self.selection.toggle(stamp) {
            self.history.added(stamp);
            self.request_image(stamp, true);
            self.persist();
        }
    }

    fn set_layout(&mut self, mode: LayoutMode) {
        if mode == self.layout_mode {
            return;
        }
        let mut retained = self
            .selection
            .slots
            .iter()
            .flatten()
            .take(mode.count())
            .cloned();
        self.selection.slots = std::array::from_fn(|_| retained.next());
        self.selection.active = self.selection.active.min(mode.count() - 1);
        self.layout_mode = mode;
        let settings = self
            .defaults
            .get(mode)
            .cloned()
            .unwrap_or_else(|| LayoutSettings::factory(mode));
        self.apply_layout_settings(&settings);
        self.dragging = None;
        self.crop_start = None;
        self.persist();
    }

    fn current_layout_settings(&self) -> LayoutSettings {
        LayoutSettings {
            separation: self.separation,
            vertical_margin: self.vertical_margin,
            background: self.background,
            border_color: self.border_color,
            border_style: self.border_style,
            border_width: self.border_width,
            max_mb: self.max_mb,
        }
    }
    fn apply_layout_settings(&mut self, settings: &LayoutSettings) {
        self.separation = settings.separation;
        self.vertical_margin = settings.vertical_margin;
        self.background = settings.background;
        self.border_color = settings.border_color;
        self.border_style = settings.border_style;
        self.border_width = settings.border_width;
        self.max_mb = settings.max_mb;
    }
    fn save_defaults(&mut self) {
        if self.defaults_error.is_some() {
            return;
        }
        let Some(path) = self.defaults_path.clone() else {
            return;
        };
        let mut saved = self.defaults.clone();
        saved.set(self.layout_mode, self.current_layout_settings());
        match saved.save(&path) {
            Ok(()) => {
                self.defaults = saved;
                self.persist();
                self.status = format!("Defaults saved to {}", path.display());
                self.status_error = false;
            }
            Err(error) => self.fail(format!("{error:#}")),
        }
    }
    fn reset_controls(&mut self) {
        let settings = self
            .defaults
            .get(self.layout_mode)
            .cloned()
            .unwrap_or_else(|| LayoutSettings::factory(self.layout_mode));
        self.apply_layout_settings(&settings);
        self.dragging = None;
        self.crop_start = None;
        self.persist();
    }

    fn pick_output_folder(&mut self) {
        let initial = self
            .history
            .output_directory(self.folder.as_deref())
            .filter(|folder| folder.is_dir())
            .or_else(|| self.folder.clone());
        let mut dialog = rfd::FileDialog::new().set_title("Choose output folder");
        if let Some(folder) = initial {
            dialog = dialog.set_directory(folder);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.history.output_folder = Some(folder);
            self.persist();
        }
    }

    fn generate(&mut self, ctx: &egui::Context) {
        let Some(composition) = self.selection.composition_for(
            self.layout_mode,
            self.separation,
            self.vertical_margin,
            self.background,
            self.border_color,
            self.border_style,
            self.border_width,
            self.max_mb,
        ) else {
            return;
        };
        let Some(input_folder) = self.folder.as_deref() else {
            self.fail("Choose a photo folder first".into());
            return;
        };
        let directory = match self.history.prepare_output_directory(input_folder) {
            Ok(directory) => directory,
            Err(error) => {
                self.fail(format!("{error:#}"));
                return;
            }
        };
        let name = format!(
            "samsung-tv-{}up-{}.jpg",
            self.layout_mode.count(),
            crate::history::now()
        );
        let dialog = rfd::FileDialog::new()
            .set_title("Generate 4K JPG")
            .add_filter("JPEG image", &["jpg", "jpeg"])
            .set_file_name(&name)
            .set_directory(directory);
        let Some(mut path) = dialog.save_file() else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("jpg");
        }
        self.exporting = true;
        self.status = "Rendering your full-resolution composition...".into();
        self.status_error = false;
        self.workers.export(composition, path, ctx.clone());
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("brand")
            .exact_height(82.0)
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(26, 18)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(40.0, 36.0), Sense::hover());
                    for i in 0..3 {
                        let r = Rect::from_min_size(
                            rect.min + vec2(i as f32 * 12.0, if i == 1 { 0.0 } else { 5.0 }),
                            vec2(8.0, 28.0),
                        );
                        ui.painter().rect_filled(r, 1.5, ACCENT);
                    }
                    ui.vertical(|ui| {
                        ui.label(RichText::new("SAMSUNG TV").size(21.0).strong().color(TEXT));
                        ui.label(
                            RichText::new("3-UP PORTRAIT COMPOSER")
                                .size(9.0)
                                .color(MUTED),
                        );
                    });
                    ui.add_space(30.0);
                    pill(ui, "4K UHD", ACCENT);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.selectable_label(self.show_history, "History").clicked() {
                            self.show_history = !self.show_history;
                        }
                        ui.add_space(10.0);
                        ui.label(RichText::new("LOCAL  /  PRIVATE").size(10.0).color(MUTED));
                        status_dot(ui, ACCENT);
                    });
                });
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status")
            .exact_height(40.0)
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(22, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.exporting || self.scanning {
                        ui.spinner();
                    } else {
                        ui.colored_label(
                            if self.status_error { ERROR } else { ACCENT },
                            if self.status_error { "!" } else { "OK" },
                        );
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.status)
                                .size(11.0)
                                .color(if self.status_error { ERROR } else { MUTED }),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&self.status);
                });
            });
    }

    fn library(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("library")
            .resizable(true)
            .default_width(306.0)
            .width_range(260.0..=420.0)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(18))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    eyebrow(ui, "01  /  YOUR LIBRARY");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(self.photos.len().to_string())
                                .color(ACCENT)
                                .size(11.0),
                        );
                    });
                });
                ui.add_space(12.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 38.0],
                        egui::Button::new("Open photo folder")
                            .fill(CARD)
                            .stroke(Stroke::new(1.0_f32, LINE)),
                    )
                    .clicked()
                {
                    self.pick_folder(ctx);
                }
                if let Some(folder) = self.folder.clone() {
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    folder.file_name().unwrap_or_default().to_string_lossy(),
                                )
                                .size(12.0)
                                .color(TEXT),
                            )
                            .truncate(),
                        )
                        .on_hover_text(folder.display().to_string());
                        if ui.small_button("Refresh").clicked() {
                            self.open_folder(folder, ctx);
                        }
                    });
                } else {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Your photos stay on this computer.")
                            .size(11.0)
                            .color(MUTED),
                    );
                }
                ui.add_space(16.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Search filenames...")
                        .desired_width(f32::INFINITY)
                        .margin(vec2(10.0, 9.0)),
                );
                ui.add_space(10.0);
                let previous_sort = (self.sort_order, self.sort_descending);
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("sort_order").width(115.0).selected_text(self.sort_order.label()).show_ui(ui, |ui| {
                        for order in [PhotoSort::DateTaken, PhotoSort::Filename, PhotoSort::Created, PhotoSort::Modified] {
                            ui.selectable_value(&mut self.sort_order, order, order.label());
                        }
                    }).response.on_hover_text("Date Taken uses the EXIF capture date in camera local time. Creation date uses the filesystem timestamp. Missing dates sort last.");
                    let direction = match (self.sort_order, self.sort_descending) {
                        (PhotoSort::Filename, false) => "A to Z",
                        (PhotoSort::Filename, true) => "Z to A",
                        (_, false) => "Oldest first",
                        (_, true) => "Newest first",
                    };
                    if ui.small_button(direction).clicked() { self.sort_descending = !self.sort_descending; }
                });
                if previous_sort != (self.sort_order, self.sort_descending) { self.sort_photos(); self.persist(); }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for (filter, label) in [
                        (LibraryFilter::All, "All"),
                        (LibraryFilter::Available, "Available"),
                        (LibraryFilter::Generated, "Generated"),
                    ] {
                        ui.selectable_value(&mut self.filter, filter, label);
                    }
                });
                ui.add_space(10.0);
                ui.separator();
                if self.scanning {
                    ui.add(
                        egui::ProgressBar::new(if self.scan_total == 0 {
                            0.0
                        } else {
                            self.photos.len() as f32 / self.scan_total as f32
                        })
                        .animate(true)
                        .text("Reading photo details"),
                    );
                }
                let search = self.search.to_lowercase();
                let indices: Vec<_> = self
                    .photos
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| {
                        let generated = self.history.generated(&p.stamp);
                        p.stamp.name().to_lowercase().contains(&search)
                            && match self.filter {
                                LibraryFilter::All => true,
                                LibraryFilter::Available => {
                                    !generated && p.dimensions[1] > p.dimensions[0]
                                }
                                LibraryFilter::Generated => generated,
                            }
                    })
                    .map(|(i, _)| i)
                    .collect();
                if indices.is_empty() && !self.scanning {
                    ui.add_space(35.0);
                    ui.label(
                        RichText::new(if self.folder.is_none() {
                            "A composition starts\nwith your photographs."
                        } else {
                            "No matching JPG files."
                        })
                        .size(17.0)
                        .color(MUTED),
                    );
                }
                let remaining = ui.available_height() - 38.0;
                egui::ScrollArea::vertical()
                    .id_salt("photos")
                    .max_height(remaining.max(80.0))
                    .auto_shrink([false, false])
                    .show_rows(ui, 82.0, indices.len(), |ui, range| {
                        for index in range {
                            let photo = &self.photos[indices[index]];
                            let stamp = photo.stamp.clone();
                            let dims = photo.dimensions;
                            self.request_image(&stamp, false);
                            let selected = self.selection.position(&stamp);
                            let generated = self.history.generated(&stamp);
                            let portrait = dims[1] > dims[0];
                            let broken = self.image_errors.get(&stamp.path);
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 76.0),
                                Sense::click(),
                            );
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::SelectableLabel,
                                    portrait && broken.is_none(),
                                    selected.is_some(),
                                    format!(
                                        "{}{}",
                                        stamp.name(),
                                        if generated {
                                            ", generated, reusable"
                                        } else {
                                            ""
                                        }
                                    ),
                                )
                            });
                            let fill = if selected.is_some() {
                                Color32::from_rgb(35, 57, 54)
                            } else if response.hovered() {
                                CARD
                            } else {
                                PANEL
                            };
                            ui.painter().rect_filled(rect, 8.0, fill);
                            if selected.is_some() {
                                ui.painter().rect_stroke(
                                    rect,
                                    8.0,
                                    Stroke::new(1.0_f32, ACCENT),
                                    StrokeKind::Inside,
                                );
                            }
                            let thumb_rect =
                                Rect::from_min_size(rect.min + vec2(8.0, 6.0), vec2(43.0, 64.0));
                            ui.painter().rect_filled(thumb_rect, 3.0, CARD);
                            if let Some(texture) = self.thumbs.get(&stamp.path) {
                                let fitted = fit_rect(thumb_rect, texture.size_vec2());
                                ui.painter().image(
                                    texture.id(),
                                    fitted,
                                    full_uv(),
                                    if generated {
                                        Color32::from_gray(95)
                                    } else {
                                        Color32::WHITE
                                    },
                                );
                            }
                            let color = if generated || !portrait {
                                MUTED.gamma_multiply(0.68)
                            } else {
                                TEXT
                            };
                            let name = stamp.name();
                            let available = rect.width() - 103.0;
                            let galley = ui.painter().layout(
                                name,
                                FontId::proportional(12.0),
                                color,
                                available,
                            );
                            ui.painter()
                                .galley(rect.min + vec2(62.0, 17.0), galley, color);
                            let detail = if broken.is_some() {
                                "Cannot load photo".into()
                            } else if !portrait {
                                "Landscape • unavailable".into()
                            } else if generated {
                                "Generated • reusable".into()
                            } else if self.history.was_added(&stamp) {
                                "Added previously".into()
                            } else {
                                format!("{} × {}", dims[0], dims[1])
                            };
                            ui.painter().text(
                                rect.min + vec2(62.0, 47.0),
                                Align2::LEFT_TOP,
                                detail,
                                FontId::proportional(10.0),
                                MUTED,
                            );
                            if let Some(slot) = selected {
                                let center = Pos2::new(rect.right() - 19.0, rect.center().y);
                                ui.painter().circle_filled(center, 10.0, ACCENT);
                                ui.painter().text(
                                    center,
                                    Align2::CENTER_CENTER,
                                    (slot + 1).to_string(),
                                    FontId::proportional(11.0),
                                    BG,
                                );
                            }
                            let response = response.on_hover_text(
                                broken
                                    .cloned()
                                    .unwrap_or_else(|| stamp.path.display().to_string()),
                            );
                            if response.clicked() && portrait && broken.is_none() {
                                self.toggle(&stamp);
                            }
                        }
                    });
                ui.add_space(8.0);
                let generated = self
                    .photos
                    .iter()
                    .filter(|p| self.history.generated(&p.stamp))
                    .count();
                ui.label(
                    RichText::new(format!(
                        "{generated} generated  /  {} in folder",
                        self.photos.len()
                    ))
                    .size(10.0)
                    .color(MUTED),
                );
                if !self.scan_errors.is_empty() {
                    ui.colored_label(
                        ERROR,
                        format!("{} unreadable files skipped", self.scan_errors.len()),
                    )
                    .on_hover_text(self.scan_errors.join("\n"));
                }
            });
    }

    fn export_panel(&mut self, ctx: &egui::Context) -> f32 {
        egui::SidePanel::right("export").resizable(false).exact_width(286.0).frame(egui::Frame::new().fill(PANEL).inner_margin(22)).show(ctx, |ui| {
            let settings_height = (ui.available_height() - 92.0).max(160.0);
            egui::ScrollArea::vertical().max_height(settings_height).auto_shrink([false, false]).show(ui, |ui| {
                eyebrow(ui, "03  /  THE FINISHING TOUCH");
                ui.add_space(18.0);
                ui.label(RichText::new("Made for the\nbig screen.").size(27.0).strong().color(TEXT));
                ui.add_space(10.0);
                ui.label(RichText::new("Your moments. One beautifully\nbalanced frame.").size(12.0).color(MUTED));
                ui.add_space(16.0);
                if ui.add_enabled(!self.exporting && self.defaults_error.is_none() && self.defaults_path.is_some(), egui::Button::new("Save as defaults")).on_hover_text("Save this layout and its settings for the next launch").clicked() { self.save_defaults(); }
                if let Some(path) = &self.defaults_path && ui.small_button("Copy config path").clicked() { ctx.copy_text(path.display().to_string()); }
                if let Some(error) = &self.defaults_error { ui.colored_label(ERROR, error); }
                if ui.add_enabled(!self.exporting, egui::Button::new("Reset to defaults")).on_hover_text("Reset gap, top/bottom margin, background, border color, style, width and output size limit").clicked() { self.reset_controls(); }
                ui.add_space(10.0);
                eyebrow(ui, "LAYOUT");
                let mut layout_mode = self.layout_mode;
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut layout_mode, LayoutMode::Two, "2-up");
                    ui.selectable_value(&mut layout_mode, LayoutMode::Three, "3-up");
                });
                if layout_mode != self.layout_mode { self.set_layout(layout_mode); }
                let previous_gap = self.separation;
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = (ui.available_width() - 110.0).clamp(60.0, 130.0);
                    ui.add(egui::Slider::new(&mut self.separation, 32..=self.layout_mode.max_gap()).text("Gap").suffix(" px").step_by(2.0));
                });
                ui.label(RichText::new("Space between portrait frames").size(10.0).color(MUTED));
                if previous_gap != self.separation { self.persist(); }
                if self.layout_mode == LayoutMode::Two {
                    ui.add_space(10.0);
                    let previous_margin = self.vertical_margin;
                    ui.label(RichText::new("Top / bottom margin").size(11.0).color(MUTED));
                    ui.scope(|ui| {
                        ui.spacing_mut().slider_width = (ui.available_width() - 130.0).clamp(60.0, 110.0);
                        ui.add(egui::Slider::new(&mut self.vertical_margin, 0..=crate::layout::MAX_VERTICAL_MARGIN).text("Margin").suffix(" px").step_by(2.0));
                    });
                    ui.label(RichText::new("Resizes both portraits proportionally").size(10.0).color(MUTED));
                    if previous_margin != self.vertical_margin { self.persist(); }
                }

                ui.add_space(16.0);
                info_row(ui, "RESOLUTION", "3840 × 2160");
                info_row(ui, "FORMAT", "JPG · 4:4:4 color");
                info_row(ui, "BORDER WIDTH", &format!("{} px", self.border_width));
                ui.add_space(18.0);
                ui.separator();
                ui.add_space(18.0);
                eyebrow(ui, "BACKGROUND");
                ui.add_space(8.0);
                let previous = (self.background, self.border_color);
                ui.horizontal(|ui| {
                    let mut rgb = self.background.rgb();
                    if ui.color_edit_button_srgb(&mut rgb).on_hover_text("Choose background color").changed() { self.background = Background::Custom(rgb); }
                    ui.label(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
                });
                ui.horizontal(|ui| {
                    if ui.small_button("Charcoal").clicked() { self.background = Background::Template; }
                    if ui.small_button("Black").clicked() { self.background = Background::Black; }
                });
                ui.add_space(14.0);
                eyebrow(ui, "BORDER COLOR");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut self.border_color).on_hover_text("Choose border color");
                    ui.label(format!("#{:02X}{:02X}{:02X}", self.border_color[0], self.border_color[1], self.border_color[2]));
                    if ui.small_button("White").clicked() { self.border_color = crate::layout::default_border_color(); }
                });
                if previous != (self.background, self.border_color) { self.persist(); }
                ui.add_space(12.0);
                let previous_border = (self.border_style, self.border_width);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Style").size(11.0).color(MUTED));
                    egui::ComboBox::from_id_salt("border_style").selected_text(self.border_style.label()).width(125.0).show_ui(ui, |ui| {
                        for style in BorderStyle::ALL { ui.selectable_value(&mut self.border_style, style, style.label()); }
                    });
                });
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = (ui.available_width() - 110.0).clamp(60.0, 130.0);
                    ui.add(egui::Slider::new(&mut self.border_width, crate::border::MIN_WIDTH..=crate::border::MAX_WIDTH).text("Width").suffix(" px"));
                });
                if previous_border != (self.border_style, self.border_width) { self.persist(); }
                ui.add_space(24.0);
                eyebrow(ui, "OUTPUT SIZE LIMIT");
                ui.add_space(7.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{:.1}", self.max_mb)).size(37.0).strong().color(TEXT));
                    ui.label(RichText::new("MB").size(14.0).color(MUTED));
                });
                let slider = ui.add(egui::Slider::new(&mut self.max_mb, MIN_MB..=MAX_MB).step_by(0.1).show_value(false));
                if slider.drag_stopped() || (slider.changed() && !slider.dragged()) { self.persist(); }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("1.5 MB").size(10.0).color(MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| { ui.label(RichText::new("10.5 MB").size(10.0).color(MUTED)); });
                });
                ui.add_space(10.0);
                ui.label(RichText::new("Best quality within your limit. Simple images may produce smaller files.").size(11.0).color(MUTED));
                ui.add_space(26.0);
                eyebrow(ui, "OUTPUT FOLDER");
                ui.add_space(7.0);
                if let Some(folder) = self.history.output_directory(self.folder.as_deref()) {
                    let path = folder.display().to_string();
                    ui.add(egui::Label::new(RichText::new(&path).size(11.0).color(TEXT)).truncate()).on_hover_text(path);
                } else {
                    ui.label(RichText::new("Choose a photo folder first").size(11.0).color(MUTED));
                }
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.exporting, egui::Button::new("Change folder")).clicked() { self.pick_output_folder(); }
                    if ui.add_enabled(self.history.output_folder.is_some() && !self.exporting, egui::Button::new("Use default")).clicked() {
                        self.history.output_folder = None;
                        self.persist();
                    }
                });
                ui.label(RichText::new(if self.history.output_folder.is_none() { "Default: output inside your photo folder" } else { "Custom folder, remembered between sessions" }).size(10.0).color(MUTED));
                ui.add_space(18.0);

                if let Some(path) = self.last_export.clone() {
                    egui::Frame::new().fill(CARD).corner_radius(8).inner_margin(12).show(ui, |ui| {
                        ui.colored_label(ACCENT, "Export saved");
                        ui.add(egui::Label::new(RichText::new(path.file_name().unwrap_or_default().to_string_lossy()).size(11.0)).wrap());
                        if ui.small_button("Open output folder").clicked() && let Err(error) = crate::desktop::open_output_folder(&path) { self.fail(format!("{error:#}")); }
                    });
                }
                if let Some(error) = &self.history_error {
                    ui.add_space(10.0);
                    ui.label(RichText::new("History needs attention").strong().color(ERROR));
                    ui.label(RichText::new(error).size(11.0).color(ERROR));
                    ui.label(RichText::new("Exports still work. Existing history is preserved. Close the app and repair or back up history.json before removing it.").size(10.0).color(MUTED));
                    if let Some(path) = &self.history_path && ui.small_button("Copy history path").clicked() { ctx.copy_text(path.display().to_string()); }
                }
                ui.add_space(24.0);
                ui.separator();
                ui.add_space(14.0);
                ui.label(RichText::new("CENTERED FOR YOUR TV").size(9.0).color(MUTED));
                ui.add_space(5.0);
                ui.label(RichText::new("Even spacing. Custom colors.\nNo stretching. No uploads.").size(11.0).color(MUTED));
            });
            ui.add_space(12.0);
                let ready = self.selection.count() == self.layout_mode.count() && !self.exporting;
                let button = egui::Button::new(RichText::new(if self.exporting { "Generating..." } else { "Generate 4K JPG" }).strong().size(14.0).color(BG)).fill(ACCENT).corner_radius(8);
                if ui.add_enabled_ui(ready, |ui| ui.add_sized([ui.available_width(), 48.0], button)).inner.clicked() { self.generate(ctx); }
                ui.add_space(9.0);
                ui.label(RichText::new(if self.selection.count() < self.layout_mode.count() { format!("Choose {} more photo{} to continue", self.layout_mode.count() - self.selection.count(), if self.selection.count() + 1 == self.layout_mode.count() { "" } else { "s" }) } else { "Confirm the filename in the Save dialog.".into() }).size(10.0).color(MUTED));

            ui.min_rect().width()
        }).inner
    }

    fn canvas(&mut self, ui: &mut Ui) -> Rect {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                eyebrow(ui, "02  /  YOUR COMPOSITION");
                ui.add_space(7.0);
                ui.label(
                    RichText::new("Find your balance.")
                        .size(25.0)
                        .strong()
                        .color(TEXT),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.selectable_value(&mut self.mode, CanvasMode::Crop, "Adjust crop");
                ui.selectable_value(&mut self.mode, CanvasMode::Arrange, "Arrange");
            });
        });
        ui.add_space(17.0);
        let available = ui.available_size();
        // Reserve space for the selected-photo inspector and slot controls.
        let max_height = (available.y - 270.0).max(175.0);
        let width = available.x.min(max_height * WIDTH as f32 / HEIGHT as f32);
        let size = vec2(width, width * HEIGHT as f32 / WIDTH as f32);
        let (_, area) = ui.allocate_space(vec2(available.x, size.y));
        let canvas = Rect::from_center_size(area.center(), size);
        let painter = ui.painter();
        painter.rect_filled(canvas.expand(5.0), 3.0, Color32::BLACK.gamma_multiply(0.35));
        painter.rect_filled(
            canvas,
            0.0,
            Color32::from_rgb(
                self.background.rgb()[0],
                self.background.rgb()[1],
                self.background.rgb()[2],
            ),
        );
        let scale = canvas.width() / WIDTH as f32;
        let mut targets = [Rect::NOTHING; 3];
        for (i, pixel) in self
            .layout_mode
            .frames_with_margin(self.separation, self.border_width, self.vertical_margin)
            .iter()
            .enumerate()
        {
            let outer = Rect::from_min_size(
                canvas.min + vec2(pixel.x as f32, pixel.y as f32) * scale,
                vec2(pixel.width as f32, pixel.height as f32) * scale,
            );
            targets[i] = outer;
            let inner = outer.shrink(self.border_width as f32 * scale);
            let response = ui.interact(outer, ui.id().with(("slot", i)), Sense::click_and_drag());
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    true,
                    self.selection.active == i,
                    format!(
                        "Canvas photo {}: {}",
                        i + 1,
                        self.selection.slots[i]
                            .as_ref()
                            .map_or("empty".into(), |p| p.file.name())
                    ),
                )
            });
            if response.clicked() {
                self.selection.active = i;
            }
            paint_preview_border(
                ui.painter(),
                outer,
                self.border_color,
                self.border_style,
                self.border_width,
                scale,
            );
            if let Some(placement) = &self.selection.slots[i] {
                let texture = self
                    .previews
                    .get(&placement.file.path)
                    .or_else(|| self.thumbs.get(&placement.file.path));
                if let Some(texture) = texture {
                    let [x, y, w, h] = placement.crop.source_rect(
                        [texture.size()[0] as u32, texture.size()[1] as u32],
                        [
                            pixel.width - self.border_width * 2,
                            pixel.height - self.border_width * 2,
                        ],
                    );
                    let uv = Rect::from_min_size(
                        egui::pos2(x / texture.size()[0] as f32, y / texture.size()[1] as f32),
                        vec2(w / texture.size()[0] as f32, h / texture.size()[1] as f32),
                    );
                    ui.painter().image(texture.id(), inner, uv, Color32::WHITE);
                } else {
                    ui.painter().rect_filled(inner, 0.0, CARD);
                    ui.painter().text(
                        inner.center(),
                        Align2::CENTER_CENTER,
                        "Loading...",
                        FontId::proportional(11.0),
                        MUTED,
                    );
                }
            } else {
                ui.painter()
                    .rect_filled(inner, 0.0, Color32::from_rgb(39, 44, 48));
                ui.painter().text(
                    inner.center() - vec2(0.0, 13.0),
                    Align2::CENTER_CENTER,
                    format!("0{}", i + 1),
                    FontId::proportional(31.0),
                    MUTED.gamma_multiply(0.55),
                );
                ui.painter().text(
                    inner.center() + vec2(0.0, 19.0),
                    Align2::CENTER_CENTER,
                    "Choose a photo",
                    FontId::proportional(10.0),
                    MUTED,
                );
            }
            if self.selection.active == i && self.selection.slots[i].is_some() {
                ui.painter().rect_stroke(
                    outer.expand(3.0),
                    0.0,
                    Stroke::new(1.5_f32, ACCENT),
                    StrokeKind::Outside,
                );
            }
            if response.drag_started() && self.selection.slots[i].is_some() {
                self.selection.active = i;
                if self.mode == CanvasMode::Arrange {
                    self.dragging = Some(i);
                } else {
                    self.crop_start = self.selection.slots[i].as_ref().map(|p| p.crop);
                }
            }
            if self.mode == CanvasMode::Crop && response.dragged() {
                let dimensions = self.selection.slots[i]
                    .as_ref()
                    .and_then(|s| self.photos.iter().find(|p| p.stamp == s.file))
                    .map(|p| p.dimensions);
                if let (Some(start), Some(placement), Some(dimensions)) = (
                    self.crop_start,
                    self.selection.slots[i].as_mut(),
                    dimensions,
                ) {
                    let [_, _, crop_w, crop_h] = start.source_rect(
                        dimensions,
                        [
                            pixel.width - self.border_width * 2,
                            pixel.height - self.border_width * 2,
                        ],
                    );
                    // The crop is anchored at pointer-down, so use the complete gesture.
                    // A per-frame delta would snap back when the pointer pauses.
                    let delta = response.total_drag_delta().unwrap_or_default();
                    let overflow_x = dimensions[0] as f32 - crop_w;
                    let overflow_y = dimensions[1] as f32 - crop_h;
                    if overflow_x > 0.5 {
                        placement.crop.x = (start.x
                            - delta.x * crop_w / inner.width() / overflow_x)
                            .clamp(0.0, 1.0);
                    }
                    if overflow_y > 0.5 {
                        placement.crop.y = (start.y
                            - delta.y * crop_h / inner.height() / overflow_y)
                            .clamp(0.0, 1.0);
                    }
                }
            }
            response.on_hover_cursor(if self.mode == CanvasMode::Arrange {
                egui::CursorIcon::Grab
            } else {
                egui::CursorIcon::Move
            });
        }
        if let Some(from) = self.dragging {
            if let Some(pointer) = ui.ctx().pointer_interact_pos() {
                let to = targets.iter().position(|r| r.contains(pointer));
                if let Some(to) = to {
                    ui.painter().rect_stroke(
                        targets[to].expand(5.0),
                        0.0,
                        Stroke::new(2.0_f32, ACCENT),
                        StrokeKind::Outside,
                    );
                }
                ui.painter().rect_filled(
                    Rect::from_center_size(pointer + vec2(0.0, -26.0), vec2(140.0, 27.0)),
                    6.0,
                    ACCENT,
                );
                ui.painter().text(
                    pointer + vec2(0.0, -26.0),
                    Align2::CENTER_CENTER,
                    format!("Move photo {} here", from + 1),
                    FontId::proportional(11.0),
                    BG,
                );
                if ui.input(|i| i.pointer.any_released()) {
                    if let Some(to) = to {
                        self.selection.swap(from, to);
                    }
                    self.dragging = None;
                }
            }
            if !ui.input(|i| i.pointer.any_down()) {
                self.dragging = None;
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.crop_start = None;
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if self.mode == CanvasMode::Arrange {
                    "Drag photos between frames to reorder"
                } else {
                    "Drag inside a photo to adjust its crop. Zoom below for more room."
                })
                .size(11.0)
                .color(MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("3840 × 2160  /  16:9")
                        .size(10.0)
                        .color(MUTED),
                );
            });
        });
        ui.add_space(16.0);
        self.slots(ui);
        ui.add_space(12.0);
        self.inspector(ui);
        canvas
    }

    fn slots(&mut self, ui: &mut Ui) {
        let count = self.layout_mode.count();
        let width = (ui.available_width() - (count - 1) as f32 * ui.spacing().item_spacing.x)
            / count as f32;
        ui.horizontal(|ui| {
            for i in 0..count {
                let selected = self.selection.active == i;
                let (rect, response) = ui.allocate_exact_size(vec2(width, 69.0), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    8.0,
                    if selected {
                        Color32::from_rgb(31, 48, 46)
                    } else {
                        CARD
                    },
                );
                ui.painter().rect_stroke(
                    rect,
                    8.0,
                    Stroke::new(
                        1.0_f32,
                        if selected {
                            ACCENT.gamma_multiply(0.5)
                        } else {
                            LINE
                        },
                    ),
                    StrokeKind::Inside,
                );
                let text_x = if let Some(placement) = &self.selection.slots[i] {
                    if let Some(texture) = self
                        .thumbs
                        .get(&placement.file.path)
                        .or_else(|| self.previews.get(&placement.file.path))
                    {
                        let thumb =
                            Rect::from_min_size(rect.min + vec2(9.0, 8.0), vec2(32.0, 52.0));
                        ui.painter().image(
                            texture.id(),
                            fit_rect(thumb, texture.size_vec2()),
                            full_uv(),
                            Color32::WHITE,
                        );
                    }
                    50.0
                } else {
                    13.0
                };
                ui.painter().text(
                    rect.min + vec2(text_x, 14.0),
                    Align2::LEFT_TOP,
                    format!(
                        "0{}  /  {}",
                        i + 1,
                        if count == 2 {
                            ["LEFT", "RIGHT"][i]
                        } else {
                            ["LEFT", "CENTER", "RIGHT"][i]
                        }
                    ),
                    FontId::proportional(9.0),
                    if selected { ACCENT } else { MUTED },
                );
                let name = self.selection.slots[i]
                    .as_ref()
                    .map_or("Empty slot".into(), |p| p.file.name());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        true,
                        selected,
                        format!("Select slot {}: {name}", i + 1),
                    )
                });
                let galley = ui.painter().layout(
                    name,
                    FontId::proportional(10.0),
                    TEXT,
                    (width - text_x - 25.0).max(20.0),
                );
                ui.painter()
                    .galley(rect.min + vec2(text_x, 34.0), galley, TEXT);
                if response.clicked() {
                    self.selection.active = i;
                }
                if self.selection.slots[i].is_some() {
                    let close = Rect::from_center_size(
                        egui::pos2(rect.right() - 13.0, rect.top() + 14.0),
                        vec2(20.0, 20.0),
                    );
                    let response = ui
                        .interact(close, ui.id().with(("remove", i)), Sense::click())
                        .on_hover_text("Remove photo from this slot");
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            format!("Remove photo {}", i + 1),
                        )
                    });
                    ui.painter().text(
                        close.center(),
                        Align2::CENTER_CENTER,
                        "×",
                        FontId::proportional(16.0),
                        MUTED,
                    );
                    if response.clicked() {
                        self.selection.slots[i] = None;
                    }
                }
            }
        });
    }

    fn inspector(&mut self, ui: &mut Ui) {
        let i = self.selection.active;
        egui::Frame::new()
            .fill(PANEL)
            .corner_radius(8)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 330.0).clamp(60.0, 220.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("PHOTO {}", i + 1))
                            .size(10.0)
                            .strong()
                            .color(ACCENT),
                    );
                    if let Some(placement) = self.selection.slots[i].as_mut() {
                        ui.label(RichText::new("Zoom").size(11.0).color(MUTED));
                        ui.add(
                            egui::Slider::new(&mut placement.crop.zoom, 1.0..=3.0)
                                .suffix("×")
                                .fixed_decimals(2),
                        );
                        if ui.small_button("Reset crop").clicked() {
                            placement.crop = Crop::default();
                        }
                    } else {
                        ui.label(
                            RichText::new("Select a portrait from your library")
                                .size(11.0)
                                .color(MUTED),
                        );
                    }
                    if ui
                        .add_enabled(i > 0, egui::Button::new("<"))
                        .on_hover_text("Move slot left")
                        .clicked()
                    {
                        self.selection.swap(i, i.saturating_sub(1));
                    }
                    if ui
                        .add_enabled(i + 1 < self.layout_mode.count(), egui::Button::new(">"))
                        .on_hover_text("Move slot right")
                        .clicked()
                    {
                        self.selection.swap(i, i + 1);
                    }
                });
            });
    }

    fn history_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_history;
        egui::Window::new("Your creative history")
            .open(&mut open)
            .default_width(690.0)
            .default_height(470.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "{} exports  /  {} different photos added",
                        self.history.exports.len(),
                        self.history.additions.len()
                    ))
                    .size(12.0)
                    .color(MUTED),
                );
                ui.add_space(12.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.history.exports.is_empty() {
                        ui.label("Your generated compositions will appear here.");
                    }
                    for record in self.history.exports.iter().rev().take(100) {
                        egui::Frame::new()
                            .fill(CARD)
                            .corner_radius(8)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(
                                            record
                                                .summary
                                                .path
                                                .file_name()
                                                .unwrap_or_default()
                                                .to_string_lossy(),
                                        )
                                        .strong(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.2} MB · Q{}",
                                                record.summary.bytes as f64 / 1_000_000.0,
                                                record.summary.quality
                                            ))
                                            .color(ACCENT)
                                            .size(11.0),
                                        );
                                    });
                                });
                                ui.label(
                                    RichText::new(
                                        record
                                            .composition
                                            .placements
                                            .iter()
                                            .map(|p| p.file.name())
                                            .collect::<Vec<_>>()
                                            .join("   /   "),
                                    )
                                    .size(11.0)
                                    .color(MUTED),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(record.summary.path.display().to_string())
                                            .size(10.0)
                                            .color(MUTED),
                                    )
                                    .wrap(),
                                );
                                if ui.small_button("Copy path").clicked() {
                                    ctx.copy_text(record.summary.path.display().to_string());
                                }
                            });
                        ui.add_space(8.0);
                    }
                    ui.add_space(14.0);
                    ui.collapsing("Photos added to compositions", |ui| {
                        for addition in self.history.additions.iter().rev().take(200) {
                            ui.label(format!(
                                "{}  ·  added {} time(s)",
                                addition.file.name(),
                                addition.count
                            ));
                        }
                    });
                });
            });
        self.show_history = open;
    }
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll(ctx);
        if self.exporting && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.status = "Please wait for the export to finish before closing the app.".into();
        }
        if !self.exporting
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O))
        {
            self.pick_folder(ctx);
        }
        if !self.exporting
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter))
            && self.selection.count() == self.layout_mode.count()
        {
            self.generate(ctx);
        }
        self.top_bar(ctx);
        self.status_bar(ctx);
        self.library(ctx);
        self.export_panel(ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(28, 24)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.canvas(ui);
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} OF {} PHOTOS SELECTED",
                                    self.selection.count(),
                                    self.layout_mode.count()
                                ))
                                .size(10.0)
                                .color(MUTED),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Clear selection").clicked() {
                                    self.selection = Selection::default();
                                }
                            });
                        });
                    });
            });
        if self.show_history {
            self.history_window(ctx);
        }
        if self.exporting {
            egui::Window::new("Creating your composition")
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Rendering at 4K and finding the best JPEG quality...");
                    });
                    ui.label(
                        RichText::new("Keep the app open until the export finishes.")
                            .size(11.0)
                            .color(MUTED),
                    );
                });
        }
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist();
    }
}

fn eyebrow(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(10.0).strong().color(MUTED));
}
fn pill(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.3)))
        .corner_radius(5)
        .inner_margin(egui::Margin::symmetric(9, 6))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.0).strong().color(color));
        });
}
fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(9.0).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(11.0).color(TEXT));
        });
    });
    ui.add_space(7.0);
}
fn full_uv() -> Rect {
    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}
fn fit_rect(container: Rect, size: Vec2) -> Rect {
    let scale = (container.width() / size.x).min(container.height() / size.y);
    Rect::from_center_size(container.center(), size * scale)
}
fn configure(ctx: &egui::Context) {
    let mut style = egui::Style {
        visuals: egui::Visuals::dark(),
        ..Default::default()
    };
    style.visuals.panel_fill = PANEL;
    style.visuals.window_fill = PANEL;
    style.visuals.extreme_bg_color = BG;
    style.visuals.faint_bg_color = CARD;
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.selection.bg_fill = Color32::from_rgb(42, 80, 69);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    style.visuals.widgets.inactive.weak_bg_fill = CARD;
    style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 59, 65);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(45, 79, 70);
    style.spacing.item_spacing = vec2(10.0, 6.0);
    style.spacing.button_padding = vec2(11.0, 7.0);
    style.spacing.slider_width = 220.0;
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, FontId::proportional(12.0));
    ctx.set_style(style);
}

pub fn app_icon() -> egui::IconData {
    let mut rgba = vec![0u8; 64 * 64 * 4];
    for y in 0..64 {
        for x in 0..64 {
            let index = (y * 64 + x) * 4;
            let stripe = (12..52).contains(&x) && (13..51).contains(&y) && (x - 12) % 14 < 10;
            rgba[index..index + 4].copy_from_slice(if stripe {
                &[113, 226, 194, 255]
            } else {
                &[17, 20, 25, 255]
            });
        }
    }
    egui::IconData {
        rgba,
        width: 64,
        height: 64,
    }
}

fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.0, color);
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;

fn paint_preview_border(
    painter: &egui::Painter,
    outer: Rect,
    color: [u8; 3],
    style: BorderStyle,
    width: u32,
    scale: f32,
) {
    let mut mesh = egui::Mesh::default();
    for depth in 0..width {
        let a = outer.shrink(depth as f32 * scale);
        let b = a.shrink(scale);
        let faces = [
            [a.left_top(), a.right_top(), b.right_top(), b.left_top()],
            [a.left_bottom(), a.left_top(), b.left_top(), b.left_bottom()],
            [
                a.right_bottom(),
                a.left_bottom(),
                b.left_bottom(),
                b.right_bottom(),
            ],
            [
                a.right_top(),
                a.right_bottom(),
                b.right_bottom(),
                b.right_top(),
            ],
        ];
        for (points, rgb) in faces
            .into_iter()
            .zip(style.ring_colors(color, depth, width))
        {
            let index = mesh.vertices.len() as u32;
            for point in points {
                mesh.colored_vertex(point, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
            }
            mesh.add_triangle(index, index + 1, index + 2);
            mesh.add_triangle(index, index + 2, index + 3);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}
