#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod bridge;
mod devices;
mod icon;
mod install;
mod media;
mod router;
mod settings;
mod shared;
mod window;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

use devices::{Device, Flow};
use install::GameInfo;
use router::RouteState;
use settings::Settings;
use shared::Shared;

const ORANGE: egui::Color32 = egui::Color32::from_rgb(219, 135, 41);
const TEXT: egui::Color32 = egui::Color32::from_rgb(224, 217, 199);
const PANEL: egui::Color32 = egui::Color32::from_rgb(38, 37, 33);
const DIM: egui::Color32 = egui::Color32::from_rgb(140, 134, 120);
const GOOD: egui::Color32 = egui::Color32::from_rgb(140, 190, 90);
const BAD: egui::Color32 = egui::Color32::from_rgb(220, 90, 70);
const WIDTH: f32 = 440.0;
const VBCABLE_URL: &str = "https://vb-audio.com/Cable/";

struct App {
    shared: Arc<Shared>,
    settings: Arc<Mutex<Settings>>,
    route: Arc<Mutex<RouteState>>,
    audio: Arc<Mutex<audio::AudioState>>,
    height: f32,
    last_refresh: std::time::Instant,
    renders: Vec<Device>,
    default_output: String,
    captures: Vec<Device>,
    game: GameInfo,
    note: String,
    hide_on_start: bool,
    _tray: Option<tray_icon::TrayIcon>,
}

impl App {
    fn refresh(&mut self) {
        let def = devices::default_id(Flow::Render).unwrap_or_default();
        self.renders = devices::list(Flow::Render);
        self.default_output = self.renders.iter().find(|d| d.id == def).map(|d| d.name.clone()).unwrap_or_default();
        self.last_refresh = std::time::Instant::now();
        self.renders = devices::list(Flow::Render);
        self.captures = devices::list(Flow::Capture);
        self.game = install::detect();
    }

