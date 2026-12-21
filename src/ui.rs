//! Look of the window: colours, text sizes and the few widgets egui does not draw the way this app wants.
//! The palette and the shapes come from Camallo; icons are drawn with shapes, so they do not depend
//! on which glyphs a font has.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Key, Margin, Painter, PointerButton, Pos2, Rect, ResizeDirection, Response, RichText,
    Role, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, ViewportCommand, WidgetInfo, pos2, vec2,
};

pub const BG: Color32 = Color32::from_rgb(0x1a, 0x1c, 0x1e);
pub const PANEL: Color32 = Color32::from_rgb(0x22, 0x25, 0x27);
pub const CARD: Color32 = Color32::from_rgb(0x2a, 0x2d, 0x30);
pub const FIELD: Color32 = Color32::from_rgb(0x34, 0x38, 0x3b);
/// The edge of a field, a checkbox or a slider: three to one against the card it sits on, so the control can be seen.
pub const EDGE: Color32 = Color32::from_rgb(0x76, 0x7b, 0x80);
pub const LINE: Color32 = Color32::from_rgb(0x3b, 0x40, 0x44);
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xea, 0xec);
pub const MUTED: Color32 = Color32::from_rgb(0x9b, 0xa1, 0xa7);
pub const TITLE: Color32 = Color32::from_rgb(0x0f, 0x10, 0x11);
/// Accent, a wine red: each app of the family has its own. Progress bar and outlines.
pub const ACCENT: Color32 = Color32::from_rgb(0xb0, 0x56, 0x7a);
/// Fill of the main buttons and of the icon tile: white text on it reads at 6.5:1.
pub const ACCENT_FILL: Color32 = Color32::from_rgb(0x97, 0x40, 0x5f);
/// The same fill under the pointer; the text on it stays above 4.5:1.
pub const ACCENT_FILL_HOVER: Color32 = Color32::from_rgb(0xa3, 0x48, 0x6a);
/// The accent as text or outline on a dark background: lighter, so it stays readable.
pub const ACCENT_TEXT: Color32 = Color32::from_rgb(0xe7, 0xa6, 0xc0);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x3a, 0x22, 0x30);
/// A selected choice under the pointer: a step lighter than the dim accent.
const ACCENT_DIM_HOVER: Color32 = Color32::from_rgb(0x4a, 0x2b, 0x3d);
pub const ON_ACCENT: Color32 = Color32::WHITE;
pub const DANGER: Color32 = Color32::from_rgb(0xff, 0x6e, 0x6e);
pub const DANGER_DIM: Color32 = Color32::from_rgb(0x41, 0x25, 0x28);
/// A finished job.
pub const SUCCESS: Color32 = Color32::from_rgb(0x4e, 0xc3, 0x8b);
/// Something to look at that is not an error: an encoder that was not verified, a file that exists.
pub const WARN: Color32 = Color32::from_rgb(0xe3, 0xa6, 0x3c);

const HOVER: Color32 = Color32::from_rgb(0x42, 0x47, 0x4c);
const PRESSED: Color32 = Color32::from_rgb(0x4c, 0x52, 0x58);

/// Dark theme with one accent colour, rounded shapes and a bit more air than egui's default.
/// The five sizes of text: the fine print, the secondary line, the text of the window, a title in a card or a
/// question, and the heading of a page. Nothing else is used, so the hierarchy reads the same everywhere.
pub const T_SMALL: f32 = 12.0;
pub const T_CAPTION: f32 = 13.0;
pub const T_BODY: f32 = 14.5;
pub const T_TITLE: f32 = 17.0;
pub const T_HEADING: f32 = 20.0;

/// Whether the system asks for less motion (the switch for animations in Windows, in GNOME). Read once: it changes
/// rarely, and asking the system for it at every frame would cost more than the animation.
pub fn reduced_motion() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| (cfg!(debug_assertions) && std::env::var_os("STIVA_REDUCE_MOTION").is_some()) || system_reduces_motion())
}

#[cfg(windows)]
fn system_reduces_motion() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut on = windows::core::BOOL(1);
    // SAFETY: the pointer is to a BOOL that lives through the call, which is what this query writes.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut on as *mut windows::core::BOOL).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    asked.is_ok() && !on.as_bool()
}

#[cfg(target_os = "macos")]
fn system_reduces_motion() -> bool {
    std::process::Command::new("/usr/bin/defaults")
        .args(["read", "com.apple.universalaccess", "reduceMotion"])
        .output()
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "1")
}

