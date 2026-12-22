//! The panel: the species on the left, the plant's picture in the middle, its parameters and the save on the right.

use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use plant_species_gen::PRESETS;
use pulsar_reflection::EngineClass as _;
use rust_i18n::t;
use ui::button::{Button, ButtonVariants as _};
use ui::dock::{Panel, PanelEvent};
use ui::input::{InputEvent, InputState, TextInput};
use ui::spinner::Spinner;
use ui::{
    ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _, TitleBar, h_flex,
    v_flex,
};
use ui_common::{PropertyStateManager, render_property_row_runtime};

use crate::handlers::{self, Generated, Request, Status, VARIANTS};
use crate::utils::params::{self, SpeciesParams};

/// Where a saved plant goes unless the user says otherwise.
const FOLDER: &str = "vegetation";

pub struct SpeciesPanel {
    focus: FocusHandle,
    /// The editor's window.
    pub(crate) main: Option<AnyWindowHandle>,
    pub(crate) species: usize,
    pub(crate) variant: usize,
    pub(crate) side: u32,
    pub(crate) params: SpeciesParams,
    fields: PropertyStateManager,
    pub(crate) name: Entity<InputState>,
    pub(crate) folder: Entity<InputState>,
    /// The name is the user's: choosing another species leaves it.
    pub(crate) named: bool,
    pub(crate) generated: Option<Arc<Generated>>,
    pub(crate) picture: Option<Arc<RenderImage>>,
    pub(crate) shown: Option<Request>,
    pub(crate) working: Option<Task<()>>,
    pub(crate) saving: Option<Task<()>>,
    pub(crate) status: Option<Status>,
    /// The plant last saved, for "Open in Clade editor".
    pub(crate) saved: Option<std::path::PathBuf>,
    _subs: Vec<Subscription>,
}

/// A preset's name as people say it.
pub(crate) fn species_label(name: &str) -> String {
    match name {
        "picea_abies" => t!("PlantSpecies.Species.Spruce"),
        "pinus_sylvestris" => t!("PlantSpecies.Species.Pine"),
        "quercus_robur" => t!("PlantSpecies.Species.Oak"),
        "betula_pendula" => t!("PlantSpecies.Species.Birch"),
        "calluna_vulgaris" => t!("PlantSpecies.Species.Heather"),
        other => return other.to_string(),
    }
    .to_string()
}

fn param_label(name: &str) -> String {
    match name {
        "height" => t!("PlantSpecies.Param.Height"),
        "crown_radius" => t!("PlantSpecies.Param.CrownRadius"),
        "crown_base_percent" => t!("PlantSpecies.Param.CrownBase"),
        "trunk_radius_cm" => t!("PlantSpecies.Param.TrunkRadius"),
        "leaf_area_index" => t!("PlantSpecies.Param.LeafAreaIndex"),
        "leaf_texture_px" => t!("PlantSpecies.Param.LeafTexture"),
        "bark_texture_px" => t!("PlantSpecies.Param.BarkTexture"),
        "leaf_detail_percent" => t!("PlantSpecies.Param.LeafDetail"),
        "bark_detail_percent" => t!("PlantSpecies.Param.BarkDetail"),
        other => return other.to_string(),
    }
    .to_string()
}

