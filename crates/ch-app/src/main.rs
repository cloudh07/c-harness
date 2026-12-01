// Release builds on Windows would otherwise open a console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod approval_card;
mod assets;
mod brand;
mod button_look;
mod cells;
mod composer_card;
mod copy;
mod driver;
mod first_run;
mod frame;
mod gallery;
mod inspector;
mod launch;
mod ledger;
mod link;
mod outbound_view;
mod panels;
mod parts;
mod preflight;
mod reply_rows;
mod resize;
mod ring;
mod seg;
mod session_row;
mod session_view;
mod settings;
mod settings_view;
mod sidebar;
mod thread_rows;
mod top_bar;
mod trace_rows;
mod view_model;
mod widgets;

use ch_ui::{DARK, LIGHT, Palette};
// The `Action` derive behind `actions!` names its paths through `gpui`.
use gpui_kit::gpui;
use gpui_kit::{
    AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, KeyBinding,
    ParentElement, Render, Styled, Subscription, TitlebarOptions, Window, WindowAppearance,
    WindowBounds, WindowOptions, application, div, px, rgb, size,
};

use crate::composer_card::StopRun;
use crate::first_run::{FirstRunView, SetupDone, UseVerify};
use crate::session_view::{OpenSettings, SessionView};
use crate::settings::{Settings, ThemePref};
use crate::settings_view::{ReopenSetup, SettingsSaved, SettingsView, ThemeChanged};
use crate::widgets::sync_theme;

gpui::actions!(
    shell,
    [NewSession, ShowSettings, ToggleSidebar, ToggleInspector]
);

fn main() {
    application().with_assets(assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        // "secondary" is the command key on macOS and control elsewhere, as the hints print it.
        cx.bind_keys([
            KeyBinding::new("secondary-n", NewSession, None),
            KeyBinding::new("secondary-,", ShowSettings, None),
            KeyBinding::new("secondary-b", ToggleSidebar, None),
            KeyBinding::new("secondary-i", ToggleInspector, None),
            KeyBinding::new("escape", StopRun, Some(session_view::KEY_CONTEXT)),
        ]);
        // The name notifications are shown under. On Windows the first notification of a run
        // also registers it for the current user, under HKCU\Software\Classes\AppUserModelId.
        cx.set_app_identity("c-harness", "C-Harness");
        cx.on_system_notification_response(|_, cx| {
            cx.activate(true);
            for window in cx.windows() {
                // A window that closed meanwhile has nothing to bring forward.
                let _ = window.update(cx, |_, window, _| window.activate_window());
            }
        });
        cx.on_window_closed(|cx, _| cx.quit()).detach();

        if std::env::args().any(|arg| arg == gallery::FLAG) {
            if let Err(err) = gallery::open(cx) {
                eprintln!("c-harness: could not open the gallery: {err:#}");
                cx.quit();
            }
            return;
        }

        resize::init(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(size(px(1280.0), px(800.0)), cx)),
            window_min_size: Some(size(px(960.0), px(600.0))),
            titlebar: Some(TitlebarOptions {
                title: Some("C-Harness".into()),
                ..Default::default()
            }),
            app_id: Some("c-harness".into()),
            ..Default::default()
        };
        let opened = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| Shell::new(window, cx))
        });
        if let Err(err) = opened {
            eprintln!("c-harness: could not open a window: {err:#}");
            cx.quit();
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    FirstRun,
    Session,
    Settings,
}

/// Where the window opens. A settings file that could not be read is fixed in Settings
/// first; otherwise missing setup opens the first-run steps.
fn first_screen(setup_missing: bool, load_failed: bool) -> Screen {
    if load_failed {
        Screen::Settings
    } else if setup_missing {
        Screen::FirstRun
    } else {
        Screen::Session
    }
}

/// Where leaving setup goes. Skipping with fields still missing opens Settings, where they are
/// filled in, instead of a session that cannot start.
fn setup_exit(problems_remain: bool) -> Screen {
    if problems_remain {
        Screen::Settings
    } else {
        Screen::Session
    }
}