#[cfg(target_os = "linux")]
fn system_reduces_motion() -> bool {
    std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output()
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "false")
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        let v = &mut s.visuals;
        v.dark_mode = true;
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(10);
        v.extreme_bg_color = FIELD;
        v.faint_bg_color = CARD;
        v.hyperlink_color = ACCENT_TEXT;
        v.selection.bg_fill = ACCENT_DIM;
        v.selection.stroke = Stroke::new(1.0, ACCENT_TEXT);

        let r = CornerRadius::same(9);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = PANEL;
        w.noninteractive.weak_bg_fill = PANEL;
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        w.noninteractive.corner_radius = r;
        w.inactive.bg_fill = FIELD;
        w.inactive.weak_bg_fill = FIELD;
        w.inactive.bg_stroke = Stroke::new(1.0, EDGE);
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = HOVER;
        w.hovered.weak_bg_fill = HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0, MUTED);
        w.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        w.hovered.corner_radius = r;
        w.active.bg_fill = PRESSED;
        w.active.weak_bg_fill = PRESSED;
        w.active.bg_stroke = Stroke::new(1.0, ACCENT_TEXT);
        w.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        w.active.corner_radius = r;
        w.open.bg_fill = FIELD;
        w.open.weak_bg_fill = FIELD;
        w.open.bg_stroke = Stroke::new(1.0, MUTED);
        w.open.fg_stroke = Stroke::new(1.0, TEXT);
        w.open.corner_radius = r;

        if reduced_motion() {
            s.animation_time = 0.0;
        }
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.combo_width = 90.0;

        use egui::FontFamily::{Monospace, Proportional};
        s.text_styles = [
            (TextStyle::Heading, FontId::new(T_HEADING, Proportional)),
            (TextStyle::Body, FontId::new(T_BODY, Proportional)),
            (TextStyle::Button, FontId::new(T_BODY, Proportional)),
            (TextStyle::Small, FontId::new(T_SMALL, Proportional)),
            (TextStyle::Monospace, FontId::new(12.5, Monospace)),
        ]
        .into();
    });
}

/// The system's own interface font: Segoe UI on Windows, San Francisco on macOS, what fontconfig gives for
/// "sans-serif" on Linux. The font
/// bundled with egui is a light weight, which is thin at small sizes; the bundled ones stay as fallback.
pub fn fonts(ctx: &egui::Context) {
    #[cfg(windows)]
    {
        use std::sync::Arc;
        let dir = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into()).join("Fonts");
        let mut defs = egui::FontDefinitions::default();
        let mut found = false;
        if let Ok(bytes) = std::fs::read(dir.join("segoeui.ttf")) {
            defs.font_data.insert("segoeui".into(), Arc::new(egui::FontData::from_owned(bytes)));
            defs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoeui".into());
            found = true;
        }
        if let Ok(bytes) = std::fs::read(dir.join("seguisym.ttf")) {
            defs.font_data.insert("seguisym".into(), Arc::new(egui::FontData::from_owned(bytes)));
            defs.families.entry(egui::FontFamily::Proportional).or_default().push("seguisym".into());
            found = true;
        }
        if found {
            ctx.set_fonts(defs);
        }
    }
    #[cfg(not(windows))]
    if let Some(bytes) = system_font() {
        let mut defs = egui::FontDefinitions::default();
        defs.font_data.insert("system".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        defs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "system".into());
        ctx.set_fonts(defs);
    }
}

/// The regular weight of the font fontconfig picks for "sans-serif", when it is a plain font file of a sane size.
#[cfg(not(windows))]
fn system_font() -> Option<Vec<u8>> {
    // macOS has no fontconfig; its interface font is one file.
    if cfg!(target_os = "macos") {
        return std::fs::read("/System/Library/Fonts/SFNS.ttf").ok();
    }
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{weight}", "sans-serif:weight=80"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?;
    let (file, weight) = text.split_once('\n')?;
    // 80 is regular in fontconfig; a variable font may answer with a range, so take its first number.
    let weight: u32 = weight.trim().trim_start_matches('[').split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    if !(70..=100).contains(&weight) {
        return None;
    }
    let path = std::path::Path::new(file.trim());
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "ttf" | "otf") || std::fs::metadata(path).ok()?.len() > 25_000_000 {
        return None;
    }
    std::fs::read(path).ok()
}

pub fn muted(t: impl Into<String>) -> RichText {
    RichText::new(t.into()).color(MUTED).size(T_CAPTION)
}

fn mode_id() -> Id {
    Id::unique("keyboard_mode")
}

/// Remembers whether the last input was a key that moves the focus or a press of the pointer. A ring around a
/// control belongs to the keyboard: after a click it would only be noise. Called once per frame.
pub fn track_input_mode(ctx: &egui::Context) {
    let (keys, pressed) = ctx.input(|i| {
        let keys = [Key::Tab, Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight, Key::Enter, Key::Space]
            .into_iter()
            .any(|k| i.key_pressed(k));
        (keys, i.pointer.any_pressed())
    });
    if pressed {
        ctx.data_mut(|d| d.insert_temp(mode_id(), false));
    } else if keys {
        ctx.data_mut(|d| d.insert_temp(mode_id(), true));
    }
}