impl SpeciesPanel {
    pub fn new(main: Option<AnyWindowHandle>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t!("PlantSpecies.Save.Name").to_string())
        });
        let folder = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t!("PlantSpecies.Save.Folder").to_string())
        });
        folder.update(cx, |input, cx| input.set_value_silent(FOLDER, window, cx));
        let subs = vec![
            cx.subscribe(&name, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.named = true;
                    this.status = None;
                    cx.notify();
                }
            }),
            cx.on_release(|this: &mut Self, cx| {
                if let Some(picture) = this.picture.take() {
                    cx.drop_image(picture, None);
                }
            }),
        ];
        let mut this = Self {
            focus: cx.focus_handle(),
            main,
            species: 0,
            variant: 0,
            side: 0,
            params: SpeciesParams::of(&PRESETS[0]()),
            fields: PropertyStateManager::new(),
            name,
            folder,
            named: false,
            generated: None,
            picture: None,
            shown: None,
            working: None,
            saving: None,
            status: None,
            saved: None,
            _subs: subs,
        };
        handlers::propose_name(&mut this, window, cx);
        handlers::refresh(&mut this, cx);
        this
    }

    fn species_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_none()
            .w(px(190.0))
            .p_2()
            .gap_1()
            .border_r_1()
            .border_color(cx.theme().border)
            .children(PRESETS.iter().enumerate().map(|(i, preset)| {
                Button::new(("plant-species", i))
                    .label(species_label(preset().name))
                    .ghost()
                    .small()
                    .w_full()
                    .selected(self.species == i)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        handlers::choose_species(this, i, window, cx)
                    }))
            }))
    }

    fn picture_column(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let well = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .relative()
            .rounded_md()
            .bg(theme.muted.opacity(0.4));
        // Painted rather than an `img`, which takes its height from its width whatever room it has.
        let well = match self.picture.clone() {
            Some(image) => well.child(
                canvas(
                    |_, _, _| (),
                    move |place, (), window, _| {
                        let place = ObjectFit::Contain.get_bounds(place, image.size(0));
                        if let Err(why) =
                            window.paint_image(place, Corners::default(), image, 0, false)
                        {
                            tracing::warn!("plant species: the picture was not drawn: {why}");
                        }
                    },
                )
                .size_full(),
            ),
            None => well,
        };
        let turn = |id: &'static str,
                    icon: IconName,
                    tooltip: String,
                    eighths: u32,
                    cx: &mut Context<Self>| {
            Button::new(id)
                .icon(icon)
                .small()
                .ghost()
                .tooltip(tooltip)
                .on_click(cx.listener(move |this, _, _, cx| handlers::turn(this, eighths, cx)))
        };
        let stats = self.generated.as_ref().map(|generated| {
            let m = &generated.metrics;
            [
                t!(
                    "PlantSpecies.Stats.Height",
                    value = format!("{:.2}", m.height)
                )
                .to_string(),
                t!(
                    "PlantSpecies.Stats.CrownRadius",
                    value = format!("{:.2}", m.crown_radius)
                )
                .to_string(),
                t!(
                    "PlantSpecies.Stats.LeafAreaIndex",
                    value = format!("{:.2}", m.leaf_area_index)
                )
                .to_string(),
                t!("PlantSpecies.Stats.Twigs", value = m.twigs).to_string(),
                t!(
                    "PlantSpecies.Stats.Triangles",
                    value = format!("{:.2}", m.drawn_triangles as f64 / 1e6)
                )
                .to_string(),
            ]
        });
        v_flex()
            .flex_1()
            .min_w_0()
            .p_2()
            .gap_2()
            .child(well)
            .child(
                h_flex()
                    .justify_center()
                    .items_center()
                    .gap_2()
                    .child(turn(
                        "plant-turn-left",
                        IconName::ArrowLeft,
                        t!("PlantSpecies.TurnLeft").to_string(),
                        crate::utils::preview::SIDES - 1,
                        cx,
                    ))
                    .child(turn(
                        "plant-turn-right",
                        IconName::ArrowRight,
                        t!("PlantSpecies.TurnRight").to_string(),
                        1,
                        cx,
                    ))
                    .when(self.working.is_some(), |row| {
                        row.child(Spinner::new()).child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(t!("PlantSpecies.Generating").to_string()),
                        )
                    }),
            )
            .children(stats.map(|lines| {
                h_flex()
                    .flex_wrap()
                    .justify_center()
                    .gap_3()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .children(lines)
            }))
    }

    fn parameters(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let preset = PRESETS[self.species]();
        let panel = cx.entity().downgrade();
        let mut rows = Vec::new();
        for property in self.params.get_properties() {
            let current = (property.getter)(&self.params);
            let (panel, name) = (panel.clone(), property.name);
            let write_back = Arc::new(
                move |value: Box<dyn std::any::Any + Send>, _: &mut Window, cx: &mut App| {
                    // Fails only once the panel is gone, with its editors.
                    _ = panel.update(cx, |this, cx| handlers::set_param(this, name, value, cx));
                },
            );
            let row = render_property_row_runtime(
                &mut self.fields,
                "plant-species",
                "species",
                "SpeciesParams",
                &param_label(name),
                name,
                property.type_info,
                current.as_ref(),
                write_back,
                window,
                cx,
            );
            let (lo, hi) = params::range(&preset, name);
            rows.push(
                v_flex().gap_0p5().child(row).child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(t!("PlantSpecies.Range", min = lo, max = hi).to_string()),
                ),
            );
        }
        rows.into_iter()
            .fold(v_flex().gap_2(), |column, row| column.child(row))
    }

    fn save_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let replace = matches!(self.status, Some(Status::Exists(_)));
        let label = if replace {
            t!("PlantSpecies.Save.Replace")
        } else {
            t!("PlantSpecies.Save.Button")
        };
        let status = self.status.as_ref().map(|status| {
            let (color, text) = match status {
                Status::Saved(path) => (
                    theme.muted_foreground,
                    t!("PlantSpecies.Save.Saved", path = path.display()).to_string(),
                ),
                Status::Exists(path) => (
                    theme.warning,
                    t!("PlantSpecies.Save.Exists", path = path.display()).to_string(),
                ),
                Status::Failed(why) => (theme.danger, why.to_string()),
            };
            div().text_xs().text_color(color).child(text)
        });
        v_flex()
            .gap_2()
            .pt_3()
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(t!("PlantSpecies.Save.Name").to_string()),
            )
            .child(TextInput::new(&self.name).small())
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(t!("PlantSpecies.Save.Folder").to_string()),
            )
            .child(TextInput::new(&self.folder).small())
            .child(
                Button::new("plant-species-save")
                    .label(label.to_string())
                    .primary()
                    .small()
                    .disabled(self.saving.is_some())
                    .on_click(cx.listener(|this, _, _, cx| handlers::save(this, cx))),
            )
            .children(status)
            .when(self.saved.is_some() && self.main.is_some(), |column| {
                column.child(
                    Button::new("plant-species-open")
                        .label(t!("PlantSpecies.OpenInCladeEditor").to_string())
                        .small()
                        .on_click(cx.listener(|this, _, _, cx| handlers::open_saved(this, cx))),
                )
            })
    }
}

