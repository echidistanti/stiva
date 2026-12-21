//! Everything that is drawn. The state lives in `app`; this file reads it and records what the user did
//! as `Action`s, which are carried out after the frame has been drawn.

use crate::after::WhenDone;
use crate::app::{self, App, Last, Page, QueueTab, Report, Run, Setup, Source, Src, Tab};
use crate::encode::Job;
use crate::filters::{self, Crop, Deinterlace, Filters, Margins, Rotate, Strength};
use crate::model::{AUDIO_KBPS, AudioCodec, Container, Mixdown, RateMode, SIZE_STEPS, SvtTune, VideoCodec};
use crate::platform;
use crate::presets::{self, Group, Preset};
use crate::probe::{channel_name, human_bitrate, human_change, human_duration, human_size};
use crate::queue::{self, State};
use crate::settings::{DestMode, OnExists};
use crate::strings as s;
use crate::ui::{self, muted};
use eframe::egui::{self, Margin, RichText, Stroke};
use std::path::PathBuf;

pub enum Action {
    OpenPicker,
    CloseSource,
    AddToQueue,
    Encode,
    /// Stop was pressed: ask before the unfinished file is thrown away.
    AskStop,
    Stop,
    KeepEncoding,
    Pause,
    Resume,
    ShowEditor,
    ShowQueue,
    /// Stops the download of ffmpeg at its next chunk.
    CancelDownload,
    RemoveItem(u64),
    RetryItem(u64),
    /// Opens or closes a job on the queue page, to show the tracks it keeps.
    ToggleItem(u64),
    ClearFinished,
    ApplyPreset(String),
    SavePreset,
    OpenSaveAs,
    AskDelete,
    ExportPreset,
    ImportPreset,
    PickOutFolder,
    /// Gives every file still waiting the settings of this preset.
    ChangeQueuePreset(String),
    PickToolsDir,
    UseDownloaded,
    /// Use the ffmpeg and ffprobe in this folder, which the system has.
    #[cfg(not(windows))]
    UseToolsDir(PathBuf),
    Redownload,
    RetrySetup,
    Dismiss,
    OpenFile(PathBuf),
    Reveal(PathBuf),
    AskOverwrite,
    AskRename,
    AskCancel,
    Undo,
    DismissUndo,
    DismissRefused,
    DismissToast,
    CancelPower,
    PowerNow,
    SetContainer(Container),
}

/// A line of text that stops at the edge instead of pushing the buttons away.
fn clipped(ui: &mut egui::Ui, text: RichText) -> egui::Response {
    ui.add(egui::Label::new(text).truncate())
}

/// A pill that opens a menu under it when pressed.
fn pill_menu(ui: &mut egui::Ui, text: &str, add: impl FnOnce(&mut egui::Ui)) {
    let button = ui::button(ui, text, ui::Kind::Soft);
    egui::Popup::menu(&button).show(add);
}

/// The name of a setting, level with the first line of its control even when the control is several lines tall.
fn label_cell(ui: &mut egui::Ui, text: &str) {
    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.add_space(6.0);
        ui.label(muted(text));
    });
}

/// One line of the settings: the name on the left, the control (and its hint below it) on the right.
fn setting_row(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(120.0, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(egui::vec2(120.0, 30.0));
            ui.label(muted(name));
        });
        ui.vertical(add);
    });
}

fn amber(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(ui::T_CAPTION).color(ui::WARN));
}

fn video_line(info: &crate::probe::SourceInfo) -> Option<String> {
    let v = info.video.as_ref()?;
    let mut t = format!("{} {}x{}", v.codec.to_uppercase(), v.width, v.height);
    if v.fps > 0.0 {
        t.push_str(&format!(" {:.2} fps", v.fps).replace(".00 fps", " fps"));
    }
    Some(t)
}

fn sub_label(i: usize, t: &crate::probe::SubTrack) -> String {
    let mut parts = vec![format!("Track {}", i + 1)];
    if !t.lang.is_empty() {
        parts.push(t.lang.clone());
    }
    if !t.title.is_empty() {
        parts.push(t.title.clone());
    }
    parts.push(
        match t.codec.as_str() {
            "subrip" | "srt" => "SubRip",
            "ass" | "ssa" => "ASS",
            "mov_text" => "MP4 text",
            "webvtt" => "WebVTT",
            "hdmv_pgs_subtitle" => "Blu-ray picture",
            "dvd_subtitle" => "DVD picture",
            other => other,
        }
        .to_string(),
    );
    if t.forced {
        parts.push("forced".into());
    }
    parts.join(" · ")
}

fn audio_label(i: usize, t: &crate::probe::AudioTrack) -> String {
    let mut parts = vec![format!("Track {}", i + 1)];
    if !t.lang.is_empty() {
        parts.push(t.lang.clone());
    }
    if !t.title.is_empty() {
        parts.push(t.title.clone());
    }
    parts.push(t.codec.to_uppercase());
    parts.push(channel_name(t.channels, &t.layout));
    if t.sample_rate > 0 {
        parts.push(format!("{} kHz", t.sample_rate as f32 / 1000.0));
    }
    if let Some(b) = t.bit_rate {
        parts.push(human_bitrate(b));
    }
    parts.join(" · ")
}

