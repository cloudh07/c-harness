//! The keyboard shortcuts, bound for the OS the app runs on.
//!
//! `secondary` is the command key on macOS and control elsewhere, as the hints print it. Only a
//! parser that is told the OS can read it: `KeyBinding::new` parses without one and panics on
//! `secondary`, which stopped the app before its first window. So each shortcut is loaded
//! against the host OS instead.

use std::rc::Rc;

use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate};

use crate::composer_card::StopRun;
use crate::session_view;
use crate::{NewSession, ShowSettings, ToggleInspector, ToggleSidebar};

/// One shortcut: its keys, the action it sends, and the key context it is limited to, if any.
type Shortcut = (&'static str, Box<dyn Action>, Option<&'static str>);

fn shortcuts() -> [Shortcut; 5] {
    [
        ("secondary-n", Box::new(NewSession), None),
        ("secondary-,", Box::new(ShowSettings), None),
        ("secondary-b", Box::new(ToggleSidebar), None),
        ("secondary-i", Box::new(ToggleInspector), None),
        ("escape", Box::new(StopRun), Some(session_view::KEY_CONTEXT)),
    ]
}

/// Binds every shortcut that loads. One that does not is reported and left out: a missing
/// shortcut is no reason for the app not to open.
pub(crate) fn bind(cx: &mut App) {
    let bindings: Vec<KeyBinding> = shortcuts()
        .into_iter()
        .filter_map(
            |(keys, action, context)| match load(keys, action, context, cx) {
                Ok(binding) => Some(binding),
                Err(err) => {
                    eprintln!("c-harness: could not bind {keys}: {err:#}");
                    None
                }
            },
        )
        .collect();
    cx.bind_keys(bindings);
}

fn load(
    keys: &str,
    action: Box<dyn Action>,
    context: Option<&str>,
    cx: &App,
) -> gpui_kit::Result<KeyBinding> {
    let context = context
        .map(KeyBindingContextPredicate::parse)
        .transpose()?
        .map(Rc::new);
    Ok(KeyBinding::load(keys, action, context, false, None, cx)?)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Keystroke, OperatingSystem};

    use super::*;

    const DESKTOPS: [OperatingSystem; 3] = [
        OperatingSystem::Mac,
        OperatingSystem::Windows,
        OperatingSystem::Linux,
    ];

    #[test]
    fn every_shortcut_reads_on_each_desktop_os() {
        for os in DESKTOPS {
            for (keys, _, context) in shortcuts() {
                if let Err(err) = Keystroke::parse_with_os(keys, os) {
                    panic!("{keys} does not read on {os:?}: {err}");
                }
                if let Some(context) = context {
                    assert!(
                        KeyBindingContextPredicate::parse(context).is_ok(),
                        "the context {context} does not read"
                    );
                }
            }
        }
    }

    #[test]
    fn secondary_is_command_on_macos_and_control_elsewhere() {
        let mac = Keystroke::parse_with_os("secondary-,", OperatingSystem::Mac).unwrap();
        assert!(mac.modifiers.platform && !mac.modifiers.control);
        assert_eq!(mac.key, ",");
        for os in [OperatingSystem::Windows, OperatingSystem::Linux] {
            let other = Keystroke::parse_with_os("secondary-,", os).unwrap();
            assert!(
                other.modifiers.control && !other.modifiers.platform,
                "{os:?}"
            );
        }
    }

    #[test]
    fn the_parser_behind_key_binding_new_refuses_secondary() {
        // Why the shortcuts are loaded against the OS: this is what `KeyBinding::new` unwraps.
        assert!(Keystroke::parse("secondary-n").is_err());
        assert!(Keystroke::parse("escape").is_ok());
    }
}
