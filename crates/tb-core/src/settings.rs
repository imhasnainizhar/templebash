//! Everything the user can change. `tb-store` loads, saves and changes it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::action::{Shortcut, default_shortcuts};
use crate::art::TextArt;
use crate::builtin;
use crate::color::ColorRole;
use crate::geom::CELL_ADVANCE;
use crate::id::{TemplateId, ThemeId};
use crate::layout;
use crate::template::{Arrangement, LineStyle, PerSize, SizeClass, Template};
use crate::theme::{CursorStyle, Theme};

/// Goes up when something in the file changes its meaning or shape, or gains a field that older
/// versions must not drop. A new list entry, enum value or field of the settings structs needs no
/// new number: an older version skips it and writes it back (`tb-store`; fields only after 1.0.0).
/// A new field inside a theme, template, piece or shortcut is still dropped.
pub const SETTINGS_VERSION: u32 = 1;
pub const MIN_FONT_SIZE: u16 = 11;
pub const MAX_FONT_SIZE: u16 = 22;
pub const MIN_CURSOR_SPEED: f32 = 0.5;
pub const MAX_CURSOR_SPEED: f32 = 2.0;
/// Pixels.
pub const MAX_BLUR: u8 = 30;
/// Times the normal speed of the wheel and the touchpad.
pub const MIN_SCROLL_SPEED: f32 = 0.25;
pub const MAX_SCROLL_SPEED: f32 = 4.0;
/// Columns of the narrowest text box on the start screen.
pub const MIN_NARROWEST_BOX: u16 = 12;
pub const MAX_NARROWEST_BOX: u16 = 60;
pub const DEFAULT_NARROWEST_BOX: u16 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CursorSettings {
    pub style: CursorStyle,
    /// Animation speed, [`MIN_CURSOR_SPEED`] to [`MAX_CURSOR_SPEED`].
    pub speed: f32,
    /// No animation when the system asks for reduced motion.
    pub respect_reduced_motion: bool,
    pub effect: CursorEffect,
}

impl Default for CursorSettings {
    fn default() -> Self {
        Self {
            style: CursorStyle::default(),
            speed: 1.0,
            respect_reduced_motion: true,
            effect: CursorEffect::default(),
        }
    }
}

/// What the cursor leaves behind when it moves. Any but `None` replaces glide and trail (BH-term-18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CursorEffect {
    None,
    #[default]
    Sweep,
    Fire,
    Ice,
    Forest,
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

/// How the list of what can come next is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListStyle {
    /// A box at the cursor.
    Popover,
    /// A table over the full width, directly below the line.
    Strip,
    Off,
}

impl Default for PerSize<ListStyle> {
    fn default() -> Self {
        Self {
            wide: ListStyle::Popover,
            medium: ListStyle::Popover,
            small: ListStyle::Strip,
        }
    }
}

/// What is offered while a command is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suggestions {
    /// The rest of the command, in gray after the cursor.
    pub ghost: bool,
    pub list: PerSize<ListStyle>,
}

impl Default for Suggestions {
    fn default() -> Self {
        Self {
            ghost: true,
            list: PerSize::default(),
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
    /// Art that can move does, unless the system asks for less motion.
    pub start_motion: bool,
    pub window: WindowSettings,
    pub panes: PaneStyle,
    pub shell: ShellChoice,
    pub suggestions: Suggestions,
    /// Clearing the screen leaves the start screen and clears what is below it.
    pub clear_keeps_start_screen: bool,
    /// A banner that the shell's own files print before the first prompt is taken off the screen.
    pub hide_startup_output: bool,
    /// How fast the wheel and the touchpad scroll, [`MIN_SCROLL_SPEED`] to [`MAX_SCROLL_SPEED`];
    /// 1 is three lines for a notch of a wheel and the system's distance for a touchpad.
    pub scroll_speed: f32,
    /// A text box of the start screen that would get fewer columns moves to a new row,
    /// [`MIN_NARROWEST_BOX`] to [`MAX_NARROWEST_BOX`].
    pub narrowest_box: u16,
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
            start_motion: true,
            window: WindowSettings::default(),
            panes: PaneStyle::default(),
            shell: ShellChoice::Default,
            suggestions: Suggestions::default(),
            clear_keeps_start_screen: true,
            hide_startup_output: true,
            scroll_speed: 1.0,
            narrowest_box: DEFAULT_NARROWEST_BOX,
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

    /// [`layout::settled`] with the font, the narrowest box and the pictures that these settings
    /// draw with.
    pub fn settled(&self, template: &Template, size: SizeClass) -> Arrangement {
        let theme = self.find_theme(&self.theme);
        let theme = theme.unwrap_or_else(|| builtin::default_theme());
        let cell = f32::from(self.font_size) * CELL_ADVANCE;
        let narrowest = self.narrowest_box;
        layout::settled_at(template, size, narrowest, cell, &theme.art, &self.own_art)
    }
}