    fn device_combo(ui: &mut egui::Ui, label: &str, list: &[Device], value: &mut String, fallback: Option<&Device>) -> bool {
        let shown = list
            .iter()
            .find(|d| d.id == *value)
            .or(fallback)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| "-".into());
        let mut changed = false;
        ui.label(egui::RichText::new(label).color(DIM));
        egui::ComboBox::from_id_salt(label)
            .width(ui.available_width())
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for d in list {
                    if ui.selectable_label(*value == d.id, &d.name).clicked() {
                        *value = d.id.clone();
                        changed = true;
                    }
                }
            });
        changed
    }

    fn choice_combo(ui: &mut egui::Ui, label: &str, options: &[(String, String)], value: &mut String) {
        let shown = options
            .iter()
            .find(|(id, _)| id == value)
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| options.first().map(|o| o.1.clone()).unwrap_or_default());
        ui.label(egui::RichText::new(label).color(DIM));
        egui::ComboBox::from_id_salt(label)
            .width(ui.available_width())
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (id, name) in options {
                    if ui.selectable_label(value == id, name).clicked() {
                        *value = id.clone();
                    }
                }
            });
    }

    fn status_row(ui: &mut egui::Ui, label: &str, ok: bool, detail: &str) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(if ok { "+" } else { "-" }).color(if ok { GOOD } else { BAD }));
            ui.label(egui::RichText::new(label).color(TEXT));
            ui.label(egui::RichText::new(detail).color(DIM));
        });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let route = self.route.lock().unwrap().clone();
        let cable_in = router::cable_input(&self.renders).cloned();
        let cable_out = router::cable_output(&self.captures).cloned();

        ui.add_space(6.0);
        ui.label(egui::RichText::new("STATUS").color(ORANGE).strong());
        let out = self.default_output.to_lowercase();
        if out.contains("cable") {
            ui.label(
                egui::RichText::new(format!("Windows plays everything into {}. Set your speakers or headphones as the output in Settings > System > Sound.", self.default_output))
                    .color(BAD),
            );
        }
        let cable = cable_in.is_some() && cable_out.is_some();
        ui.horizontal(|ui| {
            Self::status_row(ui, "VB-CABLE", cable, if cable { "found" } else { "not installed" });
            if !cable {
                ui.hyperlink_to("get it", VBCABLE_URL);
            }
        });
        let hifi = router::hifi_input(&self.renders).is_some() && router::hifi_output(&self.captures).is_some();
        ui.horizontal(|ui| {
            Self::status_row(ui, "Hi-Fi Cable", hifi, if hifi { "found" } else { "not installed (needed for the radio sound)" });
            if !hifi {
                ui.hyperlink_to("get it", VBCABLE_URL);
            }
        });
        let au = self.audio.lock().unwrap().clone();
        let au_detail = if au.running { "running".to_string() } else if !au.error.is_empty() { au.error.clone() } else { "off".to_string() };
        Self::status_row(ui, "Radio sound", au.running, &au_detail);
        for (label, level) in [("Spotify comes in", audio::peak(&audio::IN_PEAK)), ("The game hears", audio::peak(&audio::GAME_PEAK))] {
            ui.horizontal(|ui| {
                ui.add_sized([120.0, 16.0], egui::Label::new(egui::RichText::new(label).color(DIM)));
                ui.add(egui::ProgressBar::new(level.clamp(0.0, 1.0)).desired_width(ui.available_width()).desired_height(8.0).fill(ORANGE));
            });
        }
        Self::status_row(ui, "Spotify", route.spotify_running, if route.spotify_running { "running" } else { "not running" });
        Self::status_row(
            ui,
            "STALKER 2",
            route.game_running,
            if route.routed { "running, audio routed" } else if route.game_running { "running" } else { "not running" },
        );
        let game_detail = match (&self.game.dir, self.game.ue4ss, &self.game.pocketradio, self.game.installed) {
            (None, ..) => "game not found".to_string(),
            (_, false, ..) => "UE4SS not found".to_string(),
            (_, _, None, _) => "PocketRadio not found".to_string(),
            (_, _, Some(v), true) => format!("PocketRadio {v}, Spotify station installed"),
            (_, _, Some(v), false) => format!("PocketRadio {v}, Spotify station not installed"),
        };
        Self::status_row(ui, "Mod", self.game.installed, &game_detail);
        ui.horizontal(|ui| {
            let can = self.game.pocketradio.is_some() && self.game.ue4ss;
            if ui.add_enabled(can && !self.game.installed, egui::Button::new("Install Spotify station")).clicked() {
                self.note = install::install(&self.game).unwrap_or_else(|e| format!("Install failed: {e}"));
                self.game = install::detect();
            }
            if ui.add_enabled(self.game.installed, egui::Button::new("Remove")).clicked() {
                self.note = install::uninstall(&self.game).unwrap_or_else(|e| format!("Remove failed: {e}"));
                self.game = install::detect();
            }
            if ui.button("Refresh").clicked() {
                self.refresh();
            }
        });
        if !route.message.is_empty() {
            ui.label(egui::RichText::new(&route.message).color(DIM));
        }
        if !self.note.is_empty() {
            ui.label(egui::RichText::new(&self.note).color(DIM));
        }

        ui.add_space(8.0);
        ui.label(egui::RichText::new("SETTINGS").color(ORANGE).strong());
        let mut s = self.settings.lock().unwrap().clone();
        let before = s.clone();
        if ui.checkbox(&mut s.autostart, "Start with Windows").changed() {
            if let Err(e) = settings::set_autostart(s.autostart) {
                self.note = format!("Autostart: {e}");
                s.autostart = !s.autostart;
            }
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut s.fx, "Radio sound");
            ui.add_enabled(s.fx, egui::Slider::new(&mut s.strength, 0.0..=1.0).show_value(false).text("effect"));
            ui.add_enabled(s.fx, egui::Slider::new(&mut s.noise, 0.0..=1.0).show_value(false).text("static"));
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Closing the window").color(TEXT));
            ui.radio_value(&mut s.close_to_tray, true, "hides it to the tray");
            ui.radio_value(&mut s.close_to_tray, false, "quits");
        });
        ui.checkbox(&mut s.auto_route, "Switch audio while STALKER 2 runs");
        ui.add_enabled(s.auto_route, egui::Checkbox::new(&mut s.restore, "Put audio back when the game closes"));
        ui.add_space(4.0);
        Self::device_combo(ui, "Spotify plays to", &self.renders, &mut s.spotify_output, cable_in.as_ref());
        Self::device_combo(ui, "The game listens to", &self.captures, &mut s.game_input, router::game_source(&self.captures));
        let mut from = vec![(String::new(), "Auto (VB-CABLE Output)".to_string())];
        from.extend(self.captures.iter().map(|d| (d.name.clone(), d.name.clone())));
        Self::choice_combo(ui, "Radio takes Spotify from", &from, &mut s.radio_from);
        let mut to = vec![(String::new(), "Auto (Hi-Fi Cable Input)".to_string())];
        to.extend(self.renders.iter().map(|d| (d.name.clone(), d.name.clone())));
        Self::choice_combo(ui, "Radio sends the sound to", &to, &mut s.radio_to);
        ui.add_space(6.0);
        ui.label(egui::RichText::new("AFTER THE GAME CLOSES").color(ORANGE).strong());
        ui.add_enabled_ui(s.auto_route && s.restore, |ui| {
            let mut spotify_back = vec![
                (String::new(), "Whatever it was before".to_string()),
                ("default".to_string(), "Windows default output".to_string()),
            ];
            spotify_back.extend(self.renders.iter().map(|d| (d.id.clone(), d.name.clone())));
            Self::choice_combo(ui, "Spotify goes back to", &spotify_back, &mut s.after_spotify);
            let mut input_back = vec![(String::new(), "Whatever it was before".to_string())];
            input_back.extend(self.captures.iter().map(|d| (d.id.clone(), d.name.clone())));
            Self::choice_combo(ui, "Default input goes back to", &input_back, &mut s.after_input);
        });
        if s != before {
            s.save();
            *self.settings.lock().unwrap() = s;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        if self.hide_on_start {
            self.hide_on_start = false;
            window::hide();
        }
        if ui.ctx().input(|i| i.viewport().close_requested()) && self.settings.lock().unwrap().close_to_tray && self._tray.is_some() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            window::hide();
        }
        if self.last_refresh.elapsed() > Duration::from_secs(10) {
            self.refresh();
        }
        let s = self.shared.status();
        let mut content = 0.0;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PANEL).inner_margin(12.0))
            .show(ui, |ui| {
                let top = ui.cursor().top();
                let head = if !s.connected {
                    "WAITING FOR SPOTIFY"
                } else if s.playing {
                    "ON AIR"
                } else {
                    "PAUSED"
                };
                ui.label(egui::RichText::new(head).color(ORANGE).strong().size(13.0));
                ui.add_space(4.0);
                let title = if s.title.is_empty() { "-" } else { s.title.as_str() };
                ui.add(egui::Label::new(egui::RichText::new(title).color(TEXT).strong().size(16.0)).truncate());
                ui.add(egui::Label::new(egui::RichText::new(&s.artist).color(DIM).size(13.0)).truncate());
                ui.separator();
                self.settings_ui(ui);
                content = ui.cursor().top() - top + 24.0;
            });
        let height = content.ceil().max(200.0);
        if (height - self.height).abs() > 1.0 {
            self.height = height;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(WIDTH, height)));
        }
    }
}

