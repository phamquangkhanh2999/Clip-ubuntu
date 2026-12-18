use std::collections::HashMap;
use std::fs;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, Frame,
    Key, Layout, Margin, Modifiers, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2,
};

use crate::clipboard::{copy_image_as_file, copy_item, copy_text};
use crate::ocr::{run_ocr, OcrResult};
use crate::store::{
    classify_text, format_bytes, hash_bytes, history_path, now_unix, relative_time_vi, ClipItem,
    ClipKind, HistoryStore,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterTab {
    All,
    Pinned,
    Text,
    Link,
    Image,
    File,
}

impl FilterTab {
    const ALL_TABS: [FilterTab; 6] = [
        Self::All,
        Self::Pinned,
        Self::Text,
        Self::Link,
        Self::Image,
        Self::File,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "Tất cả",
            Self::Pinned => "Ghim",
            Self::Text => "Text",
            Self::Link => "Link",
            Self::Image => "Ảnh",
            Self::File => "File",
        }
    }

    fn matches(self, item: &ClipItem) -> bool {
        match self {
            // "Tất cả" shows recent history only (pinned items live cleanly in "Ghim")
            Self::All => !item.pinned,
            Self::Pinned => item.pinned,
            Self::Text => !item.pinned && matches!(item.kind, ClipKind::Text | ClipKind::Ocr),
            Self::Link => !item.pinned && item.kind == ClipKind::Link,
            Self::Image => !item.pinned && item.kind == ClipKind::Image,
            Self::File => !item.pinned && item.kind == ClipKind::File,
        }
    }
}

struct Palette {
    shell_bg: Color32,
    shell_border: Color32,
    input_bg: Color32,
    card_bg: Color32,
    card_hover: Color32,
    card_border: Color32,
    card_border_sel: Color32,
    pill_active_bg: Color32,
    pill_active_border: Color32,
    pill_idle_bg: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    danger: Color32,
    warn: Color32,
}

impl Palette {
    fn dark() -> Self {
        Self {
            shell_bg: Color32::from_rgba_unmultiplied(30, 28, 44, 248),
            shell_border: Color32::from_rgb(96, 92, 134),
            input_bg: Color32::from_rgb(22, 20, 34),
            card_bg: Color32::from_rgb(43, 41, 61),
            card_hover: Color32::from_rgb(57, 54, 82),
            card_border: Color32::from_rgb(68, 65, 96),
            card_border_sel: Color32::from_rgb(186, 180, 240),
            pill_active_bg: Color32::from_rgb(76, 72, 110),
            pill_active_border: Color32::from_rgb(198, 194, 242),
            pill_idle_bg: Color32::from_rgb(38, 36, 55),
            text: Color32::from_rgb(242, 243, 250),
            muted: Color32::from_rgb(158, 162, 192),
            accent: Color32::from_rgb(138, 130, 248),
            danger: Color32::from_rgb(248, 113, 113),
            warn: Color32::from_rgb(251, 191, 36),
        }
    }

    fn light() -> Self {
        Self {
            shell_bg: Color32::from_rgba_unmultiplied(245, 246, 252, 250),
            shell_border: Color32::from_rgb(185, 190, 218),
            input_bg: Color32::from_rgb(255, 255, 255),
            card_bg: Color32::from_rgb(255, 255, 255),
            card_hover: Color32::from_rgb(238, 239, 254),
            card_border: Color32::from_rgb(220, 223, 238),
            card_border_sel: Color32::from_rgb(108, 102, 240),
            pill_active_bg: Color32::from_rgb(108, 102, 240),
            pill_active_border: Color32::from_rgb(90, 84, 225),
            pill_idle_bg: Color32::from_rgb(232, 234, 246),
            text: Color32::from_rgb(24, 26, 40),
            muted: Color32::from_rgb(102, 108, 136),
            accent: Color32::from_rgb(99, 102, 241),
            danger: Color32::from_rgb(220, 38, 38),
            warn: Color32::from_rgb(217, 119, 6),
        }
    }
}

#[derive(Clone, Copy)]
enum VectorIcon {
    Search,
    Pin { filled: bool },
    Trash,
    Pause,
    Play,
    Sun,
    Moon,
    Close,
    Clear,
    Zoom,
    Plus,
}