/// The outline that shows which control the keyboard has reached; the same on every custom control, drawn
/// a little outside it so it never covers the control's own edge.
fn focus_ring(ui: &Ui, resp: &Response, shape: FocusShape) {
    let keyboard = ui.data(|d| d.get_temp::<bool>(mode_id())).unwrap_or(false);
    if !(resp.has_focus() && keyboard) {
        return;
    }
    let stroke = Stroke::new(2.0, ACCENT_TEXT);
    match shape {
        FocusShape::Card(rect) => {
            ui.painter().rect_stroke(rect.expand(3.0), CornerRadius::same(15), stroke, StrokeKind::Middle);
        }
        FocusShape::Pill(rect) => {
            ui.painter().rect_stroke(rect.expand(3.0), CornerRadius::same(255), stroke, StrokeKind::Middle);
        }
        FocusShape::Round(rect, radius) => {
            ui.painter().rect_stroke(rect.expand(3.0), CornerRadius::same(radius + 3), stroke, StrokeKind::Middle);
        }
        FocusShape::Circle(center, radius) => {
            ui.painter().circle_stroke(center, radius + 3.0, stroke);
        }
    }
}

/// The ring for a whole card that answers a click, drawn just outside it.
pub fn card_focus_ring(ui: &Ui, resp: &Response) {
    focus_ring(ui, resp, FocusShape::Card(resp.rect));
}

enum FocusShape {
    Card(Rect),
    Pill(Rect),
    /// A box with the given corner radius, for the controls that are not pills.
    Round(Rect, u8),
    Circle(Pos2, f32),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// The one action of the moment.
    Primary,
    Soft,
    /// No background until hovered.
    Ghost,
    /// A choice that is on.
    Selected,
    /// An action that destroys something: red, and never the one the eye is led to.
    Danger,
}

impl Kind {
    /// Text colour, fill, fill when hovered, outline.
    fn colors(self) -> (Color32, Color32, Color32, Stroke) {
        match self {
            Kind::Primary => (ON_ACCENT, ACCENT_FILL, ACCENT_FILL_HOVER, Stroke::NONE),
            Kind::Danger => (DANGER, DANGER_DIM, Color32::from_rgb(0x52, 0x2e, 0x31), Stroke::new(1.0, DANGER)),
            Kind::Soft => (TEXT, FIELD, HOVER, Stroke::NONE),
            Kind::Ghost => (MUTED, Color32::TRANSPARENT, FIELD, Stroke::NONE),
            Kind::Selected => (ACCENT_TEXT, ACCENT_DIM, ACCENT_DIM_HOVER, Stroke::new(1.0, ACCENT)),
        }
    }
}

/// The right-click menu of a text field, which egui does not have: cut, copy and paste, with the keys that do the same.
/// The field takes the focus back first, because the clipboard commands act on the focused field.
pub fn edit_menu(field: &Response) {
    field.context_menu(|ui| {
        let [cut, copy, paste] = crate::strings::EDIT_MENU;
        for (label, key, cmd) in [
            (cut, Key::X, ViewportCommand::RequestCut),
            (copy, Key::C, ViewportCommand::RequestCopy),
            (paste, Key::V, ViewportCommand::RequestPaste),
        ] {
            let text = ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key));
            if ui.add(egui::Button::new(label).shortcut_text(text)).clicked() {
                field.request_focus();
                ui.ctx().send_viewport_cmd(cmd);
                ui.close();
            }
        }
    });
}

/// A rounded button. `size` is the text size, so the main action can be bigger.
pub fn pill(ui: &mut Ui, text: &str, kind: Kind, size: f32) -> Response {
    let (fg, fill, hover, stroke) = kind.colors();
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(size), fg);
    let pad = vec2(size * 0.95, size * 0.5);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::click());
    resp.widget_info(|| match kind {
        Kind::Selected => WidgetInfo::selected(Role::Button, ui.is_enabled(), true, text),
        _ => WidgetInfo::labeled(Role::Button, ui.is_enabled(), text),
    });
    if ui.is_rect_visible(rect) {
        focus_ring(ui, &resp, FocusShape::Pill(rect));
        let enabled = ui.is_enabled();
        let bg = if !enabled {
            fill.gamma_multiply(0.45)
        } else if resp.is_pointer_button_down_on() {
            hover.gamma_multiply(0.85)
        } else if resp.hovered() {
            hover
        } else {
            fill
        };
        let text_color = if kind == Kind::Ghost && resp.hovered() { TEXT } else { fg };
        ui.painter().rect(rect, CornerRadius::same(255), bg, stroke, StrokeKind::Inside);
        let at = rect.center() - galley.size() / 2.0;
        let text_color = if enabled { text_color } else { text_color.gamma_multiply(0.5) };
        ui.painter().galley_with_override_text_color(at, galley, text_color);
    }
    if resp.hovered() && ui.is_enabled() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// A page of the window (the file, the queue) in the bar at the top: plain text, underlined while it is the page
