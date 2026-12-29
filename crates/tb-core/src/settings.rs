//! Everything the user can change. `tb-store` loads, saves and changes it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::action::{Shortcut, default_shortcuts};
use crate::art::TextArt;
use crate::builtin;
use crate::color::ColorRole;
use crate::id::{TemplateId, ThemeId};
use crate::template::{LineStyle, Template};
use crate::theme::{CursorStyle, Theme};

/// Goes up when something in the file changes its meaning or shape, or gains a field that older
/// versions must not drop. A new list entry or enum value needs no new number: an older version
/// skips it and writes it back (`tb-store`).
pub const SETTINGS_VERSION: u32 = 1;
pub const MIN_FONT_SIZE: u16 = 11;
pub const MAX_FONT_SIZE: u16 = 22;
pub const MIN_CURSOR_SPEED: f32 = 0.5;
pub const MAX_CURSOR_SPEED: f32 = 2.0;
/// Pixels.
pub const MAX_BLUR: u8 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CursorSettings {
    pub style: CursorStyle,
    /// Animation speed, [`MIN_CURSOR_SPEED`] to [`MAX_CURSOR_SPEED`].
    pub speed: f32,
    /// No animation when the system asks for reduced motion.
    pub respect_reduced_motion: bool,
}

impl Default for CursorSettings {
    fn default() -> Self {
        Self {
            style: CursorStyle::default(),
            speed: 1.0,
            respect_reduced_motion: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    /// Percent, 0 is opaque.
    pub transparency: u8,
    /// Pixels, up to [`MAX_BLUR`]. Only where the system can blur.
    pub blur: u8,
    /// Limits transparency so text stays readable.
    pub keep_text_readable: bool,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            transparency: 0,
            blur: 12,
            keep_text_readable: true,
        }
    }
}

/// Borders and dividers between split views.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneStyle {
    pub line: LineStyle,
    pub color: ColorRole,
}

impl Default for PaneStyle {
    fn default() -> Self {
        Self {
            line: LineStyle::Thin,
            color: ColorRole::Faint,
        }
    }
}

/// The shell a new view runs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellChoice {
    /// The user's shell on Linux, the bundled bash on Windows and macOS.
    #[default]
    Default,
    Program(PathBuf),
    /// A WSL distribution on Windows.
    Wsl(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub theme: ThemeId,
    pub template: TemplateId,
    pub font_size: u16,
    pub cursor: CursorSettings,
    pub start_screen: bool,
    pub window: WindowSettings,
    pub panes: PaneStyle,
    pub shell: ShellChoice,
    pub shortcuts: Vec<Shortcut>,
    pub setup_done: bool,
    /// The user's own themes. Built-ins are never stored.
    pub own_themes: Vec<Theme>,
    pub own_templates: Vec<Template>,
    /// Art the user made from their own images.
    pub own_art: Vec<TextArt>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            theme: ThemeId::new(builtin::DEFAULT_THEME),
            template: TemplateId::new(builtin::DEFAULT_TEMPLATE),
            font_size: 14,
            cursor: CursorSettings::default(),
            start_screen: true,
            window: WindowSettings::default(),
            panes: PaneStyle::default(),
            shell: ShellChoice::Default,
            shortcuts: default_shortcuts(),
            setup_done: false,
            own_themes: Vec::new(),
            own_templates: Vec::new(),
            own_art: Vec::new(),
        }
    }
}

impl Settings {
    /// Looks in the built-in themes first, then in the user's.
    pub fn find_theme(&self, id: &ThemeId) -> Option<&Theme> {
        builtin::themes()
            .iter()
            .chain(&self.own_themes)
            .find(|t| &t.id == id)
    }

    /// Looks in the built-in templates first, then in the user's.
    pub fn find_template(&self, id: &TemplateId) -> Option<&Template> {
        builtin::templates()
            .iter()
            .chain(&self.own_templates)
            .find(|t| &t.id == id)
    }
}