impl App {
    /// Open files, then the two pages of the window as tabs that stay where they are, then the options at the right.
    /// Built in the order it is read, so the keyboard goes from left to right.
    fn top_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ready = self.tools().is_some();
        let flash = self.flash_level();
        if flash > 0.0 {
            ui.ctx().request_repaint();
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add_enabled_ui(ready, |ui| {
                if ui::pill(ui, s::OPEN_FILE, ui::Kind::Soft, ui::T_BODY).on_hover_text(s::TIP_OPEN).clicked() {
                    actions.push(Action::OpenPicker);
                }
                ui.add_space(12.0);
                let file = ui::page_tab(ui, s::PAGE_FILE, self.page == Page::Editor, 0, 0.0).on_hover_text(s::TIP_PAGE_FILE);
                if file.clicked() {
                    actions.push(Action::ShowEditor);
                }
                let queue = ui::page_tab(ui, s::PAGE_QUEUE, self.page == Page::Queue, self.queue.open(), flash).on_hover_text(s::TIP_QUEUE);
                if queue.clicked() {
                    actions.push(Action::ShowQueue);
                }
            });
            ui::push_right(ui, ui::pill_width(ui, s::OPTIONS, ui::T_BODY));
            let kind = if self.show_options { ui::Kind::Selected } else { ui::Kind::Soft };
            if ui::pill(ui, s::OPTIONS, kind, ui::T_BODY).on_hover_text(s::TIP_OPTIONS).clicked() {
                self.show_options = !self.show_options;
            }
        });
    }

    /// The options float over the window, under the gear, so the rest does not jump when they open.
    fn options_area(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        egui::Area::new(egui::Id::NULL.with("options"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_TOP, [-16.0, ui::TITLE_HEIGHT + 62.0])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(ui::CARD)
                    .stroke(Stroke::new(1.0, ui::LINE))
                    .corner_radius(egui::CornerRadius::same(14))
                    .inner_margin(Margin::same(16))
                    .shadow(egui::Shadow { offset: [0, 6], blur: 24, spread: 0, color: egui::Color32::from_black_alpha(130) })
                    .show(ui, |ui| {
                        ui.set_width(600.0);
                        self.options_card(ui, actions);
                    });
            });
    }

    fn options_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::Grid::new("options").num_columns(2).spacing([18.0, 12.0]).show(ui, |ui| {
            label_cell(ui, s::OPT_EXISTS);
            let before = self.set.on_exists;
            egui::ComboBox::from_id_salt("exists").selected_text(self.set.on_exists.label()).width(220.0).show_ui(ui, |ui| {
                for o in OnExists::ALL {
                    ui.selectable_value(&mut self.set.on_exists, o, o.label());
                }
            });
            if self.set.on_exists != before {
                self.mark_dirty();
            }
            ui.end_row();
            label_cell(ui, s::OPT_TEXT_SIZE);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let ctx = ui.ctx().clone();
                    if ui::button(ui, s::OPT_SMALLER, ui::Kind::Soft).clicked() {
                        egui::gui_zoom::zoom_out(&ctx);
                    }
                    if ui::button(ui, s::OPT_LARGER, ui::Kind::Soft).clicked() {
                        egui::gui_zoom::zoom_in(&ctx);
                    }
                    if ui::button(ui, s::OPT_TEXT_NORMAL, ui::Kind::Soft).clicked() {
                        ctx.set_zoom_factor(1.0);
                    }
                    ui.label(muted(format!("{}%", (ctx.zoom_factor() * 100.0).round() as u32)));
                });
                ui.label(muted(s::OPT_TEXT_HINT));
            });
            ui.end_row();
            label_cell(ui, s::OPT_FFMPEG);
            ui.vertical(|ui| {
                let version = self.caps.as_ref().map(|c| c.version.clone()).unwrap_or_default();
                #[cfg(windows)]
                let origin = if self.using_custom_tools() { s::OPT_FFMPEG_CUSTOM } else { s::OPT_FFMPEG_OWN };
                #[cfg(not(windows))]
                let origin = match (self.using_custom_tools(), self.using_system_tools()) {
                    (true, true) => s::OPT_FFMPEG_SYSTEM,
                    (true, false) => s::OPT_FFMPEG_CUSTOM,
                    _ => s::OPT_FFMPEG_OWN,
                };
                ui.label(muted(format!("{origin}. {version}")));
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    if ui::button(ui, s::CHOOSE_FOLDER, ui::Kind::Soft).clicked() {
                        actions.push(Action::PickToolsDir);
                    }
                    // Outside Windows there may be no downloaded copy to go back to, and there is the system's own.
                    let downloaded = cfg!(windows) || crate::deps::downloaded().is_some();
                    #[cfg(not(windows))]
                    if let Some(sys) = self.system_tools.as_ref().filter(|_| !self.using_system_tools()) {
                        if let Some(dir) = sys.ffmpeg.parent() {
                            if ui::button(ui, s::OPT_USE_SYSTEM, ui::Kind::Soft).clicked() {
                                actions.push(Action::UseToolsDir(dir.to_path_buf()));
                            }
                        }
                    }
                    if self.set.ffmpeg_dir.is_some() && downloaded && ui::button(ui, s::OPT_USE_DOWNLOADED, ui::Kind::Soft).clicked() {
                        actions.push(Action::UseDownloaded);
                    }
                    if self.set.ffmpeg_dir.is_none() || !downloaded {
                        #[cfg(windows)]
                        let label = s::OPT_UPDATE;
                        #[cfg(not(windows))]
                        let label = if downloaded { s::OPT_UPDATE } else { s::OPT_DOWNLOAD };
                        if ui::button(ui, label, ui::Kind::Soft).on_hover_text(s::OPT_UPDATE_TIP).clicked() {
                            actions.push(Action::Redownload);
                        }
                    }
                });
            });
            ui.end_row();
        });
    }

    fn setup_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        match &self.setup {
            Setup::Checking => {
                // Usually over in a moment: the card shows only if it takes long enough to be noticed.
                let wait = std::time::Duration::from_millis(400);
                if self.setup_started.elapsed() < wait {
                    ui.ctx().request_repaint_after(wait);
                    return;
                }
                ui.add_space((ui.available_height() * 0.18).max(10.0));
                ui::card(ui, ui::CARD, Stroke::new(1.0, ui::LINE), |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(ui::T_BODY).color(ui::MUTED));
                        ui.label(muted(s::SETUP_CHECKING));
                    });
                });
            }
            Setup::Downloading { status, frac } => {
                ui.add_space((ui.available_height() * 0.18).max(10.0));
                ui::card(ui, ui::CARD, Stroke::new(1.0, ui::LINE), |ui| {
                    ui.label(RichText::new(s::SETUP_TITLE).size(ui::T_HEADING).strong());
                    ui.label(muted(s::SETUP_BODY));
                    ui.add_space(8.0);
                    ui::bar(ui, *frac, ui::ACCENT);
                    ui.label(muted(status.clone()));
                    // Only while bytes arrive: checking and unpacking take seconds and cannot be stopped halfway.
                    if frac.is_some() {
                        ui.add_space(6.0);
                        if ui::button(ui, s::CANCEL, ui::Kind::Soft).clicked() {
                            actions.push(Action::CancelDownload);
                        }
                    }
                });
            }
            #[cfg(not(windows))]
            Setup::Choose { system } => {
                ui.add_space((ui.available_height() * 0.18).max(10.0));
                let system = system.clone();
                ui::card(ui, ui::CARD, Stroke::new(1.0, ui::LINE), |ui| match &system {
                    Some((tools, version)) => {
                        ui.label(RichText::new(s::SETUP_FOUND_TITLE).size(ui::T_HEADING).strong());
                        ui.label(muted(format!("{} · {}", tools.ffmpeg.display(), version.strip_prefix("ffmpeg ").unwrap_or(version))));
                        ui.label(muted(s::SETUP_FOUND_BODY));
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if let Some(dir) = tools.ffmpeg.parent() {
                                if ui::pill(ui, s::SETUP_USE_THIS, ui::Kind::Primary, ui::T_BODY).clicked() {
                                    actions.push(Action::UseToolsDir(dir.to_path_buf()));
                                }
                            }
                            if ui::button(ui, s::SETUP_DOWNLOAD_FULL, ui::Kind::Soft).clicked() {
                                actions.push(Action::Redownload);
                            }
                            if ui::button(ui, s::CHOOSE_FOLDER, ui::Kind::Soft).clicked() {
                                actions.push(Action::PickToolsDir);
                            }
                        });
                    }
                    None => {
                        ui.label(RichText::new(s::SETUP_NONE_TITLE).size(ui::T_HEADING).strong());
                        ui.label(muted(s::SETUP_NONE_BODY));
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui::pill(ui, s::SETUP_DOWNLOAD, ui::Kind::Primary, ui::T_BODY).clicked() {
                                actions.push(Action::Redownload);
                            }
                            if ui::button(ui, s::CHOOSE_FOLDER, ui::Kind::Soft).clicked() {
                                actions.push(Action::PickToolsDir);
                            }
                            if ui::button(ui, s::RETRY, ui::Kind::Soft).clicked() {
                                actions.push(Action::RetrySetup);
                            }
                        });
                    }
                });
            }
            Setup::Failed(why) => {
                ui.add_space((ui.available_height() * 0.18).max(10.0));
                let why = why.clone();
                // A download the user called off is not an error.
                let cancelled = why == crate::deps::CANCELLED;
                let (title, color, edge) =
                    if cancelled { (s::SETUP_CANCELLED, ui::TEXT, ui::LINE) } else { (s::SETUP_FAILED, ui::DANGER, ui::DANGER_DIM) };
                ui::card(ui, ui::CARD, Stroke::new(1.0, edge), |ui| {
                    ui.label(RichText::new(title).size(ui::T_HEADING).strong().color(color));
                    ui.label(muted(why));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui::pill(ui, s::RETRY, ui::Kind::Primary, ui::T_BODY).clicked() {
                            actions.push(Action::RetrySetup);
                        }
                        if ui::button(ui, s::CHOOSE_FOLDER, ui::Kind::Soft).clicked() {
                            actions.push(Action::PickToolsDir);
                        }
                    });
                });
            }
            Setup::Ready(_) => {}
        }
    }

    fn source_card(&mut self, ui: &mut egui::Ui, hovering: bool, compact: bool, actions: &mut Vec<Action>) {
        let container = self.set.encode.container;
        let outline = if hovering { Stroke::new(1.5, ui::ACCENT) } else { Stroke::new(1.0, ui::LINE) };
        match &mut self.src {
            Src::Empty => ui::card(ui, ui::CARD, outline, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(14.0);
                    ui::empty_icon(ui, hovering);
                    ui.add_space(6.0);
                    let (title, body) = if platform::drop_works() { (s::DROP_TITLE, s::DROP_BODY) } else { (s::OPEN_TITLE, s::OPEN_BODY) };
                    ui.label(RichText::new(if hovering { s::DROP_RELEASE } else { title }).size(ui::T_HEADING).strong());
                    ui.label(muted(body));
                    ui.add_space(14.0);
                });
            }),
            Src::Scanning(p) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui::card(ui, ui::CARD, outline, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(ui::T_HEADING).color(ui::MUTED));
                        ui.label(muted(format!("{} {name}...", s::READING)));
                    });
                });
            }
            Src::Failed(p, why) => {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let (sentence, details) =
                    why.split_once('\n').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((why.clone(), String::new()));
                ui::card(ui, ui::CARD, Stroke::new(1.0, ui::DANGER_DIM), |ui| {
                    ui.label(RichText::new(name).size(ui::T_BODY).strong());
                    ui.label(RichText::new(sentence).size(ui::T_CAPTION).color(ui::DANGER));
                    if !details.is_empty() {
                        egui::CollapsingHeader::new(muted(s::DETAILS)).id_salt("probe_details").show(ui, |ui| {
                            ui.label(muted(details));
                        });
                    }
                });
            }
            Src::Ready(src) => {
                let mut close = false;
                let mut make = None;
                ui::card(ui, ui::CARD, outline, |ui| source_details(ui, src, container, compact, &mut close, &mut make));
                if close {
                    actions.push(Action::CloseSource);
                }
                if let Some(c) = make {
                    actions.push(Action::SetContainer(c));
                }
            }
        }
    }

    /// The presets as cards, grouped by what they are for; the audio ones first for a file that is only sound.
    fn preset_grid(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let selected = self.set.preset.clone().filter(|n| self.preset(n).is_some());
        let modified = self.preset_modified();
        let sound_only = matches!(&self.src, Src::Ready(src) if src.info.video.is_none());
        let mut order = Group::ALL.to_vec();
        if sound_only {
            order.retain(|g| *g != Group::Audio);
            order.insert(0, Group::Audio);
        }
        let mut sections: Vec<(&str, Vec<&Preset>)> =
            order.iter().map(|g| (g.label(), self.builtin.iter().filter(|p| Group::of(&p.name) == Some(*g)).collect::<Vec<_>>())).collect();
        if !self.user_presets.is_empty() {
            sections.push((s::PRESET_YOURS, self.user_presets.iter().collect()));
        }
        let gap = 8.0;
        let room = ui.available_width();
        let cols = (((room + gap) / (PRESET_CARD_MIN + gap)).floor() as usize).clamp(1, 3);
        let width = (room - gap * (cols as f32 - 1.0)) / cols as f32;
        let mut pick = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
            for (label, presets) in sections.iter().filter(|(_, p)| !p.is_empty()) {
                ui.label(muted(*label));
                for row in presets.chunks(cols) {
                    ui.horizontal(|ui| {
                        for p in row {
                            let on = selected.as_deref() == Some(p.name.as_str());
                            let detail = presets::detail(&p.settings);
                            if ui::preset_card(ui, width, &p.name, &detail, on, on && modified).clicked() {
                                pick = Some(p.name.clone());
                            }
                        }
                    });
                }
            }
        });
        if let Some(n) = pick {
            actions.push(Action::ApplyPreset(n));
        }
    }

    fn settings_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let caps = self.caps.clone();
        let has = |enc: &str| caps.as_ref().is_none_or(|c| c.has(enc));
        let before = self.set.encode.clone();
        // The bitrate a target size comes to for the file in the window, so the choice can be judged.
        let target_hint = match &self.src {
            Src::Ready(src) if self.set.encode.rate == RateMode::TargetSize => {
                let job = Job {
                    src: src.info.clone(),
                    audio_sel: src.audio_selection(),
                    settings: self.set.encode.clone(),
                    range: src.range().ok().flatten(),
                    ..Default::default()
                };
                Some(job.target_kbps())
            }
            _ => None,
        };
        let selected = self.set.preset.clone().filter(|n| self.preset(n).is_some());
        let own = selected.as_deref().is_some_and(|n| !self.is_builtin(n));
        let modified = self.preset_modified();
        let summary = match selected {
            Some(_) => queue::summary(&self.set.encode),
            None => format!("{} \u{b7} {}", s::PRESET_CUSTOM, queue::summary(&self.set.encode)),
        };
        ui::card(ui, ui::CARD, Stroke::new(1.0, ui::LINE), |ui| {
            self.preset_grid(ui, actions);
            ui.add_space(8.0);
            let open = self.set.customize;
            let head = ui::disclosure(ui, s::CUSTOMIZE, &summary, open);
            if head.clicked() {
                self.set.customize = !open;
                self.mark_dirty();
                // Opened under a tall grid, the settings would be below the fold: bring them up to the top.
                if !open {
                    ui.scroll_to_rect(head.rect, Some(egui::Align::Min));
                }
            }
            if !self.set.customize {
                if let Some(n) = &self.note {
                    ui.add_space(6.0);
                    amber(ui, n);
                }
                return;
            }
            ui.add_space(6.0);
            ui::tab_strip(ui, |ui| {
                for (tab, name) in
                    [(Tab::Output, s::TAB_OUTPUT), (Tab::Video, s::TAB_VIDEO), (Tab::Audio, s::TAB_AUDIO), (Tab::Filters, s::TAB_FILTERS)]
                {
                    if ui::tab(ui, name, self.tab == tab).clicked() {
                        self.tab = tab;
                    }
                }
                // At the right, as they are read: Save (for your own preset, once changed), Save as, then the menu.
                let gap = 8.0;
                ui.spacing_mut().item_spacing.x = gap;
                let save = own && modified;
                let right_w = ui::pill_width(ui, s::PRESET_SAVE_AS, ui::T_BODY)
                    + gap
                    + ui::pill_width(ui, s::PRESET_MORE, ui::T_BODY)
                    + if save { ui::pill_width(ui, s::PRESET_SAVE, ui::T_BODY) + gap } else { 0.0 };
                ui::push_right(ui, right_w);
                if save && ui::button(ui, s::PRESET_SAVE, ui::Kind::Soft).clicked() {
                    actions.push(Action::SavePreset);
                }
                if ui::button(ui, s::PRESET_SAVE_AS, ui::Kind::Soft).clicked() {
                    actions.push(Action::OpenSaveAs);
                }
                pill_menu(ui, s::PRESET_MORE, |ui| {
                    if ui.button(s::PRESET_EXPORT).clicked() {
                        actions.push(Action::ExportPreset);
                    }
                    if ui.button(s::PRESET_IMPORT).clicked() {
                        actions.push(Action::ImportPreset);
                    }
                    if own && ui.button(s::PRESET_DELETE).clicked() {
                        actions.push(Action::AskDelete);
                    }
                });
            });
            ui.add_space(10.0);
            let enc = &mut self.set.encode;
            match self.tab {
                Tab::Output => {
                    setting_row(ui, s::FORMAT, |ui| {
                        egui::ComboBox::from_id_salt("container").selected_text(enc.container.label()).width(190.0).show_ui(ui, |ui| {
                            for c in Container::ALL {
                                ui.selectable_value(&mut enc.container, c, c.label());
                            }
                        });
                        ui.label(muted(app::container_note(enc.container)));
                    });
                    if !enc.container.audio_only() {
                        setting_row(ui, s::SIZE_LABEL, |ui| {
                            let step = SIZE_STEPS.iter().find(|(_, l, sh)| enc.max_size == Some((*l, *sh)));
                            let shown = match (enc.max_size, step) {
                                (None, _) => s::SIZE_SOURCE,
                                (Some(_), Some((name, ..))) => name,
                                (Some(_), None) => s::SIZE_CUSTOM,
                            };
                            egui::ComboBox::from_id_salt("size").selected_text(shown).width(190.0).show_ui(ui, |ui| {
                                ui.selectable_value(&mut enc.max_size, None, s::SIZE_SOURCE);
                                for (name, l, sh) in SIZE_STEPS {
                                    ui.selectable_value(&mut enc.max_size, Some((l, sh)), name);
                                }
                            });
                            ui.label(muted(s::SIZE_HINT));
                        });
                        if let Some((w, h)) = &mut enc.max_size {
                            setting_row(ui, s::SIZE_FIT, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add(egui::DragValue::new(w).range(64..=16384).suffix(" px"));
                                    ui.label(muted("x"));
                                    ui.add(egui::DragValue::new(h).range(64..=16384).suffix(" px"));
                                });
                                ui.label(muted(s::SIZE_FIT_HINT));
                            });
                        }
                    }
                }
                Tab::Filters => {
                    if enc.container.audio_only() {
                        ui.label(muted(s::NO_VIDEO_HERE));
                    } else {
                        filters_tab(ui, &mut enc.filters);
                    }
                }
                Tab::Video => {
                    if enc.container.audio_only() {
                        ui.label(muted(s::NO_VIDEO_HERE));
                    } else {
                        setting_row(ui, s::VIDEO_CODEC, |ui| {
                            let mut pick = enc.video_codec;
                            egui::ComboBox::from_id_salt("vcodec").selected_text(enc.video_codec.label()).width(190.0).show_ui(ui, |ui| {
                                for c in enc.container.video_codecs() {
                                    let ok = has(c.encoder());
                                    if c.is_hardware() && !ok {
                                        continue; // no such chip here: not worth a greyed-out line
                                    }
                                    let text = if ok { c.label().to_string() } else { format!("{} ({})", c.label(), s::NOT_IN_FFMPEG) };
                                    ui.add_enabled_ui(ok, |ui| ui.selectable_value(&mut pick, *c, text));
                                }
                            });
                            enc.set_video_codec(pick);
                        });
                        setting_row(ui, s::VIDEO_BITS, |ui| {
                            if caps.as_ref().is_some_and(|c| c.has_ten_bit(enc.video_codec.encoder())) {
                                let shown = if enc.bit_depth >= 10 { s::BITS_10 } else { s::BITS_8 };
                                egui::ComboBox::from_id_salt("bits").selected_text(shown).width(190.0).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut enc.bit_depth, 8, s::BITS_8);
                                    ui.selectable_value(&mut enc.bit_depth, 10, s::BITS_10);
                                });
                                ui.label(muted(s::BITS_HINT));
                            } else {
                                ui.add_enabled_ui(false, |ui| {
                                    egui::ComboBox::from_id_salt("bits").selected_text(s::BITS_ONLY_8).width(190.0).show_ui(ui, |_| {});
                                });
                                let why =
                                    if enc.video_codec.can_ten_bit() && caps.is_some() { s::BITS_FAILED_HINT } else { s::BITS_ONLY_8_HINT };
                                ui.label(muted(why));
                            }
                        });
                        let bitrate_ok = caps.as_ref().is_none_or(|c| c.has_bitrate(enc.video_codec));
                        setting_row(ui, s::RATE_MODE, |ui| {
                            egui::ComboBox::from_id_salt("rate").selected_text(enc.rate.label()).width(190.0).show_ui(ui, |ui| {
                                for m in RateMode::ALL {
                                    ui.add_enabled_ui(m == RateMode::Quality || bitrate_ok, |ui| {
                                        ui.selectable_value(&mut enc.rate, m, m.label())
                                    });
                                }
                            });
                            if !bitrate_ok {
                                ui.label(muted(s::RATE_NEEDS_CHIP_TEST));
                            }
                        });
                        match enc.rate {
                            RateMode::Quality => setting_row(ui, s::RATE_QUALITY, |ui| {
                                let (lo, hi) = enc.video_codec.crf_range();
                                ui.horizontal(|ui| {
                                    ui.label(muted(s::BETTER));
                                    ui.add(egui::Slider::new(&mut enc.crf, lo..=hi).show_value(true));
                                    ui.label(muted(s::SMALLER));
                                });
                                ui.label(muted(if enc.video_codec.is_hardware() {
                                    s::VIDEO_QUALITY_HINT_HW
                                } else {
                                    s::VIDEO_QUALITY_HINT
                                }));
                            }),
                            RateMode::Bitrate => setting_row(ui, s::RATE_BITRATE, |ui| {
                                ui.add(egui::DragValue::new(&mut enc.video_kbps).range(50..=200_000).speed(20.0).suffix(" kb/s"));
                                ui.label(muted(s::RATE_BITRATE_HINT));
                            }),
                            RateMode::TargetSize => setting_row(ui, s::RATE_SIZE, |ui| {
                                ui.add(egui::DragValue::new(&mut enc.target_mb).range(1..=200_000).speed(5.0).suffix(" MB"));
                                ui.label(muted(s::RATE_SIZE_HINT));
                                match &target_hint {
                                    Some(Ok(k)) => ui.label(muted(format!(
                                        "That is about {} for the video of this file.",
                                        human_bitrate(u64::from(*k) * 1000)
                                    ))),
                                    Some(Err(e)) => ui.label(RichText::new(e.clone()).size(ui::T_CAPTION).color(ui::WARN)),
                                    None => ui.label(muted(s::RATE_SIZE_NEEDS_FILE)),
                                };
                            }),
                        }
                        if enc.rate != RateMode::Quality && enc.video_codec.can_two_pass() {
                            setting_row(ui, s::TWO_PASS, |ui| {
                                ui.checkbox(&mut enc.two_pass, s::TWO_PASS_HINT);
                            });
                        }
                        if enc.video_codec.has_speed() {
                            setting_row(ui, s::VIDEO_SPEED, |ui| {
                                egui::ComboBox::from_id_salt("preset").selected_text(enc.preset.clone()).width(190.0).show_ui(ui, |ui| {
                                    for p in enc.video_codec.presets() {
                                        ui.selectable_value(&mut enc.preset, p.to_string(), *p);
                                    }
                                });
                                ui.label(muted(s::VIDEO_SPEED_HINT));
                            });
                        }
                        if enc.video_codec == VideoCodec::SvtAv1 {
                            setting_row(ui, s::SVT_TUNE, |ui| {
                                egui::ComboBox::from_id_salt("svt_tune").selected_text(enc.svt_tune.label()).width(190.0).show_ui(
                                    ui,
                                    |ui| {
                                        for t in SvtTune::ALL {
                                            ui.selectable_value(&mut enc.svt_tune, t, t.label());
                                        }
                                    },
                                );
                                ui.label(muted(s::SVT_TUNE_HINT));
                            });
                            setting_row(ui, s::FILM_GRAIN, |ui| {
                                ui.add(
                                    egui::Slider::new(&mut enc.film_grain, 0..=50)
                                        .custom_formatter(|v, _| if v < 1.0 { s::FILM_GRAIN_OFF.to_string() } else { format!("{v:.0}") }),
                                );
                                ui.label(muted(s::FILM_GRAIN_HINT));
                                if enc.film_grain > 0 {
                                    ui.checkbox(&mut enc.grain_denoise, s::GRAIN_DENOISE);
                                }
                            });
                        }
                        setting_row(ui, s::EXTRA_VIDEO, |ui| {
                            ui::edit_menu(&ui.add(
                                egui::TextEdit::singleline(&mut enc.extra_video).hint_text(s::EXTRA_VIDEO_EXAMPLE).desired_width(300.0),
                            ));
                            ui.label(muted(s::EXTRA_VIDEO_HINT));
                        });
                        if enc.video_codec.is_hardware() {
                            ui.add_space(4.0);
                            ui.label(muted(s::HARDWARE_NOTE));
                            if enc.video_codec.is_av1() {
                                ui.label(muted(s::AV1_HW_NOTE));
                            }
                        }
                    }
                }
                Tab::Audio => {
                    setting_row(ui, s::AUDIO_CODEC, |ui| {
                        let mut pick = enc.audio_codec;
                        egui::ComboBox::from_id_salt("acodec").selected_text(enc.audio_codec.label()).width(190.0).show_ui(ui, |ui| {
                            for c in enc.container.audio_codecs() {
                                let ok = c.encoder().is_none_or(&has);
                                let text = if ok { c.label().to_string() } else { format!("{} ({})", c.label(), s::NOT_IN_FFMPEG) };
                                ui.add_enabled_ui(ok, |ui| ui.selectable_value(&mut pick, *c, text));
                            }
                        });
                        enc.set_audio_codec(pick);
                    });
                    if enc.audio_codec.has_bitrate() {
                        setting_row(ui, s::AUDIO_BITRATE, |ui| {
                            egui::ComboBox::from_id_salt("kbps").selected_text(format!("{} kb/s", enc.audio_kbps)).width(190.0).show_ui(
                                ui,
                                |ui| {
                                    for k in AUDIO_KBPS {
                                        ui.selectable_value(&mut enc.audio_kbps, k, format!("{k} kb/s"));
                                    }
                                },
                            );
                        });
                    }
                    if !matches!(enc.audio_codec, AudioCodec::Copy | AudioCodec::None) {
                        setting_row(ui, s::AUDIO_MIXDOWN, |ui| {
                            egui::ComboBox::from_id_salt("mixdown").selected_text(enc.mixdown.label()).width(190.0).show_ui(ui, |ui| {
                                for m in Mixdown::ALL {
                                    ui.selectable_value(&mut enc.mixdown, m, m.label());
                                }
                            });
                            ui.label(muted(s::AUDIO_MIXDOWN_HINT));
                        });
                        setting_row(ui, s::AUDIO_GAIN, |ui| {
                            ui.add(egui::Slider::new(&mut enc.gain_db, -20.0..=20.0).suffix(" dB").fixed_decimals(1));
                        });
                    }
                    match enc.audio_codec {
                        AudioCodec::Copy => {
                            ui.add_space(4.0);
                            ui.label(muted(s::AUDIO_COPY_NOTE));
                        }
                        AudioCodec::None => {
                            ui.add_space(4.0);
                            ui.label(muted(s::AUDIO_NONE_NOTE));
                        }
                        _ => {}
                    }
                }
            }
            if let Some(n) = &self.note {
                ui.add_space(6.0);
                amber(ui, n);
            }
        });
        self.after_settings_edit(&before);
    }

    /// Where the files go, at the left; the action of the window at the bottom right, where the eye ends up. Built in
    /// the order it is read, so the keyboard reaches the path and its choices before the button that starts the work.
    fn destination_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let shown = self.out_dir_for_display();
        let paused = self.run.as_ref().map(Run::is_paused);
        let waiting = self.queue.waiting();
        let file_open = matches!(self.src, Src::Ready(_));
        let can_encode = self.can_encode();
        let editor = self.page == Page::Editor;
        // Says which files the button takes: the one in the window and the ones that wait.
        let encode_text = match (file_open, waiting) {
            (true, w) if w > 0 => format!("{} {w} {}", s::ENCODE_THIS_AND, s::ENCODE_WAITING),
            (false, w) if w > 1 => format!("{} {w} files", s::ENCODE),
            _ => s::ENCODE.to_string(),
        };
        let (pause_text, pause_action, pause_tip) = match paused {
            Some(true) => (s::RESUME, Action::Resume, s::TIP_RESUME),
            _ => (s::PAUSE, Action::Pause, s::TIP_PAUSE),
        };
        ui.horizontal(|ui| {
            let gap = 8.0;
            ui.spacing_mut().item_spacing.x = gap;
            // What sits at the right, measured first: Add to queue in the editor, then Encode; while a file is being
            // encoded, Stop and then Pause. Pause takes the corner where Encode was, so a second click on the same spot
            // pauses, which can be undone, and never throws the work away.
            let add_w = if editor { ui::pill_width(ui, s::ADD_TO_QUEUE, ui::T_BODY) + gap } else { 0.0 };
            let right_w = add_w
                + match paused {
                    Some(_) => ui::pill_width(ui, s::STOP, ui::T_TITLE) + gap + ui::pill_width(ui, pause_text, ui::T_TITLE),
                    None => ui::pill_width(ui, &encode_text, ui::T_TITLE),
                };
            // Where the file goes, as one group on the left: the path and what to do with it.
            ui.label(muted(s::SAVE_TO));
            // What the controls after the path take, so the path gets the rest and is cut at its end.
            let controls = 270.0;
            let room = (ui.available_width() - controls - right_w - 12.0).max(80.0);
            ui.scope(|ui| {
                ui.set_max_width(room);
                clipped(ui, RichText::new(shown.display().to_string()).size(ui::T_CAPTION).color(ui::TEXT));
            });
            let mut next = self.dest_mode_next();
            ui.add_enabled_ui(!next, |ui| {
                if ui::button(ui, s::CHANGE, ui::Kind::Soft).clicked() {
                    actions.push(Action::PickOutFolder);
                }
            });
            if ui.checkbox(&mut next, s::NEXT_TO_SOURCE).changed() {
                self.set.dest_mode = if next { DestMode::NextToSource } else { DestMode::Folder };
                self.mark_dirty();
            }
            ui::push_right(ui, right_w);
            // Next to the action of the window: the file in it goes into the queue instead, and the next one can be set up.
            if editor {
                ui.add_enabled_ui(file_open, |ui| {
                    let r = ui::button(ui, s::ADD_TO_QUEUE, ui::Kind::Soft);
                    let r = if file_open { r.on_hover_text(s::TIP_ADD) } else { r.on_disabled_hover_text(s::TIP_ADD_DISABLED) };
                    if r.clicked() {
                        actions.push(Action::AddToQueue);
                    }
                });
            }
            match paused {
                Some(_) => {
                    if ui::pill(ui, s::STOP, ui::Kind::Soft, ui::T_TITLE).on_hover_text(s::TIP_STOP).clicked() {
                        actions.push(Action::AskStop);
                    }
                    if ui::pill(ui, pause_text, ui::Kind::Primary, ui::T_TITLE).on_hover_text(pause_tip).clicked() {
                        actions.push(pause_action);
                    }
                }
                None => {
                    ui.add_enabled_ui(can_encode, |ui| {
                        if ui::pill(ui, &encode_text, ui::Kind::Primary, ui::T_TITLE).on_hover_text(s::TIP_ENCODE).clicked() {
                            actions.push(Action::Encode);
                        }
                    });
                }
            }
        });
    }

    fn strip(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        if let Some(run) = &self.run {
            let span = run.job.span();
            let name = run.job.out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let frac = run.progress.and_then(|p| p.fraction(span));
            // The queue page has its own choice of what to do when done, so it is never there twice.
            let editor = self.page == Page::Editor;
            ui.horizontal(|ui| {
                let right = if editor { when_done_width(ui) } else { 0.0 };
                if run.is_paused() {
                    ui.label(RichText::new(s::PAUSED).size(ui::T_BODY).strong().color(ui::WARN));
                } else {
                    ui.label(RichText::new(s::ENCODING).size(ui::T_BODY).strong());
                }
                ui.scope(|ui| {
                    ui.set_max_width((ui.available_width() - right - 8.0).max(40.0));
                    clipped(ui, muted(name));
                });
                if editor {
                    ui::push_right(ui, right);
                    when_done_box(ui, "when_done_strip", &mut self.when_done);
                }
            });
            // On the queue page the card of the file being encoded has the progress: here only the log, once.
            if !editor {
                log_box(ui, &run.log, false, "log_run");
                return;
            }
            ui.add_space(4.0);
            ui::bar(ui, frac, ui::ACCENT);
            ui.add_space(2.0);
            let mut parts = vec![];
            if let Some(p) = &run.progress {
                if p.passes > 1 {
                    parts.push(format!("pass {} of {}", p.pass, p.passes));
                }
                if let Some(f) = frac {
                    parts.push(format!("{}%", (f * 100.0).floor() as u32));
                }
                if p.fps > 0.0 {
                    parts.push(format!("{:.1} fps", p.fps));
                }
                if p.speed > 0.0 {
                    parts.push(format!("{:.2}x", p.speed));
                }
            }
            parts.push(format!("{} elapsed", human_duration(run.active().as_secs_f64())));
            if let Some(eta) = run.eta() {
                parts.push(format!("{} left", human_duration(eta)));
            }
            if let Some(p) = &run.progress {
                if p.kbps > 0.0 {
                    parts.push(format!("{:.0} kb/s", p.kbps));
                }
                if p.size > 0 {
                    parts.push(human_size(p.size));
                }
            }
            let waiting = self.queue.waiting();
            if waiting > 0 {
                parts.push(format!("{waiting} {}", s::MORE_WAITING));
            }
            ui.label(muted(parts.join(" · ")));
            log_box(ui, &run.log, false, "log_run");
            return;
        }
        let Some(Last { report, name, log }) = &self.last else {
            return;
        };
        ui.horizontal(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let done = matches!(report, Report::Done { .. });
            let right_w = ui::SMALL_BUTTON
                + if done {
                    ui::pill_width(ui, s::SHOW_IN_FOLDER, ui::T_BODY) + gap + ui::pill_width(ui, s::PLAY, ui::T_BODY) + gap
                } else {
                    0.0
                };
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - right_w - gap).max(80.0));
                match report {
                    Report::Done { from, bytes, elapsed, .. } => {
                        ui.label(RichText::new(s::DONE).size(ui::T_BODY).strong().color(ui::SUCCESS));
                        clipped(ui, muted(format!("{name} · {} · {}", human_change(*from, *bytes), human_duration(elapsed.as_secs_f64()))));
                    }
                    Report::Failed { code, tail } => {
                        ui.label(RichText::new(s::FAILED).size(ui::T_BODY).strong().color(ui::DANGER));
                        let last = tail.last().cloned().unwrap_or_else(|| format!("ffmpeg stopped with code {}", code.unwrap_or(-1)));
                        clipped(ui, RichText::new(last).size(ui::T_CAPTION).color(ui::DANGER));
                    }
                    Report::Cancelled => {
                        ui.label(muted(s::STOPPED));
                    }
                    Report::Skipped(p) => {
                        ui.label(RichText::new(s::SKIPPED).size(ui::T_CAPTION).color(ui::WARN));
                        clipped(ui, muted(p.display().to_string()));
                    }
                }
            });
            ui::push_right(ui, right_w);
            if let Report::Done { out, .. } = report {
                if ui::button(ui, s::SHOW_IN_FOLDER, ui::Kind::Soft).clicked() {
                    actions.push(Action::Reveal(out.clone()));
                }
                if ui::button(ui, s::PLAY, ui::Kind::Primary).clicked() {
                    actions.push(Action::OpenFile(out.clone()));
                }
            }
            if ui::close(ui, s::DISMISS).on_hover_text(s::DISMISS).clicked() {
                actions.push(Action::Dismiss);
            }
        });
        if !log.is_empty() {
            log_box(ui, log, matches!(report, Report::Failed { .. }), "log_last");
        }
    }

    /// The few seconds before a sleep or a shutdown, in which it can still be called off.
    fn power_modal(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let Some((what, left)) = self.power_left() else { return };
        let (title, now) = match what {
            WhenDone::Shutdown => (s::POWER_SHUTDOWN, s::POWER_NOW_SHUTDOWN),
            _ => (s::POWER_SLEEP, s::POWER_NOW_SLEEP),
        };
        egui::Modal::new(egui::Id::NULL.with("power")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(RichText::new(format!("{title} {left} s")).size(ui::T_TITLE).strong());
            ui.add_space(4.0);
            ui.label(muted(s::POWER_BODY));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui::pill(ui, s::POWER_CANCEL, ui::Kind::Primary, ui::T_BODY).clicked() {
                    actions.push(Action::CancelPower);
                }
                if ui::button(ui, now, ui::Kind::Soft).clicked() {
                    actions.push(Action::PowerNow);
                }
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            actions.push(Action::CancelPower);
        }
    }

    /// Stop throws away the file being made and halts the queue: it asks first, as quitting does.
    fn stop_modal(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if !self.confirm_stop {
            return;
        }
        let Some(run) = &self.run else {
            // The encode ended while the question was open: there is nothing left to stop.
            self.confirm_stop = false;
            return;
        };
        let name = run.job.out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let waiting = self.queue.waiting();
        egui::Modal::new(egui::Id::NULL.with("stop")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(s::STOP_TITLE).size(ui::T_TITLE).strong());
            ui.add_space(4.0);
            ui.label(muted(format!("{} {name}", s::STOP_BODY)));
            if waiting > 0 {
                ui.label(muted(format!("{waiting} {}", s::STOP_WAITING)));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                // The safe answer leads; the one that throws the work away is red and last.
                if ui::pill(ui, s::QUIT_KEEP, ui::Kind::Primary, ui::T_BODY).clicked() {
                    actions.push(Action::KeepEncoding);
                }
                if ui::button(ui, s::STOP_YES, ui::Kind::Danger).clicked() {
                    actions.push(Action::Stop);
                }
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            actions.push(Action::KeepEncoding);
        }
    }

    /// Files of a batch that did not go into the queue, and why. It stays until the user closes it.
    fn refused_banner(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        const SHOWN: usize = 6;
        ui::card(ui, ui::CARD, Stroke::new(1.0, ui::WARN), |ui| {
            ui.horizontal_top(|ui| {
                // The text first and the button that closes it after, as they are read.
                let w = (ui.available_width() - ui::SMALL_BUTTON - 8.0).max(80.0);
                ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(w);
                    let n = self.refused.len();
                    let title = if n == 1 { s::REFUSED_ONE.to_string() } else { format!("{n} {}", s::REFUSED_MANY) };
                    ui.label(RichText::new(title).size(ui::T_BODY).strong().color(ui::WARN));
                    for (name, why) in self.refused.iter().take(SHOWN) {
                        let why = why.lines().next().unwrap_or_default();
                        ui.label(muted(format!("{name}: {why}")));
                    }
                    if self.refused.len() > SHOWN {
                        ui.label(muted(format!("and {} {}", self.refused.len() - SHOWN, s::REFUSED_MORE)));
                    }
                });
                if ui::close(ui, s::DISMISS).on_hover_text(s::DISMISS).clicked() {
                    actions.push(Action::DismissRefused);
                }
            });
        });
        ui.add_space(12.0);
    }

    /// The lines above the strip: what a click just did, and the way to take back what was taken away.
    fn notices(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        if let Some(t) = &self.toast {
            ui.horizontal(|ui| {
                let gap = ui.spacing().item_spacing.x;
                let view = t.view_queue && self.page == Page::Editor;
                let right_w = ui::SMALL_BUTTON + if view { ui::pill_width(ui, s::VIEW_QUEUE, ui::T_BODY) + gap } else { 0.0 };
                let color = if t.warn { ui::WARN } else { ui::SUCCESS };
                ui.label(RichText::new(&t.title).size(ui::T_BODY).strong().color(color));
                ui.scope(|ui| {
                    ui.set_max_width((ui.available_width() - right_w - gap).max(40.0));
                    clipped(ui, muted(&t.detail));
                });
                ui::push_right(ui, right_w);
                if view && ui::button(ui, s::VIEW_QUEUE, ui::Kind::Soft).clicked() {
                    actions.push(Action::ShowQueue);
                }
                if ui::close(ui, s::DISMISS).on_hover_text(s::DISMISS).clicked() {
                    actions.push(Action::DismissToast);
                }
            });
        }
        self.undo_line(ui, actions);
    }

    /// One line that gives back what was just taken away.
    fn undo_line(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let Some(text) = self.undo_text() else { return };
        ui.horizontal(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let right_w = ui::pill_width(ui, s::UNDO, ui::T_BODY) + gap + ui::SMALL_BUTTON;
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - right_w - gap).max(40.0));
                clipped(ui, muted(text));
            });
            ui::push_right(ui, right_w);
            if ui::button(ui, s::UNDO, ui::Kind::Soft).clicked() {
                actions.push(Action::Undo);
            }
            if ui::close(ui, s::DISMISS).on_hover_text(s::DISMISS).clicked() {
                actions.push(Action::DismissUndo);
            }
        });
    }

    /// Ctrl+O, Ctrl+Enter and Space, unless a question is open or the user is typing.
    fn shortcuts(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let modal =
            self.ask.is_some() || self.confirm_quit || self.confirm_stop || self.preset_name.is_some() || self.preset_delete.is_some();
        if modal || self.tools().is_none() {
            return;
        }
        let ctrl = egui::Modifiers::COMMAND;
        if ctx.input_mut(|i| i.consume_key(ctrl, egui::Key::Comma)) {
            self.show_options = !self.show_options;
        }
        if self.show_options && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.show_options = false;
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, egui::Key::O)) {
            actions.push(Action::OpenPicker);
        }
        if ctx.input_mut(|i| i.consume_key(ctrl, egui::Key::Enter)) && self.can_encode() {
            actions.push(Action::Encode);
        }
        // Ctrl+V with file paths opens them, as a drop would; text pasted into a field is for the field.
        if !ctx.egui_wants_keyboard_input() {
            let pasted: Vec<PathBuf> = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| if let egui::Event::Paste(t) = e { Some(platform::pasted_paths(t)) } else { None })
                    .flatten()
                    .collect()
            });
            if !pasted.is_empty() {
                self.open_files(pasted.into_iter().filter(|p| p.is_file()).collect());
            }
        }
        let idle = !ctx.egui_wants_keyboard_input() && ctx.memory(|m| m.focused().is_none());
        if idle && let Some(run) = &self.run {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                actions.push(if run.is_paused() { Action::Resume } else { Action::Pause });
            }
        }
    }

    fn ask_modal(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let Some(item) = self.ask.and_then(|id| self.queue.get(id)) else { return };
        let path = item.job.out.display().to_string();
        egui::Modal::new(egui::Id::NULL.with("ask_exists")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(s::ASK_TITLE).size(ui::T_TITLE).strong());
            ui.add_space(4.0);
            ui.label(muted(path));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                // The safe answer leads; the one that destroys a file is red and last.
                if ui::pill(ui, s::ASK_RENAME, ui::Kind::Primary, ui::T_BODY).clicked() {
                    actions.push(Action::AskRename);
                }
                if ui::button(ui, s::ASK_CANCEL, ui::Kind::Soft).clicked() {
                    actions.push(Action::AskCancel);
                }
                if ui::button(ui, s::ASK_OVERWRITE, ui::Kind::Danger).clicked() {
                    actions.push(Action::AskOverwrite);
                }
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            actions.push(Action::AskCancel);
        }
    }

    fn queue_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let (open, finished) = (self.queue.open(), self.queue.finished());
        let waiting = self.queue.waiting();
        let presets: Vec<String> = self.builtin.iter().chain(self.user_presets.iter()).map(|p| p.name.clone()).collect();
        ui::tab_strip(ui, |ui| {
            for (tab, text) in [
                (QueueTab::Queued, format!("{} ({open})", s::TAB_QUEUED)),
                (QueueTab::Completed, format!("{} ({finished})", s::TAB_COMPLETED)),
            ] {
                if ui::tab(ui, &text, self.qtab == tab).clicked() {
                    self.qtab = tab;
                }
            }
            // At the right, as they are read: what the tab offers, then what to do when everything is done.
            let gap = 8.0;
            ui.spacing_mut().item_spacing.x = gap;
            let change = self.qtab == QueueTab::Queued && waiting > 0;
            let clear = self.qtab == QueueTab::Completed && finished > 0;
            let right_w = when_done_width(ui)
                + if change { ui::pill_width(ui, s::CHANGE_PRESET, ui::T_BODY) + gap } else { 0.0 }
                + if clear { ui::pill_width(ui, s::CLEAR_COMPLETED, ui::T_BODY) + gap } else { 0.0 };
            ui::push_right(ui, right_w);
            // One preset for everything that has not started yet.
            if change {
                let button = ui::button(ui, s::CHANGE_PRESET, ui::Kind::Soft).on_hover_text(s::TIP_CHANGE_PRESET);
                egui::Popup::menu(&button).show(|ui| {
                    for name in &presets {
                        if ui.button(name).clicked() {
                            actions.push(Action::ChangeQueuePreset(name.clone()));
                        }
                    }
                });
            }
            if clear && ui::button(ui, s::CLEAR_COMPLETED, ui::Kind::Ghost).clicked() {
                actions.push(Action::ClearFinished);
            }
            when_done_box(ui, "when_done_queue", &mut self.when_done);
        });
        ui.add_space(10.0);
        let want_open = self.qtab == QueueTab::Queued;
        let rows: Vec<(u64, String, String, State, std::path::PathBuf)> = self
            .queue
            .items
            .iter()
            .filter(|i| i.state.is_open() == want_open)
            .map(|i| {
                let name = i.job.src.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                // The preset the job was set up with leads, so a queue of many files reads at a glance.
                let preset = self.preset_name_for(&i.job.settings).unwrap_or(s::PRESET_CUSTOM);
                (i.id, name, format!("{preset} \u{b7} {}", queue::summary(&i.job.settings)), i.state.clone(), i.job.out.clone())
            })
            .collect();
        if rows.is_empty() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                if want_open {
                    ui::empty_icon(ui, false);
                    ui.add_space(6.0);
                    ui.label(RichText::new(s::QUEUE_EMPTY_TITLE).size(ui::T_HEADING).strong());
                    ui.label(muted(if platform::drop_works() { s::QUEUE_EMPTY } else { s::QUEUE_EMPTY_NO_DROP }));
                    ui.add_space(14.0);
                    if ui::pill(ui, s::OPEN_FILE, ui::Kind::Soft, ui::T_BODY).on_hover_text(s::TIP_OPEN).clicked() {
                        actions.push(Action::OpenPicker);
                    }
                } else {
                    ui.label(muted(s::COMPLETED_EMPTY));
                }
            });
            return;
        }
        for (id, name, summary, state, out) in rows {
            let open = self.expanded.contains(&id);
            // The whole card answers a click and opens on the tracks; its buttons sit above it and keep their own clicks.
            let card = ui.scope_builder(egui::UiBuilder::new().id_salt(("queue_item", id)).sense(egui::Sense::click()), |ui| {
                // Text that can be selected would take the click for itself.
                ui.style_mut().interaction.selectable_labels = false;
                let hot = ui.response().contains_pointer();
                let line = if hot { ui::MUTED } else { ui::LINE };
                ui::card(ui, ui::CARD, Stroke::new(1.0, line), |ui| {
                    ui.set_width(ui.available_width());
                    self.queue_row(ui, id, &name, &summary, &state, &out, open, hot, actions);
                    if open && let Some(item) = self.queue.get(id) {
                        job_tracks(ui, &item.job);
                    }
                });
            });
            // Reached with the keyboard it is a button that shows or hides the tracks.
            card.response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &name));
            ui::card_focus_ring(ui, &card.response);
            if card.response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                actions.push(Action::ToggleItem(id));
            }
            ui.add_space(8.0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn queue_row(
        &self,
        ui: &mut egui::Ui,
        id: u64,
        name: &str,
        summary: &str,
        state: &State,
        out: &std::path::Path,
        open: bool,
        hot: bool,
        actions: &mut Vec<Action>,
    ) {
        let paused = self.run.as_ref().is_some_and(Run::is_paused);
        ui.horizontal(|ui| {
            // The name at the left, then what can be done with the job at the right, as they are read.
            let gap = ui.spacing().item_spacing.x;
            let small = |ui: &egui::Ui, t: &str| ui::text_width(ui, t, ui::T_CAPTION);
            let right_w = match state {
                State::Waiting => small(ui, s::WAITING) + gap + ui::SMALL_BUTTON,
                State::Running => small(ui, if paused { s::PAUSED } else { s::ENCODING }),
                State::Done { .. } => {
                    ui::pill_width(ui, s::SHOW_IN_FOLDER, ui::T_BODY)
                        + gap
                        + ui::pill_width(ui, s::PLAY, ui::T_BODY)
                        + gap
                        + ui::SMALL_BUTTON
                }
                State::Failed(_) | State::Stopped | State::Skipped(_) => {
                    ui::pill_width(ui, s::RUN_AGAIN, ui::T_BODY) + gap + ui::SMALL_BUTTON
                }
            };
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - right_w - gap).max(60.0));
                ui.spacing_mut().item_spacing.x = 6.0;
                ui::chevron(ui, open, hot);
                clipped(ui, RichText::new(name).size(ui::T_BODY).strong());
            });
            ui::push_right(ui, right_w);
            match state {
                State::Waiting => {
                    ui.label(muted(s::WAITING));
                    if ui::close(ui, s::REMOVE).on_hover_text(s::REMOVE).clicked() {
                        actions.push(Action::RemoveItem(id));
                    }
                }
                State::Running => {
                    if paused {
                        ui.label(RichText::new(s::PAUSED).size(ui::T_CAPTION).color(ui::WARN));
                    } else {
                        ui.label(RichText::new(s::ENCODING).size(ui::T_CAPTION).color(ui::ACCENT_TEXT));
                    }
                }
                State::Done { out, .. } => {
                    if ui::button(ui, s::SHOW_IN_FOLDER, ui::Kind::Soft).clicked() {
                        actions.push(Action::Reveal(out.clone()));
                    }
                    if ui::button(ui, s::PLAY, ui::Kind::Primary).clicked() {
                        actions.push(Action::OpenFile(out.clone()));
                    }
                    if ui::close(ui, s::REMOVE).on_hover_text(s::REMOVE).clicked() {
                        actions.push(Action::RemoveItem(id));
                    }
                }
                State::Failed(_) | State::Stopped | State::Skipped(_) => {
                    if ui::button(ui, s::RUN_AGAIN, ui::Kind::Soft).clicked() {
                        actions.push(Action::RetryItem(id));
                    }
                    if ui::close(ui, s::REMOVE).on_hover_text(s::REMOVE).clicked() {
                        actions.push(Action::RemoveItem(id));
                    }
                }
            }
        });
        ui.add_space(2.0);
        match state {
            State::Done { bytes, secs, .. } => {
                let from = self.queue.get(id).map_or(0, |i| i.job.src.size);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s::DONE).size(ui::T_CAPTION).strong().color(ui::SUCCESS));
                    clipped(ui, muted(format!("{} · {} · {summary}", human_change(from, *bytes), human_duration(*secs))));
                });
            }
            State::Failed(why) => {
                ui.label(RichText::new(why).size(ui::T_CAPTION).color(ui::DANGER));
                ui.label(muted(summary));
            }
            State::Stopped => {
                ui.label(muted(format!("{} · {summary}", s::STOPPED_SHORT)));
            }
            State::Skipped(p) => {
                ui.label(RichText::new(s::SKIPPED_EXISTS).size(ui::T_CAPTION).color(ui::WARN));
                clipped(ui, muted(p.display().to_string()));
            }
            State::Waiting => {
                ui.label(muted(summary));
                clipped(ui, muted(format!("to {}", out.display())));
            }
            State::Running => {
                ui.label(muted(summary));
                if let Some(run) = self.run.as_ref().filter(|r| r.item == id) {
                    let frac = run.progress.and_then(|p| p.fraction(run.job.span()));
                    ui.add_space(4.0);
                    ui::bar(ui, frac, ui::ACCENT);
                    let mut parts = vec![];
                    if let Some(p) = run.progress.filter(|p| p.passes > 1) {
                        parts.push(format!("pass {} of {}", p.pass, p.passes));
                    }
                    if let Some(f) = frac {
                        parts.push(format!("{}%", (f * 100.0).floor() as u32));
                    }
                    if let Some(eta) = run.eta() {
                        parts.push(format!("{} left", human_duration(eta)));
                    }
                    if let Some(p) = run.progress.filter(|p| p.fps > 0.0) {
                        parts.push(format!("{:.1} fps", p.fps));
                    }
                    ui.label(muted(parts.join(" · ")));
                }
            }
        }
    }

    /// The two small questions about presets: what to call a new one, and whether to delete one.
    fn preset_modals(&mut self, ctx: &egui::Context) {
        if let Some(mut name) = self.preset_name.clone() {
            let (mut save, mut cancel) = (false, false);
            let replaces = self.user_presets.iter().any(|p| p.name.eq_ignore_ascii_case(name.trim()));
            let error = self.preset_error(&name);
            egui::Modal::new(egui::Id::NULL.with("preset_name")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new(s::PRESET_SAVE_TITLE).size(ui::T_TITLE).strong());
                ui.add_space(8.0);
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .hint_text(s::PRESET_NAME_HINT)
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(10, 6)),
                );
                ui::edit_menu(&edit);
                if !edit.has_focus() && !edit.lost_focus() {
                    edit.request_focus();
                }
                if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                ui.add_space(4.0);
                match &error {
                    Some(e) => amber(ui, e),
                    None if replaces => amber(ui, s::PRESET_REPLACES),
                    None => {}
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(error.is_none(), |ui| {
                        if ui::pill(ui, s::PRESET_SAVE, ui::Kind::Primary, ui::T_BODY).clicked() {
                            save = true;
                        }
                    });
                    if ui::button(ui, s::CANCEL, ui::Kind::Ghost).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        cancel = true;
                    }
                });
            });
            self.preset_name = Some(name.clone());
            if save && error.is_none() {
                match self.save_preset_as(&name) {
                    Ok(()) => self.preset_name = None,
                    Err(e) => self.note = Some(e),
                }
            } else if cancel {
                self.preset_name = None;
            }
        }
        if let Some(name) = self.preset_delete.clone() {
            let (mut yes, mut no) = (false, false);
            egui::Modal::new(egui::Id::NULL.with("preset_delete")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new(s::PRESET_DELETE_TITLE).size(ui::T_TITLE).strong());
                ui.add_space(4.0);
                ui.label(muted(name.clone()));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    // The safe answer leads; the one that destroys the preset is red and last.
                    if ui::pill(ui, s::PRESET_DELETE_NO, ui::Kind::Primary, ui::T_BODY).clicked() {
                        no = true;
                    }
                    if ui::button(ui, s::PRESET_DELETE_YES, ui::Kind::Danger).clicked() {
                        yes = true;
                    }
                });
            });
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                no = true;
            }
            if yes {
                self.delete_preset(&name);
            }
            if yes || no {
                self.preset_delete = None;
            }
        }
    }

    /// Closing the window while an encode runs asks first; ffmpeg must not be left running without a window.
    fn quit_modal(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.run.is_some() && !self.quit_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_quit = true;
        }
        if !self.confirm_quit {
            return;
        }
        let mut leave = false;
        egui::Modal::new(egui::Id::NULL.with("quit")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(s::QUIT_TITLE).size(ui::T_TITLE).strong());
            ui.add_space(4.0);
            ui.label(muted(s::QUIT_BODY));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui::pill(ui, s::QUIT_STOP, ui::Kind::Primary, ui::T_BODY).clicked() {
                    leave = true;
                }
                if ui::button(ui, s::QUIT_KEEP, ui::Kind::Soft).clicked() {
                    self.confirm_quit = false;
                }
            });
        });
        if leave {
            self.quit_confirmed = true;
            self.confirm_quit = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn handle(&mut self, a: Action) {
        match a {
            Action::OpenPicker => self.open_picker(),
            Action::CloseSource => self.close_source(),
            Action::AddToQueue => {
                self.add_current(false);
            }
            Action::Encode => {
                // The work goes on in the queue, so that is what the window shows from here.
                if self.encode() {
                    self.page = Page::Queue;
                    self.qtab = QueueTab::Queued;
                }
            }
            Action::ToggleItem(id) => {
                if !self.expanded.remove(&id) {
                    self.expanded.insert(id);
                }
            }
            Action::AskStop => self.confirm_stop = true,
            Action::Stop => {
                self.confirm_stop = false;
                self.stop();
            }
            Action::KeepEncoding => self.confirm_stop = false,
            Action::Pause => self.pause(),
            Action::Resume => self.resume(),
            Action::ShowEditor => self.page = Page::Editor,
            Action::CancelDownload => crate::deps::CANCEL.store(true, std::sync::atomic::Ordering::Relaxed),
            Action::ShowQueue => {
                self.page = Page::Queue;
                self.toast = None;
            }
            Action::RemoveItem(id) => self.remove_item(id),
            Action::RetryItem(id) => {
                self.queue.retry(id);
                self.queue_save();
                self.qtab = QueueTab::Queued;
            }
            Action::ClearFinished => self.clear_finished(),
            Action::Undo => self.undo(),
            Action::DismissUndo => self.undo = None,
            Action::DismissRefused => self.refused.clear(),
            Action::DismissToast => self.toast = None,
            Action::CancelPower => self.power = None,
            Action::PowerNow => {
                if let Some(p) = &mut self.power {
                    p.at = std::time::Instant::now();
                }
            }
            Action::SetContainer(c) => {
                let before = self.set.encode.clone();
                self.set.encode.container = c;
                self.after_settings_edit(&before);
            }
            Action::ApplyPreset(name) => self.apply_preset(&name),
            Action::SavePreset => self.save_preset_over(),
            Action::OpenSaveAs => self.preset_name = Some(self.set.preset.clone().filter(|n| !self.is_builtin(n)).unwrap_or_default()),
            Action::AskDelete => self.preset_delete = self.set.preset.clone().filter(|n| !self.is_builtin(n)),
            Action::ExportPreset => self.export_preset(),
            Action::ImportPreset => self.import_preset(),
            Action::PickOutFolder => self.pick_folder(Some(self.set.out_dir()), app::Msg::PickedFolder),
            Action::ChangeQueuePreset(name) => self.change_waiting_preset(&name),
            Action::PickToolsDir => self.pick_folder(self.set.ffmpeg_dir.clone(), app::Msg::PickedToolsDir),
            Action::UseDownloaded => {
                self.set.ffmpeg_dir = None;
                self.mark_dirty();
                self.start_setup(false);
            }
            #[cfg(not(windows))]
            Action::UseToolsDir(dir) => {
                self.set.ffmpeg_dir = Some(dir);
                self.mark_dirty();
                self.start_setup(false);
            }
            Action::Redownload => self.start_setup(true),
            Action::RetrySetup => self.start_setup(false),
            Action::Dismiss => self.last = None,
            Action::OpenFile(p) => app::open_path(&p),
            Action::Reveal(p) => app::reveal(&p),
            Action::AskOverwrite => {
                if let Some(id) = self.ask.take() {
                    self.launch(id);
                }
            }
            Action::AskRename => {
                if let Some(id) = self.ask.take() {
                    if let Some(item) = self.queue.get_mut(id) {
                        item.job.out = crate::settings::unique(&item.job.out);
                    }
                    self.launch(id);
                }
            }
            Action::AskCancel => {
                if let Some(id) = self.ask.take() {
                    if let Some(item) = self.queue.get_mut(id) {
                        item.state = State::Skipped(item.job.out.clone());
                        let name = item.job.out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        self.last = Some(app::Last { report: app::Report::Skipped(item.job.out.clone()), name, log: vec![] });
                    }
                    self.queue_save();
                    self.start_next();
                }
            }
        }
    }
}