impl Render for SpeciesPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parameters = self.parameters(window, cx).into_any_element();
        let theme = cx.theme().clone();
        let variants = h_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(t!("PlantSpecies.Variant").to_string()),
            )
            .children(VARIANTS.iter().enumerate().map(|(i, letter)| {
                Button::new(("plant-variant", i))
                    .label(*letter)
                    .xsmall()
                    .ghost()
                    .selected(self.variant == i)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        handlers::choose_variant(this, i, window, cx)
                    }))
            }));
        let side = v_flex()
            .id("plant-species-parameters")
            .flex_none()
            .w(px(300.0))
            .h_full()
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .border_l_1()
            .border_color(theme.border)
            .child(variants)
            .child(parameters)
            .child(
                Button::new("plant-species-reset")
                    .label(t!("PlantSpecies.Reset").to_string())
                    .small()
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| handlers::reset(this, cx))),
            )
            .child(self.save_section(cx));
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .bg(theme.background)
            .text_color(theme.foreground)
            .text_sm()
            .child(TitleBar::new().child(div().child(t!("PlantSpecies.Title").to_string())))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_stretch()
                    .child(self.species_list(cx))
                    .child(self.picture_column(cx))
                    .child(side),
            )
    }
}

impl Panel for SpeciesPanel {
    fn panel_name(&self) -> &'static str {
        "plant_species"
    }

    fn title(&self, _window: &Window, _cx: &App) -> AnyElement {
        t!("PlantSpecies.Title").to_string().into_any_element()
    }
}

impl EventEmitter<PanelEvent> for SpeciesPanel {}

impl Focusable for SpeciesPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}
