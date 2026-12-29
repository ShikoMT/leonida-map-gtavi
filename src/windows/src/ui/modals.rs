//! Ventanas: Configuración (`#settings-modal`), Ayuda (`#help-modal`), Juego y mods (`#mod-modal`),
//! Configurar Jugar (`#play-setup`) y la intro. Medidas de `referencia/app_actual/pantallas/`.

use super::kit::{self, F, Grad, T, rgba, white};
use super::win::{self, B, MUTED, Tab, rect, sys};
use super::trophy_card::Style;
use super::{LayoutRecorder, UiActions, UiState};
use crate::i18n::{I18n, Lang, tr};
use crate::pacing::FpsLimit;
use egui::{Align2, Color32, Rect, Stroke, TextEdit, pos2, vec2};

pub const KOFI_URL: &str = "https://ko-fi.com/O4E22CKP3T";
pub const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Lang,
    Map,
    Host,
    Updates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HelpTab {
    #[default]
    Features,
    Shortcuts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModTab {
    #[default]
    Game,
    Tracker,
    Phone,
}

/// Opens a URL in the user's default browser without blocking the UI thread.
pub fn open_external_url(url: &str) {
    let url = url.to_string();
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &url])
                .creation_flags(0x0800_0000) // no console window
                .spawn();
        }
    });
}

const PATH_BTN_LS: T = T(F::M700, 12.5, 0.5);