/// Width of the "When done" menu.
const WHEN_DONE_W: f32 = 150.0;

/// One of the bars at the bottom of the window: the whole width, its own background and a line along its top, as a
/// panel has.
fn bottom_bar(ui: &mut egui::Ui, fill: egui::Color32, margin: Margin, add: impl FnOnce(&mut egui::Ui)) {
    let rect = egui::Frame::new()
        .fill(fill)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        })
        .response
        .rect;
    ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, ui::LINE));
}

/// "When done" choice, the same in the strip and on the queue page: its name, then the menu.
fn when_done_box(ui: &mut egui::Ui, id: &str, value: &mut WhenDone) {
    ui.label(muted(s::WHEN_DONE));
    egui::ComboBox::from_id_salt(id).selected_text(value.label()).width(WHEN_DONE_W).show_ui(ui, |ui| {
        for w in WhenDone::ALL {
            ui.selectable_value(value, w, w.label());
        }
    });
}

/// The room `when_done_box` takes in a row, to make way for it before it is drawn.
fn when_done_width(ui: &egui::Ui) -> f32 {
    ui::text_width(ui, s::WHEN_DONE, ui::T_CAPTION) + ui.spacing().item_spacing.x + WHEN_DONE_W
}

fn filters_tab(ui: &mut egui::Ui, f: &mut Filters) {
    setting_row(ui, s::FILTER_CROP, |ui| {
        let shown = match f.crop {
            Crop::None => s::FILTER_CROP_NONE,
            Crop::Auto => s::FILTER_CROP_AUTO,
            Crop::Manual(_) => s::FILTER_CROP_MANUAL,
        };
        egui::ComboBox::from_id_salt("crop").selected_text(shown).width(250.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut f.crop, Crop::None, s::FILTER_CROP_NONE);
            ui.selectable_value(&mut f.crop, Crop::Auto, s::FILTER_CROP_AUTO);
            let manual = Crop::Manual(if let Crop::Manual(m) = f.crop { m } else { Margins::default() });
            if ui.selectable_label(matches!(f.crop, Crop::Manual(_)), s::FILTER_CROP_MANUAL).clicked() {
                f.crop = manual;
            }
        });
        match &mut f.crop {
            Crop::None => {}
            Crop::Auto => {
                ui.label(muted(s::FILTER_CROP_AUTO_HINT));
            }
            Crop::Manual(m) => {
                ui.horizontal(|ui| {
                    for (name, v) in [
                        (s::FILTER_LEFT, &mut m.left),
                        (s::FILTER_TOP, &mut m.top),
                        (s::FILTER_RIGHT, &mut m.right),
                        (s::FILTER_BOTTOM, &mut m.bottom),
                    ] {
                        ui.label(muted(name));
                        ui.add(egui::DragValue::new(v).range(0..=filters::MAX_MARGIN).suffix(" px"));
                    }
                });
                ui.label(muted(s::FILTER_CROP_MANUAL_HINT));
            }
        }
    });
    setting_row(ui, s::FILTER_ROTATE, |ui| {
        egui::ComboBox::from_id_salt("rotate").selected_text(f.rotate.label()).width(250.0).show_ui(ui, |ui| {
            for r in Rotate::ALL {
                ui.selectable_value(&mut f.rotate, r, r.label());
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut f.flip_h, s::FILTER_FLIP_H);
            ui.checkbox(&mut f.flip_v, s::FILTER_FLIP_V);
        });
    });
    setting_row(ui, s::FILTER_DEINTERLACE, |ui| {
        egui::ComboBox::from_id_salt("deint").selected_text(f.deinterlace.label()).width(250.0).show_ui(ui, |ui| {
            for d in Deinterlace::ALL {
                ui.selectable_value(&mut f.deinterlace, d, d.label());
            }
        });
        ui.label(muted(s::FILTER_DEINTERLACE_HINT));
    });
    setting_row(ui, s::FILTER_DETELECINE, |ui| {
        ui.checkbox(&mut f.detelecine, s::FILTER_DETELECINE_ON);
        ui.label(muted(s::FILTER_DETELECINE_HINT));
    });
    setting_row(ui, s::FILTER_DENOISE, |ui| {
        egui::ComboBox::from_id_salt("denoise").selected_text(f.denoise.label()).width(250.0).show_ui(ui, |ui| {
            for d in Strength::ALL {
                ui.selectable_value(&mut f.denoise, d, d.label());
            }
        });
        ui.label(muted(s::FILTER_DENOISE_HINT));
    });
    setting_row(ui, s::FILTER_SHARPEN, |ui| {
        egui::ComboBox::from_id_salt("sharpen").selected_text(f.sharpen.label()).width(250.0).show_ui(ui, |ui| {
            for d in Strength::ALL {
                ui.selectable_value(&mut f.sharpen, d, d.label());
            }
        });
    });
    setting_row(ui, s::FILTER_GRAYSCALE, |ui| {
        ui.checkbox(&mut f.grayscale, "");
    });
    setting_row(ui, s::FILTER_CUSTOM, |ui| {
        ui::edit_menu(&ui.add(
            egui::TextEdit::singleline(&mut f.custom).hint_text("eq=brightness=0.05").desired_width(330.0).margin(Margin::symmetric(10, 6)),
        ));
        ui.label(muted(s::FILTER_CUSTOM_HINT));
    });
    ui.add_space(4.0);
    ui.label(muted(s::FILTER_ORDER_NOTE));
}

