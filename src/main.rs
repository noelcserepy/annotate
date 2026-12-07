#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod doc;
mod editor;
mod history;
mod library;
#[cfg(target_os = "macos")]
mod mac;
mod render;
mod settings;
mod tray;
mod welcome;
#[cfg(target_os = "windows")]
mod win;

use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState, hotkey::HotKey};
use gpui::{App, AppContext, Application, Bounds, Global, TitlebarOptions, WindowBounds, WindowHandle, WindowOptions, px, size};
use tray_icon::{TrayIcon, menu::MenuEvent};

use library::Library;
use settings::{GLOBAL, Settings, SettingsView, Shortcut};

pub enum Command {
    Capture,
    /// Reopen the editor for a history entry.
    Open(String),
    /// The window listing more history than the menu has room for.
    Library,
    Settings,
    Quit,
    /// A global shortcut was pressed, by its hotkey id.
    Hotkey(u32),
}

impl Command {
    pub fn id(&self) -> String {
        match self {
            Command::Capture => "capture".into(),
            Command::Open(id) => format!("open:{id}"),
            Command::Library => "library".into(),
            Command::Settings => "settings".into(),
            Command::Quit => "quit".into(),
            Command::Hotkey(id) => format!("hotkey:{id}"),
        }
    }

    fn from_id(id: &str) -> Option<Command> {
        match id {
            "capture" => Some(Command::Capture),
            "library" => Some(Command::Library),
            "settings" => Some(Command::Settings),
            "quit" => Some(Command::Quit),
            _ => id.strip_prefix("open:").map(|id| Command::Open(id.into())),
        }
    }
}

pub struct AppState {
    pub settings: Settings,
    hotkeys: GlobalHotKeyManager,
    /// The global shortcuts registered now.
    registered: Vec<(HotKey, Shortcut)>,
    capturing: bool,
    settings_window: Option<WindowHandle<SettingsView>>,
    library_window: Option<WindowHandle<Library>>,
    tray: TrayIcon,
}

impl Global for AppState {}

impl AppState {
    pub fn update_settings(cx: &mut App, f: impl FnOnce(&mut Settings)) {
        let state = cx.global_mut::<AppState>();
        let before = state.settings.clone();
        f(&mut state.settings);
        state.settings.save();
        let global = |keys: &settings::Keys| GLOBAL.map(|s| s.of(keys).to_string());
        if global(&before.keys) != global(&state.settings.keys) {
            state.set_hotkeys(true);
        }
        if before.launch_at_login != state.settings.launch_at_login {
            settings::apply_launch_at_login(state.settings.launch_at_login);
        }
    }

    /// Off while the settings window records a new shortcut, so pressing a current one
    /// doesn't start a capture.
    pub fn set_hotkey_enabled(enabled: bool, cx: &mut App) {
        cx.global_mut::<AppState>().set_hotkeys(enabled);
    }

    fn set_hotkeys(&mut self, enabled: bool) {
        for (old, _) in self.registered.drain(..) {
            self.hotkeys.unregister(old).ok();
        }
        if !enabled {
            return;
        }
        for shortcut in GLOBAL {
            let keys = shortcut.of(&self.settings.keys);
            match keys.parse::<HotKey>() {
                Ok(hotkey) => match self.hotkeys.register(hotkey) {
                    Ok(()) => self.registered.push((hotkey, shortcut)),
                    Err(e) => eprintln!("register {keys}: {e}"),
                },
                Err(e) => eprintln!("parse {keys}: {e}"),
            }
        }
    }
}

fn run(command: Command, cx: &mut App) {
    match command {
        Command::Capture => capture(false, cx),
        Command::Open(id) => {
            if let Some(capture) = history::load(&id, &cx.global::<AppState>().settings.style) {
                editor::open(capture, cx);
            }
        }
        Command::Library => library::open(cx),
        Command::Settings => open_settings(cx),
        Command::Quit => cx.quit(),
        Command::Hotkey(id) => {
            let state = cx.global::<AppState>();
            match state.registered.iter().find(|(hotkey, _)| hotkey.id() == id).map(|&(_, shortcut)| shortcut) {
                Some(Shortcut::Capture) => capture(false, cx),
                Some(Shortcut::CaptureScreen) => capture(true, cx),
                Some(Shortcut::Reopen) => reopen(cx),
                _ => {}
            }
        }
    }
}