/// Renders `#settings-modal` (Language, Updates, Phone).
pub fn show_settings_modal(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    layers: &mut crate::world_data::LayerVisibility,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    if !ui_state.show_settings_modal {
        return;
    }
    let screen = ctx.screen_rect();
    let close = win::modal(ctx, "settings_modal", |ui, p| {
        let bw = 518.0_f32.min(screen.width() - 66.0);
        let perf_sub = i18n.ui(lang, "set_perf_sub");
        let small = T(F::V600, 11.5, 0.0);
        let perf = kit::para_galley(&p, bw - 88.0, 19.0, &[(perf_sub.to_owned(), small, MUTED)]);
        let perf_h = 42.0 + 19.0 * perf.rows.len() as f32;
        let lead_txt = match ui_state.settings_tab {
            SettingsTab::Lang => i18n.ui(lang, "set_lang_desc"),
            SettingsTab::Map => i18n.ui(lang, "set_map_desc"),
            SettingsTab::Updates => i18n.ui(lang, "upd_desc"),
            SettingsTab::Host => i18n.ui(lang, "host_desc"),
        };
        let lh = win::lead_h(&p, bw, lead_txt);
        let host_tip = i18n.ui(lang, "host_tip");
        let tip_h = win::tip_h(&p, bw, false, host_tip);
        let content = match ui_state.settings_tab {
            SettingsTab::Lang => lh + 314.0 + perf_h,
            SettingsTab::Map => lh + 235.0,
            SettingsTab::Updates => lh + 309.0,
            SettingsTab::Host => lh + 390.0 + tip_h,
        };
        let (w, fade) = win::tabbed(ctx, "config", ui_state.settings_tab as usize, screen, bw + 42.0, 132.3 + content + 84.0);
        let w = win::movable(ui, "config", w);
        recorder.record("#settings-modal", w);
        kit::window(&p, w);
        let close = win::header(
            ui, &p, w, i18n.ui(lang, "set_title"), i18n.ui(lang, "set_sub"), "#set-title", "#set-close", recorder,
        );
        // Guía rápida, al lado de la cruz
        let hr = rect(w.max.x - 91.0, w.min.y + 21.6, 34.0, 34.0);
        recorder.record("#set-help", hr);
        let help = win::click(ui, hr);
        if help.hovered() {
            kit::fill(&p, hr, 9, white(0.08));
        }
        kit::svg(&p, "help", Rect::from_center_size(hr.center(), vec2(19.0, 19.0)), white(if help.hovered() { 1.0 } else { 0.75 }));
        if help.on_hover_text(i18n.ui(lang, "tip_help")).clicked() {
            ui_state.show_help_modal = true;
        }
        let bx = w.min.x + 21.0;
        let seg = rect(bx, w.min.y + 72.3, bw, 42.0);
        let tabs = [
            Tab { icon: "gear", label: i18n.ui(lang, "set_tab_lang"), id: "#set-tab-btn-lang", dot: None },
            Tab { icon: "layers", label: i18n.ui(lang, "set_tab_map"), id: "#set-tab-btn-map", dot: None },
            Tab { icon: "t_phone2", label: i18n.ui(lang, "set_tab_host"), id: "#set-tab-btn-host", dot: None },
            Tab { icon: "t_sync", label: i18n.ui(lang, "set_tab_upd"), id: "#set-tab-btn-upd", dot: ui_state.has_update().then_some(("#set-tab-upd-dot", false)) },
        ];
        const KINDS: [SettingsTab; 4] = [SettingsTab::Lang, SettingsTab::Map, SettingsTab::Host, SettingsTab::Updates];
        let sel = KINDS.iter().position(|k| *k == ui_state.settings_tab).unwrap_or(0);
        if let Some(i) = win::seg(ui, &p, seg, &tabs, sel, 8.0, recorder) {
            ui_state.settings_tab = KINDS[i];
            ui_state.lang_menu = false;
        }

        // Pie con Ko-fi
        let f = win::foot(&p, w, 63.0);
        let kt = T(F::M700, 12.5, 0.0);
        let ktxt = i18n.ui(lang, "set_kofi_btn");
        let kr = rect(f.min.x + 20.0, f.min.y + 13.0, kt.width(&p, ktxt) + 55.0, 38.0);
        recorder.record("#set-kofi-btn", kr);
        let kresp = win::click(ui, kr);
        let kc = if kresp.hovered() {
            kit::grad(&p, kr, 19, &[Grad::Linear(100.0, &[(0.0, (255, 94, 91, 1.0)), (1.0, (255, 122, 89, 1.0))])]);
            Color32::WHITE
        } else {
            kit::fill(&p, kr, 19, rgba(255, 94, 91, 0.12));
            kit::border(&p, kr, 19, rgba(255, 120, 110, 0.45));
            Color32::from_rgb(255, 209, 204)
        };
        kit::svg(&p, "kofi", rect(kr.min.x + 11.0, kr.center().y - 10.0, 20.0, 20.0), Color32::WHITE);
        kit::mark(kr, ktxt);
        let kt_r = kit::txl(&p, kr.min.x + 40.0, kr.center().y, ktxt, kt, kc);
        recorder.record("#set-kofi-title", Rect::from_min_size(pos2(kt_r.min.x, kr.center().y - 7.5), vec2(kt_r.width(), 15.0)));
        if kresp.clicked() {
            open_external_url(KOFI_URL);
        }
        let st = T(F::V600, 11.5, 0.0);
        let sub = i18n.ui(lang, "set_kofi_sub");
        let sw = st.width(&p, sub);
        let sub_r = Rect::from_min_size(pos2(f.max.x - 20.0 - sw, kr.center().y - 7.5), vec2(sw, 15.0));
        recorder.record("#set-kofi-sub", sub_r);
        sys(&p, sub_r.min.x, kr.center().y, sub, F::V600, 11.5, MUTED);

        // Cuerpo (se desplaza si la ventana no entra)
        let body = Rect::from_min_max(pos2(w.min.x + 1.0, seg.max.y), pos2(w.max.x - 1.0, f.min.y));
        let off = win::scroll(ui, "settings", body, if fade < 1.0 { 0.0 } else { 18.0 + content + 20.0 });
        let by = seg.max.y + 18.0 - off;
        let old_clip = ui.clip_rect();
        if off > 0.0 || body.height() < 18.0 + content {
            ui.set_clip_rect(body);
        }
        if fade < 1.0 {
            ui.set_opacity(fade);
        }
        let p = ui.painter().clone();
        kit::para(&p, pos2(bx, by), bw, 19.5, &win::lead(lead_txt));

        let mut lang_at = None;
        match ui_state.settings_tab {
            SettingsTab::Lang => {
                recorder.record("#set-tab-lang", rect(bx, by, bw, content));
                recorder.record("#set-lang-desc", rect(bx, by, bw, 19.5));
                let r = rect(bx, by + lh + 14.0, bw, 52.0);
                win::rows_box(&p, r);
                kit::svg(&p, "t_globe", Rect::from_center_size(pos2(r.min.x + 25.0, r.center().y), vec2(18.0, 18.0)), white(0.85));
                kit::txl(&p, r.min.x + 46.0, r.center().y, tr(lang, "Idioma", "Language"), T(F::M700, 13.0, 0.0), Color32::WHITE);
                let sel = rect(r.max.x - 179.0, r.min.y + 9.0, 170.0, 34.0);
                recorder.record("#set-lang", sel);
                let resp = win::click(ui, sel);
                let open = ui_state.lang_menu;
                kit::fill(&p, sel, 9, white(if resp.hovered() || open { 0.12 } else { 0.07 }));
                kit::border(&p, sel, 9, if open { rgba(255, 120, 190, 0.7) } else { white(0.16) });
                kit::txl(&p, sel.min.x + 13.0, sel.center().y, lang.name(), T(F::M700, 12.5, 0.0), Color32::WHITE);
                let (c, d) = (pos2(sel.max.x - 18.0, sel.center().y), if open { -2.5 } else { 2.5 });
                p.line(vec![c + vec2(-5.0, -d), c + vec2(0.0, d), c + vec2(5.0, -d)], Stroke::new(1.8_f32, white(0.8)));
                if resp.clicked() {
                    ui_state.lang_menu = !open;
                }
                lang_at = Some(sel);
                let y = r.max.y + 20.0;
                win::label(&p, bx, y, i18n.ui(lang, "set_when_opening"));
                style_controls(ui, &p, bx + bw, y + 7.0, lang, ui_state, actions);
                let r = rect(bx, y + 22.0, bw, 61.0);
                win::rows_box(&p, r);
                win::row_text(&p, r.min.x + 15.0, r.min.y + 1.0, i18n.ui(lang, "set_splash_title"), i18n.ui(lang, "set_splash_sub"));
                let t = rect(r.max.x - 61.0, r.min.y + 17.5, 46.0, 26.0);
                recorder.record("#set-splash-toggle", t);
                let hit = win::click(ui, t);
                kit::toggle(&p, t, ui_state.splash_enabled);
                if hit.clicked() {
                    ui_state.splash_enabled = !ui_state.splash_enabled;
                    actions.settings_changed = true;
                }

                let y = r.max.y + 20.0;
                win::label(&p, bx, y, i18n.ui(lang, "set_perf_lbl"));
                fps_controls(ui, &p, bx + bw, y + 7.0, lang, ui_state, actions);
                let r = rect(bx, y + 22.0, bw, perf_h);
                win::rows_box(&p, r);
                kit::txl(&p, r.min.x + 15.0, r.min.y + 21.0, i18n.ui(lang, "set_perf_title"), T(F::M700, 13.0, 0.0), Color32::WHITE);
                p.galley(pos2(r.min.x + 15.0, r.min.y + 30.0), perf, Color32::WHITE);
                let t = rect(r.max.x - 61.0, r.center().y - 13.0, 46.0, 26.0);
                recorder.record("#set-perf-toggle", t);
                let hit = win::click(ui, t);
                kit::toggle(&p, t, ui_state.perf_mode);
                if hit.clicked() {
                    ui_state.perf_mode = !ui_state.perf_mode;
                    actions.perf_mode_changed = true;
                    actions.settings_changed = true;
                }

                let y = r.max.y + 20.0;
                win::label(&p, bx, y, tr(lang, "Trofeos", "Trophies"));
                trophy_controls(ui, &p, bx + bw, y + 7.0, lang, ui_state, actions);
                let r = rect(bx, y + 22.0, bw, 61.0);
                win::rows_box(&p, r);
                let c = &mut ui_state.trophy_cards;
                let sub = match (c.on, c.choice, c.game) {
                    (false, ..) => tr(lang, "Apagada: al ganar uno sale solo un aviso corto de texto", "Off: when you earn one you only get a short text notice").to_owned(),
                    (true, None, Some(g)) => format!("{} {}", tr(lang, "Salta cuando ganás uno mientras jugás. En el juego usás", "Pops up when you earn one while playing. In the game you use"), g.name()),
                    _ => tr(lang, "Salta cuando ganás uno mientras jugás, con la app abierta", "Pops up when you earn one while playing, with the app open").to_owned(),
                };
                win::row_text(&p, r.min.x + 15.0, r.min.y + 1.0, tr(lang, "Tarjeta de trofeo", "Trophy card"), &sub);
                let t = rect(r.max.x - 61.0, r.min.y + 17.5, 46.0, 26.0);
                recorder.record("#set-trophy-toggle", t);
                let hit = win::click(ui, t);
                kit::toggle(&p, t, c.on);
                if hit.clicked() {
                    c.on = !c.on;
                    if c.on {
                        c.show_sample();
                    } else {
                        c.drop_samples();
                    }
                    actions.settings_changed = true;
                }
            }

            SettingsTab::Map => {
                recorder.record("#set-tab-map", rect(bx, by, bw, content));
                let rows = [
                    ("l_bld", "layer_buildings", &mut layers.buildings),
                    ("l_road", "layer_roads", &mut layers.roads),
                    ("l_text", "layer_labels", &mut layers.labels),
                    ("l_border", "layer_borders", &mut layers.borders),
                ];
                for (i, (icon, key, val)) in rows.into_iter().enumerate() {
                    let r = rect(bx, by + lh + 14.0 + i as f32 * 57.0, bw, 50.0);
                    recorder.record(&format!(".lm-lay[{i}]"), r);
                    let hit = win::click(ui, r);
                    kit::fill(&p, r, 12, white(if hit.hovered() { 0.07 } else { 0.04 }));
                    kit::border(&p, r, 12, win::LINE);
                    kit::svg(&p, icon, Rect::from_center_size(pos2(r.min.x + 25.0, r.center().y), vec2(19.0, 19.0)), white(0.85));
                    kit::txl(&p, r.min.x + 48.0, r.center().y, i18n.ui(lang, key), T(F::M700, 13.0, 0.0), Color32::WHITE);
                    kit::toggle(&p, rect(r.max.x - 61.0, r.center().y - 13.0, 46.0, 26.0), *val);
                    if hit.clicked() {
                        *val = !*val;
                        actions.layers_changed = true;
                    }
                }
            }

            SettingsTab::Updates => {
                recorder.record("#set-tab-upd", rect(bx, by, bw, content));
                let r = rect(bx, by + lh + 12.0, bw, 40.0);
                recorder.record("#um-check", r);
                if win::btn(ui, &p, r, B::Pri, None, i18n.ui(lang, "upd_check"), PATH_BTN_LS) {
                    actions.check_updates = true;
                }
                let r = rect(bx, r.max.y + 12.0, bw, 139.0);
                let offline = ["Sin conexión", "Offline"].contains(&ui_state.upd_status_srv.as_str());
                let tone = |v: &str| u8::from(!v.is_empty());
                let or = |v: &str, d: &str| if v.is_empty() { d.to_owned() } else { v.to_owned() };
                let state = |need: Option<bool>, new: String| match need {
                    None => ("—".to_owned(), 0),
                    Some(true) => (new, 2),
                    Some(false) => (tr(lang, "Al día", "Up to date").to_owned(), 1),
                };
                let data = state(ui_state.upd_data, tr(lang, "Hay datos nuevos", "New data available").to_owned());
                let exe = state(ui_state.upd_exe, format!("{} → v{}", APP_VERSION, ui_state.upd_status_exe));
                status_rows(&p, r, &[
                    (
                        i18n.ui(lang, "upd_row_srv"), "#um-st-srv",
                        or(&ui_state.upd_status_srv, i18n.ui(lang, "upd_unchecked")),
                        if offline { 3 } else { tone(&ui_state.upd_status_srv) },
                    ),
                    (i18n.ui(lang, "upd_row_data"), "#um-st-ver", data.0, data.1),
                    (i18n.ui(lang, "upd_row_exe"), "#um-st-exe", exe.0, exe.1),
                ], recorder);
                let half = (bw - 10.0) * 0.5;
                let a = rect(bx, r.max.y + 14.0, bw, 40.0);
                recorder.record("#um-update", a);
                let need = ui_state.has_update();
                let label = if let (true, Some((got, all))) = (ui_state.upd_busy, ui_state.upd_got) {
                    let mb = |b: u64| {
                        let s = format!("{:.1}", b as f64 / 1_048_576.0);
                        if lang.is_en() { s } else { s.replace('.', ",") }
                    };
                    format!("{} {} {} {} MB", tr(lang, "Bajando lo que cambió:", "Downloading what changed:"), mb(got), tr(lang, "de", "of"), mb(all))
                } else if ui_state.upd_busy {
                    tr(lang, "Preparando la actualización…", "Getting the update ready…").to_owned()
                } else if ui_state.upd_exe == Some(true) {
                    format!("{} v{}", tr(lang, "Actualizar ahora a la", "Update now to"), ui_state.upd_status_exe)
                } else if need {
                    tr(lang, "Actualizar ahora", "Update now").to_owned()
                } else if ui_state.upd_exe.is_some() {
                    tr(lang, "Ya tenés la última versión", "You have the latest version").to_owned()
                } else {
                    tr(lang, "Primero buscá si hay una versión nueva", "First check for a new version").to_owned()
                };
                let kind = if need && !ui_state.upd_busy { B::Go } else { B::Plain };
                if win::btn(ui, &p, a, kind, None, &label, PATH_BTN_LS) && !ui_state.upd_busy {
                    if need {
                        actions.install_update = true;
                    } else {
                        actions.check_updates = true;
                    }
                }
                if need && !ui_state.upd_busy {
                    win::upd_dot(&p, a.right_top() + vec2(-3.0, 3.0));
                }
                let nw = rect(bx, a.max.y + 12.0, half, 40.0);
                recorder.record("#um-news", nw);
                if win::btn(ui, &p, nw, B::Plain, None, tr(lang, "Ver novedades", "What's new"), PATH_BTN_LS) {
                    ui_state.show_news = true;
                }
                let s = rect(nw.max.x + 10.0, nw.min.y, half, 40.0);
                recorder.record("#um-sync-prog", s);
                if win::btn(ui, &p, s, B::Plain, None, i18n.ui(lang, "upd_btn_sync"), PATH_BTN_LS) {
                    ui_state.settings_tab = SettingsTab::Host;
                }
            }

            SettingsTab::Host => {
                recorder.record("#set-tab-host", rect(bx, by, bw, content));
                // Puerto y botón de iniciar
                let r = rect(bx, by + lh + 12.0, bw, 58.0);
                win::dark_box(&p, r);
                let lt = kit::txl(&p, r.min.x + 15.0, r.center().y, i18n.ui(lang, "host_port"), T(F::M700, 11.5, 0.0), rgba(215, 224, 248, 0.8));
                let port = rect(lt.max.x + 10.0, r.center().y - 18.0, 105.0, 36.0);
                recorder.record("#hm-port", port);
                kit::fill(&p, port, 9, white(0.06));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(port));
                let resp = child.add_sized(
                    port.size(),
                    TextEdit::singleline(&mut ui_state.host_port_text)
                        .char_limit(5)
                        .frame(false)
                        .horizontal_align(egui::Align::Center)
                        .vertical_align(egui::Align::Center)
                        .text_color(Color32::WHITE)
                        .font(F::V600.id(13.0)),
                );
                kit::border(&p, port, 9, if resp.has_focus() { rgba(255, 120, 190, 0.7) } else { win::LINE });
                let tog = Rect::from_min_max(pos2(port.max.x + 10.0, r.center().y - 20.0), pos2(r.max.x - 9.0, r.center().y + 20.0));
                recorder.record("#hm-toggle", tog);
                let (kind, txt) = if ui_state.host_running {
                    (B::Danger, i18n.ui(lang, "host_stop"))
                } else {
                    (B::Pri, i18n.ui(lang, "host_start"))
                };
                if win::btn(ui, &p, tog, kind, None, txt, PATH_BTN_LS) {
                    actions.toggle_wifi_host = true;
                }

                // Dirección
                let r = rect(bx, r.max.y + 12.0, bw, 52.0);
                win::dark_box(&p, r);
                kit::txl(
                    &p, r.min.x + 15.0, r.min.y + 18.0, &i18n.ui(lang, "host_addr_lbl").to_uppercase(),
                    T(F::M800, 10.0, 0.8), Color32::from_rgb(134, 239, 172),
                );
                recorder.record("#hm-url", rect(r.min.x + 15.0, r.min.y + 24.5, 190.0, 16.0));
                kit::txl(
                    &p, r.min.x + 15.0, r.min.y + 33.0, &ui_state.host_url_display,
                    T(F::Mono, 13.5, 0.0), Color32::from_rgb(196, 245, 223),
                );
                let (cr, copy) = win::btn_sm_right(ui, &p, r.max.x - 9.0, r.center().y, i18n.ui(lang, "ic_copy"));
                recorder.record("#hm-copy", cr);
                if copy {
                    ctx.copy_text(ui_state.host_url_display.clone());
                }

                // Estados
                let r = rect(bx, r.max.y + 12.0, bw, 139.0);
                let phone = match ui_state.host_phone.as_deref() {
                    None => tr(lang, "Sin conexión", "Not connected").to_owned(),
                    Some("") => tr(lang, "Conectado", "Connected").to_owned(),
                    Some(name) => format!("{} · {name}", tr(lang, "Conectado", "Connected")),
                };
                let pick = |ok: bool, a: &'static str, b: &'static str| i18n.ui(lang, if ok { a } else { b }).to_owned();
                status_rows(&p, r, &[
                    (i18n.ui(lang, "host_row_run"), "#hm-st-run", pick(ui_state.host_running, "host_running", "host_stopped"), ui_state.host_running.into()),
                    (tr(lang, "Teléfono", "Phone"), "#hm-st-phone", phone, ui_state.host_phone.is_some().into()),
                    (i18n.ui(lang, "host_row_fw"), "#hm-st-fw", pick(ui_state.host_fw_open, "host_fw_ok", "host_fw_none"), ui_state.host_fw_open.into()),
                ], recorder);

                // Iniciar solo
                let y = r.max.y + 12.0;
                sys(&p, bx + 2.0, y + 13.5, i18n.ui(lang, "host_autostart"), F::V600, 12.5, white(0.9));
                let c = rect(bx + bw - 22.0, y + 5.0, 17.0, 17.0);
                recorder.record("#hm-autostart", c);
                let hit = win::click(ui, rect(bx, y, bw, 27.0));
                if ui_state.host_autostart {
                    kit::fill(&p, c, 3, Color32::from_rgb(255, 79, 154));
                    win::check(&p, c.center(), 1.0, Stroke::new(2.0_f32, Color32::WHITE));
                } else {
                    kit::fill(&p, c, 3, if hit.hovered() { Color32::from_gray(242) } else { Color32::WHITE });
                    kit::border(&p, c, 3, Color32::from_gray(118));
                }
                if hit.clicked() {
                    ui_state.host_autostart = !ui_state.host_autostart;
                    actions.settings_changed = true;
                }

                let r = rect(bx, y + 41.0, bw, 40.0);
                recorder.record("#hm-firewall", r);
                if win::btn(ui, &p, r, B::Warn, None, i18n.ui(lang, "host_firewall_btn"), PATH_BTN_LS) {
                    actions.open_firewall_port = true;
                }
                win::tip(&p, rect(bx, r.max.y + 12.0, bw, tip_h), None, host_tip);
            }
        }
        ui.set_clip_rect(old_clip);
        if let Some(sel) = lang_at.filter(|_| ui_state.lang_menu) {
            lang_list(ui, screen, sel, lang, ui_state, recorder, actions);
        }
        (w, close)
    });
    if !ui_state.show_settings_modal || close {
        ui_state.lang_menu = false;
    }
    if close || ui_state.show_help_modal {
        ui_state.show_settings_modal = false;
    }
}

