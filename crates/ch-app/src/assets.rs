//! Every SVG the window draws: the board's icons, Lucide icons, provider logos and the brand
//! mark. They are compiled into the binary, so nothing is read from disk at run time.
//!
//! `svg()` paints a file as a mask in the element's text color, so each file is one color and
//! the brand mark is drawn as stacked lanes.

use std::borrow::Cow;

use ch_ui::{Palette, Status, ToolGroup};
use gpui_kit::{AssetSource, Pixels, Result, SharedString, Styled, Svg, rgb, svg};

macro_rules! files {
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_bytes!(concat!("../assets/", $path)) as &[u8])),*]
    };
}

macro_rules! icons {
    (
        board { $($board:ident => $board_file:literal),* $(,)? }
        lucide { $($lucide:ident => $lucide_file:literal),* $(,)? }
    ) => {
        /// An icon. Where the design board draws a concept the icon is the board's drawing, from
        /// `assets/icons/board`; the rest are Lucide icons, and `assets/icons/LICENSE` carries
        /// Lucide's ISC license.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon {
            $($board,)*
            $($lucide),*
        }

        impl Icon {
            /// The board's own icons, in the order the board lists them.
            pub const BOARD: &[Icon] = &[$(Icon::$board),*];

            pub const fn path(self) -> &'static str {
                match self {
                    $(Icon::$board => concat!("icons/board/", $board_file, ".svg"),)*
                    $(Icon::$lucide => concat!("icons/", $lucide_file, ".svg")),*
                }
            }
        }

        const ICON_FILES: &[(&str, &[u8])] = &[
            $((
                concat!("icons/board/", $board_file, ".svg"),
                include_bytes!(concat!("../assets/icons/board/", $board_file, ".svg")) as &[u8],
            ),)*
            $((
                concat!("icons/", $lucide_file, ".svg"),
                include_bytes!(concat!("../assets/icons/", $lucide_file, ".svg")) as &[u8],
            )),*
        ];
    };
}

icons! {
    board {
        Check => "check",
        X => "x",
        ChevronRight => "chev",
        ChevronDown => "down",
        Plus => "plus",
        Terminal => "term",
        Edit => "edit",
        Settings => "gear",
        PanelLeft => "side",
        Stop => "stop",
        ArrowUp => "up",
        Copy => "copy",
        Undo => "undo",
        Info => "info",
        Warning => "warn",
        GitBranch => "branch",
    }
    lucide {
        Bot => "bot",
        CircleAlert => "circle-alert",
        CircleCheck => "circle-check",
        CircleDashed => "circle-dashed",
        CircleDollarSign => "circle-dollar-sign",
        CircleDot => "circle-dot",
        CircleX => "circle-x",
        Download => "download",
        ExternalLink => "external-link",
        Eye => "eye",
        FileDiff => "file-diff",
        FolderGit => "folder-git-2",
        Gauge => "gauge",
        GitCommit => "git-commit-horizontal",
        GitPullRequest => "git-pull-request",
        Globe => "globe",
        ListChecks => "list-checks",
        LoaderCircle => "loader-circle",
        Monitor => "monitor",
        Moon => "moon",
        PanelRight => "panel-right",
        Plug => "plug",
        ShieldAlert => "shield-alert",
        ShieldCheck => "shield-check",
        Sparkles => "sparkles",
        Sun => "sun",
    }
}

/// Logos for the providers omp knows a key variable for. `assets/providers/LICENSE` says where
/// they come from and whose trademarks they are.
const PROVIDERS: &[(&str, &str)] = &[
    ("anthropic", "providers/anthropic.svg"),
    ("cerebras", "providers/cerebras.svg"),
    ("google", "providers/google.svg"),
    ("groq", "providers/groq.svg"),
    ("mistral", "providers/mistral.svg"),
    ("openai", "providers/openai.svg"),
    ("openrouter", "providers/openrouter.svg"),
    ("xai", "providers/xai.svg"),
    ("zai", "providers/zai.svg"),
];

const OTHER_FILES: &[(&str, &[u8])] = files![
    "providers/anthropic.svg",
    "providers/cerebras.svg",
    "providers/google.svg",
    "providers/groq.svg",
    "providers/mistral.svg",
    "providers/openai.svg",
    "providers/openrouter.svg",
    "providers/xai.svg",
    "providers/zai.svg",
    "brand/outer.svg",
    "brand/middle.svg",
    "brand/inner.svg",
    "brand/core.svg",
    "brand/compact-outer.svg",
    "brand/compact-inner.svg",
    "brand/compact-core.svg",
    "brand/small-outer.svg",
    "brand/small-middle.svg",
    "brand/small-inner.svg",
    "brand/small-core.svg",
];

