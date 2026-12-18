use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, ContentFit, CssProvider, Entry,
    EventControllerKey, GestureClick, Label, Orientation, Picture, PolicyType, PropagationPhase,
    ScrolledWindow, Stack, StackTransitionType, TextView, WindowHandle,
};

use crate::clipboard::{copy_image_as_file, copy_item};
use crate::store::{
    classify_text, format_bytes, hash_bytes, now_unix, relative_time_vi, ClipItem, ClipKind,
    HistoryStore,
};

const DARK_CSS: &str = r#"
window {
    background-color: #1b1a28;
    color: #f1f3fa;
    border: 1px solid #49456b;
    border-radius: 14px;
}
.top-handle {
    padding: 12px 14px 6px 14px;
}
.search-entry {
    background-color: #13121e;
    color: #f1f3fa;
    border: 1px solid #3d3a5c;
    border-radius: 18px;
    padding: 6px 14px;
    min-height: 22px;
    caret-color: #9b94ff;
}
.search-entry:focus {
    border-color: #8a82f8;
}
.icon-btn {
    background: transparent;
    color: #c5c8e2;
    border: none;
    border-radius: 8px;
    padding: 4px 6px;
    min-width: 28px;
    min-height: 28px;
}
.icon-btn:hover {
    background-color: #312f4a;
    color: #ffffff;
}
.icon-btn.active-warn {
    color: #fbbf24;
}
.icon-btn.pinned {
    color: #9b94ff;
}
.pill-btn {
    background: transparent;
    color: #a6aac8;
    border: 1px solid transparent;
    border-radius: 16px;
    padding: 4px 12px;
    font-size: 12.5px;
    min-height: 26px;
}
.pill-btn:hover {
    background-color: #2b2940;
    color: #f1f3fa;
}
.pill-btn.active {
    background-color: #46426a;
    color: #ffffff;
    border-color: #a6a0e6;
}
.clip-card {
    background-color: #262438;
    border: 1px solid #3c3957;
    border-radius: 12px;
    padding: 10px 12px;
}
.clip-card:hover {
    background-color: #302d47;
    border-color: #5c5785;
}
.clip-card.selected {
    background-color: #363352;
    border-color: #9c95f0;
}
.card-title {
    color: #f2f4fb;
    font-size: 13px;
}
.card-meta {
    color: #9a9fc0;
    font-size: 11px;
}
.footer-bar {
    padding: 8px 14px 10px 14px;
    border-top: 1px solid #2e2c44;
    color: #8f94b5;
    font-size: 11px;
}
.primary-btn {
    background-color: #7c73f0;
    color: #ffffff;
    border: none;
    border-radius: 14px;
    padding: 5px 14px;
    font-weight: 600;
}
.primary-btn:hover {
    background-color: #8f87f8;
}
.secondary-btn {
    background-color: #2e2c45;
    color: #e2e4f4;
    border: 1px solid #484469;
    border-radius: 14px;
    padding: 5px 12px;
}
.secondary-btn:hover {
    background-color: #3b3857;
}
.add-box {
    background-color: #232134;
    border: 1px solid #595485;
    border-radius: 12px;
    padding: 10px 12px;
}
textview, textview text {
    background-color: #161524;
    color: #f1f3fa;
}
.thumb-pic {
    border-radius: 6px;
}
"#;