struct Shell {
    palette: Palette,
    screen: Screen,
    session: Entity<SessionView>,
    settings: Entity<SettingsView>,
    /// Made the first time setup is shown, so a finished setup never runs the checks.
    first_run: Option<(Entity<FirstRunView>, Vec<Subscription>)>,
    /// Settings was opened from a setup step, so saving goes back to that step.
    back_to_setup: bool,
    /// The handle on the sidebar's edge, a stop for Tab so the arrow keys can move it.
    sidebar_edge: FocusHandle,
    /// Held by the whole window, so the shortcuts work while nothing inside it has focus.
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// The saved settings, and why they could not be read when that happened. A broken file
/// falls back to defaults so the window still opens and the user can fix it from Settings.
fn load_settings() -> (Settings, Option<String>) {
    let Some(path) = settings::default_path() else {
        return (
            Settings::default(),
            Some("This system has no config folder, so settings cannot be saved.".to_string()),
        );
    };
    match settings::load(&path) {
        Ok(saved) => (saved, None),
        Err(e) => (Settings::default(), Some(e.to_string())),
    }
}

fn is_dark(appearance: WindowAppearance) -> bool {
    match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => true,
        WindowAppearance::Light | WindowAppearance::VibrantLight => false,
    }
}

/// A theme the user picked wins; `System` follows the OS as it changes.
fn theme_is_dark(pref: ThemePref, appearance: WindowAppearance) -> bool {
    match pref {
        ThemePref::System => is_dark(appearance),
        ThemePref::Light => false,
        ThemePref::Dark => true,
    }
}

fn palette_for(dark: bool) -> Palette {
    if dark { DARK } else { LIGHT }
}

impl Shell {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (saved, load_error) = load_settings();
        let dark = theme_is_dark(saved.theme, window.appearance());
        let palette = palette_for(dark);
        sync_theme(palette, dark, cx);

        let screen = first_screen(!saved.problems().is_empty(), load_error.is_some());
        let first_run = (screen == Screen::FirstRun)
            .then(|| Self::make_first_run(saved.clone(), palette, window, cx));
        let session = cx.new(|cx| SessionView::new(saved.clone(), palette, window, cx));
        let settings = cx.new(|cx| SettingsView::new(saved, load_error, palette, window, cx));

