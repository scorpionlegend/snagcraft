//! Native macOS menu bar, built with `muda`, used instead of the in-app menus.

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MacAction {
    Open,
    Save,
    SaveAs,
    Print,
    ClosePage,
    Undo,
    Redo,
    Copy,
    Paste,
    DeleteSelected,
    ZoomIn,
    ZoomOut,
    Zoom100,
    Fit,
    Capture,
    About,
    Settings,
    ThemeDark,
    ThemeLight,
    ThemeSystem,
}

pub struct MacMenu {
    _menu: Menu,
}

fn item(id: &str, text: &str, accel: Option<Accelerator>) -> MenuItem {
    MenuItem::with_id(id, text, true, accel)
}

fn cmd(key: Code) -> Option<Accelerator> {
    Some(Accelerator::new(Modifiers::META, key))
}

fn cmd_shift(key: Code) -> Option<Accelerator> {
    Some(Accelerator::new(Modifiers::META | Modifiers::SHIFT, key))
}

/// Build the menu bar and install it on the macOS application.
pub fn install() -> MacMenu {
    let menu = Menu::new();

    // On macOS the first submenu becomes the application menu.
    let app_menu = Submenu::new("SnagCraft", true);
    let _ = app_menu.append(&item("about", "About SnagCraft", None));
    let _ = app_menu.append(&item("settings", "Settings…", cmd(Code::Comma)));
    let _ = app_menu.append(&PredefinedMenuItem::separator());
    let _ = app_menu.append(&PredefinedMenuItem::quit(Some("Quit SnagCraft")));

    let file = Submenu::new("File", true);
    let _ = file.append(&item("open", "Open…", cmd(Code::KeyO)));
    let _ = file.append(&item("save", "Save", cmd(Code::KeyS)));
    let _ = file.append(&item("save_as", "Save As…", None));
    let _ = file.append(&item("print", "Print…", cmd(Code::KeyP)));
    let _ = file.append(&PredefinedMenuItem::separator());
    let _ = file.append(&item("close_page", "Close Page", cmd(Code::KeyW)));

    let edit = Submenu::new("Edit", true);
    let _ = edit.append(&item("undo", "Undo", None));
    let _ = edit.append(&item("redo", "Redo", None));
    let _ = edit.append(&PredefinedMenuItem::separator());
    let _ = edit.append(&item("copy", "Copy Image", None));
    let _ = edit.append(&item("paste", "Paste Image", None));
    let _ = edit.append(&item("delete", "Delete Selected", None));

    let view = Submenu::new("View", true);
    let _ = view.append(&item("zoom_in", "Zoom In", cmd(Code::Equal)));
    let _ = view.append(&item("zoom_out", "Zoom Out", cmd(Code::Minus)));
    let _ = view.append(&item("zoom_100", "Actual Size", cmd(Code::Digit1)));
    let _ = view.append(&item("fit", "Fit to Window", cmd(Code::Digit0)));
    let _ = view.append(&PredefinedMenuItem::separator());
    let _ = view.append(&item("theme_dark", "Dark Mode", None));
    let _ = view.append(&item("theme_light", "Light Mode", None));
    let _ = view.append(&item("theme_system", "Follow System Appearance", None));

    let capture = Submenu::new("Capture", true);
    let _ = capture.append(&item(
        "capture",
        "Capture Region…",
        cmd_shift(Code::KeyC),
    ));

    let help = Submenu::new("Help", true);
    let _ = help.append(&item("help_about", "About SnagCraft", None));

    let _ = menu.append(&app_menu);
    let _ = menu.append(&file);
    let _ = menu.append(&edit);
    let _ = menu.append(&view);
    let _ = menu.append(&capture);
    let _ = menu.append(&help);

    #[cfg(target_os = "macos")]
    menu.init_for_nsapp();

    MacMenu { _menu: menu }
}

impl MacMenu {
    /// Next menu action the user picked, if any.
    pub fn poll(&self) -> Option<MacAction> {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if let Some(action) = action_for(&event.id().0) {
                return Some(action);
            }
        }
        None
    }
}

fn action_for(id: &str) -> Option<MacAction> {
    Some(match id {
        "open" => MacAction::Open,
        "save" => MacAction::Save,
        "save_as" => MacAction::SaveAs,
        "print" => MacAction::Print,
        "close_page" => MacAction::ClosePage,
        "undo" => MacAction::Undo,
        "redo" => MacAction::Redo,
        "copy" => MacAction::Copy,
        "paste" => MacAction::Paste,
        "delete" => MacAction::DeleteSelected,
        "zoom_in" => MacAction::ZoomIn,
        "zoom_out" => MacAction::ZoomOut,
        "zoom_100" => MacAction::Zoom100,
        "fit" => MacAction::Fit,
        "capture" => MacAction::Capture,
        "about" | "help_about" => MacAction::About,
        "settings" => MacAction::Settings,
        "theme_dark" => MacAction::ThemeDark,
        "theme_light" => MacAction::ThemeLight,
        "theme_system" => MacAction::ThemeSystem,
        _ => return None,
    })
}