/// `.mm-checks`: filas de 46 px con su estado a la derecha.
fn status_rows(p: &egui::Painter, r: Rect, rows: &[(&str, &str, String, u8)], rec: &mut LayoutRecorder) {
    win::rows_box(p, r);
    for (i, (lbl, id, val, tone)) in rows.iter().enumerate() {
        let y = r.min.y + i as f32 * 46.0;
        if i > 0 {
            win::row_line(p, r, y);
        }
        sys(p, r.min.x + 15.0, y + 23.5, lbl, F::V600, 12.5, white(0.9));
        win::badge(p, r.max.x - 15.0, y + 23.5, val, *tone, id, rec);
    }
}

/// Lista de idiomas debajo de su botón. Tapa lo de atrás: un clic afuera la cierra y nada más.
fn lang_list(ui: &mut egui::Ui, screen: Rect, sel: Rect, lang: Lang, ui_state: &mut UiState, recorder: &mut LayoutRecorder, actions: &mut UiActions) {
    const ROW: f32 = 36.0;
    let out = ui.interact(screen, ui.id().with("lang_out"), egui::Sense::click());
    let p = ui.painter().with_clip_rect(screen);
    let h = Lang::ALL.len() as f32 * ROW + 10.0;
    let y = if sel.max.y + 6.0 + h > screen.max.y - 8.0 { sel.min.y - 6.0 - h } else { sel.max.y + 6.0 };
    let r = rect(sel.min.x, y, sel.width(), h);
    kit::shadow(&p, r, 11, 10, 26, rgba(0, 0, 0, 0.6));
    kit::fill(&p, r, 11, Color32::from_rgb(29, 24, 50));
    kit::border(&p, r, 11, white(0.16));
    for (i, l) in Lang::ALL.into_iter().enumerate() {
        let o = rect(r.min.x + 5.0, r.min.y + 5.0 + i as f32 * ROW, r.width() - 10.0, ROW);
        recorder.record(&format!("#set-lang-{}", l.code()), o);
        let resp = win::click(ui, o);
        let on = l == lang;
        if on {
            kit::fill(&p, o, 8, rgba(255, 79, 154, 0.2));
        } else if resp.hovered() {
            kit::fill(&p, o, 8, white(0.09));
        }
        kit::txl(&p, o.min.x + 10.0, o.center().y, l.name(), T(F::M700, 12.5, 0.0), if on || resp.hovered() { Color32::WHITE } else { white(0.8) });
        if on {
            win::check(&p, pos2(o.max.x - 15.0, o.center().y), 0.9, Stroke::new(2.0_f32, Color32::from_rgb(255, 122, 182)));
        }
        if resp.clicked() {
            ui_state.lang_menu = false;
            if !on {
                actions.set_lang = Some(l);
            }
        }
    }
    if out.clicked() {
        ui_state.lang_menu = false;
    }
}