const LIGHT_CSS: &str = r#"
window {
    background-color: #f4f5fb;
    color: #1a1c2b;
    border: 1px solid #c6cadf;
    border-radius: 14px;
}
.top-handle {
    padding: 12px 14px 6px 14px;
}
.search-entry {
    background-color: #ffffff;
    color: #1a1c2b;
    border: 1px solid #cfd3e6;
    border-radius: 18px;
    padding: 6px 14px;
    min-height: 22px;
}
.search-entry:focus {
    border-color: #6366f1;
}
.icon-btn {
    background: transparent;
    color: #4b5170;
    border: none;
    border-radius: 8px;
    padding: 4px 6px;
    min-width: 28px;
    min-height: 28px;
}
.icon-btn:hover {
    background-color: #e4e6f4;
    color: #1a1c2b;
}
.icon-btn.active-warn {
    color: #d97706;
}
.icon-btn.pinned {
    color: #4f46e5;
}
.pill-btn {
    background: transparent;
    color: #5a6080;
    border: 1px solid transparent;
    border-radius: 16px;
    padding: 4px 12px;
    font-size: 12.5px;
    min-height: 26px;
}
.pill-btn:hover {
    background-color: #e6e8f5;
    color: #1a1c2b;
}
.pill-btn.active {
    background-color: #6366f1;
    color: #ffffff;
    border-color: #4f46e5;
}
.clip-card {
    background-color: #ffffff;
    border: 1px solid #dcdfee;
    border-radius: 12px;
    padding: 10px 12px;
}
.clip-card:hover {
    background-color: #f0f1fc;
    border-color: #a5b4fc;
}
.clip-card.selected {
    background-color: #e8e9fe;
    border-color: #6366f1;
}
.card-title {
    color: #1a1c2b;
    font-size: 13px;
}
.card-meta {
    color: #666c8a;
    font-size: 11px;
}
.footer-bar {
    padding: 8px 14px 10px 14px;
    border-top: 1px solid #dcdfee;
    color: #666c8a;
    font-size: 11px;
}
.primary-btn {
    background-color: #6366f1;
    color: #ffffff;
    border: none;
    border-radius: 14px;
    padding: 5px 14px;
    font-weight: 600;
}
.secondary-btn {
    background-color: #e6e8f5;
    color: #1a1c2b;
    border: 1px solid #cfd3e6;
    border-radius: 14px;
    padding: 5px 12px;
}
.add-box {
    background-color: #ffffff;
    border: 1px solid #a5b4fc;
    border-radius: 12px;
    padding: 10px 12px;
}
textview, textview text {
    background-color: #f8f9fd;
    color: #1a1c2b;
}
"#;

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
    const ALL: [FilterTab; 6] = [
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
            Self::All => !item.pinned,
            Self::Pinned => item.pinned,
            Self::Text => !item.pinned && item.kind == ClipKind::Text,
            Self::Link => !item.pinned && item.kind == ClipKind::Link,
            Self::Image => !item.pinned && item.kind == ClipKind::Image,
            Self::File => !item.pinned && item.kind == ClipKind::File,
        }
    }
}

struct AppState {
    store: HistoryStore,
    active_tab: FilterTab,
    search_query: String,
    selected_idx: usize,
    dark_mode: bool,
    filtered_ids: Vec<String>,
    preview_item: Option<ClipItem>,
}