fn draw_vector_icon(painter: &egui::Painter, rect: Rect, icon: VectorIcon, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.36;
    let st = Stroke::new(1.5_f32, color);

    match icon {
        VectorIcon::Search | VectorIcon::Zoom => {
            let center = Pos2::new(c.x - r * 0.18, c.y - r * 0.18);
            painter.circle_stroke(center, r * 0.68, st);
            let p1 = Pos2::new(center.x + r * 0.48, center.y + r * 0.48);
            let p2 = Pos2::new(c.x + r * 0.85, c.y + r * 0.85);
            painter.line_segment([p1, p2], Stroke::new(1.7_f32, color));
        }
        VectorIcon::Pin { filled } => {
            let head = Rect::from_center_size(
                Pos2::new(c.x, c.y - r * 0.35),
                Vec2::new(r * 1.1, r * 0.55),
            );
            if filled {
                painter.rect_filled(head, CornerRadius::same(2), color);
            } else {
                painter.rect_stroke(head, CornerRadius::same(2), st, StrokeKind::Inside);
            }
            painter.line_segment(
                [Pos2::new(c.x - r * 0.75, c.y + r * 0.15), Pos2::new(c.x + r * 0.75, c.y + r * 0.15)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y + r * 0.15), Pos2::new(c.x, c.y + r * 0.95)],
                st,
            );
        }
        VectorIcon::Trash => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.85, c.y - r * 0.55), Pos2::new(c.x + r * 0.85, c.y - r * 0.55)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.35, c.y - r * 0.85), Pos2::new(c.x + r * 0.35, c.y - r * 0.85)],
                st,
            );
            let body = Rect::from_min_max(
                Pos2::new(c.x - r * 0.62, c.y - r * 0.55),
                Pos2::new(c.x + r * 0.62, c.y + r * 0.85),
            );
            painter.rect_stroke(body, CornerRadius::same(2), st, StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(c.x - r * 0.22, c.y - r * 0.2), Pos2::new(c.x - r * 0.22, c.y + r * 0.55)],
                Stroke::new(1.2_f32, color),
            );
            painter.line_segment(
                [Pos2::new(c.x + r * 0.22, c.y - r * 0.2), Pos2::new(c.x + r * 0.22, c.y + r * 0.55)],
                Stroke::new(1.2_f32, color),
            );
        }
        VectorIcon::Pause => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.36, c.y - r * 0.7), Pos2::new(c.x - r * 0.36, c.y + r * 0.7)],
                Stroke::new(2.0_f32, color),
            );
            painter.line_segment(
                [Pos2::new(c.x + r * 0.36, c.y - r * 0.7), Pos2::new(c.x + r * 0.36, c.y + r * 0.7)],
                Stroke::new(2.0_f32, color),
            );
        }
        VectorIcon::Play => {
            let pts = vec![
                Pos2::new(c.x - r * 0.45, c.y - r * 0.72),
                Pos2::new(c.x + r * 0.75, c.y),
                Pos2::new(c.x - r * 0.45, c.y + r * 0.72),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        VectorIcon::Sun => {
            painter.circle_stroke(c, r * 0.46, st);
            for k in 0..8 {
                let ang = (k as f32) * std::f32::consts::FRAC_PI_4;
                let p1 = Pos2::new(c.x + ang.cos() * r * 0.68, c.y + ang.sin() * r * 0.68);
                let p2 = Pos2::new(c.x + ang.cos() * r * 0.96, c.y + ang.sin() * r * 0.96);
                painter.line_segment([p1, p2], Stroke::new(1.3_f32, color));
            }
        }
        VectorIcon::Moon => {
            painter.circle_stroke(c, r * 0.72, st);
            painter.circle_filled(
                Pos2::new(c.x + r * 0.34, c.y - r * 0.25),
                r * 0.56,
                Color32::from_rgb(38, 36, 55),
            );
        }
        VectorIcon::Close => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.62, c.y - r * 0.62), Pos2::new(c.x + r * 0.62, c.y + r * 0.62)],
                Stroke::new(1.6_f32, color),
            );
            painter.line_segment(
                [Pos2::new(c.x + r * 0.62, c.y - r * 0.62), Pos2::new(c.x - r * 0.62, c.y + r * 0.62)],
                Stroke::new(1.6_f32, color),
            );
        }
        VectorIcon::Clear => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.75, c.y - r * 0.45), Pos2::new(c.x + r * 0.75, c.y - r * 0.45)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.55, c.y), Pos2::new(c.x + r * 0.55, c.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.3, c.y + r * 0.45), Pos2::new(c.x + r * 0.3, c.y + r * 0.45)],
                st,
            );
        }
        VectorIcon::Plus => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.65, c.y), Pos2::new(c.x + r * 0.65, c.y)],
                Stroke::new(1.8_f32, color),
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - r * 0.65), Pos2::new(c.x, c.y + r * 0.65)],
                Stroke::new(1.8_f32, color),
            );
        }
    }
}