/// Botón chico de opción, de derecha a izquierda desde `x`.
fn chip(ui: &mut egui::Ui, p: &egui::Painter, x: &mut f32, cy: f32, s: &str, on: bool) -> bool {
    let t = T(F::M700, 10.5, 0.0);
    let w = (t.width(p, s) + 14.0).round();
    *x -= w;
    let r = rect(*x, cy - 10.0, w, 20.0);
    *x -= 4.0;
    let resp = win::click(ui, r);
    if on {
        kit::grad(p, r, 6, &[Grad::Linear(100.0, kit::PILL)]);
    } else {
        kit::fill(p, r, 6, white(if resp.hovered() { 0.12 } else { 0.06 }));
        kit::border(p, r, 6, white(0.12));
    }
    kit::txc(p, r, s, t, if on || resp.hovered() { Color32::WHITE } else { white(0.72) });
    resp.clicked()
}

/// Estilo de la tarjeta de trofeo. Elegir uno muestra un ejemplo.
fn trophy_controls(ui: &mut egui::Ui, p: &egui::Painter, right: f32, cy: f32, lang: Lang, ui_state: &mut UiState, actions: &mut UiActions) {
    let mut x = right;
    let c = &mut ui_state.trophy_cards;
    let all = [Some(Style::Steam), Some(Style::Xbox), Some(Style::Ps5), None];
    for st in all {
        let s = st.map_or(tr(lang, "Igual que el juego", "Same as the game"), Style::name);
        if chip(ui, p, &mut x, cy, s, c.on && c.choice == st) {
            c.choice = st;
            c.on = true;
            c.show_sample();
            actions.settings_changed = true;
        }
    }
}

/// Límite de FPS y medidor (solo de la app nativa), a la derecha del rótulo "Rendimiento".
/// Aspecto de las barras: el de siempre o el del juego.
fn style_controls(ui: &mut egui::Ui, p: &egui::Painter, right: f32, cy: f32, lang: Lang, ui_state: &mut UiState, actions: &mut UiActions) {
    let mut x = right;
    for (s, gta) in [("GTA", true), (tr(lang, "Clásico", "Classic"), false)] {
        let on = ui_state.gta.on == gta;
        if chip(ui, p, &mut x, cy, s, on) && !on {
            ui_state.switch_style(gta);
            ui_state.gta.go(super::gta::GtaTab::Map);
            actions.settings_changed = true;
        }
    }
    kit::txr(p, x - 4.0, cy, tr(lang, "ESTILO DE BARRAS", "BAR STYLE"), T(F::M800, 10.5, 0.6), MUTED);
}

fn fps_controls(ui: &mut egui::Ui, p: &egui::Painter, right: f32, cy: f32, lang: Lang, ui_state: &mut UiState, actions: &mut UiActions) {
    let mut x = right;
    if chip(ui, p, &mut x, cy, tr(lang, "Medidor", "Meter"), ui_state.show_fps_meter) {
        ui_state.show_fps_meter = !ui_state.show_fps_meter;
        actions.fps_meter_changed = true;
        actions.settings_changed = true;
    }
    for lim in FpsLimit::ALL.into_iter().rev() {
        let s = match lim {
            FpsLimit::Monitor => tr(lang, "Pantalla", "Monitor").to_owned(),
            FpsLimit::Max(n) => n.to_string(),
            FpsLimit::Unlimited => tr(lang, "Sin límite", "Unlimited").to_owned(),
        };
        let on = ui_state.fps_limit == lim;
        if chip(ui, p, &mut x, cy, &s, on) && !on {
            ui_state.fps_limit = lim;
            actions.set_fps_limit = Some(lim);
            actions.settings_changed = true;
        }
    }
    kit::txr(p, x - 4.0, cy, "FPS", T(F::M800, 10.5, 0.6), MUTED);
}

/// Atajos de la guía (de a dos por renglón).
const KEYS: usize = 20;

