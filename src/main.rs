#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod config;
mod hotkey;
mod ocr;
mod selection;
mod snip;
mod translate;
use config::AppConfig;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, State};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST},
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                SystemParametersInfoW, SPI_GETWORKAREA, SW_SHOWNORMAL,
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
            },
        },
    },
};
struct AppState {
    config: Mutex<AppConfig>,
    hotkeys: Arc<hotkey::Hotkeys>,
    recording: AtomicBool,
    busy: AtomicBool,
    popup_anchor: Mutex<Option<Anchor>>,
    popup_state: Mutex<serde_json::Value>,
    startup_error: Mutex<Option<String>>,
}
#[derive(Clone, Copy)]
struct Anchor {
    x: i32,
    y: i32,
    above: i32,
}
fn snapshot(state: &AppState) -> Result<AppConfig, String> {
    state
        .config
        .lock()
        .map(|c| c.clone())
        .map_err(|_| "Ayar kilidi alınamadı.".into())
}
fn mutate(
    app: &tauri::AppHandle,
    state: &AppState,
    change: impl FnOnce(&mut AppConfig) -> Result<(), String>,
) -> Result<serde_json::Value, String> {
    let mut guard = state.config.lock().map_err(|_| "Ayar kilidi alınamadı.")?;
    let old = guard.clone();
    let mut next = old.clone();
    change(&mut next)?;
    let hotkeys_changed = old.shortcut_selection != next.shortcut_selection
        || old.shortcut_ocr != next.shortcut_ocr
        || old.paused != next.paused;
    if old.shortcut_selection != next.shortcut_selection || old.shortcut_ocr != next.shortcut_ocr {
        state
            .hotkeys
            .validate(&next.shortcut_selection, &next.shortcut_ocr)?;
    }
    if hotkeys_changed {
        state.hotkeys.apply(
            &next.shortcut_selection,
            &next.shortcut_ocr,
            next.paused || state.recording.load(Ordering::SeqCst),
        )?;
    }
    if next.autostart != old.autostart {
        if let Err(e) = config::sync_autostart(next.autostart) {
            if hotkeys_changed {
                let _ = state.hotkeys.apply(
                    &old.shortcut_selection,
                    &old.shortcut_ocr,
                    old.paused || state.recording.load(Ordering::SeqCst),
                );
            }
            return Err(e);
        }
    }
    if let Err(e) = next.save() {
        if next.autostart != old.autostart {
            let _ = config::sync_autostart(old.autostart);
        }
        if hotkeys_changed {
            let _ = state.hotkeys.apply(
                &old.shortcut_selection,
                &old.shortcut_ocr,
                old.paused || state.recording.load(Ordering::SeqCst),
            );
        }
        return Err(e);
    }
    *guard = next.clone();
    if let Ok(mut error) = state.startup_error.lock() {
        *error = None;
    }
    let _ = app.emit("config-changed", next.view());
    Ok(next.view())
}
#[tauri::command]
fn get_config_view(state: State<AppState>) -> Result<serde_json::Value, String> {
    let mut v = snapshot(&state)?.view();
    v["startup_error"] = serde_json::json!(state
        .startup_error
        .lock()
        .map_err(|_| "Durum okunamadı.")?
        .clone());
    Ok(v)
}
#[tauri::command]
fn get_popup_state(state: State<AppState>) -> Result<serde_json::Value, String> {
    state
        .popup_state
        .lock()
        .map(|value| value.clone())
        .map_err(|_| "Çeviri durumu okunamadı.".into())
}
fn publish_popup(app: &tauri::AppHandle, event: &str, payload: serde_json::Value) {
    let state = app.state::<AppState>();
    if let Ok(mut stored) = state.popup_state.lock() {
        let revision = stored["revision"].as_u64().unwrap_or(0) + 1;
        *stored = serde_json::json!({"event":event,"payload":payload,"revision":revision});
        let _ = app.emit_to("popup", event, stored.clone());
    };
}
#[tauri::command]
async fn reverse_translate(
    app: tauri::AppHandle,
    text: String,
    current_direction: String,
) -> Result<(), String> {
    if text.trim().is_empty() {
        return Ok(());
    }
    let target = match current_direction.as_str() {
        "EN → TR" => "en",
        "TR → EN" => "tr",
        _ => return Err("Geçersiz çeviri yönü.".into()),
    };
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if state.busy.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let _busy = Busy(&state.busy);
        let result = (|| {
            let cfg = snapshot(&state)?;
            publish_popup(&app, "loading", serde_json::json!("Ters yönde çevriliyor…"));
            translate::translate_directed(&text, Some(target), &cfg)
        })();
        match result {
            Ok(result) => publish_popup(&app, "translation", serde_json::json!(result)),
            Err(error) => publish_popup(&app, "translation-error", serde_json::json!(error)),
        }
        Ok(())
    })
    .await
    .map_err(|_| "Tersine çeviri işlemi durdu.".to_owned())?
}
#[tauri::command]
fn update_settings(
    app: tauri::AppHandle,
    state: State<AppState>,
    theme: String,
    autostart: bool,
    engine: String,
) -> Result<serde_json::Value, String> {
    if !["dark", "light"].contains(&theme.as_str())
        || !["free", "gemini", "groq", "local"].contains(&engine.as_str())
    {
        return Err("Geçersiz ayar.".into());
    }
    mutate(&app, &state, |c| {
        c.theme = theme;
        c.autostart = autostart;
        c.engine = engine;
        Ok(())
    })
}
#[tauri::command]
fn update_shortcuts(
    app: tauri::AppHandle,
    state: State<AppState>,
    selection: String,
    ocr: String,
) -> Result<serde_json::Value, String> {
    mutate(&app, &state, |c| {
        c.shortcut_selection = selection;
        c.shortcut_ocr = ocr;
        Ok(())
    })
}
#[tauri::command]
fn set_recording_shortcut(state: State<AppState>, recording: bool) -> Result<(), String> {
    state.recording.store(recording, Ordering::SeqCst);
    let c = snapshot(&state)?;
    state.hotkeys.apply(
        &c.shortcut_selection,
        &c.shortcut_ocr,
        c.paused || recording,
    )?;
    Ok(())
}
#[tauri::command]
fn hide_window(window: tauri::WebviewWindow, state: State<AppState>) -> Result<(), String> {
    if window.label() == "settings" {
        let _ = set_recording_shortcut(state, false);
    }
    window.hide().map_err(|_| "Pencere gizlenemedi.".into())
}
fn work_area(x: i32, y: i32) -> RECT {
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            info.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            }
        }
    }
}
fn position_popup(app: &tauri::AppHandle, anchor: Anchor, height: u32) {
    if let Some(w) = app.get_webview_window("popup") {
        let area = work_area(anchor.x, anchor.y);
        let scale = w.scale_factor().unwrap_or(1.0);
        let width = (440.0 * scale) as i32;
        let height = (height as f64 * scale) as i32;
        let x = anchor
            .x
            .clamp(area.left, (area.right - width).max(area.left));
        let y = if anchor.y + height > area.bottom {
            anchor.above - height - 8
        } else {
            anchor.y
        };
        let _ = w.set_position(PhysicalPosition::new(
            x,
            y.clamp(area.top, (area.bottom - height).max(area.top)),
        ));
    }
}
#[tauri::command]
fn resize_content(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: State<AppState>,
    height: f64,
) -> Result<(), String> {
    if !height.is_finite() {
        return Err("Geçersiz boyut.".into());
    }
    let height = height.clamp(80.0, 1600.0);
    let pos = window
        .outer_position()
        .unwrap_or(PhysicalPosition::new(0, 0));
    let area = work_area(pos.x, pos.y);
    let scale = window.scale_factor().unwrap_or(1.0);
    let physical_height = (height * scale).min((area.bottom - area.top - 16).max(80) as f64) as u32;
    window
        .set_size(PhysicalSize::new(
            (if window.label() == "settings" {
                360.0
            } else {
                440.0
            } * scale) as u32,
            physical_height,
        ))
        .map_err(|_| "Pencere boyutu değişmedi.")?;
    if window.label() == "popup" {
        if let Some(a) = *state.popup_anchor.lock().map_err(|_| "Konum okunamadı.")? {
            position_popup(&app, a, (physical_height as f64 / scale) as u32);
        }
    } else {
        show_settings(&app, false);
    }
    Ok(())
}
#[tauri::command]
fn copy_translation(text: String) -> Result<(), String> {
    selection::write_clipboard(&text)
}
#[tauri::command]
fn open_external_url(kind: String) -> Result<(), String> {
    let url = match kind.as_str() {
        "gemini_key" => "https://aistudio.google.com/apikey",
        "groq_key" => "https://console.groq.com/keys",
        _ => return Err("İzin verilmeyen bağlantı.".into()),
    };
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        Err("Varsayılan tarayıcı açılamadı.".into())
    } else {
        Ok(())
    }
}
#[tauri::command]
async fn paste_and_test_api_key(
    app: tauri::AppHandle,
    provider: String,
    manual_key: Option<String>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !["gemini", "groq"].contains(&provider.as_str()) {
            return Err("Geçersiz sağlayıcı.".into());
        }
        let manual_key = manual_key.filter(|k| !k.trim().is_empty());
        let from_clipboard = manual_key.is_none();
        let key = match manual_key {
            Some(k) => k,
            None => selection::read_clipboard()?.unwrap_or_default(),
        };
        let key = key.trim().to_owned();
        if from_clipboard {
            validate_clipboard_api_key(&provider, &key)?;
        }
        if key.is_empty() || key.len() > 1024 || key.chars().any(char::is_whitespace) {
            return Err("Panoya geçerli API anahtarını kopyalayın.".into());
        }
        let state = app.state::<AppState>();
        let mut test = snapshot(&state)?;
        test.engine = provider.clone();
        if provider == "gemini" {
            test.gemini_api_key = key.clone();
        } else {
            test.groq_api_key = key.clone();
        }
        translate::translate("Cold turkey", &test)?;
        mutate(&app, &state, |c| {
            if provider == "gemini" {
                c.gemini_api_key = key;
            } else {
                c.groq_api_key = key;
            }
            c.engine = provider;
            Ok(())
        })?;
        Ok("✓ Bağlandı. Anahtar doğrulandı ve kaydedildi.".into())
    })
    .await
    .map_err(|_| "Anahtar doğrulama işlemi durdu.".to_owned())?
}
#[tauri::command]
async fn detect_local_ai(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (url, model) = translate::detect_local()?;
        let state = app.state::<AppState>();
        mutate(&app, &state, |c| {
            c.local_url = url;
            c.local_model = model;
            c.engine = "local".into();
            Ok(())
        })
    })
    .await
    .map_err(|_| "Yerel model araması durdu.".to_owned())?
}
fn validate_clipboard_api_key(provider: &str, key: &str) -> Result<(), String> {
    match provider {
        "gemini" if key.starts_with("AIza") || key.starts_with("AQ.") => Ok(()),
        "groq" if key.starts_with("gsk_") => Ok(()),
        "gemini" => {
            Err("Panoda geçerli bir Gemini (AIza... veya AQ....) API anahtarı bulunamadı.".into())
        }
        "groq" => Err("Panoda geçerli bir Groq (gsk_...) API anahtarı bulunamadı.".into()),
        _ => Err("Geçersiz sağlayıcı.".into()),
    }
}
fn show_settings(app: &tauri::AppHandle, focus: bool) {
    if let Some(w) = app.get_webview_window("settings") {
        let mut area = RECT::default();
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&mut area as *mut RECT).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        if let Ok(size) = w.outer_size() {
            let _ = w.set_position(PhysicalPosition::new(
                (area.right - size.width as i32 - 12).max(area.left),
                (area.bottom - size.height as i32 - 12).max(area.top),
            ));
        }
        if focus {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
}
struct Busy<'a>(&'a AtomicBool);
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}
fn trigger(app: tauri::AppHandle, id: u32) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        if state.recording.load(Ordering::SeqCst)
            || snapshot(&state).map(|c| c.paused).unwrap_or(true)
            || state.busy.swap(true, Ordering::SeqCst)
        {
            return;
        }
        let state = app.state::<AppState>();
        let _busy = Busy(&state.busy);
        let result = (|| -> Result<(), String> {
            let (text, anchor) = if id == 1 {
                match selection::capture()? {
                    Some((s, x, y)) => (
                        s,
                        Anchor {
                            x,
                            y: y + 16,
                            above: y,
                        },
                    ),
                    None => return Ok(()),
                }
            } else {
                if let Some(w) = app.get_webview_window("popup") {
                    let _ = w.hide();
                }
                match snip::capture()? {
                    Some(c) => {
                        let a = Anchor {
                            x: c.rect_x + c.rect_w / 2 - 220,
                            y: c.rect_y + c.rect_h + 8,
                            above: c.rect_y,
                        };
                        show_loading(&app, a, "Ekran metni okunuyor…");
                        let text = ocr::recognize(&c)?;
                        if text.is_empty() {
                            if let Some(w) = app.get_webview_window("popup") {
                                let _ = w.hide();
                            }
                            return Ok(());
                        }
                        (text, a)
                    }
                    None => return Ok(()),
                }
            };
            show_loading(&app, anchor, "Çevriliyor...");
            let result = translate::translate(&text, &snapshot(&state)?)?;
            publish_popup(&app, "translation", serde_json::json!(result));
            Ok(())
        })();
        if let Err(error) = result {
            if let Some(w) = app.get_webview_window("popup") {
                if !w.is_visible().unwrap_or(false) {
                    let mut p = POINT::default();
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
                    }
                    show_loading(
                        &app,
                        Anchor {
                            x: p.x,
                            y: p.y + 16,
                            above: p.y,
                        },
                        "",
                    );
                }
            }
            publish_popup(&app, "translation-error", serde_json::json!(error));
        }
    });
}
fn show_loading(app: &tauri::AppHandle, anchor: Anchor, message: &str) {
    if let Ok(mut a) = app.state::<AppState>().popup_anchor.lock() {
        *a = Some(anchor);
    }
    position_popup(app, anchor, 120);
    publish_popup(app, "loading", serde_json::json!(message));
    if let Some(w) = app.get_webview_window("popup") {
        let _ = w.show();
        let _ = w.set_focus();
    }
}
fn main() {
    tauri::Builder::default()
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_settings(app, true)
        }))
        .invoke_handler(tauri::generate_handler![
            get_config_view,
            get_popup_state,
            reverse_translate,
            update_settings,
            update_shortcuts,
            set_recording_shortcut,
            hide_window,
            resize_content,
            copy_translation,
            open_external_url,
            paste_and_test_api_key,
            detect_local_ai
        ])
        .setup(|app| {
            let (config, mut errors) = match AppConfig::load() {
                Ok(c) => (c, Vec::new()),
                Err(e) => (AppConfig::default(), vec![e]),
            };
            if errors.is_empty() {
                if let Err(e) = config::sync_autostart(config.autostart) {
                    errors.push(e);
                }
            }
            let handle = app.handle().clone();
            let hotkeys = hotkey::Hotkeys::start(move |id| trigger(handle.clone(), id));
            if let Err(e) = hotkeys.apply(
                &config.shortcut_selection,
                &config.shortcut_ocr,
                config.paused,
            ) {
                errors.push(e);
            }
            let paused = config.paused;
            app.manage(AppState {
                config: Mutex::new(config),
                hotkeys,
                recording: AtomicBool::new(false),
                busy: AtomicBool::new(false),
                popup_anchor: Mutex::new(None),
                popup_state: Mutex::new(serde_json::Value::Null),
                startup_error: Mutex::new(if errors.is_empty() {
                    None
                } else {
                    Some(errors.join("\n"))
                }),
            });
            use tauri::{
                menu::{CheckMenuItem, Menu, MenuItem},
                tray::TrayIconBuilder,
            };
            let settings = MenuItem::with_id(app, "settings", "Ayarlar...", true, None::<&str>)?;
            let pause = CheckMenuItem::with_id(
                app,
                "pause",
                "Kısayolları Duraklat",
                true,
                paused,
                None::<&str>,
            )?;
            let quit = MenuItem::with_id(app, "quit", "Çıkış", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&settings, &pause, &quit])?;
            let check = pause.clone();
            let mut tray = TrayIconBuilder::new()
                .tooltip("TranslateThat")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "settings" => show_settings(app, true),
                    "quit" => app.exit(0),
                    "pause" => {
                        let state = app.state::<AppState>();
                        let result = mutate(app, &state, |c| {
                            c.paused = !c.paused;
                            Ok(())
                        });
                        match result {
                            Ok(v) => {
                                let _ = check.set_checked(v["paused"].as_bool().unwrap_or(false));
                            }
                            Err(e) => {
                                let _ = app.emit_to("settings", "notice", e);
                                show_settings(app, true);
                            }
                        }
                    }
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            if let Some(popup) = app.get_webview_window("popup") {
                let p = popup.clone();
                popup.on_window_event(move |e| {
                    if matches!(e, tauri::WindowEvent::Focused(false)) {
                        let _ = p.hide();
                    }
                });
            }
            if let Some(settings) = app.get_webview_window("settings") {
                let handle = app.handle().clone();
                settings.on_window_event(move |e| {
                    if matches!(e, tauri::WindowEvent::Focused(false)) {
                        let s = handle.state::<AppState>();
                        if s.recording.swap(false, Ordering::SeqCst) {
                            if let Ok(c) = snapshot(&s) {
                                let _ = s.hotkeys.apply(
                                    &c.shortcut_selection,
                                    &c.shortcut_ocr,
                                    c.paused,
                                );
                            }
                        }
                        let _ = handle.emit_to("settings", "recording-cancelled", ());
                    }
                });
            }
            if app
                .state::<AppState>()
                .startup_error
                .lock()
                .unwrap()
                .is_some()
            {
                show_settings(app.handle(), true);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("TranslateThat başlatılamadı");
}

#[cfg(test)]
mod tests {
    use super::validate_clipboard_api_key;

    #[test]
    fn clipboard_key_accepts_provider_prefix() {
        assert!(validate_clipboard_api_key("gemini", "AIza-example-only").is_ok());
        assert!(validate_clipboard_api_key("gemini", "AQ.example-only").is_ok());
        assert!(validate_clipboard_api_key("groq", "gsk_example_only").is_ok());
    }

    #[test]
    fn clipboard_key_rejects_text_and_wrong_provider() {
        for (provider, key) in [
            ("gemini", "ordinary clipboard text"),
            ("groq", "ordinary clipboard text"),
            ("gemini", "gsk_example_only"),
            ("groq", "AIza-example-only"),
            ("gemini", "aiza-example-only"),
            ("groq", ""),
            ("unknown", "gsk_example_only"),
        ] {
            assert!(validate_clipboard_api_key(provider, key).is_err());
        }
    }
}
