//! The composer as the board draws it: a raised card inside a surface, with the field, the
//! suggestions and a bar of controls, and a tray under it that names the place and the keys.
//!
//! What the composer takes depends on where the session stands. [`shape`] reads that once into
//! a placeholder and a [`Takes`], and every piece below follows from those two, so the app and
//! the gallery draw the same five board states from the same rules.

use ch_core::SessionState;
use ch_ui::cell_row;
use ch_ui::{Palette, tokens};
use gpui_kit::base::Button;
// The `Action` derive behind `actions!` names its paths through `gpui`.
use gpui_kit::gpui;
use gpui_kit::{
    AnyElement, BoxShadow, Div, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    div, point, px, rgb,
};

use crate::assets::{Icon, icon};
use crate::cells::cells;
use crate::parts::kbd;
use crate::session_view::is_working;
use crate::settings::ApprovalMode;
use crate::view_model::cap_hint;
use crate::widgets::{Tone, drop_shadows, hsla, menu_button, on_ground, sized_icon_button, tip};

/// The field's least height and its inset inside the card.
const FIELD_MIN: f32 = 44.0;
const FIELD_PAD_X: f32 = 4.0;
/// The card's gap between its parts, and its padding: top, sides, bottom.
const CARD_GAP: f32 = 8.0;
const CARD_PAD_TOP: f32 = 12.0;
const CARD_PAD_X: f32 = 10.0;
const CARD_PAD_BOTTOM: f32 = 8.0;
/// Between the controls on the bar, and between suggestions.
const BAR_GAP: f32 = 2.0;
const SUGGESTION_GAP: f32 = 6.0;
/// The tray's side padding, the gap between its groups, and inside one key group.
const TRAY_PAD_X: f32 = 12.0;
const TRAY_GAP: f32 = 12.0;
const KEY_GROUP_GAP: f32 = 5.0;
const TRAY_ICON: f32 = 14.0;

// Esc stops a run, as the tray says while one goes. The field hands Esc on once it has nothing
// of its own to dismiss.
gpui::actions!(composer, [StopRun]);

/// Prompts a new session offers before anything is typed. They name no file, so they fit any
/// repository.
pub const SUGGESTIONS: [&str; 3] = [
    "Explain how this repository is laid out",
    "Explain what the last commit changed",
    "Find a function without tests and add one",
];

/// What the composer takes right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// A prompt: Enter sends it.
    Prompt,
    /// Nothing new while the agent works: the action button is Stop and Esc stops the run.
    Stop,
    /// A prompt later: the field stays typeable, sending waits.
    Waits,
    /// Nothing: the session is over.
    Nothing,
}

impl Takes {
    #[must_use]
    pub fn esc_stops(self) -> bool {
        self == Takes::Stop
    }

    /// Whether the field and the mode can be used at all.
    #[must_use]
    pub fn usable(self) -> bool {
        self != Takes::Nothing
    }

    /// The model cannot change under a run.
    #[must_use]
    pub fn model_enabled(self) -> bool {
        self.usable() && self != Takes::Stop
    }

    #[must_use]
    pub fn can_send(self, draft: &str) -> bool {
        self == Takes::Prompt && !draft.trim().is_empty()
    }
}

/// The placeholder and what the composer takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    pub placeholder: SharedString,
    pub takes: Takes,
}

fn shaped(takes: Takes, placeholder: impl Into<SharedString>) -> Shape {
    Shape {
        placeholder: placeholder.into(),
        takes,
    }
}

/// What holds a live session's prompts back, most pressing first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Closed,
    Restoring,
    Saving,
    /// At the cost cap, in cents.
    Cap(u32),
    Free,
}

/// The most pressing hold.
#[must_use]
pub fn hold(closed: bool, restoring: bool, saving: bool, cap: Option<u32>) -> Hold {
    match (closed, restoring, saving, cap) {
        (true, ..) => Hold::Closed,
        (false, true, ..) => Hold::Restoring,
        (false, false, true, _) => Hold::Saving,
        (false, false, false, Some(cents)) => Hold::Cap(cents),
        (false, false, false, None) => Hold::Free,
    }
}

/// A live session as the composer reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Live {
    pub hold: Hold,
    pub state: SessionState,
    pub can_prompt: bool,
    pub stopping: bool,
}

