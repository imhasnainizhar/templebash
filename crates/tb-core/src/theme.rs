//! Themes and cursor styles.

use serde::{Deserialize, Serialize};

use crate::change::ColorSlot;
use crate::color::{ColorRole, Rgb};
use crate::id::{ArtId, TemplateId, ThemeId};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorShape {
    #[default]
    Block,
    Bar,
    Underline,
    Slanted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorStyle {
    pub shape: CursorShape,
    pub blink: bool,
    /// Moves smoothly between cells.
    pub glide: bool,
    /// Leaves a short trail when it moves.
    pub trail: bool,
}

impl Default for CursorStyle {
    fn default() -> Self {
        Self {
            shape: CursorShape::Block,
            blink: true,
            glide: true,
            trail: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeColors {
    pub background: Rgb,
    pub surface: Rgb,
    pub surface_high: Rgb,
    pub text: Rgb,
    pub dim: Rgb,
    /// Borders.
    pub faint: Rgb,
    pub accent: Rgb,
    /// Text on an accent background.
    pub accent_text: Rgb,
    pub cursor: Rgb,
    pub selection: Rgb,
    /// The accent used in the Settings window, which is dark in every theme.
    pub settings_accent: Rgb,
    /// Black, red, green, yellow, blue, magenta, cyan, white, then the bright ones.
    pub ansi: [Rgb; 16],
}

impl ThemeColors {
    pub fn role(&self, role: ColorRole) -> Rgb {
        match role {
            ColorRole::Text => self.text,
            ColorRole::Dim => self.dim,
            ColorRole::Faint => self.faint,
            ColorRole::Accent => self.accent,
            ColorRole::Red => self.ansi[1],
            ColorRole::Green => self.ansi[2],
            ColorRole::Yellow => self.ansi[3],
            ColorRole::Blue => self.ansi[4],
            ColorRole::Magenta => self.ansi[5],
            ColorRole::Cyan => self.ansi[6],
        }
    }
}

/// Text below this contrast ratio is hard to read (BH-set-06, NF-start-12).
pub const MIN_TEXT_CONTRAST: f64 = 4.5;

/// What a colour is read against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Backdrop {
    Background,
    /// [`ThemeColors::surface`].
    Panel,
    Selection,
}

/// One colour pair that is hard to read. The user may keep it; show a warning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LowContrast {
    pub slot: ColorSlot,
    pub backdrop: Backdrop,
    pub ratio: f64,
}

impl ThemeColors {
    /// The pairs under [`MIN_TEXT_CONTRAST`]: text, dim, accent and the coloured
    /// ANSI entries. ANSI black and white are left out, as in the preview.
    pub fn low_contrast(&self) -> Vec<LowContrast> {
        use Backdrop::{Background, Panel, Selection};
        let mut pairs = vec![
            (ColorSlot::Text, self.text, Background),
            (ColorSlot::Dim, self.dim, Background),
            (ColorSlot::Dim, self.dim, Panel),
            (ColorSlot::Accent, self.accent, Background),
            (ColorSlot::Text, self.text, Selection),
        ];
        for i in (1..=6u8).chain(9..=14) {
            pairs.push((ColorSlot::Ansi(i), self.ansi[usize::from(i)], Background));
        }
        pairs
            .into_iter()
            .filter_map(|(slot, color, backdrop)| {
                let under = match backdrop {
                    Background => self.background,
                    Panel => self.surface,
                    Selection => self.selection,
                };
                let ratio = color.contrast_ratio(under);
                (ratio < MIN_TEXT_CONTRAST).then_some(LowContrast {
                    slot,
                    backdrop,
                    ratio,
                })
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub id: ThemeId,
    pub name: String,
    pub description: String,
    pub colors: ThemeColors,
    pub template: TemplateId,
    pub art: ArtId,
    pub cursor: CursorStyle,
}