/// Renders `#help-modal` (Features & Shortcuts tabs).
pub fn show_help_modal(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    i18n: &I18n,
    recorder: &mut LayoutRecorder,
) {
    if !ui_state.show_help_modal {
        return;
    }
    let screen = ctx.screen_rect();
    let cards: [(&str, &str, &str, &str); 8] = [
        (
            "Mapa 2D y 3D",
            "2D and 3D map",
            "Hacé zoom y el mapa pasa solo de 2D a 3D con edificios reales. Desde los **condados** de arriba saltás a cada barrio o ciudad.",
            "Zoom in and the map switches from 2D to 3D on its own, with real buildings. Use the **counties** at the top to jump to any neighborhood or city.",
        ),
        (
            "En vivo con GTA VI",
            "Live with GTA VI",
            "Tocá la **tuerquita** al lado de **Jugar** para instalar el mod de VISE. Ves dónde estás, el mapa sigue el día y la noche del juego y podés mandarle destinos.",
            "Click the **gear** next to **Play** to install the VISE mod. You see where you are, the map follows the game's day and night, and you can send it waypoints.",
        ),
        (
            "Estilo GTA",
            "GTA style",
            "Tocá el botón **GTA** de la lista y la app se ve como el menú del juego. Volvés cuando quieras con el botón **Clásico**, en el mismo lugar. Las capas del mapa están en **Configuración**.",
            "Click the **GTA** button in the list and the app looks like the game's menu. Go back anytime with the **Classic** button in the same place. Map layers are in **Settings**.",
        ),
        (
            "Filtros y el más cercano",
            "Filters and nearest",
            "Prendé solo lo que buscás; algunas categorías se abren para elegir por tipo. **Más cercano sin encontrar** te lleva directo al próximo.",
            "Turn on only what you're after; some categories open up so you can pick by type. **Nearest unfound** takes you straight to the next one.",
        ),
        (
            "Misterios y perdibles",
            "Mysteries and missables",
            "En **Resumen** tenés cada misión secreta paso a paso y lo que podés perderte en cada capítulo.",
            "**Brief** has every secret mission step by step, plus what you can miss in each chapter.",
        ),
        (
            "Fotos y notas",
            "Photos and notes",
            "En cualquier punto podés escribir notas y pegar una captura con **Ctrl+V** para acordarte qué buscar o qué puerta abrir.",
            "On any point you can write notes and paste a screenshot with **Ctrl+V** to remember what to look for or which door to open.",
        ),
        (
            "Radar de cercanía",
            "Proximity radar",
            "Mientras jugás, si pasás a menos de 220 m de algo que te falta, te avisa abajo para marcarlo o fijar el destino.",
            "While you play, if you get within 220 m of something you're missing, it lets you know at the bottom so you can mark it or set a waypoint.",
        ),
        (
            "Minimapa",
            "Minimap",
            "El botón de **ventana flotante** deja un minimapa siempre arriba del juego. Gira con vos, muestra la calle y el destino, y cambiás su transparencia. Volvés con **Esc**.",
            "The **floating window** button leaves a minimap always on top of the game. It turns with you, shows the street and waypoint, and you can change its opacity. Go back with **Esc**.",
        ),
    ];
    let looks = [
        ("c_map", Color32::from_rgb(255, 207, 86)),
        ("c_live", Color32::from_rgb(196, 181, 253)),
        ("c_pad", Color32::from_rgb(255, 122, 182)),
        ("c_target", Color32::from_rgb(255, 140, 198)),
        ("c_route", Color32::from_rgb(192, 132, 252)),
        ("c_cam", Color32::from_rgb(125, 211, 252)),
        ("c_radar2", Color32::from_rgb(110, 231, 183)),
        ("c_float", Color32::from_rgb(253, 186, 116)),
    ];
    let list: Vec<(&str, Color32, &str, &str)> = cards
        .iter()
        .zip(looks)
        .map(|(c, l)| (l.0, l.1, tr(lang, c.0, c.1), tr(lang, c.2, c.3)))
        .collect();
    let close = win::modal(ctx, "help_modal", |ui, p| {
        let bw = 678.0_f32.min(screen.width() - 66.0);
        let feats = ui_state.help_tab == HelpTab::Features;
        let tip = i18n.ui(lang, "help_tip_feats");
        let tip_h = if feats { win::tip_h(&p, bw, true, tip) } else { 44.8 };
        let top_h = if feats { win::cards_h(&p, bw, &list) } else { (KEYS / 2) as f32 * 43.0 };
        let content = top_h + 16.0 + tip_h;
        let (w, fade) = win::tabbed(ctx, "ayuda", !feats as usize, screen, bw + 42.0, 132.3 + content + 21.0);
        let w = win::movable(ui, "ayuda", w);
        recorder.record("#help-modal", w);
        kit::window(&p, w);
        let close = win::header(ui, &p, w, i18n.ui(lang, "help_title"), i18n.ui(lang, "help_sub"), "", "#hm-close", recorder);
        let bx = w.min.x + 21.0;
        let seg = rect(bx, w.min.y + 72.3, bw, 42.0);
        recorder.record("#lm-help-seg", seg);
        let tabs = [
            Tab { icon: "t_star", label: i18n.ui(lang, "help_tab_feats"), id: "", dot: None },
            Tab { icon: "t_keys", label: i18n.ui(lang, "help_tab_keys"), id: "", dot: None },
        ];
        if let Some(i) = win::seg(ui, &p, seg, &tabs, if feats { 0 } else { 1 }, 8.0, recorder) {
            ui_state.help_tab = if i == 0 { HelpTab::Features } else { HelpTab::Shortcuts };
        }
        let body = Rect::from_min_max(pos2(w.min.x + 1.0, seg.max.y), w.max - vec2(1.0, 1.0));
        let off = win::scroll(ui, if feats { "help_feats" } else { "help_keys" }, body, if fade < 1.0 { 0.0 } else { 18.0 + content + 20.0 });
        let by = seg.max.y + 18.0 - off;
        let old_clip = ui.clip_rect();
        if body.height() < 18.0 + content {
            ui.set_clip_rect(body);
        }
        if fade < 1.0 {
            ui.set_opacity(fade);
        }
        let p = ui.painter().clone();
        let tip_r = rect(bx, by + top_h + 16.0, bw, tip_h);
        let pink = Color32::from_rgb(255, 140, 198);
        if feats {
            win::cards(ui, &p, bx, by, bw, &list);
            win::tip(&p, tip_r, Some(("c_bulb", pink)), tip);
        } else {
            let keys: [(&str, &str, &[&str]); KEYS] = [
                ("Mover el mapa", "Move the map", &["W", "A", "S", "D"]),
                ("Acercar o alejar", "Zoom in or out", &[tr(lang, "Rueda", "Wheel")]),
                ("Girar e inclinar (arrastrando)", "Turn and tilt (drag)", &[tr(lang, "Clic derecho", "Right click")]),
                ("Cambiar vista 2D / 3D", "Switch 2D / 3D view", &[tr(lang, "Espacio", "Space")]),
                ("Centrar en vos", "Center on you", &["C"]),
                ("Seguir al jugador", "Follow the player", &["G"]),
                ("Mirar al norte", "Face north", &["N"]),
                ("Mostrar / ocultar la estela", "Show / hide the trail", &["T"]),
                ("Fijar destino", "Set waypoint", &["F"]),
                ("Quitar el destino", "Remove waypoint", &["Shift", "F"]),
                ("Añadir marcador", "Add marker", &["M"]),
                ("Pegar captura en la ficha", "Paste screenshot in the card", &["Ctrl", "V"]),
                ("Abrir / cerrar la lista", "Open / close the list", &["L"]),
                ("Ocultar / ver encontrados", "Hide / show found", &["H"]),
                ("GTA: cambiar de pestaña", "GTA: switch tab", &["Q", "E"]),
                ("GTA: usar el menú", "GTA: use the menu", &["W", "A", "S", "D", "Enter"]),
                ("Abrir / cerrar el minimapa", "Open / close the minimap", &["Ctrl", "Shift", "M"]),
                ("Configuración", "Settings", &[","]),
                ("Abrir esta guía", "Open this guide", &["?"]),
                ("Cerrar o volver", "Close or go back", &["Esc"]),
            ];
            let cw = (bw - 22.0) * 0.5;
            for (i, (es, en, caps)) in keys.iter().enumerate() {
                let x = (bx + (i % 2) as f32 * (cw + 22.0)).round();
                let y = by + (i / 2) as f32 * 43.0;
                kit::fill(&p, rect(x, y + 42.0, cw, 1.0), 0, win::LINE);
                let cy = y + 21.0;
                sys(&p, x + 2.0, cy, tr(lang, es, en), F::V600, 13.0, white(0.9));
                let plus = matches!(caps[0], "Ctrl" | "Shift");
                let gap = if plus { 16.0 } else { 4.0 };
                let mut kx = x + cw.round() - 2.0;
                for (n, cap) in caps.iter().enumerate().rev() {
                    kx -= win::key_w(&p, cap);
                    win::key(&p, kx, cy, cap);
                    if n > 0 {
                        if plus {
                            kit::tx(&p, pos2(kx - 8.0, cy), Align2::CENTER_CENTER, "+", T(F::V600, 11.0, 0.0), MUTED);
                        }
                        kx -= gap;
                    }
                }
            }
            win::tip_bg(&p, tip_r);
            let cy = tip_r.center().y;
            kit::svg(&p, "c_info2", rect(bx + 15.0, cy - 9.0, 18.0, 18.0), pink);
            let (combo, rest) = i18n.ui(lang, "help_tip_keys").trim_start_matches("**").split_once("**").unwrap_or(("", ""));
            let mut x = bx + 43.0;
            for (n, k) in combo.split('+').enumerate() {
                if n > 0 {
                    kit::tx(&p, pos2(x + 4.5, cy), Align2::CENTER_CENTER, "+", T(F::V600, 12.5, 0.0), white(0.85));
                    x += 9.0;
                }
                x += win::key(&p, x, cy, k);
            }
            sys(&p, x, cy, rest, F::V600, 12.5, white(0.85));
        }
        ui.set_clip_rect(old_clip);
        (w, close)
    });
    if close {
        ui_state.show_help_modal = false;
    }
}