struct UiRefs {
    window: ApplicationWindow,
    css_provider: CssProvider,
    stack: Stack,
    search_entry: Entry,
    cards_box: GtkBox,
    tab_buttons: Vec<(FilterTab, Button)>,
    pause_btn: Button,
    theme_btn: Button,
    add_box: GtkBox,
    add_text: TextView,
    preview_title: Label,
    preview_picture: Picture,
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

fn rebuild_list(state: &Rc<RefCell<AppState>>, ui: &Rc<UiRefs>) {
    // Clear existing cards cleanly
    while let Some(child) = ui.cards_box.first_child() {
        ui.cards_box.remove(&child);
    }

    let (items, active_tab, selected_idx, pinned_count, paused) = {
        let mut st = state.borrow_mut();
        let q = st.search_query.trim().to_ascii_lowercase();
        let matched: Vec<ClipItem> = st
            .store
            .items
            .iter()
            .filter(|item| st.active_tab.matches(item))
            .filter(|item| {
                q.is_empty()
                    || item.text.to_ascii_lowercase().contains(&q)
                    || item.source_label.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        if !matched.is_empty() && st.selected_idx >= matched.len() {
            st.selected_idx = matched.len() - 1;
        }
        st.filtered_ids = matched.iter().map(|i| i.id.clone()).collect();
        let pinned_count = st.store.items.iter().filter(|i| i.pinned).count();
        (
            matched,
            st.active_tab,
            st.selected_idx,
            pinned_count,
            st.store.paused,
        )
    };

    // Update pill labels and active state
    for (tab, btn) in &ui.tab_buttons {
        if *tab == FilterTab::Pinned && pinned_count > 0 {
            btn.set_label(&format!("Ghim ({pinned_count})"));
        } else {
            btn.set_label(tab.label());
        }
        if *tab == active_tab {
            btn.add_css_class("active");
        } else {
            btn.remove_css_class("active");
        }
    }

    // Update pause button visual
    if paused {
        ui.pause_btn.set_icon_name("media-playback-start-symbolic");
        ui.pause_btn.add_css_class("active-warn");
        ui.pause_btn
            .set_tooltip_text(Some("Đang tạm dừng — Bấm để tiếp tục ghi"));
    } else {
        ui.pause_btn.set_icon_name("media-playback-pause-symbolic");
        ui.pause_btn.remove_css_class("active-warn");
        ui.pause_btn
            .set_tooltip_text(Some("Tạm dừng ghi (Chế độ riêng tư)"));
    }

    if items.is_empty() {
        let empty = Label::new(Some("Chưa có mục nào trong tab này."));
        empty.add_css_class("card-meta");
        empty.set_margin_top(48);
        ui.cards_box.append(&empty);
        return;
    }

    let now = now_unix();

    for (vis_idx, item) in items.into_iter().enumerate() {
        let card = GtkBox::new(Orientation::Horizontal, 10);
        card.add_css_class("clip-card");
        if vis_idx == selected_idx {
            card.add_css_class("selected");
        }

        // Left clickable content area (separated from right action buttons so Pin/Delete never trigger copy!)
        let content_area = GtkBox::new(Orientation::Horizontal, 10);
        content_area.set_hexpand(true);

        if item.kind == ClipKind::Image {
            if let Some(path) = &item.image_path {
                let pic = Picture::for_filename(path);
                pic.add_css_class("thumb-pic");
                pic.set_size_request(82, 48);
                pic.set_content_fit(ContentFit::Cover);
                content_area.append(&pic);
            }
        }

        let text_col = GtkBox::new(Orientation::Vertical, 4);
        text_col.set_hexpand(true);
        text_col.set_valign(Align::Center);

        let title_str = if item.kind == ClipKind::Image {
            match (item.image_width, item.image_height) {
                (Some(w), Some(h)) => format!("Ảnh {w}×{h} • {}", format_bytes(item.byte_size)),
                _ => format!("Ảnh • {}", format_bytes(item.byte_size)),
            }
        } else {
            single_line_preview(&item.text, 74)
        };
        let title_lbl = Label::new(Some(&title_str));
        title_lbl.add_css_class("card-title");
        title_lbl.set_halign(Align::Start);
        title_lbl.set_xalign(0.0);
        title_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let meta_str = format!(
            "{} • {}",
            if item.pinned {
                "Đã ghim"
            } else {
                item.kind.label()
            },
            relative_time_vi(item.created_at, now)
        );
        let meta_lbl = Label::new(Some(&meta_str));
        meta_lbl.add_css_class("card-meta");
        meta_lbl.set_halign(Align::Start);
        meta_lbl.set_xalign(0.0);

        text_col.append(&title_lbl);
        text_col.append(&meta_lbl);
        content_area.append(&text_col);

        // Click on content_area copies & closes
        let click = GestureClick::new();
        let item_copy = item.clone();
        let win_clone = ui.window.clone();
        click.connect_released(move |_, _, _, _| {
            if copy_item(&item_copy, false).is_ok() {
                win_clone.close();
            }
        });
        content_area.add_controller(click);
        card.append(&content_area);

        // Right action buttons box (completely independent of content_area click!)
        let actions = GtkBox::new(Orientation::Horizontal, 2);
        actions.set_valign(Align::Center);

        if vis_idx < 9 {
            let hint = Label::new(Some(&format!("Alt+{}", vis_idx + 1)));
            hint.add_css_class("card-meta");
            hint.set_margin_end(4);
            actions.append(&hint);
        }

        if item.kind == ClipKind::Image {
            let zoom_btn = Button::from_icon_name("system-search-symbolic");
            zoom_btn.add_css_class("icon-btn");
            zoom_btn.set_tooltip_text(Some("Xem ảnh phóng to"));
            let st_c = Rc::clone(state);
            let ui_c = Rc::clone(ui);
            let item_p = item.clone();
            zoom_btn.connect_clicked(move |_| {
                let info = match (item_p.image_width, item_p.image_height) {
                    (Some(w), Some(h)) => {
                        format!("{w}×{h} • {}", format_bytes(item_p.byte_size))
                    }
                    _ => format_bytes(item_p.byte_size),
                };
                ui_c.preview_title.set_text(&info);
                if let Some(path) = &item_p.image_path {
                    ui_c.preview_picture.set_filename(Some(path));
                }
                st_c.borrow_mut().preview_item = Some(item_p.clone());
                ui_c.stack.set_visible_child_name("preview");
            });
            actions.append(&zoom_btn);
        }

        let pin_btn = Button::from_icon_name("view-pin-symbolic");
        pin_btn.add_css_class("icon-btn");
        if item.pinned {
            pin_btn.add_css_class("pinned");
        }
        pin_btn.set_tooltip_text(Some(if item.pinned { "Bỏ ghim" } else { "Ghim" }));
        {
            let st_c = Rc::clone(state);
            let ui_c = Rc::clone(ui);
            let id = item.id.clone();
            pin_btn.connect_clicked(move |_| {
                {
                    let mut st = st_c.borrow_mut();
                    st.store.toggle_pin(&id);
                    let _ = st.store.save();
                }
                rebuild_list(&st_c, &ui_c);
            });
        }
        actions.append(&pin_btn);

        let del_btn = Button::from_icon_name("user-trash-symbolic");
        del_btn.add_css_class("icon-btn");
        del_btn.set_tooltip_text(Some("Xóa mục này"));
        {
            let st_c = Rc::clone(state);
            let ui_c = Rc::clone(ui);
            let id = item.id.clone();
            del_btn.connect_clicked(move |_| {
                {
                    let mut st = st_c.borrow_mut();
                    st.store.delete(&id);
                    let _ = st.store.save();
                }
                rebuild_list(&st_c, &ui_c);
            });
        }
        actions.append(&del_btn);

        card.append(&actions);
        ui.cards_box.append(&card);
    }
}

pub fn run_gui(start_hidden: bool) -> Result<(), String> {
    let app = Application::builder()
        .application_id("dev.cliprs.app")
        .build();

    let instance_slot: Rc<RefCell<Option<(Rc<RefCell<AppState>>, Rc<UiRefs>, gio::ApplicationHoldGuard)>>> =
        Rc::new(RefCell::new(None));
    let first_hidden = Rc::new(RefCell::new(start_hidden));

    app.connect_activate(move |app| {
        let mut slot = instance_slot.borrow_mut();
        if let Some((state, ui, _hold)) = slot.as_ref() {
            if ui.window.is_visible() {
                ui.window.set_visible(false);
            } else {
                {
                    let mut st = state.borrow_mut();
                    st.store = HistoryStore::load();
                    st.search_query.clear();
                    st.selected_idx = 0;
                    st.preview_item = None;
                }
                ui.search_entry.set_text("");
                ui.add_box.set_visible(false);
                ui.stack.set_visible_child_name("list");
                rebuild_list(state, ui);
                ui.window.set_visible(true);
                ui.window.present();
                ui.search_entry.grab_focus();
            }
            return;
        }

        let hold = app.hold();
        let (state, ui) = build_window(app);
        let hide_initially = {
            let mut flag = first_hidden.borrow_mut();
            let v = *flag;
            *flag = false;
            v
        };
        if !hide_initially {
            ui.window.set_visible(true);
            ui.window.present();
            ui.search_entry.grab_focus();
        }
        *slot = Some((state, ui, hold));
    });

    app.run_with_args::<&str>(&[]);
    Ok(())
}

fn build_window(app: &Application) -> (Rc<RefCell<AppState>>, Rc<UiRefs>) {
    let css_provider = CssProvider::new();
    css_provider.load_from_string(DARK_CSS);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css_provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Clip-RS")
        .default_width(450)
        .default_height(590)
        .decorated(false)
        .resizable(true)
        .build();

    window.connect_close_request(|w| {
        w.set_visible(false);
        glib::Propagation::Stop
    });

    let state = Rc::new(RefCell::new(AppState {
        store: HistoryStore::load(),
        active_tab: FilterTab::All,
        search_query: String::new(),
        selected_idx: 0,
        dark_mode: true,
        filtered_ids: Vec::new(),
        preview_item: None,
    }));

    let stack = Stack::new();
    stack.set_transition_type(StackTransitionType::Crossfade);
    stack.set_transition_duration(120);

    // ===== PAGE 1: MAIN LIST VIEW =====
    let root = GtkBox::new(Orientation::Vertical, 0);

    // Native GTK4 WindowHandle: drag anywhere on top header bar natively on Wayland!
    let top_handle = WindowHandle::new();
    let top_bar = GtkBox::new(Orientation::Horizontal, 6);
    top_bar.add_css_class("top-handle");

    let search_entry = Entry::new();
    search_entry.add_css_class("search-entry");
    search_entry.set_placeholder_text(Some("Tìm kiếm..."));
    search_entry.set_hexpand(true);
    top_bar.append(&search_entry);

    let clear_btn = Button::from_icon_name("edit-clear-all-symbolic");
    clear_btn.add_css_class("icon-btn");
    clear_btn.set_tooltip_text(Some("Dọn tất cả mục chưa ghim"));
    top_bar.append(&clear_btn);

    let pause_btn = Button::from_icon_name("media-playback-pause-symbolic");
    pause_btn.add_css_class("icon-btn");
    top_bar.append(&pause_btn);

    let theme_btn = Button::from_icon_name("weather-clear-symbolic");
    theme_btn.add_css_class("icon-btn");
    theme_btn.set_tooltip_text(Some("Đổi Sáng / Tối"));
    top_bar.append(&theme_btn);

    let close_btn = Button::from_icon_name("window-close-symbolic");
    close_btn.add_css_class("icon-btn");
    close_btn.set_tooltip_text(Some("Đóng (Esc)"));
    top_bar.append(&close_btn);

    top_handle.set_child(Some(&top_bar));
    root.append(&top_handle);

    // Filter pills row
    let pills_row = GtkBox::new(Orientation::Horizontal, 4);
    pills_row.set_margin_start(14);
    pills_row.set_margin_end(14);
    pills_row.set_margin_top(4);
    pills_row.set_margin_bottom(8);

    let mut tab_buttons = Vec::new();
    for tab in FilterTab::ALL {
        let btn = Button::with_label(tab.label());
        btn.add_css_class("pill-btn");
        pills_row.append(&btn);
        tab_buttons.push((tab, btn));
    }

    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    pills_row.append(&spacer);

    let add_btn = Button::from_icon_name("list-add-symbolic");
    add_btn.add_css_class("icon-btn");
    add_btn.set_tooltip_text(Some("Thêm mục ghim nhanh"));
    pills_row.append(&add_btn);
    root.append(&pills_row);

    // Collapsible quick-add pinned snippet box
    let add_box = GtkBox::new(Orientation::Vertical, 6);
    add_box.add_css_class("add-box");
    add_box.set_margin_start(14);
    add_box.set_margin_end(14);
    add_box.set_margin_bottom(8);
    add_box.set_visible(false);

    let add_hint = Label::new(Some("Thêm mục ghim nhanh (lệnh SSH, email, mẫu câu...)"));
    add_hint.add_css_class("card-meta");
    add_hint.set_halign(Align::Start);
    add_box.append(&add_hint);

    let add_text = TextView::new();
    add_text.set_height_request(56);
    add_text.set_wrap_mode(gtk4::WrapMode::WordChar);
    add_box.append(&add_text);

    let add_actions = GtkBox::new(Orientation::Horizontal, 8);
    let save_pin_btn = Button::with_label("Lưu & Ghim");
    save_pin_btn.add_css_class("primary-btn");
    let cancel_pin_btn = Button::with_label("Hủy");
    cancel_pin_btn.add_css_class("secondary-btn");
    add_actions.append(&save_pin_btn);
    add_actions.append(&cancel_pin_btn);
    add_box.append(&add_actions);
    root.append(&add_box);

    // Scrollable cards list
    let cards_box = GtkBox::new(Orientation::Vertical, 8);
    cards_box.set_margin_start(14);
    cards_box.set_margin_end(14);
    cards_box.set_margin_bottom(10);

    let scroller = ScrolledWindow::new();
    scroller.set_vexpand(true);
    scroller.set_hscrollbar_policy(PolicyType::Never);
    scroller.set_child(Some(&cards_box));
    root.append(&scroller);

    // Footer bar
    let footer = Label::new(Some(
        "Enter Copy  •  Shift+Enter Plain  •  Alt+1–9  •  Ctrl+P Ghim  •  Esc",
    ));
    footer.add_css_class("footer-bar");
    root.append(&footer);

    stack.add_named(&root, Some("list"));

    // ===== PAGE 2: SIMPLE IMAGE PREVIEW =====
    let preview_root = GtkBox::new(Orientation::Vertical, 10);
    preview_root.set_margin_top(12);
    preview_root.set_margin_bottom(12);
    preview_root.set_margin_start(14);
    preview_root.set_margin_end(14);

    let preview_header_handle = WindowHandle::new();
    let preview_header = GtkBox::new(Orientation::Horizontal, 8);
    let preview_title = Label::new(Some("Xem ảnh"));
    preview_title.add_css_class("card-title");
    preview_title.set_hexpand(true);
    preview_title.set_halign(Align::Start);

    let copy_img_btn = Button::with_label("Copy ảnh");
    copy_img_btn.add_css_class("primary-btn");
    let copy_file_btn = Button::with_label("Copy File");
    copy_file_btn.add_css_class("secondary-btn");
    let back_btn = Button::with_label("Đóng");
    back_btn.add_css_class("secondary-btn");

    preview_header.append(&preview_title);
    preview_header.append(&copy_img_btn);
    preview_header.append(&copy_file_btn);
    preview_header.append(&back_btn);
    preview_header_handle.set_child(Some(&preview_header));
    preview_root.append(&preview_header_handle);

    let preview_picture = Picture::new();
    preview_picture.set_vexpand(true);
    preview_picture.set_hexpand(true);
    preview_picture.set_content_fit(ContentFit::Contain);
    preview_root.append(&preview_picture);

    stack.add_named(&preview_root, Some("preview"));
    window.set_child(Some(&stack));

    let ui = Rc::new(UiRefs {
        window: window.clone(),
        css_provider,
        stack: stack.clone(),
        search_entry: search_entry.clone(),
        cards_box,
        tab_buttons,
        pause_btn: pause_btn.clone(),
        theme_btn: theme_btn.clone(),
        add_box: add_box.clone(),
        add_text: add_text.clone(),
        preview_title,
        preview_picture,
    });

    // Wire search
    {
        let st_c = Rc::clone(&state);
        let ui_c = Rc::clone(&ui);
        search_entry.connect_changed(move |entry| {
            {
                let mut st = st_c.borrow_mut();
                st.search_query = entry.text().to_string();
                st.selected_idx = 0;
            }
            rebuild_list(&st_c, &ui_c);
        });
    }

    // Wire tab pills
    for (tab, btn) in &ui.tab_buttons {
        let tab = *tab;
        let st_c = Rc::clone(&state);
        let ui_c = Rc::clone(&ui);
        btn.connect_clicked(move |_| {
            {
                let mut st = st_c.borrow_mut();
                st.active_tab = tab;
                st.selected_idx = 0;
            }
            rebuild_list(&st_c, &ui_c);
        });
    }

    // Wire top buttons
    {
        let win_c = window.clone();
        close_btn.connect_clicked(move |_| win_c.close());
    }
    {
        let st_c = Rc::clone(&state);
        let ui_c = Rc::clone(&ui);
        clear_btn.connect_clicked(move |_| {
            {
                let mut st = st_c.borrow_mut();
                st.store.clear_unpinned();
                let _ = st.store.save();
            }
            rebuild_list(&st_c, &ui_c);
        });
    }
    {
        let st_c = Rc::clone(&state);
        let ui_c = Rc::clone(&ui);
        pause_btn.connect_clicked(move |_| {
            {
                let mut st = st_c.borrow_mut();
                st.store.paused = !st.store.paused;
                let _ = st.store.save();
            }
            rebuild_list(&st_c, &ui_c);
        });
    }
    {
        let st_c = Rc::clone(&state);
        let ui_c = Rc::clone(&ui);
        theme_btn.connect_clicked(move |_| {
            let dark = {
                let mut st = st_c.borrow_mut();
                st.dark_mode = !st.dark_mode;
                st.dark_mode
            };
            ui_c.css_provider
                .load_from_string(if dark { DARK_CSS } else { LIGHT_CSS });
            ui_c.theme_btn.set_icon_name(if dark {
                "weather-clear-symbolic"
            } else {
                "weather-clear-night-symbolic"
            });
        });
    }

    // Wire quick-add snippet box
    {
        let ui_c = Rc::clone(&ui);
        add_btn.connect_clicked(move |_| {
            let next = !ui_c.add_box.is_visible();
            ui_c.add_box.set_visible(next);
            if next {
                ui_c.add_text.grab_focus();
            }
        });
    }
    {
        let ui_c = Rc::clone(&ui);
        cancel_pin_btn.connect_clicked(move |_| ui_c.add_box.set_visible(false));
    }
    {
        let st_c = Rc::clone(&state);
        let ui_c = Rc::clone(&ui);
        save_pin_btn.connect_clicked(move |_| {
            let buf = ui_c.add_text.buffer();
            let txt = buf
                .text(&buf.start_iter(), &buf.end_iter(), false)
                .trim()
                .to_string();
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
                {
                    let mut st = st_c.borrow_mut();
                    st.store.upsert(item);
                    let _ = st.store.save();
                }
                buf.set_text("");
                ui_c.add_box.set_visible(false);
                rebuild_list(&st_c, &ui_c);
            }
        });
    }

    // Wire image preview buttons
    {
        let ui_c = Rc::clone(&ui);
        back_btn.connect_clicked(move |_| ui_c.stack.set_visible_child_name("list"));
    }
    {
        let st_c = Rc::clone(&state);
        let win_c = window.clone();
        copy_img_btn.connect_clicked(move |_| {
            if let Some(item) = st_c.borrow().preview_item.clone() {
                if copy_item(&item, false).is_ok() {
                    win_c.close();
                }
            }
        });
    }
    {
        let st_c = Rc::clone(&state);
        let win_c = window.clone();
        copy_file_btn.connect_clicked(move |_| {
            if let Some(path) = st_c
                .borrow()
                .preview_item
                .as_ref()
                .and_then(|i| i.image_path.clone())
            {
                if copy_image_as_file(&path).is_ok() {
                    win_c.close();
                }
            }
        });
    }

    // Global keyboard shortcuts (Capture phase so they work while SearchEntry is focused)
    let key_ctrl = EventControllerKey::new();
    key_ctrl.set_propagation_phase(PropagationPhase::Capture);
    {
        let st_c = Rc::clone(&state);
        let ui_c = Rc::clone(&ui);
        key_ctrl.connect_key_pressed(move |_, key, _, mods| {
            if key == gdk::Key::Escape {
                if ui_c.stack.visible_child_name().as_deref() == Some("preview") {
                    ui_c.stack.set_visible_child_name("list");
                    return glib::Propagation::Stop;
                }
                if ui_c.add_box.is_visible() {
                    ui_c.add_box.set_visible(false);
                    return glib::Propagation::Stop;
                }
                ui_c.window.close();
                return glib::Propagation::Stop;
            }

            if ui_c.add_box.is_visible()
                || ui_c.stack.visible_child_name().as_deref() == Some("preview")
            {
                return glib::Propagation::Proceed;
            }

            if key == gdk::Key::Down {
                {
                    let mut st = st_c.borrow_mut();
                    if !st.filtered_ids.is_empty() {
                        st.selected_idx = (st.selected_idx + 1).min(st.filtered_ids.len() - 1);
                    }
                }
                rebuild_list(&st_c, &ui_c);
                return glib::Propagation::Stop;
            }

            if key == gdk::Key::Up {
                {
                    let mut st = st_c.borrow_mut();
                    st.selected_idx = st.selected_idx.saturating_sub(1);
                }
                rebuild_list(&st_c, &ui_c);
                return glib::Propagation::Stop;
            }

            if mods.contains(gdk::ModifierType::CONTROL_MASK)
                && matches!(key, gdk::Key::p | gdk::Key::P)
            {
                let id_opt = {
                    let st = st_c.borrow();
                    st.filtered_ids.get(st.selected_idx).cloned()
                };
                if let Some(id) = id_opt {
                    {
                        let mut st = st_c.borrow_mut();
                        st.store.toggle_pin(&id);
                        let _ = st.store.save();
                    }
                    rebuild_list(&st_c, &ui_c);
                }
                return glib::Propagation::Stop;
            }

            if mods.contains(gdk::ModifierType::ALT_MASK) {
                let slot = match key {
                    gdk::Key::_1 => Some(0),
                    gdk::Key::_2 => Some(1),
                    gdk::Key::_3 => Some(2),
                    gdk::Key::_4 => Some(3),
                    gdk::Key::_5 => Some(4),
                    gdk::Key::_6 => Some(5),
                    gdk::Key::_7 => Some(6),
                    gdk::Key::_8 => Some(7),
                    gdk::Key::_9 => Some(8),
                    _ => None,
                };
                if let Some(idx) = slot {
                    let item_opt = {
                        let st = st_c.borrow();
                        st.filtered_ids.get(idx).and_then(|id| {
                            st.store.items.iter().find(|i| &i.id == id).cloned()
                        })
                    };
                    if let Some(item) = item_opt {
                        if copy_item(&item, false).is_ok() {
                            ui_c.window.close();
                        }
                    }
                    return glib::Propagation::Stop;
                }
            }

            if matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) {
                let plain = mods.contains(gdk::ModifierType::SHIFT_MASK);
                let item_opt = {
                    let st = st_c.borrow();
                    st.filtered_ids.get(st.selected_idx).and_then(|id| {
                        st.store.items.iter().find(|i| &i.id == id).cloned()
                    })
                };
                if let Some(item) = item_opt {
                    if copy_item(&item, plain).is_ok() {
                        ui_c.window.close();
                    }
                }
                return glib::Propagation::Stop;
            }

            glib::Propagation::Proceed
        });
    }
    window.add_controller(key_ctrl);

    rebuild_list(&state, &ui);
    (state, ui)
}