/// showing, like the other tabs, so it never reads as a button that does something. The queue's has the number of
/// jobs in a badge, and a ring that fades for a moment after one joined (`flash` from 1 down to 0), so the eye finds
/// where it went.
pub fn page_tab(ui: &mut Ui, text: &str, selected: bool, count: usize, flash: f32) -> Response {
    let size = 15.0;
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(size), TEXT);
    let badge = (count > 0).then(|| ui.painter().layout_no_wrap(count.to_string(), FontId::proportional(T_CAPTION), ON_ACCENT));
    let pad = vec2(10.0, 8.0);
    let badge_w = badge.as_ref().map_or(0.0, |b| (b.size().x + 12.0).max(22.0));
    let gap = if badge.is_some() { 8.0 } else { 0.0 };
    // The same height with and without the badge, so the bar does not grow when the first job joins.
    let height = galley.size().y.max(20.0) + pad.y * 2.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(pad.x * 2.0 + galley.size().x + gap + badge_w, height), Sense::click());
    resp.widget_info(|| {
        let name = if count > 0 { format!("{text} ({count})") } else { text.to_owned() };
        WidgetInfo::selected(Role::Tab, ui.is_enabled(), selected, name)
    });
    if ui.is_rect_visible(rect) {
        focus_ring(ui, &resp, FocusShape::Round(rect, 6));
        let enabled = ui.is_enabled();
        let hot = resp.hovered() && enabled;
        if flash > 0.0 {
            let ring = rect.expand(2.0 + 5.0 * (1.0 - flash));
            ui.painter().rect_stroke(ring, CornerRadius::same(10), Stroke::new(2.5, ACCENT_TEXT.gamma_multiply(flash)), StrokeKind::Middle);
        }
        let color = if selected || hot { TEXT } else { MUTED };
        let color = if enabled { color } else { color.gamma_multiply(0.5) };
        let at = pos2(rect.left() + pad.x, rect.center().y - galley.size().y / 2.0);
        let text_right = at.x + galley.size().x;
        ui.painter().galley_with_override_text_color(at, galley, color);
        if let Some(b) = badge {
            let c = pos2(text_right + gap + badge_w / 2.0, rect.center().y);
            ui.painter().rect_filled(Rect::from_center_size(c, vec2(badge_w, 20.0)), CornerRadius::same(255), ACCENT_FILL);
            ui.painter().galley_with_override_text_color(c - b.size() / 2.0, b, ON_ACCENT);
        }
        let line = Rect::from_min_max(pos2(rect.left() + 4.0, rect.bottom() - 2.5), pos2(rect.right() - 4.0, rect.bottom()));
        if selected {
            ui.painter().rect_filled(line, CornerRadius::same(1), ACCENT);
        } else if hot {
            ui.painter().rect_filled(line, CornerRadius::same(1), EDGE);
        }
    }
    if resp.hovered() && ui.is_enabled() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// The width a pill with `text` at `size` takes, to make room for it before it is drawn.
pub fn pill_width(ui: &Ui, text: &str, size: f32) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(size), TEXT).size().x + size * 0.95 * 2.0
}

/// The width of one line of text at `size`.
pub fn text_width(ui: &Ui, text: &str, size: f32) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(size), TEXT).size().x
}

/// Moves on along a row so that what is added after takes exactly `width` at its right end. Rows are built in the
/// order they are read, so the keyboard goes from left to right; what sits at the right is measured first.
pub fn push_right(ui: &mut Ui, width: f32) {
    let rest = ui.available_width() - width;
    if rest > 0.0 {
        ui.add_space(rest);
    }
}

/// Small button for the usual size of text.
pub fn button(ui: &mut Ui, text: &str, kind: Kind) -> Response {
    pill(ui, text, kind, T_BODY)
}