/// Renders `#mod-modal` ("Juego y mods": Juego, Mapa en vivo, App del teléfono).
pub fn show_game_mods_modal(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    mod_status: &crate::mods::ModStatus,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    if !ui_state.show_game_mods_modal {
        return;
    }
    let screen = ctx.screen_rect();
    let pink = Color32::from_rgb(255, 122, 182);
    let violet = Color32::from_rgb(192, 132, 252);
    let yellow = Color32::from_rgb(255, 207, 86);
    let green = Color32::from_rgb(52, 211, 153);
    let gold = Color32::from_rgb(253, 186, 116);
    let phone = ui_state.mod_tab == ModTab::Phone;
    let (lead, cards) = if phone {
        (
            tr(
                lang,
                "Una app **Leonida Map** dentro del iFruit del personaje, dibujada en la pantalla del teléfono. Se sincroniza sola con este mapa.",
                "A **Leonida Map** app inside your character's iFruit, drawn on the phone screen. It syncs with this map by itself.",
            ),
            vec![
                ("c_live", pink, tr(lang, "Cerca tuyo", "Near you"), tr(lang, "Los secretos más cercanos con su ícono y distancia.", "Closest secrets with their icon and distance.")),
                ("c_flag", violet, tr(lang, "GPS en un toque", "GPS in one tap"), tr(lang, "Poné cualquier punto de destino sin salir del juego.", "Set any waypoint without leaving the game.")),
                ("c_route", yellow, tr(lang, "Ruta del Portal", "Portal route"), tr(lang, "Paso a paso. Al marcar uno, el GPS salta al siguiente.", "Step by step. Marking one advances GPS to the next.")),
                ("c_sync", green, tr(lang, "Sincronizada", "Synced"), tr(lang, "Lo que marcás en el teléfono aparece acá, y al revés.", "Progress marked on the phone syncs here and back.")),
            ],
        )
    } else {
        (
            tr(
                lang,
                "Conecta el juego con este mapa y te avisa los trofeos. Se instala todo junto, con un solo botón.",
                "Connects the game with this map and tells you about trophies. It all installs together, with one button.",
            ),
            vec![
                ("c_pin", pink, tr(lang, "Tu ubicación en vivo", "Your live location"), tr(lang, "El mapa te sigue mientras jugás.", "The map follows you while playing.")),
                ("c_flag", violet, tr(lang, "GPS desde el mapa", "GPS from the map"), tr(lang, "Elegí un punto y aparece como destino en el juego.", "Pick any point and it sets a waypoint in-game.")),
                ("sun", yellow, tr(lang, "Día y noche", "Day & night"), tr(lang, "El mapa usa la hora del juego.", "The map matches in-game time.")),
                ("c_radar", green, tr(lang, "Radar de cercanía", "Proximity radar"), tr(lang, "Muestra los secretos sin encontrar a tu alrededor.", "Alerts on unfound secrets nearby.")),
                ("c_cup", gold, tr(lang, "Trofeos y logros", "Trophies and achievements"), tr(lang, "Al ganar uno salta el cartel de PS5, Xbox o Steam, y queda marcado en Progreso.", "When you earn one, the PS5, Xbox or Steam pop-up shows, and it gets marked in Progress.")),
                ("c_map", pink, tr(lang, "Coleccionables", "Collectibles"), tr(lang, "Los que tenés cerca salen en el minimapa, y al agarrarlos se marcan solos.", "Nearby ones show on the minimap, and get marked when you pick them up.")),
            ],
        )
    };
    let phone_tip = tr(
        lang,
        "En el juego, abrí el teléfono y buscá el ícono **Leonida Map**. Si no aparece, reiniciá el juego una vez.",
        "In the game, open the phone and look for the **Leonida Map** icon. If it doesn't show up, restart the game once.",
    );
    let track_tip = tr(
        lang,
        "Los mods solo **leen** el juego y ponen el destino que elegís: no cambian tu partida ni desbloquean trofeos. En el juego, **Shift + Fin** cambia el cartel entre PS5, Xbox y Steam.",
        "The mods only **read** the game and set the waypoint you pick: they don't change your save or unlock trophies. In the game, **Shift + End** switches the pop-up between PS5, Xbox and Steam.",
    );
    let close = win::modal(ctx, "mods_modal", |ui, p| {
        let bw = 558.0_f32.min(screen.width() - 66.0);
        let lead_h = win::lead_h(&p, bw, lead);
        let cards_h = win::cards_h(&p, bw, &cards);
        let tip_h = win::tip_h(&p, bw, true, if phone { phone_tip } else { track_tip });
        let content = match ui_state.mod_tab {
            ModTab::Game => 494.3,
            ModTab::Tracker => lead_h + 14.0 + cards_h + 173.0 + 122.0 + tip_h,
            ModTab::Phone => lead_h + 14.0 + cards_h + 173.0 + tip_h,
        };
        let (w, fade) = win::tabbed(ctx, "mods", ui_state.mod_tab as usize, screen, bw + 42.0, 132.3 + content + 86.0);
        let w = win::movable(ui, "mods", w);
        recorder.record("#mod-modal", w);
        kit::window(&p, w);
        let close = win::header(
            ui, &p, w,
            tr(lang, "Juego y mods", "Game & mods"),
            tr(lang, "Funciona con VISE · mapa en vivo, GPS y app del teléfono", "Powered by VISE · live map, GPS & in-game phone app"),
            "", "#mm-close", recorder,
        );
        let bx = w.min.x + 21.0;
        let seg = rect(bx, w.min.y + 72.3, bw, 42.0);
        recorder.record("#mm-seg", seg);
        let game_ok = mod_status.vise_found && !mod_status.game_exe.is_empty();
        let track_ok = mod_status.mod_installed && mod_status.mod_up_to_date && mod_status.extras_ok();
        let phone_ok = mod_status.phone_installed && mod_status.phone_up_to_date;
        let tabs = [
            Tab { icon: "t_pad", label: tr(lang, "Juego", "Game"), id: "", dot: Some(("#mm-sd-game", game_ok)) },
            Tab { icon: "t_aim", label: tr(lang, "Mapa en vivo", "Live map"), id: "", dot: Some(("#mm-sd-track", track_ok)) },
            Tab { icon: "t_phone", label: tr(lang, "App del teléfono", "Phone app"), id: "", dot: Some(("#mm-sd-phone", phone_ok)) },
        ];
        const KINDS: [ModTab; 3] = [ModTab::Game, ModTab::Tracker, ModTab::Phone];
        let sel = KINDS.iter().position(|k| *k == ui_state.mod_tab).unwrap_or(0);
        if let Some(i) = win::seg(ui, &p, seg, &tabs, sel, 7.0, recorder) {
            ui_state.mod_tab = KINDS[i];
        }

        let f = win::foot(&p, w, 65.0);
        let ft = if mod_status.all_ready() {
            tr(lang, "Todo listo para jugar", "All set to play")
        } else {
            tr(lang, "Falta instalar o actualizar algo", "Something needs install or update")
        };
        recorder.record("#mm-foot-txt", rect(f.min.x + 20.0, f.min.y + 25.5, 155.0, 15.0));
        sys(&p, f.min.x + 20.0, f.min.y + 33.0, ft, F::V600, 11.5, MUTED);
        let pr = rect(f.max.x - 150.0, f.min.y + 13.0, 130.0, 40.0);
        recorder.record("#mm-play", pr);
        if win::btn(ui, &p, pr, B::Go, Some(("play", 12.0, 6.0)), tr(lang, "Jugar", "Play"), win::TAB) {
            actions.launch_game = true;
        }

        let body = Rect::from_min_max(pos2(w.min.x + 1.0, seg.max.y), pos2(w.max.x - 1.0, f.min.y));
        let off = win::scroll(ui, "mods", body, if fade < 1.0 { 0.0 } else { 18.0 + content + 20.0 });
        let by = seg.max.y + 18.0 - off;
        let old_clip = ui.clip_rect();
        if body.height() < 18.0 + content {
            ui.set_clip_rect(body);
        }
        if fade < 1.0 {
            ui.set_opacity(fade);
        }
        let p = ui.painter().clone();

        if ui_state.mod_tab == ModTab::Game {
            let none = tr(lang, "Sin elegir", "Not selected");
            let or = |s: &'static str, v: &str| if v.is_empty() { s.to_owned() } else { v.to_owned() };
            win::label(&p, bx, by, tr(lang, "Carpeta del juego", "Game folder"));
            let r = rect(bx, by + 22.0, bw, 50.0);
            if win::path_box(ui, &p, r, "folder", &or(none, &mod_status.vise_dir), tr(lang, "Cambiar", "Change"), ("#mm-path", "#mm-pick"), recorder) {
                actions.pick_vise_folder = true;
            }
            recorder.record("#mm-path-hint", rect(bx + 2.0, r.max.y + 7.0, bw - 4.0, 16.7));
            let hy = r.max.y + 14.5;
            let t = sys(&p, bx + 2.0, hy, tr(lang, "La carpeta donde está VISE. Los mods se instalan en ", "The folder where VISE is. Mods are installed in "), F::V600, 11.5, MUTED);
            let ct = T(F::Mono, 11.0, 0.0);
            let chip = rect(t.max.x, hy - 7.0, ct.width(&p, "\\scripts") + 10.0, 15.0);
            kit::fill(&p, chip, 5, white(0.07));
            kit::txc(&p, chip, "\\scripts", ct, Color32::from_rgb(236, 230, 255));

            let y = by + 115.7;
            win::label(&p, bx, y, tr(lang, "Lo que abre el botón Jugar", "What the Play button opens"));
            let r = rect(bx, y + 22.0, bw, 50.0);
            if win::path_box(ui, &p, r, "window", &or(none, &mod_status.game_exe), tr(lang, "Cambiar", "Change"), ("#mm-game-path", "#mm-game-pick"), recorder) {
                actions.pick_game_exe = true;
            }
            let hint = tr(
                lang,
                "Configurá el **.exe** que ejecuta el juego o el launcher de tu port.",
                "Set the **.exe** that launches the game or your port's launcher.",
            );
            kit::para(&p, pos2(bx + 2.0, r.max.y + 6.5), bw - 4.0, 16.7, &kit::rich(
                hint, (T(F::V600, 11.5, 0.0), MUTED), (T(F::V600, 11.5, 0.0), Color32::WHITE),
            ));

            let y = by + 231.3;
            win::label(&p, bx, y, tr(lang, "Requisitos", "Requirements"));
            let r = rect(bx, y + 22.0, bw, 241.0);
            win::rows_box(&p, r);
            let req_rows: [(&str, &str, &str, &str, u8); 4] = [
                (
                    tr(lang, "Carpeta del juego", "Game folder"),
                    tr(lang, "vodka-win64, o bin según el port", "vodka-win64, or bin depending on port"),
                    "#mm-st-vise",
                    if mod_status.vise_found { tr(lang, "Detectada", "Found") } else { tr(lang, "No detectada", "Not found") },
                    if mod_status.vise_found { 1 } else { 3 },
                ),
                (
                    tr(lang, "VISE (cargador de mods)", "VISE (mod loader)"),
                    tr(lang, "Se carga con xinput1_4.dll", "Loaded via xinput1_4.dll"),
                    "#mm-st-loader",
                    if mod_status.vise_loader { tr(lang, "Instalado", "Installed") } else { tr(lang, "No instalado", "Not installed") },
                    if mod_status.vise_loader { 1 } else { 3 },
                ),
                (
                    "ScriptHook VI",
                    tr(lang, "Opcional. Convive con VISE (hid.dll)", "Optional. Coexists with VISE (hid.dll)"),
                    "#mm-st-shvi",
                    if mod_status.scripthook { tr(lang, "Detectado", "Detected") } else { tr(lang, "No hace falta", "Not required") },
                    if mod_status.scripthook { 1 } else { 0 },
                ),
                (
                    tr(lang, "Recarga automática", "Auto hot-reload"),
                    tr(lang, "enable_luau_watch en vise.ini, se activa al instalar", "enable_luau_watch in vise.ini, enabled on install"),
                    "#mm-st-watch",
                    if mod_status.watch_enabled { tr(lang, "Activa", "Active") } else { tr(lang, "Inactiva", "Inactive") },
                    if mod_status.watch_enabled { 1 } else { 2 },
                ),
            ];
            for (i, (title, sub, id, val, tone)) in req_rows.iter().enumerate() {
                let y = r.min.y + if i == 0 { 1.0 } else { i as f32 * 60.0 };
                if i > 0 {
                    win::row_line(&p, r, y);
                }
                let top = if i == 0 { y } else { y + 1.0 };
                win::row_text(&p, r.min.x + 15.0, top, title, sub);
                win::badge(&p, r.max.x - 15.0, top + 29.5, val, *tone, id, recorder);
                if i == 1 && !mod_status.vise_loader {
                    let bt = T(F::V700, 11.0, 0.0).width(&p, val) + 20.0;
                    let (b, hit) = win::btn_sm_right(ui, &p, r.max.x - 15.0 - bt.round() - 8.0, top + 29.5, tr(lang, "Descargar", "Download"));
                    recorder.record("#mm-get-vise", b);
                    if hit {
                        open_external_url(crate::mods::vise_help_url(lang));
                    }
                }
            }
        } else {
            kit::para(&p, pos2(bx, by), bw, 19.5, &win::lead(lead));
            let y = by + lead_h + 14.0;
            win::cards(ui, &p, bx, y, bw, &cards);
            let y = y + cards_h + 20.0;
            win::label(&p, bx, y, tr(lang, "Estado", "Status"));
            let r = rect(bx, y + 22.0, bw, if phone { 61.0 } else { 183.0 });
            win::rows_box(&p, r);
            let (inst, fresh, file, sub_id, st_id, in_id, un_id) = if phone {
                (mod_status.phone_installed, mod_status.phone_up_to_date, "leonida_phone.luau", "#mm-phone-sub", "#mm-st-phone", "#mm-phone-install", "#mm-phone-uninstall")
            } else {
                (mod_status.mod_installed, mod_status.mod_up_to_date, "leonida_tracker.luau", "#mm-track-sub", "#mm-st-mod", "#mm-install", "#mm-uninstall")
            };
            let g = |m: &'static str, f: &'static str| if phone { f } else { m };
            let (sub, pill, tone, act) = if inst && fresh {
                (
                    tr(lang, g("Instalado y actualizado", "Instalada y actualizada"), "Installed and up to date"),
                    tr(lang, g("Actualizado", "Actualizada"), "Up to date"), 1, tr(lang, "Reinstalar", "Reinstall"),
                )
            } else if inst {
                (
                    tr(lang, "Hay una versión nueva para instalar", "A newer version is available"),
                    tr(lang, "Versión vieja", "Outdated"), 2, tr(lang, "Actualizar", "Update"),
                )
            } else {
                (
                    tr(lang, g("Todavía no está instalado en scripts", "Todavía no está instalada en scripts"), "Not installed in scripts yet"),
                    tr(lang, g("No instalado", "No instalada"), "Not installed"), 3, tr(lang, "Instalar en GTA VI", "Install in GTA VI"),
                )
            };
            // En el mapa en vivo cada fila dice qué hace el mod; el estado queda en la etiqueta
            let (title, sub) = if phone {
                (file, sub)
            } else {
                (
                    tr(lang, "Mapa en vivo", "Live map"),
                    tr(lang, "Le pasa al mapa tu posición, la hora y el destino", "Sends the map your position, the time and your waypoint"),
                )
            };
            win::row_text(&p, r.min.x + 15.0, r.min.y + 1.0, title, sub);
            recorder.record(sub_id, rect(r.min.x + 15.0, r.min.y + 32.0, T(F::V600, 11.5, 0.0).width(&p, sub), 15.0));
            win::badge(&p, r.max.x - 15.0, r.min.y + 30.5, pill, tone, st_id, recorder);
            let act = if !phone && inst && fresh && !mod_status.extras_ok() { tr(lang, "Actualizar", "Update") } else { act };
            if !phone {
                let m = mod_status;
                let extras = [
                    (
                        tr(lang, "Avisos de trofeos", "Trophy alerts"),
                        tr(lang, "Cartel al ganar uno, y se marca solo en el mapa", "Pop-up when you earn one, and it gets marked on the map"),
                        (m.trophies_on, m.trophies_installed, m.trophies_up_to_date), "#mm-trophies", "#mm-st-trophies",
                    ),
                    (
                        tr(lang, "Coleccionables en el minimapa", "Collectibles on the minimap"),
                        if ui_state.minimap_empty {
                            tr(lang, "Están apagados en los filtros: no se ve ninguno", "Switched off in the filters: none will show")
                        } else {
                            tr(lang, "Se ven los que tenés prendidos en los filtros", "Shows the ones switched on in the filters")
                        },
                        (m.collectibles_on, m.collectibles_installed, m.collectibles_up_to_date), "#mm-col", "#mm-st-col",
                    ),
                ];
                for (n, (title, sub, (on, there, fresh), id, st)) in extras.into_iter().enumerate() {
                    let y = r.min.y + 61.0 * (n + 1) as f32;
                    win::row_line(&p, r, y);
                    win::row_text(&p, r.min.x + 15.0, y + 1.0, title, sub);
                    let sw = rect(r.max.x - 57.0, y + 19.0, 42.0, 24.0);
                    recorder.record(id, sw);
                    kit::toggle(&p, sw, on);
                    if win::click(ui, sw.expand(8.0)).clicked() {
                        if n == 0 { actions.toggle_trophies_mod = true } else { actions.toggle_collectibles_mod = true }
                    }
                    let (s, tone) = if !on {
                        (tr(lang, "Apagados", "Off"), 0)
                    } else if fresh {
                        (tr(lang, "Actualizados", "Up to date"), 1)
                    } else if there {
                        (tr(lang, "Versión vieja", "Outdated"), 2)
                    } else {
                        (tr(lang, "No instalados", "Not installed"), 3)
                    };
                    win::badge(&p, sw.min.x - 12.0, y + 31.0, s, tone, st, recorder);
                }
            }

            let y = r.max.y + 16.0;
            let un = tr(lang, "Desinstalar", "Uninstall");
            let uw = if inst { (win::TAB.width(&p, un) + 34.0).round() } else { -10.0 };
            let a = rect(bx, y, bw - uw - 10.0, 40.0);
            recorder.record(in_id, a);
            if win::btn(ui, &p, a, B::Pri, None, act, win::TAB) {
                if phone { actions.install_phone_mod = true } else { actions.install_tracker_mod = true }
            }
            if inst {
                let b = rect(bx + bw - uw, y, uw, 40.0);
                recorder.record(un_id, b);
                if win::btn(ui, &p, b, B::Danger, None, un, win::TAB) {
                    if phone { actions.uninstall_phone_mod = true } else { actions.uninstall_tracker_mod = true }
                }
            }
            win::tip(&p, rect(bx, a.max.y + 14.0, bw, tip_h), Some(("c_info", white(0.85))), if phone { phone_tip } else { track_tip });
        }
        ui.set_clip_rect(old_clip);
        (w, close)
    });
    if close {
        ui_state.show_game_mods_modal = false;
    }
}