/// What the file is, as one line of plain text: length, size, picture, bit rate, chapters and, when there is a single
/// audio track, that track (several are listed with a checkbox each).
fn info_line(info: &crate::probe::SourceInfo) -> String {
    let mut parts = vec![];
    if let Some(d) = info.duration {
        parts.push(human_duration(d));
    }
    if info.size > 0 {
        parts.push(human_size(info.size));
    }
    if let Some(v) = video_line(info) {
        parts.push(v);
    }
    if let Some(b) = info.bit_rate {
        parts.push(human_bitrate(b));
    }
    if !info.chapters.is_empty() {
        parts.push(format!("{} chapters", info.chapters.len()));
    }
    match info.audio.as_slice() {
        [] => parts.push(s::NO_AUDIO_SHORT.to_string()),
        [t] => {
            let mut a = format!("{} {} {}", s::AUDIO_SHORT, t.codec.to_uppercase(), channel_name(t.channels, &t.layout));
            if t.sample_rate > 0 {
                a.push_str(&format!(" {} kHz", t.sample_rate as f32 / 1000.0));
            }
            parts.push(a);
        }
        _ => {}
    }
    // Each part keeps its words together, so a line that wraps breaks between the parts and not inside "15.6 Mb/s".
    let parts: Vec<String> = parts.iter().map(|p| p.replace(' ', "\u{a0}")).collect();
    parts.join(" \u{b7} ")
}

