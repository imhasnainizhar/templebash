//! Text art: the format of `docs/design-system/art`.

use serde::{Deserialize, Serialize};

use crate::id::ArtId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtTheme {
    Daylight,
    Midnight,
    Organic,
    Mars,
    Forest,
    /// Works in any theme.
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtSize {
    Small,
    Large,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Technique {
    AsciiShading,
    Braille,
    BlockShading,
    LineDrawing,
}

/// The background a piece was tuned for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtBackground {
    Dark,
    Light,
    Any,
}

/// One piece. `lines` and `roles` each hold `rows` strings of `columns` characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextArt {
    pub id: ArtId,
    pub name: String,
    pub theme: ArtTheme,
    pub size: ArtSize,
    pub technique: Technique,
    pub techniques: Vec<Technique>,
    pub bg: ArtBackground,
    pub columns: u16,
    pub rows: u16,
    /// A smaller piece for when this one does not fit.
    pub fallback: Option<ArtId>,
    pub note: String,
    pub lines: Vec<String>,
    /// One role code per cell, see [`crate::color::ColorRole::from_art_code`].
    pub roles: Vec<String>,
}