fn icon_button(
    ui: &mut egui::Ui,
    icon: VectorIcon,
    color: Color32,
    hover_bg: Color32,
    size: f32,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same((size * 0.35) as u8), hover_bg);
        }
        draw_vector_icon(ui.painter(), rect, icon, color);
    }
    resp.on_hover_text(tooltip)
}

struct ImagePreviewModal {
    item: ClipItem,
    zoom: f32,
    ocr_loading: bool,
    ocr_result: Option<Result<OcrResult, String>>,
    ocr_rx: Option<Receiver<Result<OcrResult, String>>>,
}

impl ImagePreviewModal {
    fn open(item: ClipItem, ctx: egui::Context) -> Self {
        let mut modal = Self {
            item,
            zoom: 1.0,
            ocr_loading: false,
            ocr_result: None,
            ocr_rx: None,
        };
        modal.start_ocr(ctx);
        modal
    }

    fn start_ocr(&mut self, ctx: egui::Context) {
        let Some(path) = self.item.image_path.clone() else {
            self.ocr_result = Some(Err("Không tìm thấy file ảnh.".to_string()));
            return;
        };
        self.ocr_loading = true;
        self.ocr_result = None;
        let (tx, rx) = mpsc::channel();
        self.ocr_rx = Some(rx);
        thread::spawn(move || {
            let res = run_ocr(&path);
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.ocr_rx {
            if let Ok(res) = rx.try_recv() {
                self.ocr_loading = false;
                self.ocr_rx = None;
                self.ocr_result = Some(res);
            }
        }
    }
}

pub struct ClipRsApp {
    store: HistoryStore,
    last_mtime: Option<SystemTime>,
    last_poll: Instant,
    opened_at: Instant,
    seen_focused: bool,
    search_query: String,
    active_tab: FilterTab,
    selected_idx: usize,
    dark_mode: bool,
    search_focused_once: bool,
    textures: HashMap<String, TextureHandle>,
    toast: Option<(String, Instant)>,
    preview_modal: Option<ImagePreviewModal>,
    add_modal_open: bool,
    add_snippet_text: String,
}

impl ClipRsApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_vietnamese_fonts(&cc.egui_ctx);
        let _ = crate::clipboard::capture_once();
        let store = HistoryStore::load();
        let last_mtime = history_mtime();
        Self {
            store,
            last_mtime,
            last_poll: Instant::now(),
            opened_at: Instant::now(),
            seen_focused: false,
            search_query: String::new(),
            active_tab: FilterTab::All,
            selected_idx: 0,
            dark_mode: true,
            search_focused_once: false,
            textures: HashMap::new(),
            toast: None,
            preview_modal: None,
            add_modal_open: false,
            add_snippet_text: String::new(),
        }
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn reload_if_changed(&mut self) {
        if self.last_poll.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_poll = Instant::now();
        let current = history_mtime();
        if current != self.last_mtime {
            self.last_mtime = current;
            self.store = HistoryStore::load();
        }
    }

    fn filtered_indices(&self) -> Vec<usize> {
        let q = self.search_query.trim().to_ascii_lowercase();
        self.store
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| self.active_tab.matches(item))
            .filter(|(_, item)| {
                if q.is_empty() {
                    return true;
                }
                item.text.to_ascii_lowercase().contains(&q)
                    || item.source_label.to_ascii_lowercase().contains(&q)
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    fn ensure_texture(&mut self, ctx: &egui::Context, item: &ClipItem) -> Option<TextureHandle> {
        let path = item.image_path.as_ref()?;
        if let Some(tex) = self.textures.get(path) {
            return Some(tex.clone());
        }
        let bytes = fs::read(path).ok()?;
        let dyn_img = image::load_from_memory(&bytes).ok()?;
        let rgba = dyn_img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let handle = ctx.load_texture(path, color_img, TextureOptions::LINEAR);
        self.textures.insert(path.clone(), handle.clone());
        Some(handle)
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context, filtered: &[usize]) {
        if self.add_modal_open {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.add_modal_open = false;
            }
            return;
        }

        if self.preview_modal.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.preview_modal = None;
            }
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if filtered.is_empty() {
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
            self.selected_idx = (self.selected_idx + 1).min(filtered.len() - 1);
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
            self.selected_idx = self.selected_idx.saturating_sub(1);
        }

        let digit_keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ];
        for (slot, &key) in digit_keys.iter().enumerate() {
            if ctx.input(|i| i.modifiers.alt && i.key_pressed(key)) {
                if let Some(&store_idx) = filtered.get(slot) {
                    let item = self.store.items[store_idx].clone();
                    if copy_item(&item, false).is_ok() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    return;
                }
            }
        }

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::P)) {
            if let Some(&store_idx) = filtered.get(self.selected_idx) {
                let id = self.store.items[store_idx].id.clone();
                self.store.toggle_pin(&id);
                let _ = self.store.save();
            }
        }

        let (enter_plain, enter_normal) = ctx.input(|i| {
            let pressed = i.key_pressed(Key::Enter);
            (
                pressed && i.modifiers.matches_exact(Modifiers::SHIFT),
                pressed && i.modifiers.is_none(),
            )
        });
        if enter_plain || enter_normal {
            if let Some(&store_idx) = filtered.get(self.selected_idx) {
                let item = self.store.items[store_idx].clone();
                if copy_item(&item, enter_plain).is_ok() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}

impl eframe::App for ClipRsApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let is_focused = ctx.input(|i| i.focused);
        if is_focused {
            self.seen_focused = true;
        } else if self.seen_focused
            && self.opened_at.elapsed() > Duration::from_millis(350)
            && self.preview_modal.is_none()
            && !self.add_modal_open
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        self.reload_if_changed();
        if let Some(modal) = &mut self.preview_modal {
            modal.poll();
        }
        ctx.request_repaint_after(Duration::from_millis(500));

        let p = if self.dark_mode {
            Palette::dark()
        } else {
            Palette::light()
        };
        apply_visuals(ctx, self.dark_mode, &p);

        let filtered = self.filtered_indices();
        if !filtered.is_empty() && self.selected_idx >= filtered.len() {
            self.selected_idx = filtered.len() - 1;
        }
        self.handle_shortcuts(ctx, &filtered);

        // Frameless rounded glassmorphic shell
        egui::CentralPanel::default()
            .frame(Frame::new().fill(Color32::TRANSPARENT).inner_margin(Margin::same(4)))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.shell_bg)
                    .stroke(Stroke::new(1.5_f32, p.shell_border))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());

                        if self.preview_modal.is_some() {
                            self.render_image_modal(ui, ctx, &p);
                            return;
                        }

                        // Easy-to-grab top drag handle bar
                        let (drag_rect, drag_resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 16.0),
                            Sense::drag(),
                        );
                        if ui.is_rect_visible(drag_rect) {
                            let pill = Rect::from_center_size(
                                Pos2::new(drag_rect.center().x, drag_rect.center().y - 2.0),
                                Vec2::new(42.0, 4.0),
                            );
                            let bar_col = if drag_resp.hovered() || drag_resp.dragged() {
                                p.card_border_sel
                            } else {
                                p.card_border
                            };
                            ui.painter().rect_filled(pill, CornerRadius::same(2), bar_col);
                        }
                        if drag_resp.drag_started() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        drag_resp.on_hover_text("Kéo để di chuyển cửa sổ");

                        self.render_top_bar(ui, ctx, &p);
                        ui.add_space(10.0);
                        self.render_filter_pills(ui, &p);

                        if self.add_modal_open {
                            ui.add_space(10.0);
                            self.render_add_snippet_box(ui, &p);
                        }

                        if let Some((msg, at)) = &self.toast {
                            if at.elapsed() < Duration::from_secs(3) {
                                ui.add_space(8.0);
                                Frame::new()
                                    .fill(p.card_hover)
                                    .stroke(Stroke::new(1.0_f32, p.card_border_sel))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(12, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(RichText::new(msg).size(12.0).color(p.text));
                                    });
                            }
                        }

                        ui.add_space(10.0);

                        // Cards area (leaving space for footer)
                        let cards_h = (ui.available_height() - 32.0).max(160.0);
                        ui.allocate_ui(Vec2::new(ui.available_width(), cards_h), |ui| {
                            self.render_cards(ui, ctx, &p, &filtered);
                        });

                        ui.add_space(6.0);
                        // Centered footer shortcuts bar (matching Image 2)
                        ui.with_layout(Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                            ui.label(
                                RichText::new("Enter Copy  •  Shift+Enter Plain  •  Alt+1–9  •  Ctrl+P Ghim  •  Esc")
                                    .size(11.5)
                                    .color(p.muted),
                            );
                        });
                    });
            });
    }
}