/// Where the session stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// No session yet; `ready` once Settings has what a launch needs.
    New {
        ready: bool,
    },
    Launching,
    Resuming,
    Live(Live),
}

/// The placeholder while the composer takes a prompt.
pub const DESCRIBE: &str = "Describe the task";

/// The placeholder and what the composer takes for `status`.
#[must_use]
pub fn shape(status: Status) -> Shape {
    match status {
        Status::New { ready: true } => shaped(Takes::Prompt, DESCRIBE),
        Status::New { ready: false } => shaped(Takes::Waits, "Finish Settings to start a session"),
        Status::Launching => shaped(Takes::Waits, "Starting the session"),
        Status::Resuming => shaped(Takes::Waits, "Resuming the session"),
        Status::Live(live) => live_shape(live),
    }
}

fn live_shape(live: Live) -> Shape {
    let working = is_working(live.state);
    match live.hold {
        Hold::Closed => {
            return shaped(
                Takes::Nothing,
                "The runner disconnected. Start a new session to keep going",
            );
        }
        Hold::Restoring => {
            return shaped(
                Takes::Waits,
                "Restoring a checkpoint. Send a prompt once it is done",
            );
        }
        Hold::Saving => return shaped(Takes::Waits, "Saving a checkpoint of the last run"),
        Hold::Cap(_) | Hold::Free => {}
    }
    if live.state == SessionState::Landed {
        return shaped(
            Takes::Nothing,
            "This session has landed. Start a new one to continue",
        );
    }
    if let Hold::Cap(cents) = live.hold {
        return shaped(Takes::Waits, cap_hint(cents));
    }
    if working && live.stopping {
        return shaped(Takes::Waits, "Stopping the agent");
    }
    if live.state == SessionState::NeedsYou {
        return shaped(Takes::Stop, "Answer the request above");
    }
    if working {
        return shaped(
            Takes::Stop,
            "The agent is working. Stop it to send something new",
        );
    }
    if live.can_prompt {
        return shaped(Takes::Prompt, DESCRIBE);
    }
    shaped(Takes::Waits, "The agent cannot take a prompt right now")
}

/// What the tray's right side says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Keys {
    /// Enter sends; Shift Enter starts a new line.
    Send,
    /// Esc stops the run.
    Stop,
    /// Why a typed prompt cannot go yet.
    Says(SharedString),
    Quiet,
}

#[must_use]
pub fn keys(shape: &Shape, has_draft: bool) -> Keys {
    match shape.takes {
        Takes::Prompt => Keys::Send,
        Takes::Stop => Keys::Stop,
        Takes::Waits | Takes::Nothing if has_draft => Keys::Says(shape.placeholder.clone()),
        Takes::Waits | Takes::Nothing => Keys::Quiet,
    }
}

/// How the outer frame shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Rest,
    /// The field has focus: a stronger border and a deeper shadow, no ring.
    Focused,
    /// The session is over.
    Dimmed,
}

#[must_use]
pub fn look(takes: Takes, focused: bool) -> Look {
    match (takes.usable(), focused) {
        (false, _) => Look::Dimmed,
        (true, true) => Look::Focused,
        (true, false) => Look::Rest,
    }
}

/// The mode button's cells, words and tooltip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeWords {
    pub lit: u8,
    pub label: &'static str,
    pub tip: &'static str,
}

#[must_use]
pub fn mode_words(mode: ApprovalMode) -> ModeWords {
    match mode {
        ApprovalMode::Write => ModeWords {
            lit: 1,
            label: "Ask before edits",
            tip: "Reads run; edits and commands wait for your answer. Applies to new sessions; \
                  change it in Settings",
        },
        ApprovalMode::AlwaysAsk => ModeWords {
            lit: 0,
            label: "Ask before every tool",
            tip: "Every tool call waits for your answer. Applies to new sessions; change it in \
                  Settings",
        },
    }
}

