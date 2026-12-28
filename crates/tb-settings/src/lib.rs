//! The Settings window and the right-click menu, drawn with egui.

// Stubs: the slice that implements this crate removes this line.
#![allow(unused_variables)]

pub mod context_menu;

use tb_core::action::Action;
use tb_core::change::Change;
use tb_core::id::ThemeId;
use tb_core::settings::Settings;

pub use egui;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Layout,
    Templates,
    TextArt,
    Themes,
    Cursor,
    Window,
    Shortcuts,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct History {
    pub can_undo: bool,
    pub can_redo: bool,
}

/// What Settings wants done. It changes nothing itself.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Apply(Change),
    Undo,
    Redo,
    /// Ask for a theme file.
    ImportTheme,
    /// Ask where to save the theme.
    ExportTheme(ThemeId),
    /// Ask for an image to turn into text art.
    ImportImage,
}

/// The Settings window. Owns which section is open and unfinished input.
#[derive(Debug, Default)]
pub struct SettingsUi {
    _private: (),
}

impl SettingsUi {
    pub fn open(&mut self, section: Section) {
        todo!()
    }

    pub fn close(&mut self) {
        todo!()
    }

    pub fn is_open(&self) -> bool {
        todo!()
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        settings: &Settings,
        history: History,
    ) -> Vec<Request> {
        todo!()
    }
}

/// The right-click menu (BH-term-11).
#[derive(Debug, Default)]
pub struct ContextMenu {
    _private: (),
}

impl ContextMenu {
    pub fn open_at(&mut self, at: egui::Pos2, has_selection: bool) {
        todo!()
    }

    pub fn close(&mut self) {
        todo!()
    }

    pub fn is_open(&self) -> bool {
        todo!()
    }

    /// The chosen action, once. The menu then closes.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        todo!()
    }
}