/// A rounded box for one block of the window.
pub fn card<R>(ui: &mut Ui, fill: Color32, outline: Stroke, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(fill)
        .stroke(outline)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A tab: plain text with a line under the one that is showing. A tab chooses what the window shows; a pill does something.
pub fn tab(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(T_BODY), TEXT);
    let pad = vec2(10.0, 7.0);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Tab, ui.is_enabled(), selected, text));
    if ui.is_rect_visible(rect) {
        focus_ring(ui, &resp, FocusShape::Round(rect, 6));
        let hot = resp.hovered();
        ui.painter().galley_with_override_text_color(rect.min + pad, galley, if selected || hot { TEXT } else { MUTED });
        let line = Rect::from_min_max(pos2(rect.left() + 4.0, rect.bottom() - 2.0), pos2(rect.right() - 4.0, rect.bottom()));
        if selected {
            ui.painter().rect_filled(line, CornerRadius::same(1), ACCENT);
        } else if hot {
            ui.painter().rect_filled(line, CornerRadius::same(1), EDGE);
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// A row of tabs with a thin rule under it, across the whole width. What is put in the row after the tabs, at the
/// right, sits on the same rule.
pub fn tab_strip<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    let rule = ui.painter().add(Shape::Noop);
    let out = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        add(ui)
    });
    let rect = out.response.rect;
    ui.painter().set(rule, Shape::hline(rect.left()..=rect.left() + width, rect.bottom() - 0.5, Stroke::new(1.0, LINE)));
    out.inner
}

/// One line of text cut at `width` with an ellipsis instead of wrapping.
fn one_line(painter: &Painter, text: &str, size: f32, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), FontId::proportional(size), color, width.max(8.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    painter.layout_job(job)
}

/// A preset to pick: its name, one line on what it makes, and a mark while it is the chosen one. `width` is the
/// width of the card; the height follows the text.
pub fn preset_card(ui: &mut Ui, width: f32, name: &str, detail: &str, selected: bool, modified: bool) -> Response {
    let pad = vec2(12.0, 9.0);
    let inner = (width - pad.x * 2.0).max(24.0);
    let painter = ui.painter().clone();
    let mark = modified.then(|| painter.layout_no_wrap(crate::strings::PRESET_MODIFIED.to_owned(), FontId::proportional(T_SMALL), WARN));
    let name_width = inner - mark.as_ref().map_or(0.0, |m| m.size().x + 8.0);
    let name_galley = one_line(&painter, name, T_BODY, if selected { ACCENT_TEXT } else { TEXT }, name_width);
    let detail_galley = one_line(&painter, detail, T_SMALL, MUTED, inner);
    let height = pad.y * 2.0 + name_galley.size().y + 2.0 + detail_galley.size().y;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    resp.widget_info(|| {
        let spoken = format!("{name}, {detail}{}", if modified { ", modified" } else { "" });
        WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, spoken)
    });
    if ui.is_rect_visible(rect) {
        focus_ring(ui, &resp, FocusShape::Round(rect, 10));
        let hot = resp.hovered();
        let (fill, stroke) = match (selected, hot) {
            (true, true) => (ACCENT_DIM_HOVER, Stroke::new(1.5, ACCENT)),
            (true, false) => (ACCENT_DIM, Stroke::new(1.5, ACCENT)),
            (false, true) => (HOVER, Stroke::NONE),
            (false, false) => (FIELD, Stroke::NONE),
        };
        painter.rect(rect, CornerRadius::same(10), fill, stroke, StrokeKind::Inside);
        painter.galley(rect.min + pad, name_galley.clone(), TEXT);
        if let Some(m) = mark {
            painter.galley(pos2(rect.right() - pad.x - m.size().x, rect.top() + pad.y + 1.0), m, WARN);
        }
        // On the hovered fill the grey detail would fall under the contrast text needs.
        let detail_at = rect.min + vec2(pad.x, pad.y + name_galley.size().y + 2.0);
        painter.galley_with_override_text_color(detail_at, detail_galley, if hot && !selected { TEXT } else { MUTED });
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// A full-width row that opens and closes part of the window: a triangle, the name and, while it is closed, a grey
/// line saying what is inside.
pub fn disclosure(ui: &mut Ui, label: &str, detail: &str, open: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), open, label));
    if ui.is_rect_visible(rect) {
        focus_ring(ui, &resp, FocusShape::Round(rect, 8));
        let hot = resp.hovered();
        if hot {
            ui.painter().rect_filled(rect, CornerRadius::same(8), FIELD);
        }
        paint_chevron(ui.painter(), pos2(rect.left() + 16.0, rect.center().y), open, if hot || open { TEXT } else { MUTED });
        let name = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(T_BODY), TEXT);
        let x = rect.left() + 32.0;
        let name_w = name.size().x;
        ui.painter().galley_with_override_text_color(pos2(x, rect.center().y - name.size().y / 2.0), name, TEXT);
        if !open && !detail.is_empty() {
            let room = rect.right() - (x + name_w + 14.0) - 10.0;
            let g = one_line(ui.painter(), detail, T_CAPTION, MUTED, room);
            ui.painter().galley_with_override_text_color(pos2(x + name_w + 14.0, rect.center().y - g.size().y / 2.0), g, MUTED);
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn cross_lines(p: &Painter, c: Pos2, d: f32, stroke: Stroke) {
    p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], stroke);
    p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], stroke);
}