fn main() -> eframe::Result {
    let mut logger = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(shared::data_dir().join("log.txt")) {
        logger.target(env_logger::Target::Pipe(Box::new(f)));
    }
    logger.init();

    if window::show() {
        return Ok(());
    }

    log::info!("bridge folder: {}", bridge::link_dir().display());
    let shared = Arc::new(Shared::new());
    let settings = Arc::new(Mutex::new(Settings::load()));
    let route = Arc::new(Mutex::new(RouteState::default()));
    let audio_state = Arc::new(Mutex::new(audio::AudioState::default()));
    {
        let s1 = settings.clone();
        let s2 = settings.clone();
        let s3 = settings.clone();
        audio::spawn(
            settings.clone(),
            audio_state.clone(),
            move || {
                let chosen = s1.lock().unwrap().radio_from.clone();
                if !chosen.is_empty() {
                    return Some(chosen);
                }
                router::cable_output(&devices::list(Flow::Capture)).map(|d| d.name.clone())
            },
            move || {
                let chosen = s2.lock().unwrap().radio_to.clone();
                if !chosen.is_empty() {
                    return Some(chosen);
                }
                router::hifi_input(&devices::list(Flow::Render)).map(|d| d.name.clone())
            },
            move || {
                let id = s3.lock().unwrap().game_input.clone();
                let list = devices::list(Flow::Capture);
                list.iter()
                    .find(|d| d.id == id)
                    .or_else(|| router::game_source(&list))
                    .map(|d| d.name.clone())
            },
        );
    }
    media::spawn(shared.clone());
    bridge::spawn(shared.clone(), settings.clone(), audio_state.clone());
    router::spawn(settings.clone(), route.clone());

    let minimized = std::env::args().any(|a| a == "--minimized");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([WIDTH, 600.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(egui::IconData {
                rgba: icon::rgba(64),
                width: 64,
                height: 64,
            })
            .with_title(window::TITLE),
        ..Default::default()
    };
    eframe::run_native(
        window::TITLE,
        options,
        Box::new(move |cc| {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = PANEL;
            visuals.selection.bg_fill = ORANGE;
            cc.egui_ctx.set_visuals(visuals);
            let tray = make_tray();
            let to_tray = settings.lock().unwrap().close_to_tray && tray.is_some();
            if minimized && !to_tray {
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            Ok(Box::new(App {
                shared,
                settings,
                route,
                audio: audio_state,
                height: 600.0,
                last_refresh: std::time::Instant::now() - Duration::from_secs(60),
                renders: Vec::new(),
                default_output: String::new(),
                captures: Vec::new(),
                game: GameInfo::default(),
                note: String::new(),
                hide_on_start: minimized && to_tray,
                _tray: tray,
            }))
        }),
    )
}

fn make_tray() -> Option<tray_icon::TrayIcon> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, TrayIconBuilder, TrayIconEvent};
    let menu = Menu::new();
    let show = MenuItem::new("Show", true, None);
    let quit = MenuItem::new("Quit", true, None);
    menu.append_items(&[&show, &quit]).ok()?;
    let show_id = show.id().clone();
    let quit_id = quit.id().clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        if e.id == show_id {
            window::show();
        } else if e.id == quit_id {
            std::process::exit(0);
        }
    }));
    TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, .. } | TrayIconEvent::DoubleClick { .. } = e {
            window::show();
        }
    }));
    let icon = Icon::from_rgba(icon::rgba(32), 32, 32).ok()?;
    TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip(window::TITLE)
        .with_menu(Box::new(menu))
        .build()
        .map_err(|e| log::warn!("tray: {e}"))
        .ok()
}