fn source_details(
    ui: &mut egui::Ui,
    src: &mut Source,
    container: Container,
    compact: bool,
    close: &mut bool,
    make: &mut Option<Container>,
) {
    let info = &src.info;
    let name = info.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    ui.horizontal_top(|ui| {
        // The name and the path first, then the button that closes the file, as they are read.
        let w = (ui.available_width() - ui::SMALL_BUTTON - 8.0).max(80.0);
        ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 2.0;
            clipped(ui, RichText::new(name).size(ui::T_TITLE).strong());
            clipped(ui, muted(info.path.display().to_string()));
        });
        if ui::close(ui, s::CLOSE_SOURCE).on_hover_text(s::CLOSE_SOURCE).clicked() {
            *close = true;
        }
    });
    ui.add_space(6.0);
    ui.label(muted(info_line(info)));
    if info.video.is_none() && !container.audio_only() && !info.audio.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(s::NO_PICTURE).size(ui::T_CAPTION).color(ui::WARN));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (c, text) in [(Container::Mp3, s::MAKE_MP3), (Container::M4a, s::MAKE_M4A), (Container::Opus, s::MAKE_OPUS)] {
                if ui::button(ui, text, ui::Kind::Soft).clicked() {
                    *make = Some(c);
                }
            }
        });
    }
    ui.add_space(8.0);
    if compact {
        // Stacked above the settings the details would push them off the screen: they fold away.
        if let Err(e) = src.range() {
            ui.label(RichText::new(e).size(ui::T_CAPTION).color(ui::DANGER));
        }
        egui::CollapsingHeader::new(RichText::new(s::SOURCE_MORE).size(ui::T_BODY).strong()).id_salt("source_more").show(ui, |ui| {
            tracks_and_range(ui, src, container);
        });
    } else {
        tracks_and_range(ui, src, container);
    }
}