/// Bring back the editor that's open, or else the one that closed last.
fn reopen(cx: &mut App) {
    if let Some(open) = cx.windows().into_iter().find_map(|w| w.downcast::<editor::Editor>()) {
        cx.activate(true);
        open.update(cx, |_, window, _| window.activate_window()).ok();
    } else if let Some(id) = history::last_touched() {
        run(Command::Open(id), cx);
    }
}

/// Let the user drag out a region to annotate, or take the whole screen.
fn capture(whole_screen: bool, cx: &mut App) {
    let state = cx.global_mut::<AppState>();
    if state.capturing {
        return;
    }
    state.capturing = true;
    let style = state.settings.style.clone();
    // Activating the app brings all of its windows forward, so close the ones a capture has no use for.
    for window in cx.windows() {
        let dialog = window.downcast::<welcome::Welcome>().is_some()
            || window.downcast::<SettingsView>().is_some()
            || window.downcast::<Library>().is_some();
        if dialog {
            window.update(cx, |_, window, _| window.remove_window()).ok();
        }
    }
    // macOS only lets us take focus right after the user's key press. Take it now, so
    // focus comes back to us when screencapture exits and the editor opens in front.
    cx.activate(true);
    cx.spawn(async move |cx| {
        let capture = history::capture(&style, whole_screen, cx).await;
        cx.update(|cx| {
            cx.global_mut::<AppState>().capturing = false;
            match capture {
                Some(capture) => editor::open(capture, cx),
                // Hand focus back to the app the user was in.
                None => cx.hide(),
            }
        })
        .ok();
    })
    .detach();
}

fn window_options(width: f32, height: f32, cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(width), px(height)), cx))),
        titlebar: Some(TitlebarOptions { title: None, appears_transparent: false, traffic_light_position: None }),
        ..Default::default()
    }
}

pub fn history_changed(cx: &mut App) {
    tray::refresh(&cx.global::<AppState>().tray);
}

pub fn open_settings(cx: &mut App) {
    cx.activate(true);
    if let Some(handle) = cx.global::<AppState>().settings_window
        && handle.update(cx, |_, window, _| window.activate_window()).is_ok()
    {
        return;
    }
    let mut options = window_options(440., 500., cx);
    options.is_resizable = false;
    let handle = cx.open_window(options, |window, cx| {
        // Windows opens new windows behind the app in front.
        window.activate_window();
        cx.new(|cx| SettingsView::new(window, cx))
    });
    cx.global_mut::<AppState>().settings_window = handle.ok();
}

fn main() {
    std::thread::spawn(|| drop(render::text()));

    let app = Application::new();
    // The tray icon can be hidden (by the notch, or the Menu Bar setting), so opening the app again opens Settings.
    // GPUI calls this only while no window is up; otherwise macOS brings the open window forward.
    app.on_reopen(open_settings);
    app.run(|cx| {
        #[cfg(target_os = "macos")]
        mac::hide_dock_icon();

        let (tx, rx) = async_channel::unbounded::<Command>();
        let hotkey_tx = tx.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                hotkey_tx.try_send(Command::Hotkey(event.id)).ok();
            }
        }));
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if let Some(command) = Command::from_id(event.id.as_ref()) {
                tx.try_send(command).ok();
            }
        }));

        let settings = Settings::load();
        settings::apply_launch_at_login(settings.launch_at_login);
        let mut state = AppState {
            settings,
            hotkeys: GlobalHotKeyManager::new().unwrap(),
            registered: Vec::new(),
            capturing: false,
            settings_window: None,
            library_window: None,
            tray: tray::build(),
        };
        state.set_hotkeys(true);
        cx.set_global(state);

        // GPUI on Windows quits once its last window closes, so keep a hidden one open.
        #[cfg(target_os = "windows")]
        cx.open_window(WindowOptions { show: false, focus: false, ..Default::default() }, |_, cx| cx.new(|_| gpui::Empty)).ok();

        if !cx.global::<AppState>().settings.welcomed {
            AppState::update_settings(cx, |s| s.welcomed = true);
            welcome::open(cx);
        }

        cx.spawn(async move |cx| {
            while let Ok(command) = rx.recv().await {
                cx.update(|cx| run(command, cx)).ok();
            }
        })
        .detach();
    });
}