impl ClipRsApp {
    fn render_top_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        ui.horizontal(|ui| {
            // Pill search box with crisp vector search icon
            let search_box_w = (ui.available_width() - 126.0).max(170.0);
            Frame::new()
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.card_border))
                .corner_radius(CornerRadius::same(18))
                .inner_margin(Margin::symmetric(12, 5))
                .show(ui, |ui| {
                    ui.set_width(search_box_w - 24.0);
                    ui.horizontal(|ui| {
                        let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        draw_vector_icon(ui.painter(), icon_rect, VectorIcon::Search, p.muted);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.search_query)
                                .frame(false)
                                .desired_width(ui.available_width())
                                .hint_text(RichText::new("Tìm kiếm...").color(p.muted)),
                        );
                        if !self.search_focused_once {
                            resp.request_focus();
                            self.search_focused_once = true;
                        }
                    });
                });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                if icon_button(ui, VectorIcon::Close, p.muted, p.card_hover, 28.0, "Đóng (Esc)").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }

                let theme_icon = if self.dark_mode {
                    VectorIcon::Sun
                } else {
                    VectorIcon::Moon
                };
                if icon_button(ui, theme_icon, p.text, p.card_hover, 28.0, "Đổi Sáng / Tối").clicked() {
                    self.dark_mode = !self.dark_mode;
                }

                let (pause_icon, pause_col, pause_tip) = if self.store.paused {
                    (VectorIcon::Play, p.warn, "Đang tạm dừng — Bấm để tiếp tục ghi")
                } else {
                    (VectorIcon::Pause, p.text, "Tạm dừng ghi (Chế độ riêng tư)")
                };
                if icon_button(ui, pause_icon, pause_col, p.card_hover, 28.0, pause_tip).clicked() {
                    self.store.paused = !self.store.paused;
                    let _ = self.store.save();
                    self.set_toast(if self.store.paused {
                        "Đã bật chế độ riêng tư (tạm dừng ghi)."
                    } else {
                        "Đã tiếp tục ghi lịch sử clipboard."
                    });
                }

                if icon_button(ui, VectorIcon::Clear, p.muted, p.card_hover, 28.0, "Dọn mục chưa ghim").clicked() {
                    self.store.clear_unpinned();
                    let _ = self.store.save();
                    self.set_toast("Đã dọn các mục chưa ghim.");
                }
            });
        });
    }

    fn render_filter_pills(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let pinned_count = self.store.items.iter().filter(|i| i.pinned).count();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for tab in FilterTab::ALL_TABS {
                let active = self.active_tab == tab;
                let fill = if active { p.pill_active_bg } else { Color32::TRANSPARENT };
                let stroke = if active {
                    Stroke::new(1.2_f32, p.pill_active_border)
                } else {
                    Stroke::NONE
                };
                let text_col = if active { Color32::WHITE } else { p.muted };
                let label = if tab == FilterTab::Pinned && pinned_count > 0 {
                    format!("Ghim ({pinned_count})")
                } else {
                    tab.label().to_string()
                };

                let btn = egui::Button::new(RichText::new(label).size(12.5).color(text_col))
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(16))
                    .min_size(Vec2::new(44.0, 28.0));
                if ui.add(btn).clicked() {
                    self.active_tab = tab;
                    self.selected_idx = 0;
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                if ui.is_rect_visible(rect) {
                    let bg = if resp.hovered() || self.add_modal_open {
                        p.pill_active_bg
                    } else {
                        p.pill_idle_bg
                    };
                    ui.painter().circle(rect.center(), 13.0, bg, Stroke::new(1.0_f32, p.card_border));
                    draw_vector_icon(ui.painter(), rect, VectorIcon::Plus, p.text);
                }
                if resp.on_hover_text("Thêm mục ghim nhanh").clicked() {
                    self.add_modal_open = !self.add_modal_open;
                }
            });
        });
    }

    fn render_add_snippet_box(&mut self, ui: &mut egui::Ui, p: &Palette) {
        Frame::new()
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.card_border_sel))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Thêm mục ghim nhanh (lệnh SSH, email, đoạn văn mẫu...)")
                        .size(12.0)
                        .color(p.muted),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.add_snippet_text)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Lưu & Ghim").size(12.5).color(Color32::WHITE))
                                .fill(p.accent)
                                .corner_radius(CornerRadius::same(14)),
                        )
                        .clicked()
                    {
                        let txt = self.add_snippet_text.trim().to_string();
                        if !txt.is_empty() {
                            let item = ClipItem {
                                id: format!("manual-{}", hash_bytes(txt.as_bytes())),
                                kind: classify_text(&txt),
                                byte_size: txt.len() as u64,
                                text: txt,
                                image_path: None,
                                image_width: None,
                                image_height: None,
                                source_label: "Đã ghim".to_string(),
                                pinned: true,
                                created_at: now_unix(),
                            };
                            self.store.upsert(item);
                            let _ = self.store.save();
                            self.add_snippet_text.clear();
                            self.add_modal_open = false;
                            self.set_toast("Đã thêm và ghim mục mới.");
                        }
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Hủy").size(12.5))
                                .corner_radius(CornerRadius::same(14)),
                        )
                        .clicked()
                    {
                        self.add_modal_open = false;
                    }
                });
            });
    }

    fn render_cards(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        p: &Palette,
        filtered: &[usize],
    ) {
        if filtered.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Chưa có mục nào — thử copy text hoặc chụp ảnh màn hình!")
                        .size(13.0)
                        .color(p.muted),
                );
            });
            return;
        }

        let now = now_unix();
        let mut action_copy: Option<ClipItem> = None;
        let mut action_pin: Option<String> = None;
        let mut action_delete: Option<String> = None;
        let mut action_preview: Option<ClipItem> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;

            for (vis_idx, &store_idx) in filtered.iter().enumerate() {
                let item = self.store.items[store_idx].clone();
                let selected = vis_idx == self.selected_idx;

                let tex = if item.kind == ClipKind::Image {
                    self.ensure_texture(ctx, &item)
                } else {
                    None
                };

                let bg = if selected { p.card_hover } else { p.card_bg };
                let stroke = Stroke::new(
                    if selected { 1.4_f32 } else { 1.0_f32 },
                    if selected { p.card_border_sel } else { p.card_border },
                );

                let frame_resp = Frame::new()
                    .fill(bg)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(13, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        if item.kind == ClipKind::Image {
                            ui.horizontal(|ui| {
                                if let Some(handle) = &tex {
                                    let thumb = egui::Image::new(handle)
                                        .fit_to_exact_size(Vec2::new(86.0, 50.0))
                                        .corner_radius(CornerRadius::same(8));
                                    if ui
                                        .add(thumb.sense(Sense::click()))
                                        .on_hover_text("Xem ảnh & quét OCR")
                                        .clicked()
                                    {
                                        action_preview = Some(item.clone());
                                    }
                                }
                                ui.add_space(6.0);

                                ui.vertical(|ui| {
                                    let title = match (item.image_width, item.image_height) {
                                        (Some(w), Some(h)) => {
                                            format!("Ảnh {w}×{h} • {}", format_bytes(item.byte_size))
                                        }
                                        _ => format!("Ảnh • {}", format_bytes(item.byte_size)),
                                    };
                                    ui.label(RichText::new(title).size(13.5).strong().color(p.text));
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        let meta = format!(
                                            "{} • {}",
                                            item.source_label,
                                            relative_time_vi(item.created_at, now)
                                        );
                                        ui.label(RichText::new(meta).size(11.5).color(p.muted));

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            if icon_button(ui, VectorIcon::Trash, p.muted, p.shell_bg, 22.0, "Xóa").clicked() {
                                                action_delete = Some(item.id.clone());
                                            }
                                            let pin_col = if item.pinned { p.accent } else { p.muted };
                                            if icon_button(
                                                ui,
                                                VectorIcon::Pin { filled: item.pinned },
                                                pin_col,
                                                p.shell_bg,
                                                22.0,
                                                "Ghim / Bỏ ghim",
                                            )
                                            .clicked()
                                            {
                                                action_pin = Some(item.id.clone());
                                            }
                                            if icon_button(ui, VectorIcon::Zoom, p.text, p.shell_bg, 22.0, "Phóng to & OCR").clicked() {
                                                action_preview = Some(item.clone());
                                            }
                                            if vis_idx < 9 {
                                                ui.label(
                                                    RichText::new(format!("Alt+{}", vis_idx + 1))
                                                        .size(11.0)
                                                        .color(p.muted),
                                                );
                                            }
                                        });
                                    });
                                });
                            });
                        } else {
                            let preview_text = single_line_preview(&item.text, 92);
                            let label_resp = ui.add(
                                egui::Label::new(
                                    RichText::new(preview_text).size(13.2).color(p.text),
                                )
                                .sense(Sense::click()),
                            );
                            if label_resp.clicked() {
                                self.selected_idx = vis_idx;
                                action_copy = Some(item.clone());
                            }

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let meta = format!(
                                    "{} • {}",
                                    if item.pinned {
                                        "Đã ghim"
                                    } else {
                                        item.kind.label()
                                    },
                                    relative_time_vi(item.created_at, now)
                                );
                                ui.label(RichText::new(meta).size(11.5).color(p.muted));

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if icon_button(ui, VectorIcon::Trash, p.muted, p.shell_bg, 22.0, "Xóa").clicked() {
                                        action_delete = Some(item.id.clone());
                                    }
                                    let pin_col = if item.pinned { p.accent } else { p.muted };
                                    if icon_button(
                                        ui,
                                        VectorIcon::Pin { filled: item.pinned },
                                        pin_col,
                                        p.shell_bg,
                                        22.0,
                                        "Ghim / Bỏ ghim",
                                    )
                                    .clicked()
                                    {
                                        action_pin = Some(item.id.clone());
                                    }
                                    if vis_idx < 9 {
                                        ui.label(
                                            RichText::new(format!("Alt+{}", vis_idx + 1))
                                                .size(11.0)
                                                .color(p.muted),
                                        );
                                    }
                                });
                            });
                        }
                    })
                    .response;

                if action_pin.is_none()
                    && action_delete.is_none()
                    && action_preview.is_none()
                    && frame_resp.interact(Sense::click()).clicked()
                {
                    self.selected_idx = vis_idx;
                    action_copy = Some(item);
                }
            }
        });

        let mut did_button_action = false;
        if let Some(id) = action_pin {
            self.store.toggle_pin(&id);
            let _ = self.store.save();
            did_button_action = true;
        }
        if let Some(id) = action_delete {
            self.store.delete(&id);
            let _ = self.store.save();
            did_button_action = true;
        }
        if let Some(item) = action_preview {
            self.preview_modal = Some(ImagePreviewModal::open(item, ctx.clone()));
            did_button_action = true;
        }
        if !did_button_action {
            if let Some(item) = action_copy {
                if copy_item(&item, false).is_ok() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn render_image_modal(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, p: &Palette) {
        let Some(modal_item) = self.preview_modal.as_ref().map(|m| m.item.clone()) else {
            return;
        };
        let tex = self.ensure_texture(ctx, &modal_item);

        let mut close_modal = false;
        let mut rescan = false;
        let mut copied_msg: Option<String> = None;
        let mut save_ocr_text: Option<String> = None;

        if let Some(modal) = &mut self.preview_modal {
            ui.horizontal(|ui| {
                let info = match (modal.item.image_width, modal.item.image_height) {
                    (Some(w), Some(h)) => {
                        format!("{w}×{h} • {}", format_bytes(modal.item.byte_size))
                    }
                    _ => format_bytes(modal.item.byte_size),
                };
                ui.label(RichText::new(info).size(13.0).strong().color(p.text));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Đóng").size(12.0))
                                .fill(p.pill_idle_bg)
                                .stroke(Stroke::new(1.0_f32, p.card_border))
                                .corner_radius(CornerRadius::same(14)),
                        )
                        .clicked()
                    {
                        close_modal = true;
                    }

                    if ui
                        .add(
                            egui::Button::new(RichText::new("Copy File").size(12.0))
                                .fill(p.pill_idle_bg)
                                .stroke(Stroke::new(1.0_f32, p.card_border))
                                .corner_radius(CornerRadius::same(14)),
                        )
                        .clicked()
                    {
                        if let Some(path) = &modal.item.image_path {
                            match copy_image_as_file(path) {
                                Ok(()) => copied_msg = Some("Đã copy ảnh dạng File!".into()),
                                Err(e) => copied_msg = Some(e),
                            }
                        }
                    }

                    if ui
                        .add_enabled(
                            !modal.ocr_loading,
                            egui::Button::new(RichText::new("Quét lại").size(12.0))
                                .fill(p.pill_active_bg)
                                .stroke(Stroke::new(1.0_f32, p.pill_active_border))
                                .corner_radius(CornerRadius::same(14)),
                        )
                        .clicked()
                    {
                        rescan = true;
                    }

                    if ui.small_button("+").clicked() {
                        modal.zoom = (modal.zoom + 0.25).min(3.0);
                    }
                    ui.label(
                        RichText::new(format!("{:.0}%", modal.zoom * 100.0))
                            .size(12.0)
                            .color(p.text),
                    );
                    if ui.small_button("−").clicked() {
                        modal.zoom = (modal.zoom - 0.25).max(0.25);
                    }
                });
            });

            ui.add_space(10.0);

            let canvas_h = (ui.available_height() - 44.0).max(200.0);
            Frame::new()
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.card_border))
                .corner_radius(CornerRadius::same(12))
                .show(ui, |ui| {
                    ui.set_min_height(canvas_h);
                    egui::ScrollArea::both().max_height(canvas_h).show(ui, |ui| {
                        if let Some(handle) = &tex {
                            let img_size = handle.size_vec2();
                            let fit_scale = ((ui.available_width() - 16.0) / img_size.x)
                                .min((canvas_h - 16.0) / img_size.y)
                                .min(1.0);
                            let scale = fit_scale * modal.zoom;
                            let display_size = img_size * scale;

                            let (rect, _) = ui.allocate_exact_size(display_size, Sense::hover());
                            ui.painter().image(
                                handle.id(),
                                rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );

                            if let Some(Ok(ocr)) = &modal.ocr_result {
                                for line in &ocr.lines {
                                    let box_rect = Rect::from_min_size(
                                        Pos2::new(
                                            rect.min.x + line.x * scale,
                                            rect.min.y + line.y * scale,
                                        ),
                                        Vec2::new(line.w * scale, line.h * scale),
                                    );
                                    let resp = ui
                                        .interact(
                                            box_rect,
                                            ui.id().with((&line.text, line.x as i32, line.y as i32)),
                                            Sense::click(),
                                        )
                                        .on_hover_text(format!("Bấm để copy:\n{}", line.text));
                                    let fill = if resp.hovered() {
                                        Color32::from_rgba_unmultiplied(138, 130, 248, 110)
                                    } else {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
                                    };
                                    let stroke_c = if resp.hovered() {
                                        Color32::from_rgb(198, 194, 255)
                                    } else {
                                        Color32::from_rgba_unmultiplied(200, 200, 255, 85)
                                    };
                                    ui.painter().rect(
                                        box_rect,
                                        CornerRadius::same(3),
                                        fill,
                                        Stroke::new(1.0_f32, stroke_c),
                                        StrokeKind::Inside,
                                    );
                                    if resp.clicked() && copy_text(&line.text).is_ok() {
                                        copied_msg = Some(format!(
                                            "Đã copy: {}",
                                            single_line_preview(&line.text, 55)
                                        ));
                                    }
                                }
                            }
                        }
                    });
                });

            ui.add_space(10.0);

            ui.horizontal(|ui| {
                if modal.ocr_loading {
                    ui.spinner();
                    ui.label(RichText::new("Đang quét chữ OCR...").size(12.0).color(p.muted));
                } else if let Some(Ok(ocr)) = &modal.ocr_result {
                    ui.label(
                        RichText::new(format!(
                            "OCR ({}, {} dòng): bấm từng dòng chữ trên ảnh để copy",
                            ocr.lang,
                            ocr.lines.len()
                        ))
                        .size(12.0)
                        .color(p.muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                !ocr.full_text.trim().is_empty(),
                                egui::Button::new(
                                    RichText::new("Copy tất cả").size(12.5).color(Color32::WHITE),
                                )
                                .fill(p.accent)
                                .corner_radius(CornerRadius::same(14)),
                            )
                            .clicked()
                        {
                            if copy_text(&ocr.full_text).is_ok() {
                                save_ocr_text = Some(ocr.full_text.clone());
                                copied_msg = Some("Đã copy toàn bộ chữ OCR!".into());
                            }
                        }
                    });
                } else if let Some(Err(err)) = &modal.ocr_result {
                    ui.label(RichText::new(err).size(11.5).color(p.danger));
                }
            });

            if rescan {
                modal.start_ocr(ctx.clone());
            }
        }

        if let Some(ocr_text) = save_ocr_text {
            let item = ClipItem {
                id: format!("ocr-{}", hash_bytes(ocr_text.as_bytes())),
                kind: ClipKind::Ocr,
                byte_size: ocr_text.len() as u64,
                text: ocr_text,
                image_path: None,
                image_width: None,
                image_height: None,
                source_label: "OCR từ ảnh".to_string(),
                pinned: false,
                created_at: now_unix(),
            };
            self.store.upsert(item);
            let _ = self.store.save();
        }
        if let Some(msg) = copied_msg {
            self.set_toast(msg);
        }
        if close_modal {
            self.preview_modal = None;
        }
    }
}