fn tracks_and_range(ui: &mut egui::Ui, src: &mut Source, container: Container) {
    let info = &src.info;
    // One track needs no choice: it is in the line above. Several are each ticked or not.
    if info.audio.len() > 1 {
        ui.label(RichText::new(s::AUDIO_TRACKS).size(ui::T_BODY).strong());
        for (i, t) in info.audio.iter().enumerate() {
            ui.checkbox(&mut src.audio_on[i], audio_label(i, t));
        }
        ui.add_space(6.0);
    }
    if !info.subs.is_empty() {
        ui.label(RichText::new(s::SUBTITLE_TRACKS).size(ui::T_BODY).strong());
        if container.audio_only() || container == Container::WebM {
            ui.label(muted(s::SUBTITLE_NONE_HERE));
        } else {
            let mut some_do_not_fit = false;
            for (i, t) in info.subs.iter().enumerate() {
                let fits = t.fits(container);
                some_do_not_fit |= !fits;
                let label = if fits { sub_label(i, t) } else { format!("{} ({})", sub_label(i, t), s::SUBTITLE_PICTURES) };
                ui.add_enabled(fits, egui::Checkbox::new(&mut src.subs_on[i], label));
            }
            if some_do_not_fit {
                ui.label(muted(s::SUBTITLE_HINT_MP4));
            }
        }
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(s::RANGE_LABEL).size(ui::T_BODY).strong());
        ui::edit_menu(
            &ui.add(egui::TextEdit::singleline(&mut src.start).hint_text("0:00").desired_width(84.0).margin(Margin::symmetric(10, 6))),
        );
        ui.label(muted(s::RANGE_TO));
        let end_hint = src.info.duration.map(human_duration).unwrap_or_default();
        ui::edit_menu(
            &ui.add(egui::TextEdit::singleline(&mut src.end).hint_text(end_hint).desired_width(84.0).margin(Margin::symmetric(10, 6))),
        );
    });
    match src.range() {
        Err(e) => {
            ui.label(RichText::new(e).size(ui::T_CAPTION).color(ui::DANGER));
        }
        Ok(_) => {
            ui.label(muted(s::RANGE_HINT));
        }
    }
}