/// Size of the small round buttons: the default for a control on a desktop, 28 points.
pub const SMALL_BUTTON: f32 = 28.0;

/// A round "x" to close something. `label` is what a screen reader says and what the tooltip shows.
pub fn close(ui: &mut Ui, label: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(SMALL_BUTTON, SMALL_BUTTON), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        focus_ring(ui, &resp, FocusShape::Circle(rect.center(), SMALL_BUTTON / 2.0));
        let hot = resp.hovered();
        if hot {
            ui.painter().circle_filled(rect.center(), SMALL_BUTTON / 2.0, FIELD);
        }
        cross_lines(ui.painter(), rect.center(), 4.5, Stroke::new(1.6, if hot { TEXT } else { MUTED }));
        // Only while hovered: setting the plain arrow otherwise would undo the hand a card under the pointer asked for.
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    resp
}

/// The small triangle of something that opens: pointing right when closed, down when open.
pub fn chevron(ui: &mut Ui, open: bool, hot: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    paint_chevron(ui.painter(), rect.center(), open, if hot || open { TEXT } else { MUTED });
}

fn paint_chevron(p: &Painter, c: Pos2, open: bool, color: Color32) {
    let pts = if open {
        vec![c + vec2(-4.5, -2.5), c + vec2(4.5, -2.5), c + vec2(0.0, 3.0)]
    } else {
        vec![c + vec2(-2.5, -4.5), c + vec2(3.0, 0.0), c + vec2(-2.5, 4.5)]
    };
    p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// A mark that cannot be clicked: a filled box with a tick for what is kept, an empty one for what is left out.
pub fn tick(ui: &mut Ui, on: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter();
    let r = Rect::from_center_size(rect.center(), vec2(13.0, 13.0));
    if on {
        p.rect_filled(r, CornerRadius::same(4), ACCENT_FILL);
        let c = r.center();
        p.add(Shape::line(vec![c + vec2(-3.5, 0.2), c + vec2(-1.0, 2.8), c + vec2(3.8, -2.6)], Stroke::new(1.7, ON_ACCENT)));
    } else {
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.2, LINE), StrokeKind::Inside);
    }
}

/// Thin progress bar. Without a fraction a short segment slides back and forth.
pub fn bar(ui: &mut Ui, fraction: Option<f32>, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    let r = CornerRadius::same(3);
    ui.painter().rect_filled(rect, r, LINE);
    match fraction {
        Some(f) => {
            let w = rect.width() * f.clamp(0.0, 1.0);
            if w > 0.5 {
                ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(w.max(6.0), rect.height())), r, color);
            }
        }
        None if reduced_motion() => {
            // Busy without a number, and still: the track filled in a lighter tone. The time beside it keeps counting.
            ui.painter().rect_filled(rect, r, color.gamma_multiply(0.45));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        None => {
            let t = ui.input(|i| i.time) as f32;
            let phase = (t * 0.8).fract();
            let pos = if phase < 0.5 { phase * 2.0 } else { (1.0 - phase) * 2.0 };
            let w = rect.width() * 0.2;
            let x = rect.left() + (rect.width() - w) * pos;
            ui.painter().rect_filled(Rect::from_min_size(pos2(x, rect.top()), vec2(w, rect.height())), r, color);
            ui.ctx().request_repaint();
        }
    }
}

/// Two stacked containers in outline, for an empty source.
pub fn empty_icon(ui: &mut Ui, hot: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(84.0, 70.0), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let ink = Stroke::new(2.5, if hot { ACCENT_TEXT } else { LINE });
    let low = Rect::from_center_size(c + vec2(0.0, 14.0), vec2(72.0, 28.0));
    let high = Rect::from_center_size(c + vec2(0.0, -14.0), vec2(54.0, 24.0));
    for (r, n) in [(low, 6), (high, 4)] {
        p.rect_stroke(r, CornerRadius::same(6), ink, StrokeKind::Middle);
        for k in 0..n {
            let x = r.left() + r.width() * (k as f32 + 1.0) / (n as f32 + 1.0);
            p.line_segment([pos2(x, r.top() + 7.0), pos2(x, r.bottom() - 7.0)], Stroke::new(2.0, ink.color));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Close,
    Minimize,
    Maximize,
    Restore,
}

/// An icon about 16 px wide around `c`, drawn with lines.
pub fn draw_icon(p: &Painter, c: Pos2, icon: Icon, color: Color32) {
    let st = |w: f32| Stroke::new(w, color);
    let at = |x: f32, y: f32| c + vec2(x, y);
    match icon {
        Icon::Close => cross_lines(p, c, 5.0, st(1.6)),
        Icon::Minimize => {
            p.line_segment([at(-5.0, 0.0), at(5.0, 0.0)], st(1.3));
        }
        Icon::Maximize => {
            p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), CornerRadius::ZERO, st(1.3), StrokeKind::Middle);
        }
        Icon::Restore => {
            p.rect_stroke(Rect::from_center_size(at(-1.0, 1.0), vec2(8.0, 8.0)), CornerRadius::ZERO, st(1.3), StrokeKind::Middle);
            p.add(Shape::line(vec![at(-2.0, -5.0), at(5.0, -5.0), at(5.0, 2.0)], st(1.3)));
        }
    }
}