/// First-run "Configurar Jugar" (`#play-setup`).
pub fn show_play_setup_modal(
    ctx: &egui::Context,
    ui_state: &mut UiState,
    lang: Lang,
    mod_status: &crate::mods::ModStatus,
    recorder: &mut LayoutRecorder,
    actions: &mut UiActions,
) {
    if !ui_state.show_play_setup_modal {
        return;
    }
    let screen = ctx.screen_rect();
    let close = win::modal(ctx, "play_setup", |ui, p| {
        let bw = 428.0_f32.min(screen.width() - 66.0);
        let sub = tr(lang, "Solo esta vez · después lo cambiás con la tuerquita al lado de Jugar", "Only this once · later you can change it with the gear next to Play");
        let sub_g = kit::para_galley(&p, bw - 90.0, 15.0, &[(sub.to_owned(), T(F::V600, 11.5, 0.0), MUTED)]);
        let head = 53.4 + 15.0 * sub_g.rows.len() as f32;
        let lead = tr(lang, "Elegí qué abre GTA VI. Puede ser el juego o el launcher del port.", "Choose what opens GTA VI. It can be the game or the port's launcher.");
        let lead_h = win::lead_h(&p, bw, lead);
        let w = win::centered(screen, bw + 42.0, head + lead_h + 321.0);
        let w = win::movable(ui, "jugar", w);
        recorder.record("#play-setup", w);
        kit::window(&p, w);
        let bx = w.min.x + 21.0;

        // Cabecera
        let mid = w.min.y + 1.0 + (head - 1.0) * 0.5 + 2.5;
        let ico = rect(bx, mid - 17.0, 34.0, 34.0);
        win::glow(&p, ico.center(), 32.0, (255, 79, 154, 0.34));
        kit::grad(&p, ico, 10, &[Grad::Linear(135.0, &[
            (0.0, (253, 180, 109, 1.0)), (0.55, (228, 101, 131, 1.0)), (1.0, (89, 65, 155, 1.0)),
        ])]);
        kit::svg(&p, "play", Rect::from_center_size(ico.center() + vec2(1.0, 0.0), vec2(16.0, 16.0)), Color32::WHITE);
        kit::txl(&p, bx + 46.0, w.min.y + 29.5, tr(lang, "Configurar Jugar", "Set up Play"), T(F::M900, 17.0, 0.17), Color32::WHITE);
        p.galley(pos2(bx + 46.0, w.min.y + 40.0), sub_g, Color32::WHITE);
        let x = rect(w.max.x - 53.0, mid - 17.0, 34.0, 34.0);
        recorder.record("#ps-close", x);
        let close = win::close_x(ui, &p, x);

        // Los dos pasos
        let y = w.min.y + 1.0 + head + 18.0;
        kit::para(&p, pos2(bx, y), bw, 19.5, &win::lead(lead));
        let y = y + lead_h + 14.0;
        let none = tr(lang, "Sin elegir", "Not selected");
        let has_exe = !mod_status.game_exe.is_empty();
        let steps = [
            (
                mod_status.vise_found, "1", tr(lang, "Carpeta del juego", "Game folder"),
                tr(lang, "Donde está VISE (vodka-win64)", "Where VISE is (vodka-win64)"),
                tr(lang, "Detectada", "Found"), "folder",
                if mod_status.vise_dir.is_empty() { none } else { mod_status.vise_dir.as_str() },
                tr(lang, "Elegir", "Choose"), ["#ps-step-dir", "#ps-st-dir", "#ps-dir", "#ps-pick-dir"],
            ),
            (
                has_exe, "2", tr(lang, "Programa del juego", "Game program"),
                tr(lang, "El .exe del juego o del launcher", "The game's or launcher's .exe"),
                tr(lang, "Listo", "Ready"), "window",
                if has_exe { mod_status.game_exe.as_str() } else { none },
                tr(lang, "Elegir .exe", "Choose .exe"), ["#ps-step-exe", "#ps-st-exe", "#ps-exe", "#ps-pick-exe"],
            ),
        ];
        for (i, (done, num, title, detail, ok, icon, path, button, ids)) in steps.into_iter().enumerate() {
            let y = y + i as f32 * 109.0;
            recorder.record(ids[0], rect(bx, y, bw, 35.0));
            let n = rect(bx, y + 4.5, 26.0, 26.0);
            let (stops, c): (&[(f32, kit::C4)], _) = if done {
                (&[(0.0, (52, 211, 153, 1.0)), (1.0, (45, 212, 191, 1.0))], Color32::from_rgb(4, 41, 28))
            } else {
                (win::PINK_VIOLET, Color32::WHITE)
            };
            kit::grad(&p, n, 13, &[Grad::Linear(135.0, stops)]);
            kit::txc(&p, n, num, T(F::M900, 12.0, 0.0), c);
            win::row_text(&p, bx + 38.0, y - 12.0, title, detail);
            let (txt, tone) = if done { (ok, 1) } else { (tr(lang, "Falta", "Missing"), 2) };
            win::badge(&p, bx + bw, y + 17.5, txt, tone, ids[1], recorder);
            if win::path_box(ui, &p, rect(bx, y + 43.0, bw, 50.0), icon, path, button, (ids[2], ids[3]), recorder) {
                if i == 0 { actions.pick_vise_folder = true } else { actions.pick_game_exe = true }
            }
        }

        let f = win::foot(&p, w, 65.0);
        sys(&p, f.min.x + 20.0, f.min.y + 33.0, tr(lang, "Después solo tocás Jugar", "Next time, just press Play"), F::V600, 11.5, MUTED);
        let pr = rect(f.max.x - 150.0, f.min.y + 13.0, 130.0, 40.0);
        recorder.record("#ps-play", pr);
        if win::btn(ui, &p, pr, B::Go, Some(("play", 15.0, 8.0)), tr(lang, "Jugar", "Play"), win::TAB) {
            actions.launch_game = true;
        }
        (w, close)
    });
    if close {
        ui_state.show_play_setup_modal = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput};

    /// En Configuración, el signo de pregunta abre la guía y los interruptores de Mapa cambian las capas.
    #[test]
    fn settings_open_guide_and_switch_layers() {
        let ctx = egui::Context::default();
        super::super::init_style_and_fonts(&ctx);
        let i18n = I18n::new(Default::default());
        let mut s = UiState { show_settings_modal: true, settings_tab: SettingsTab::Map, ..Default::default() };
        let mut layers = crate::world_data::LayerVisibility::default();
        let mut time = 0.0;
        let rec = std::cell::RefCell::new(LayoutRecorder { active: true, ..Default::default() });
        let chosen = std::cell::Cell::new(None);
        let mut tap = |s: &mut UiState, layers: &mut crate::world_data::LayerVisibility, x: f32, y: f32| {
            let pos = pos2(x, y);
            let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
            for events in [vec![Event::PointerMoved(pos)], vec![], vec![press(true)], vec![press(false)], vec![]] {
                time += 0.05;
                let raw = RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1600.0, 900.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    let mut act = UiActions::default();
                    show_settings_modal(ctx, s, Lang::Es, &i18n, layers, &mut rec.borrow_mut(), &mut act);
                    chosen.set(chosen.get().or(act.set_lang));
                });
            }
        };
        let was = layers.roads;
        tap(&mut s, &mut layers, 1021.0, 463.0);
        assert_eq!(layers.roads, !was);
        tap(&mut s, &mut layers, 1006.0, 254.0);
        assert!(s.show_help_modal && !s.show_settings_modal);

        // La lista de idiomas se abre, y un clic afuera cierra solo la lista
        s.show_help_modal = false;
        s.show_settings_modal = true;
        s.settings_tab = SettingsTab::Lang;
        let mid = |id: &str| {
            let r = &rec.borrow().items[id];
            (r.x + r.w * 0.5, r.y + r.h * 0.5)
        };
        // La pestaña termina de abrirse
        for _ in 0..4 {
            tap(&mut s, &mut layers, 800.0, 230.0);
        }
        let (x, y) = mid("#set-lang");
        tap(&mut s, &mut layers, x, y);
        assert!(s.lang_menu);
        tap(&mut s, &mut layers, 20.0, 20.0);
        assert!(!s.lang_menu && s.show_settings_modal && chosen.get().is_none());
        // Elegir el otro no toca lo que hay debajo de la lista
        let style = s.gta.on;
        tap(&mut s, &mut layers, x, y);
        let (x, y) = mid("#set-lang-en");
        tap(&mut s, &mut layers, x, y);
        assert_eq!(chosen.get(), Some(Lang::En));
        assert!(!s.lang_menu && s.gta.on == style);
    }
}