/// One track of the file a job reads, as an opened card lists it.
#[derive(Debug, PartialEq)]
struct TrackRow {
    text: String,
    /// It goes into the new file.
    kept: bool,
}

/// The tracks of one kind, with how many of them go into the new file.
#[derive(Debug, PartialEq)]
struct TrackGroup {
    title: &'static str,
    rows: Vec<TrackRow>,
    /// Why none of them is kept, when that is up to the format or the settings and not to the user's choice.
    note: Option<&'static str>,
}

impl TrackGroup {
    fn kept(&self) -> usize {
        self.rows.iter().filter(|r| r.kept).count()
    }
}

/// What a job takes from its file: the picture, the audio tracks and the subtitles, each kept or left out.
/// It goes by what the encode will really write, so a track that was ticked but cannot go in the format shows as left out.
fn track_groups(job: &Job) -> Vec<TrackGroup> {
    let (info, c) = (&job.src, job.settings.container);
    let mut groups = vec![];
    if let Some(line) = video_line(info) {
        let kept = !c.audio_only();
        groups.push(TrackGroup {
            title: s::TRACKS_VIDEO,
            rows: vec![TrackRow { text: line, kept }],
            note: (!kept).then_some(s::TRACKS_AUDIO_ONLY),
        });
    }
    let audio = job.kept_audio();
    groups.push(TrackGroup {
        title: s::AUDIO_TRACKS,
        rows: info.audio.iter().enumerate().map(|(i, t)| TrackRow { text: audio_label(i, t), kept: audio.contains(&i) }).collect(),
        note: if info.audio.is_empty() {
            Some(s::NO_AUDIO)
        } else if job.settings.audio_codec == AudioCodec::None {
            Some(s::TRACKS_NO_AUDIO)
        } else {
            None
        },
    });
    if !info.subs.is_empty() {
        let subs = job.kept_subs();
        let holds_subs = matches!(c, Container::Mkv | Container::Mp4);
        let rows = info
            .subs
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let mut text = sub_label(i, t);
                // Ticked, but MP4 cannot take pictures of text.
                if holds_subs && job.sub_sel.contains(&i) && !t.fits(c) {
                    text = format!("{text} ({})", s::SUBTITLE_PICTURES);
                }
                TrackRow { text, kept: subs.contains(&i) }
            })
            .collect();
        groups.push(TrackGroup { title: s::SUBTITLE_TRACKS, rows, note: (!holds_subs).then_some(s::SUBTITLE_NONE_HERE) });
    }
    groups
}

/// The opened part of a card on the queue page: the tracks the job keeps, and the part of the file when it is not all of it.
fn job_tracks(ui: &mut egui::Ui, job: &Job) {
    // A list to read, not controls: the lines sit closer than the rows of the settings.
    ui.spacing_mut().interact_size.y = 18.0;
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, ui::LINE));
    ui.add_space(6.0);
    for g in track_groups(job) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(g.title).size(ui::T_CAPTION).strong());
            if g.rows.len() > 1 {
                ui.label(muted(format!("{} {} {} {}", g.kept(), s::TRACKS_OF, g.rows.len(), s::TRACKS_KEPT)));
            }
        });
        if let Some(n) = g.note {
            ui.label(RichText::new(n).size(ui::T_SMALL).color(ui::WARN));
        }
        for r in &g.rows {
            ui.horizontal(|ui| {
                ui::tick(ui, r.kept);
                let text = RichText::new(&r.text).size(ui::T_CAPTION);
                clipped(ui, if r.kept { text.color(ui::TEXT) } else { text.color(ui::MUTED).strikethrough() });
            });
        }
        ui.add_space(4.0);
    }
    if let Some((a, b)) = job.range {
        ui.horizontal(|ui| {
            ui.label(RichText::new(s::TRACKS_PART).size(ui::T_CAPTION).strong());
            ui.label(
                RichText::new(format!("{} {} {}", human_duration(a), s::RANGE_TO, human_duration(b))).size(ui::T_CAPTION).color(ui::TEXT),
            );
        });
    }
}