/// A button of the title bar. `danger` turns red when hovered, like the close button of Windows.
fn window_button(ui: &mut Ui, icon: Icon, danger: bool, label: &str) -> Response {
    // Not a stop of the Tab key: the caption buttons of a window never are, the system has keys for them.
    let (rect, resp) = ui.allocate_exact_size(vec2(46.0, ui.available_height()), Sense::CLICK);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if resp.hovered() {
        let fill = if danger { Color32::from_rgb(0xe8, 0x11, 0x23) } else { Color32::from_rgb(0x2a, 0x2c, 0x2f) };
        ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
    }
    let color = if resp.hovered() { Color32::WHITE } else { MUTED };
    draw_icon(ui.painter(), rect.center(), icon, color);
    resp
}

pub const TITLE_HEIGHT: f32 = 34.0;

/// The arrows of the icon for a tile `w` wide centred on `c`, with the measures of assets/icon.svg (on 512):
/// one towards the right above, one towards the left below.
fn swap_mark(p: &Painter, c: Pos2, w: f32, ink: Color32) {
    let u = w / 480.0;
    let at = |x: f32, y: f32| c + vec2(x - 256.0, y - 256.0) * u;
    let r = CornerRadius::same((10.0 * u).round() as u8);
    p.rect_filled(Rect::from_min_max(at(112.0, 162.0), at(326.0, 214.0)), r, ink);
    p.add(Shape::convex_polygon(vec![at(298.0, 116.0), at(298.0, 260.0), at(410.0, 188.0)], ink, Stroke::NONE));
    p.rect_filled(Rect::from_min_max(at(186.0, 298.0), at(400.0, 350.0)), r, ink);
    p.add(Shape::convex_polygon(vec![at(214.0, 252.0), at(214.0, 396.0), at(102.0, 324.0)], ink, Stroke::NONE));
}

/// The words of the four window buttons, for the tooltip and for a screen reader.
#[derive(Clone, Copy)]
pub struct TitleLabels<'a> {
    pub minimize: &'a str,
    pub maximize: &'a str,
    pub restore: &'a str,
    pub close: &'a str,
}

/// The window has no frame of the system, so this bar does what the frame did: name, move, minimise, maximise, close.
/// On macOS the system's own three buttons sit at its left end, so the name moves past them and Windows' are left out.
pub fn title_bar(ui: &mut Ui, name: &str, labels: TitleLabels) {
    let past_buttons = if cfg!(target_os = "macos") { 64.0 } else { 0.0 };
    let ctx = ui.ctx().clone();
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let bar = ui.max_rect();
    // Added first, so the buttons on top of it win the pointer where they overlap.
    let drag = ui.interact(bar, ui.scope_id().with("title_drag"), Sense::CLICK | Sense::DRAG);
    if drag.drag_started_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if drag.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    let p = ui.painter();
    // The icon of the program in small: the wine tile with the two white arrows.
    let mid = pos2(bar.left() + past_buttons + 25.0, bar.center().y);
    p.rect_filled(Rect::from_center_size(mid, vec2(16.0, 16.0)), CornerRadius::same(4), ACCENT_FILL);
    swap_mark(p, mid, 16.0, ON_ACCENT);
    p.text(pos2(bar.left() + past_buttons + 40.0, bar.center().y), Align2::LEFT_CENTER, name, FontId::proportional(T_CAPTION), MUTED);
    if cfg!(target_os = "macos") {
        return;
    }

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if window_button(ui, Icon::Close, true, labels.close).on_hover_text(labels.close).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let (icon, tip) = if maximized { (Icon::Restore, labels.restore) } else { (Icon::Maximize, labels.maximize) };
        if window_button(ui, icon, false, tip).on_hover_text(tip).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        if window_button(ui, Icon::Minimize, false, labels.minimize).on_hover_text(labels.minimize).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    });
}

/// Which edge or corner of the window a point is on, within `m` pixels of the border.
pub fn edge_at(p: Pos2, r: Rect, m: f32) -> Option<ResizeDirection> {
    use ResizeDirection::*;
    let (l, rt, t, b) = (p.x - r.left() < m, r.right() - p.x < m, p.y - r.top() < m, r.bottom() - p.y < m);
    match (l, rt, t, b) {
        (true, _, true, _) => Some(NorthWest),
        (_, true, true, _) => Some(NorthEast),
        (true, _, _, true) => Some(SouthWest),
        (_, true, _, true) => Some(SouthEast),
        (true, ..) => Some(West),
        (_, true, ..) => Some(East),
        (_, _, true, _) => Some(North),
        (_, _, _, true) => Some(South),
        _ => None,
    }
}