/// `repo · branch`, leaving out a part that is missing or empty.
#[must_use]
pub fn place_words(repo: Option<&str>, branch: Option<&str>) -> Option<String> {
    let parts: Vec<&str> = [repo, branch]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The pieces the frame lays out. The app and the gallery fill them differently.
pub struct Slots {
    pub field: AnyElement,
    pub attachments: Option<AnyElement>,
    pub suggestions: Option<AnyElement>,
    pub attach: Option<AnyElement>,
    pub mode: AnyElement,
    pub model: AnyElement,
    pub action: AnyElement,
    pub tray: AnyElement,
}

/// The two-layer composer: the surface frame, the raised card, then the tray.
pub fn composer(p: Palette, shown: Look, slots: Slots) -> Div {
    let (border, shadow) = match shown {
        Look::Focused => (p.border_focus, &p.shadow_focus),
        Look::Rest | Look::Dimmed => (p.border_strong, &p.shadow),
    };
    let prose = tokens::text::PROSE;
    let hairline = BoxShadow {
        color: hsla(p.border_strong),
        offset: point(px(0.0), px(1.0)),
        blur_radius: px(0.0),
        spread_radius: px(0.0),
        inset: false,
    };
    let field = div()
        .min_h(px(FIELD_MIN))
        .px(px(FIELD_PAD_X))
        .text_size(px(prose.size))
        .line_height(px(prose.line))
        .text_color(rgb(p.text))
        .child(slots.field);
    let bar = div()
        .flex()
        .items_center()
        .gap(px(BAR_GAP))
        .children(slots.attach)
        .child(slots.mode)
        .child(div().flex_1())
        .child(slots.model)
        .child(slots.action);
    let card = div()
        .flex()
        .flex_col()
        .gap(px(CARD_GAP))
        .pt(px(CARD_PAD_TOP))
        .px(px(CARD_PAD_X))
        .pb(px(CARD_PAD_BOTTOM))
        .rounded(px(tokens::radius::CARD - 1.0))
        .bg(rgb(card_ground(p)))
        .shadow(vec![hairline])
        .children(slots.attachments)
        .child(field)
        .children(slots.suggestions)
        .child(bar);
    let frame = div()
        .flex()
        .flex_col()
        .rounded(px(tokens::radius::CARD))
        .border_1()
        .border_color(rgb(border))
        .bg(rgb(p.surface))
        .shadow(drop_shadows(shadow))
        .overflow_hidden()
        .child(card)
        .child(slots.tray);
    match shown {
        Look::Dimmed => frame.opacity(tokens::disabled::COMPOSER_OPACITY),
        Look::Rest | Look::Focused => frame,
    }
}

fn key_group(p: Palette, caps: &[&'static str], words: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(KEY_GROUP_GAP))
        .children(caps.iter().map(|&cap| kbd(p, cap)))
        .child(words)
}

/// The tray under the card: where the session works, and what the keys do.
pub fn tray(p: Palette, place: Option<&str>, shown: &Keys) -> Div {
    let meta = tokens::text::META;
    let at = div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(tokens::space::ICON_GAP))
        .children(place.map(|place| {
            div()
                .flex()
                .min_w_0()
                .items_center()
                .gap(px(tokens::space::ICON_GAP))
                .child(icon(Icon::GitBranch, px(TRAY_ICON), p.text_faint))
                .child(div().min_w_0().truncate().child(place.to_owned()))
        }));
    let right = match shown {
        Keys::Send => div()
            .flex()
            .gap(px(TRAY_GAP))
            .child(key_group(p, &["Enter"], "sends"))
            .child(key_group(p, &["Shift", "Enter"], "new line")),
        Keys::Stop => div().flex().child(key_group(p, &["Esc"], "stops the run")),
        Keys::Says(words) => div().min_w_0().truncate().child(words.clone()),
        Keys::Quiet => div(),
    };
    div()
        .flex()
        .items_center()
        .h(px(tokens::height::COMPOSER_TRAY))
        .px(px(TRAY_PAD_X))
        .gap(px(TRAY_GAP))
        .text_size(px(meta.size))
        .line_height(px(meta.line))
        .text_color(rgb(p.text_faint))
        .child(at)
        .child(right)
}

/// The card's fill. Every control on the card leaves its focus ring's gap in it, since the ring
/// paints that gap rather than letting the card show through.
const fn card_ground(p: Palette) -> u32 {
    p.elevated
}

/// Suggested prompts in a wrapping row, each with its focus ring's gap in the card's fill.
pub fn suggestions(p: Palette, chips: impl IntoIterator<Item = Button>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(px(SUGGESTION_GAP))
        .px(px(FIELD_PAD_X))
        .children(
            chips
                .into_iter()
                .map(|chip| on_ground(chip, p, card_ground(p))),
        )
}

/// The approval mode for new sessions: its cells, its words and a chevron.
pub fn mode_button(p: Palette, mode: ApprovalMode, enabled: bool) -> Button {
    let words = mode_words(mode);
    let lead = cells("mode-cells", &p, &cell_row::mode(words.lit), false);
    on_ground(
        menu_button(p, "composer-mode", Some(lead), words.label, enabled)
            .tooltip(tip(p, words.tip)),
        p,
        card_ground(p),
    )
}

/// The model new sessions start with.
pub fn model_button(p: Palette, model: &str, enabled: bool) -> Button {
    let label = if model.is_empty() {
        "Default model".to_owned()
    } else {
        model.to_owned()
    };
    on_ground(
        menu_button(p, "composer-model", None, label.clone(), enabled)
            .accessibility_label(format!("Model: {label}"))
            .tooltip(tip(p, "Change the provider and model in Settings")),
        p,
        card_ground(p),
    )
}

pub fn send_button(p: Palette, enabled: bool) -> Button {
    on_ground(
        sized_icon_button(
            p,
            "composer-send",
            Icon::ArrowUp,
            "Send",
            Tone::Primary,
            tokens::button::MEDIUM,
            enabled,
        ),
        p,
        card_ground(p),
    )
}

pub fn stop_button(p: Palette) -> Button {
    on_ground(
        sized_icon_button(
            p,
            "composer-stop",
            Icon::Stop,
            "Stop the agent",
            Tone::Primary,
            tokens::button::MEDIUM,
            true,
        ),
        p,
        card_ground(p),
    )
}

/// Attaching waits for the core, so only the gallery draws it.
pub fn attach_button(p: Palette) -> Button {
    on_ground(
        sized_icon_button(
            p,
            "composer-attach",
            Icon::Plus,
            "Attach a file",
            Tone::Ghost,
            tokens::button::SMALL,
            true,
        ),
        p,
        card_ground(p),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(state: SessionState) -> Live {
        Live {
            hold: Hold::Free,
            state,
            can_prompt: true,
            stopping: false,
        }
    }

    fn live_status(state: SessionState) -> Status {
        Status::Live(live(state))
    }

    #[test]
    fn a_closed_runner_outranks_every_state() {
        for state in [
            SessionState::Running,
            SessionState::NeedsYou,
            SessionState::Landed,
        ] {
            let status = Status::Live(Live {
                hold: hold(true, true, true, Some(500)),
                ..live(state)
            });
            let shown = shape(status);
            assert_eq!(shown.takes, Takes::Nothing, "{state:?}");
            assert!(
                shown.placeholder.contains("runner disconnected"),
                "{state:?}"
            );
        }
    }

    #[test]
    fn a_restore_or_a_save_says_why_prompts_wait() {
        let restoring = shape(Status::Live(Live {
            hold: hold(false, true, true, None),
            ..live(SessionState::Running)
        }));
        assert_eq!(restoring.takes, Takes::Waits);
        assert!(restoring.placeholder.contains("Restoring a checkpoint"));
        let saving = shape(Status::Live(Live {
            hold: hold(false, false, true, Some(500)),
            ..live(SessionState::Running)
        }));
        assert!(saving.placeholder.contains("Saving a checkpoint"));
    }

    #[test]
    fn the_hint_names_the_next_step() {
        let running = shape(live_status(SessionState::Running));
        assert_eq!(running.takes, Takes::Stop);
        assert!(running.placeholder.contains("working"));
        let asked = shape(live_status(SessionState::NeedsYou));
        assert_eq!(asked.takes, Takes::Stop);
        assert!(asked.placeholder.contains("request above"));
        let landed = shape(live_status(SessionState::Landed));
        assert_eq!(landed.takes, Takes::Nothing);
        assert!(landed.placeholder.contains("landed"));
    }

    #[test]
    fn the_cap_hint_lasts_until_something_more_pressing_shows() {
        let capped = |state| {
            shape(Status::Live(Live {
                hold: hold(false, false, false, Some(500)),
                ..live(state)
            }))
        };
        let idle = capped(SessionState::Idle);
        assert_eq!(idle.takes, Takes::Waits);
        assert!(idle.placeholder.contains("$5.00 cost cap"));
        assert!(idle.placeholder.contains("raise or clear it in Settings"));
        assert!(
            capped(SessionState::Landed).placeholder.contains("landed"),
            "landing outranks the cap"
        );
    }

    #[test]
    fn a_new_session_takes_a_prompt_once_settings_are_ready() {
        assert_eq!(shape(Status::New { ready: true }).takes, Takes::Prompt);
        assert_eq!(shape(Status::New { ready: false }).takes, Takes::Waits);
        assert_eq!(shape(Status::Launching).takes, Takes::Waits);
        assert_eq!(shape(Status::Resuming).takes, Takes::Waits);
    }

    #[test]
    fn sending_needs_a_prompt_state_and_words() {
        assert!(Takes::Prompt.can_send("fix it"));
        assert!(!Takes::Prompt.can_send("  \n"));
        assert!(!Takes::Waits.can_send("fix it"));
        assert!(!Takes::Stop.can_send("fix it"));
        assert!(Takes::Stop.esc_stops());
        assert!(!Takes::Prompt.esc_stops());
        assert!(!Takes::Stop.model_enabled());
        assert!(Takes::Waits.model_enabled());
        assert!(!Takes::Nothing.usable());
    }

    #[test]
    fn the_tray_names_the_keys_or_says_why_a_draft_waits() {
        let ready = shape(Status::New { ready: true });
        assert_eq!(keys(&ready, false), Keys::Send);
        let running = shape(live_status(SessionState::Running));
        assert_eq!(keys(&running, true), Keys::Stop);
        let waiting = shape(Status::Launching);
        assert_eq!(keys(&waiting, false), Keys::Quiet);
        assert_eq!(
            keys(&waiting, true),
            Keys::Says(waiting.placeholder.clone())
        );
    }

    #[test]
    fn only_an_ended_session_dims_and_focus_shows_otherwise() {
        assert_eq!(look(Takes::Nothing, true), Look::Dimmed);
        assert_eq!(look(Takes::Prompt, true), Look::Focused);
        assert_eq!(look(Takes::Waits, false), Look::Rest);
    }

    #[test]
    fn the_mode_lights_one_cell_when_reads_run_freely() {
        assert_eq!(mode_words(ApprovalMode::Write).lit, 1);
        assert_eq!(mode_words(ApprovalMode::Write).label, "Ask before edits");
        assert_eq!(mode_words(ApprovalMode::AlwaysAsk).lit, 0);
    }

    #[test]
    fn the_place_skips_missing_parts() {
        assert_eq!(
            place_words(Some("c-harness"), Some("fix/restore-order")).as_deref(),
            Some("c-harness · fix/restore-order")
        );
        assert_eq!(
            place_words(Some("c-harness"), None).as_deref(),
            Some("c-harness")
        );
        assert_eq!(place_words(Some(""), Some("")), None);
    }

    #[test]
    fn no_placeholder_ends_with_a_period() {
        let statuses = [
            Status::New { ready: true },
            Status::New { ready: false },
            Status::Launching,
            Status::Resuming,
            live_status(SessionState::Running),
            live_status(SessionState::NeedsYou),
            live_status(SessionState::Landed),
            Status::Live(Live {
                can_prompt: false,
                ..live(SessionState::Idle)
            }),
            Status::Live(Live {
                hold: hold(false, false, false, Some(500)),
                ..live(SessionState::Idle)
            }),
            Status::Live(Live {
                stopping: true,
                ..live(SessionState::Running)
            }),
        ];
        for status in statuses {
            let shown = shape(status);
            assert!(!shown.placeholder.ends_with('.'), "{status:?}");
        }
    }

    #[test]
    fn the_card_is_its_own_ground_in_the_dark_theme() {
        // A control left on the window's ground would open its focus ring's gap in the wrong
        // colour: in the dark theme the card is lighter than the window behind it.
        assert_ne!(card_ground(ch_ui::DARK), ch_ui::DARK.bg);
        for p in [ch_ui::LIGHT, ch_ui::DARK] {
            assert_eq!(card_ground(p), p.elevated);
        }
    }
}