/// The app's asset source, registered once at startup.
pub struct Assets;

impl Assets {
    fn files() -> impl Iterator<Item = &'static (&'static str, &'static [u8])> {
        ICON_FILES.iter().chain(OTHER_FILES)
    }
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::files()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Self::files()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

/// An icon in `color`, sized to `size`.
pub fn icon(icon: Icon, size: Pixels, color: u32) -> Svg {
    svg()
        .path(icon.path())
        .flex_none()
        .size(size)
        .text_color(rgb(color))
}

/// A provider's logo in `color`, or `None` for a provider without one.
pub fn provider_logo(provider: &str, size: Pixels, color: u32) -> Option<Svg> {
    let provider = provider.trim().to_ascii_lowercase();
    PROVIDERS
        .iter()
        .find(|(id, _)| *id == provider)
        .map(|(_, path)| {
            svg()
                .path(*path)
                .flex_none()
                .size(size)
                .text_color(rgb(color))
        })
}

pub const fn status_icon(status: Status) -> Icon {
    match status {
        Status::NeedsYou => Icon::CircleAlert,
        Status::Running => Icon::LoaderCircle,
        Status::Review => Icon::CircleDot,
        Status::Done => Icon::CircleCheck,
        Status::Error => Icon::CircleX,
        Status::Idle => Icon::CircleDashed,
        Status::NearCap => Icon::Gauge,
    }
}

pub const fn tool_icon(group: ToolGroup) -> Icon {
    match group {
        ToolGroup::Read => Icon::Eye,
        ToolGroup::Edit => Icon::Edit,
        ToolGroup::Shell => Icon::Terminal,
        ToolGroup::Web => Icon::Globe,
        ToolGroup::Mcp => Icon::Plug,
        ToolGroup::Agent => Icon::Bot,
        ToolGroup::Other => Icon::Sparkles,
    }
}

/// A status icon in that status's color for the current theme.
pub fn status_glyph(p: Palette, status: Status, size: Pixels) -> Svg {
    icon(status_icon(status), size, p.status(status))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loads(path: &str) -> bool {
        Assets
            .load(path)
            .ok()
            .flatten()
            .is_some_and(|bytes| bytes.starts_with(b"<svg"))
    }

    #[test]
    fn every_status_and_tool_icon_is_embedded() {
        for status in Status::ALL {
            let path = status_icon(status).path();
            assert!(loads(path), "{status:?}: {path}");
        }
        for group in ToolGroup::ALL {
            let path = tool_icon(group).path();
            assert!(loads(path), "{group:?}: {path}");
        }
    }

    #[test]
    fn every_known_provider_has_a_logo() {
        for (provider, path) in PROVIDERS {
            assert!(loads(path), "{provider}: {path}");
            assert!(
                crate::settings::key_env_for(provider).is_some(),
                "{provider}"
            );
        }
        assert!(provider_logo(" OpenAI ", gpui_kit::px(16.0), 0).is_some());
        assert!(provider_logo("someone-new", gpui_kit::px(16.0), 0).is_none());
    }

    #[test]
    fn unknown_paths_load_nothing() {
        assert!(!loads("icons/not-an-icon.svg"));
        assert!(!loads("../Cargo.toml"));
    }

    #[test]
    fn every_svg_is_one_mask_color() {
        for (path, bytes) in Assets::files() {
            let text = std::str::from_utf8(bytes).unwrap_or_default();
            assert!(
                text.contains("currentColor"),
                "{path} should paint in currentColor"
            );
            assert!(!text.contains('#'), "{path} hard-codes a color");
        }
    }

    #[test]
    fn the_boards_sixteen_icons_are_drawn_on_its_grid() {
        assert_eq!(Icon::BOARD.len(), 16);
        for &board in Icon::BOARD {
            let path = board.path();
            assert!(path.starts_with("icons/board/"), "{board:?}: {path}");
            let bytes = Assets.load(path).ok().flatten().unwrap_or_default();
            let text = std::str::from_utf8(&bytes).unwrap_or_default();
            assert!(text.contains(r#"viewBox="0 0 16 16""#), "{path}");
            assert!(text.contains(r#"stroke-width="1.5""#), "{path}");
        }
    }

    #[test]
    fn the_board_draws_the_controls_and_the_tool_rows() {
        for drawn in [
            Icon::ArrowUp,
            Icon::ChevronDown,
            Icon::Plus,
            Icon::X,
            Icon::Info,
            Icon::Warning,
            Icon::GitBranch,
            Icon::Settings,
            Icon::Stop,
            Icon::Copy,
            tool_icon(ToolGroup::Edit),
            tool_icon(ToolGroup::Shell),
        ] {
            assert!(Icon::BOARD.contains(&drawn), "{drawn:?}");
        }
    }
}