fn resize_cursor(d: ResizeDirection) -> egui::CursorIcon {
    use ResizeDirection::*;
    use egui::CursorIcon as C;
    match d {
        North => C::ResizeNorth,
        South => C::ResizeSouth,
        East => C::ResizeEast,
        West => C::ResizeWest,
        NorthEast => C::ResizeNorthEast,
        NorthWest => C::ResizeNorthWest,
        SouthEast => C::ResizeSouthEast,
        SouthWest => C::ResizeSouthWest,
    }
}

/// Without the system frame the window cannot be resized from its border unless this does it.
pub fn resize_edges(ctx: &egui::Context) {
    let (maximized, pos) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.pointer.hover_pos()));
    let Some(pos) = pos.filter(|_| !maximized) else {
        return;
    };
    if let Some(dir) = edge_at(pos, ctx.content_rect(), 6.0) {
        ctx.set_cursor_icon(resize_cursor(dir));
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

/// A thin line around the window, since there is no frame to show where it ends.
pub fn border(ctx: &egui::Context) {
    ctx.layer_painter(egui::LayerId::debug()).rect_stroke(
        ctx.content_rect(),
        CornerRadius::ZERO,
        Stroke::new(1.0, LINE),
        StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn border_zones_name_the_edge_or_corner() {
        use ResizeDirection::*;
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 80.0));
        assert_eq!(edge_at(pos2(50.0, 40.0), r, 6.0), None);
        assert_eq!(edge_at(pos2(2.0, 40.0), r, 6.0), Some(West));
        assert_eq!(edge_at(pos2(98.0, 40.0), r, 6.0), Some(East));
        assert_eq!(edge_at(pos2(50.0, 1.0), r, 6.0), Some(North));
        assert_eq!(edge_at(pos2(50.0, 79.0), r, 6.0), Some(South));
        assert_eq!(edge_at(pos2(1.0, 1.0), r, 6.0), Some(NorthWest));
        assert_eq!(edge_at(pos2(99.0, 1.0), r, 6.0), Some(NorthEast));
        assert_eq!(edge_at(pos2(1.0, 79.0), r, 6.0), Some(SouthWest));
        assert_eq!(edge_at(pos2(99.0, 79.0), r, 6.0), Some(SouthEast));
        assert_eq!(edge_at(pos2(7.0, 40.0), r, 6.0), None, "just inside the zone");
    }

    /// Draws every custom control once with accessibility on and returns what a screen reader would meet: the role and
    /// the name of each button, tab and choice.
    fn accessible_controls() -> Vec<(Role, String)> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            pill(ui, "Open files", Kind::Primary, 15.0);
            pill(ui, "Browse", Kind::Selected, 14.0);
            page_tab(ui, "Queue", false, 3, 0.0);
            close(ui, "Dismiss");
            window_button(ui, Icon::Close, true, "Close window");
            tab(ui, "Video", true);
            tab(ui, "Audio", false);
            preset_card(ui, 200.0, "Web 1080p", "MP4 \u{b7} H.264", true, true);
            preset_card(ui, 200.0, "Web 720p", "MP4 \u{b7} H.264", false, false);
            disclosure(ui, "Customize", "MP4", false);
        });
        out.textures_delta.clear();
        let update = out.platform_output.accesskit_update.take().expect("accessibility is on");
        update
            .nodes
            .iter()
            .filter(|(_, n)| matches!(n.role(), Role::Button | Role::Tab | Role::RadioButton))
            .map(|(_, n)| (n.role(), n.label().unwrap_or_default().to_owned()))
            .collect()
    }

    #[test]
    fn every_custom_control_has_a_name_for_a_screen_reader() {
        let found = accessible_controls();
        for (role, want) in [
            (Role::Button, "Open files"),
            (Role::Button, "Browse"),
            (Role::Tab, "Queue (3)"),
            (Role::Button, "Dismiss"),
            (Role::Button, "Close window"),
            (Role::Button, "Customize"),
            (Role::Tab, "Video"),
            (Role::Tab, "Audio"),
            (Role::RadioButton, "Web 1080p, MP4 \u{b7} H.264, modified"),
            (Role::RadioButton, "Web 720p, MP4 \u{b7} H.264"),
        ] {
            assert!(found.iter().any(|(r, n)| *r == role && n == want), "no {role:?} named {want:?}, found {found:?}");
        }
        assert!(found.iter().all(|(_, n)| !n.is_empty()), "a control without a name: {found:?}");
    }
}