fn single_line_preview(text: &str, max_chars: usize) -> String {
    let compact: String = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = String::new();
    for (idx, ch) in compact.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn history_mtime() -> Option<SystemTime> {
    fs::metadata(history_path()).ok()?.modified().ok()
}

fn apply_visuals(ctx: &egui::Context, dark: bool, p: &Palette) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_fill = p.pill_idle_bg;
    visuals.widgets.hovered.bg_fill = p.card_hover;
    visuals.widgets.active.bg_fill = p.pill_active_bg;
    ctx.set_visuals(visuals);
}

fn configure_vietnamese_fonts(ctx: &egui::Context) {
    let candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    ];
    let mut fonts = FontDefinitions::default();
    for path in candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert("vn_sans".to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "vn_sans".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

pub fn run_gui() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Clip-RS")
            .with_inner_size([460.0, 620.0])
            .with_min_inner_size([400.0, 480.0])
            .with_position([48.0, 72.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_taskbar(false)
            .with_always_on_top(),
        ..Default::default()
    };

    eframe::run_native(
        "Clip-RS",
        options,
        Box::new(|cc| Ok(Box::new(ClipRsApp::new(cc)))),
    )
    .map_err(|e| format!("Không mở được cửa sổ Clip-RS: {e}"))
}