fn log_box(ui: &mut egui::Ui, lines: &[String], open: bool, id: &str) {
    if lines.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(RichText::new(s::LOG).size(ui::T_CAPTION).color(ui::MUTED)).id_salt(id).default_open(open).show(ui, |ui| {
        // The box shows a few lines in small type; the copy is all of it, to read or send somewhere else.
        let copied_at = egui::Id::NULL.with(id).with("copied");
        let now = ui.input(|i| i.time);
        let left = ui.data(|d| d.get_temp::<f64>(copied_at)).map(|t| COPIED_FOR - (now - t)).filter(|l| *l > 0.0);
        let label = if left.is_some() { s::LOG_COPIED } else { s::COPY_LOG };
        if ui::pill(ui, label, ui::Kind::Soft, ui::T_CAPTION).on_hover_text(s::COPY_LOG_TIP).clicked() {
            ui.ctx().copy_text(lines.join("\n"));
            ui.data_mut(|d| d.insert_temp(copied_at, now));
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(COPIED_FOR));
        } else if let Some(l) = left {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(l));
        }
        let row = 16.0;
        // A quarter of the window at most, so a small window or large text never leaves the editor without room.
        let most = (ui.ctx().content_rect().height() * 0.25).clamp(48.0, 150.0);
        egui::ScrollArea::vertical().max_height(most).auto_shrink([false, true]).stick_to_bottom(true).show_rows(
            ui,
            row,
            lines.len(),
            |ui, range| {
                for l in &lines[range] {
                    ui.add(egui::Label::new(RichText::new(l).monospace().size(ui::T_SMALL).color(ui::MUTED)).extend());
                }
            },
        );
    });
}

/// How long "Copy log" says "Copied", in seconds.
const COPIED_FOR: f64 = 2.0;
/// From this width of the work area the file and the settings sit side by side.
const WIDE_AT: f32 = 960.0;
/// The narrowest a preset card is made before the grid takes one column fewer.
const PRESET_CARD_MIN: f32 = 170.0;
/// Width of the file card in the side-by-side layout.
const SOURCE_WIDTH: f32 = 340.0;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.pump();
        self.tick_power();
        self.update_taskbar(frame);
        let ctx = ui.ctx().clone();
        self.follow_zoom(&ctx);
        self.track_window(&ctx);
        self.accept_drops(&ctx);
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let mut actions: Vec<Action> = vec![];
        ui::track_input_mode(&ctx);
        self.shortcuts(&ctx, &mut actions);

        egui::Panel::top("title").exact_size(ui::TITLE_HEIGHT).frame(egui::Frame::new().fill(ui::TITLE)).show_separator_line(false).show(
            ui,
            |ui| {
                ui::title_bar(
                    ui,
                    s::APP_NAME,
                    ui::TitleLabels { minimize: s::MINIMIZE, maximize: s::MAXIMIZE, restore: s::RESTORE, close: s::CLOSE_WINDOW },
                )
            },
        );

        egui::Panel::top("bar").frame(egui::Frame::new().fill(ui::PANEL).inner_margin(Margin::symmetric(16, 12))).show(ui, |ui| {
            self.top_bar(ui, &mut actions);
        });

        let ready = self.tools().is_some();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(ui::BG)).show(ui, |ui| {
            if !ready {
                egui::Frame::new().inner_margin(Margin::same(16)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.setup_card(ui, &mut actions);
                });
                return;
            }
            // The content first and the bars at the bottom after it: the keyboard goes through the file and the presets
            // before it reaches the buttons that start the work. The bars take the height they had in the last frame.
            let full = ui.max_rect();
            let split = (full.bottom() - self.bars_height).max(full.top());
            let top = egui::Rect::from_min_max(full.min, egui::pos2(full.right(), split));
            let mut content =
                ui.new_child(egui::UiBuilder::new().max_rect(top.shrink(16.0)).layout(egui::Layout::top_down(egui::Align::Min)));
            if !self.refused.is_empty() {
                self.refused_banner(&mut content, &mut actions);
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut content, |ui| match self.page {
                Page::Editor if ui.available_width() >= WIDE_AT => {
                    // Side by side: the file on the left, what to do with it on the right, all in view.
                    let gap = 12.0;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(egui::vec2(SOURCE_WIDTH, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(SOURCE_WIDTH);
                            self.source_card(ui, hovering, false, &mut actions);
                        });
                        // Whatever the file card took, the settings get the rest, so nothing runs off the window.
                        let right = ui.available_width();
                        ui.allocate_ui_with_layout(egui::vec2(right, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(right);
                            self.settings_card(ui, &mut actions);
                        });
                    });
                }
                Page::Editor => {
                    self.source_card(ui, hovering, true, &mut actions);
                    ui.add_space(12.0);
                    self.settings_card(ui, &mut actions);
                }
                Page::Queue => self.queue_page(ui, &mut actions),
            });
            let bottom = egui::Rect::from_min_max(egui::pos2(full.left(), split), egui::pos2(full.right(), full.bottom().max(split + 1.0)));
            let mut bars = ui.new_child(egui::UiBuilder::new().max_rect(bottom).layout(egui::Layout::top_down(egui::Align::Min)));
            bars.spacing_mut().item_spacing.y = 0.0;
            if self.run.is_some() || self.last.is_some() {
                bottom_bar(&mut bars, ui::CARD, Margin::symmetric(16, 10), |ui| self.strip(ui, &mut actions));
            }
            self.expire_notices();
            if self.undo.is_some() || self.toast.is_some() {
                bottom_bar(&mut bars, ui::PANEL, Margin::symmetric(16, 6), |ui| self.notices(ui, &mut actions));
            }
            bottom_bar(&mut bars, ui::PANEL, Margin::symmetric(16, 10), |ui| self.destination_bar(ui, &mut actions));
            let used = bars.min_rect().height();
            if (used - self.bars_height).abs() > 0.5 {
                self.bars_height = used;
                ui.ctx().request_repaint();
            }
        });

        if self.show_options {
            self.options_area(&ctx, &mut actions);
        }
        self.ask_modal(&ctx, &mut actions);
        self.stop_modal(&ctx, &mut actions);
        self.power_modal(&ctx, &mut actions);
        self.preset_modals(&ctx);
        self.quit_modal(&ctx);
        // On macOS the system's frame draws the edge and does the resizing.
        if !cfg!(target_os = "macos") {
            ui::border(&ctx);
            ui::resize_edges(&ctx);
        }
        for a in actions {
            self.handle(a);
        }
        self.save_if_due(false);
    }

    fn on_exit(&mut self) {
        self.save_if_due(true);
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EncodeSettings;
    use crate::probe::{AudioTrack, SourceInfo, SubTrack, VideoInfo};

    fn job() -> Job {
        let audio = |lang: &str| AudioTrack { codec: "ac3".into(), channels: 6, lang: lang.into(), ..Default::default() };
        let sub = |codec: &str| SubTrack { codec: codec.into(), lang: "ita".into(), ..Default::default() };
        let src = SourceInfo {
            path: PathBuf::from("/in/film.mkv"),
            duration: Some(600.0),
            video: Some(VideoInfo { codec: "h264".into(), width: 1920, height: 1080, fps: 24.0, ..Default::default() }),
            audio: vec![audio("ita"), audio("eng"), audio("jpn")],
            subs: vec![sub("subrip"), sub("hdmv_pgs_subtitle")],
            ..Default::default()
        };
        Job {
            src,
            audio_sel: vec![0, 2],
            sub_sel: vec![0, 1],
            settings: EncodeSettings::default(),
            range: None,
            out: "/out/film.mp4".into(),
        }
    }

    fn kept(g: &TrackGroup) -> Vec<bool> {
        g.rows.iter().map(|r| r.kept).collect()
    }

    #[test]
    fn a_card_lists_every_track_and_marks_the_ones_that_go_in() {
        let g = track_groups(&job());
        assert_eq!(g.iter().map(|g| g.title).collect::<Vec<_>>(), [s::TRACKS_VIDEO, s::AUDIO_TRACKS, s::SUBTITLE_TRACKS]);
        assert_eq!(kept(&g[0]), [true]);
        assert_eq!(kept(&g[1]), [true, false, true]);
        assert_eq!(g[1].kept(), 2);
        assert!(g[1].rows[1].text.contains("eng"));
        // MP4 takes the text subtitles; the picture ones were ticked but cannot go in, and the card says so.
        assert_eq!(kept(&g[2]), [true, false]);
        assert!(g[2].rows[1].text.ends_with(&format!("({})", s::SUBTITLE_PICTURES)));
        assert!(g.iter().all(|g| g.note.is_none()));
    }

    #[test]
    fn what_the_settings_leave_out_shows_as_left_out_with_the_reason() {
        let mut j = job();
        j.settings.audio_codec = AudioCodec::None;
        j.settings.container = Container::WebM;
        let g = track_groups(&j);
        assert_eq!(kept(&g[1]), [false, false, false]);
        assert_eq!(g[1].note, Some(s::TRACKS_NO_AUDIO));
        assert_eq!(kept(&g[2]), [false, false]);
        assert_eq!(g[2].note, Some(s::SUBTITLE_NONE_HERE));
        assert!(!g[2].rows[1].text.contains(s::SUBTITLE_PICTURES), "the MP4 remark is for MP4 only");

        let mut j = job();
        j.settings.container = Container::Mp3;
        j.settings.normalize();
        let g = track_groups(&j);
        assert_eq!((kept(&g[0]), g[0].note), (vec![false], Some(s::TRACKS_AUDIO_ONLY)));
        assert_eq!(kept(&g[1]), [true, false, true]);
        assert_eq!(kept(&g[2]), [false, false]);
    }

    #[test]
    fn the_info_line_is_flat_text_and_names_a_single_audio_track_or_none() {
        let mut info = job().src;
        info.size = 37_200_000;
        // Three tracks are ticked one by one under the line, so the line leaves them out.
        assert!(!info_line(&info).contains(s::AUDIO_SHORT));
        info.audio.truncate(1);
        info.audio[0].codec = "aac".into();
        info.audio[0].channels = 1;
        info.audio[0].sample_rate = 44100;
        let line = info_line(&info);
        assert!(line.starts_with("10:00 \u{b7} ") && line.contains("MB \u{b7} H264\u{a0}1920x1080"), "{line}");
        assert!(line.ends_with("audio\u{a0}AAC\u{a0}mono\u{a0}44.1\u{a0}kHz"), "{line}");
        info.audio.clear();
        assert!(info_line(&info).ends_with(&s::NO_AUDIO_SHORT.replace(' ', "\u{a0}")));
    }

    #[test]
    fn a_file_without_subtitles_has_no_subtitle_group_and_one_without_audio_says_so() {
        let mut j = job();
        j.src.subs.clear();
        j.src.audio.clear();
        j.audio_sel.clear();
        let g = track_groups(&j);
        assert_eq!(g.len(), 2);
        assert!(g[1].rows.is_empty());
        assert_eq!(g[1].note, Some(s::NO_AUDIO));
    }
}