        let subscriptions = vec![
            cx.subscribe(&settings, |shell, _, event: &SettingsSaved, cx| {
                shell.settings_saved(&event.0, cx);
            }),
            cx.subscribe_in(
                &settings,
                window,
                |shell, _, _: &ReopenSetup, window, cx| {
                    shell.open_setup(window, cx);
                },
            ),
            cx.subscribe_in(
                &settings,
                window,
                |shell, _, _: &ThemeChanged, window, cx| {
                    shell.apply_theme(window, cx);
                },
            ),
            cx.subscribe(&session, |shell, _, _: &OpenSettings, cx| {
                shell.show(Screen::Settings, cx);
            }),
            cx.observe(&session, |_, _, cx| cx.notify()),
            cx.observe(&settings, |_, _, cx| cx.notify()),
            cx.observe_window_appearance(window, Shell::apply_theme),
        ];
        // With nothing focused, keys go only to the window's root, above the shell.
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            palette,
            screen,
            session,
            settings,
            first_run,
            back_to_setup: false,
            sidebar_edge: cx.focus_handle().tab_stop(true),
            focus,
            _subscriptions: subscriptions,
        }
    }

    fn make_first_run(
        saved: Settings,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<FirstRunView>, Vec<Subscription>) {
        let view = cx.new(|cx| FirstRunView::new(saved, palette, cx));
        let subscriptions = vec![
            cx.subscribe_in(
                &view,
                window,
                |shell, view, event: &UseVerify, window, cx| {
                    let saved = shell
                        .settings
                        .update(cx, |settings, cx| settings.set_verify(&event.0, window, cx));
                    if let Err(why) = saved {
                        view.update(cx, |view, cx| view.verify_failed(why, cx));
                    }
                },
            ),
            cx.subscribe(&view, |shell, _, _: &OpenSettings, cx| {
                shell.show(Screen::Settings, cx);
                shell.back_to_setup = true;
            }),
            cx.subscribe(&view, |shell, _, _: &SetupDone, cx| {
                let problems_remain = !shell.settings.read(cx).saved().problems().is_empty();
                shell.show(setup_exit(problems_remain), cx);
            }),
        ];
        (view, subscriptions)
    }

    /// Shows the first-run steps from the start, with the free checks run again.
    fn open_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((view, _)) = &self.first_run {
            view.update(cx, FirstRunView::restart);
        } else {
            let saved = self.settings.read(cx).saved().clone();
            self.first_run = Some(Self::make_first_run(saved, self.palette, window, cx));
        }
        self.show(Screen::FirstRun, cx);
    }

    fn settings_saved(&mut self, saved: &Settings, cx: &mut Context<Self>) {
        self.session
            .update(cx, |view, cx| view.set_settings(saved.clone(), cx));
        if let Some((view, _)) = &self.first_run {
            view.update(cx, |view, cx| view.set_settings(saved.clone(), cx));
        }
        if self.back_to_setup {
            self.show(Screen::FirstRun, cx);
        }
    }

    fn apply_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pref = self.settings.read(cx).theme();
        let dark = theme_is_dark(pref, window.appearance());
        let palette = palette_for(dark);
        self.palette = palette;
        sync_theme(palette, dark, cx);
        self.session
            .update(cx, |view, cx| view.set_palette(palette, cx));
        self.settings
            .update(cx, |view, cx| view.set_palette(palette, cx));
        if let Some((view, _)) = &self.first_run {
            view.update(cx, |view, cx| view.set_palette(palette, cx));
        }
        window.refresh();
    }

    /// Any move clears the way back to setup; opening Settings from a step sets it after.
    fn show(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        self.back_to_setup = false;
        cx.notify();
    }

    fn new_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session
            .update(cx, |view, cx| view.new_session(window, cx));
        self.show(Screen::Session, cx);
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let content = div().flex().flex_1().min_w_0();
        let content = match (self.screen, &self.first_run) {
            (Screen::FirstRun, Some((view, _))) => content.child(view.clone()),
            (Screen::Settings, _) => content.child(self.settings.clone()),
            // Setup is only shown once its view exists.
            (Screen::Session | Screen::FirstRun, _) => content.child(self.session.clone()),
        };
        div()
            .track_focus(&self.focus)
            .on_action(cx.listener(|shell, _: &NewSession, window, cx| {
                // The button is disabled for the same reason, so the key says nothing either.
                if shell.session.read(cx).can_start_new() {
                    shell.new_session(window, cx);
                }
            }))
            .on_action(cx.listener(|shell, _: &ShowSettings, _, cx| {
                shell.show(Screen::Settings, cx);
            }))
            .on_action(cx.listener(|_, _: &ToggleSidebar, _, cx| {
                Shell::toggle_sidebar(cx);
            }))
            .on_action(cx.listener(|shell, _: &ToggleInspector, _, cx| {
                // Only the session screen has an inspector to open.
                if shell.screen == Screen::Session {
                    shell.session.update(cx, SessionView::toggle_inspector);
                }
            }))
            .flex()
            .size_full()
            .bg(rgb(p.bg))
            .text_color(rgb(p.text))
            .child(self.sidebar(cx))
            .child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPEARANCES: [WindowAppearance; 4] = [
        WindowAppearance::Dark,
        WindowAppearance::VibrantDark,
        WindowAppearance::Light,
        WindowAppearance::VibrantLight,
    ];

    #[test]
    fn both_dark_appearances_pick_the_dark_palette() {
        assert!(is_dark(WindowAppearance::Dark));
        assert!(is_dark(WindowAppearance::VibrantDark));
        assert!(!is_dark(WindowAppearance::Light));
        assert!(!is_dark(WindowAppearance::VibrantLight));
        assert_eq!(palette_for(true), DARK);
        assert_eq!(palette_for(false), LIGHT);
    }

    #[test]
    fn the_window_opens_on_setup_only_while_setup_is_missing() {
        assert_eq!(first_screen(false, false), Screen::Session);
        assert_eq!(first_screen(true, false), Screen::FirstRun);
        // A file that could not be read is fixed in Settings before anything else.
        assert_eq!(first_screen(true, true), Screen::Settings);
        assert_eq!(first_screen(false, true), Screen::Settings);
    }

    #[test]
    fn leaving_setup_with_fields_missing_opens_settings() {
        assert_eq!(setup_exit(true), Screen::Settings);
        assert_eq!(setup_exit(false), Screen::Session);
    }

    #[test]
    fn a_picked_theme_ignores_the_system_setting() {
        for appearance in APPEARANCES {
            assert!(!theme_is_dark(ThemePref::Light, appearance));
            assert!(theme_is_dark(ThemePref::Dark, appearance));
            assert_eq!(
                theme_is_dark(ThemePref::System, appearance),
                is_dark(appearance)
            );
        }
    }
}
