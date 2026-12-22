//! The species panel of `pulsar.plant_species` (`.agents/CLADE_PLAN.md`, section 6.2): the presets of
//! `plant_species_gen`, their main parameters as reflected properties, a picture of the plant they give and a
//! button that saves it in the project: a plant source (`.plantsrc`), where the Clade cook picks it up, and beside it
//! a `.mesh` of the whole plant, which is what is placed in a level.
//!
//! The picture is taken with the Clade cook's CPU rasteriser (`helio_clade_build::raster`), the one behind the
//! Clade editor's whole-tree pictures. The Clade editor's own live viewport is not reachable from here (it is
//! private to `clade_editor` and draws a stored plant that has a `.mesh` beside it, as a saved one does), so a saved
//! plant is opened there with "Open in Clade editor".
//!
//! This crate registers nothing: the plugin's root registers [`open`], [`is_open`] and [`init`] as an editor tool.
//! Every generation, picture and write is an editor task.

rust_i18n::i18n!("locales", fallback = "en");

mod components;
mod handlers;
pub mod utils;

use gpui::{
    AnyWindowHandle, App, AppContext as _, Bounds, Global, Window, WindowBounds, WindowDecorations,
    WindowKind, WindowOptions, point, px, size,
};
use rust_i18n::t;

pub use components::SpeciesPanel;

gpui::actions!(
    plant_species,
    [
        /// Generate a Clade plant from a species preset
        GeneratePlantSpecies
    ]
);

/// The tool's button and menu entry.
pub fn tool_label() -> String {
    t!("PlantSpecies.Tool").to_string()
}

/// The panel's window, while it is open.
#[derive(Clone, Copy)]
struct PanelWindow(AnyWindowHandle);

impl Global for PanelWindow {}

/// Opens (or raises) the panel from the editor's window `window`.
pub fn open(window: &mut Window, cx: &mut App) {
    open_from(Some(window.window_handle()), cx);
}

pub fn is_open(cx: &App) -> bool {
    cx.try_global::<PanelWindow>()
        .is_some_and(|w| cx.windows().contains(&w.0))
}

/// Once, when the editor starts: the command.
pub fn init(cx: &mut App) {
    cx.on_action(|_: &GeneratePlantSpecies, cx| {
        let from = cx.active_window();
        // The window that sent the command is still being updated.
        cx.defer(move |cx| open_from(from, cx));
    });
}

/// `main` is the editor's window: a saved plant is opened there.
fn open_from(main: Option<AnyWindowHandle>, cx: &mut App) {
    if let Some(PanelWindow(open)) = cx.try_global::<PanelWindow>().copied()
        && open
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(120.0), px(100.0)),
            size: size(px(1100.0), px(760.0)),
        })),
        titlebar: Some(ui::TitleBar::title_bar_options()),
        kind: WindowKind::Normal,
        is_resizable: true,
        window_decorations: Some(WindowDecorations::Client),
        window_min_size: Some(size(px(820.0), px(520.0))),
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        let panel = cx.new(|cx| SpeciesPanel::new(main, window, cx));
        cx.new(|cx| ui::Root::new(panel.into(), window, cx))
    });
    match opened {
        Ok(handle) => cx.set_global(PanelWindow(handle.into())),
        Err(error) => tracing::error!("plant species: the window did not open: {error}"),
    }
}
