//! What the panel does: choosing, generating, saving, opening. Generating, drawing and writing are editor tasks.

use std::any::Any;
use std::path::PathBuf;
use std::sync::Arc;

use editor_task_queue::{TaskDescription, TaskDuration};
use gpui::*;
use helio_clade_format::source::PlantSource;
use plant_species_gen::{Metrics, PRESETS, Species, preset};
use plugin_editor_api::OpenAsset;
use pulsar_reflection::EngineClass as _;
use rust_i18n::t;
use ui_common::in_task::InTask as _;

use crate::components::{SpeciesPanel, species_label};
use crate::utils::materials;
use crate::utils::mesh::MAX_MESH_TRIANGLES;
use crate::utils::params::SpeciesParams;
use crate::utils::preview;
use crate::utils::save::{self, PathProblem, Saved};

const TASKS: &str = "plant_species";
/// The variant seeds a preset has, by the letter shown.
pub const VARIANTS: [&str; 3] = ["A", "B", "C"];

/// Everything a generated plant depends on.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub species: usize,
    pub variant: usize,
    pub params: SpeciesParams,
}

impl Key {
    fn species(&self) -> (Species, u64) {
        let species = PRESETS[self.species]();
        let seed = preset(species.name).map_or(0, |p| p.seeds[self.variant]);
        (self.params.applied(&species), seed)
    }
}

pub struct Generated {
    pub key: Key,
    pub source: PlantSource,
    pub metrics: Metrics,
}

impl Generated {
    fn new(key: Key) -> Self {
        let (species, seed) = key.species();
        let source = plant_species_gen::generate(&species, seed);
        let metrics = plant_species_gen::measure(&source);
        Self {
            key,
            source,
            metrics,
        }
    }
}

/// What the picture on screen is of.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub key: Key,
    pub side: u32,
}

/// The line under the save button.
pub enum Status {
    Saved(PathBuf),
    /// A file is there: saving again replaces it.
    Exists(PathBuf),
    Failed(SharedString),
}

pub fn key(panel: &SpeciesPanel) -> Key {
    Key {
        species: panel.species,
        variant: panel.variant,
        params: panel.params.clone(),
    }
}

/// Generates and draws what the panel now asks for, unless it is on screen or a task is at work: that task asks
/// again when it ends, so only the newest choice is ever waiting.
pub fn refresh(panel: &mut SpeciesPanel, cx: &mut Context<SpeciesPanel>) {
    let request = Request {
        key: key(panel),
        side: panel.side,
    };
    if panel.working.is_some() || panel.shown.as_ref() == Some(&request) {
        cx.notify();
        return;
    }
    let reuse = panel.generated.clone().filter(|g| g.key == request.key);
    let species = species_label(PRESETS[request.key.species]().name);
    let wanted = request.clone();
    panel.working = Some(cx.try_in_task(
        TaskDescription::new(
            t!("PlantSpecies.Task.Generate", species = species).to_string(),
            TASKS,
            TaskDuration::Short,
        ),
        move |ctx| {
            let generated = reuse.unwrap_or_else(|| {
                ctx.set_phase("Growing the plant");
                Arc::new(Generated::new(wanted.key.clone()))
            });
            ctx.set_phase("Drawing the plant");
            let still = preview::still(&generated.source, wanted.side);
            (generated, still)
        },
        move |panel, result, cx| {
            panel.working = None;
            let Ok((generated, still)) = result else {
                // Not tried again until the choice changes.
                panel.shown = Some(request);
                refresh(panel, cx);
                return cx.notify();
            };
            panel.generated = Some(generated);
            // The UI uploads the bytes as they are, red first.
            let image = still
                .and_then(|s| image::RgbaImage::from_raw(s.width, s.height, s.rgba))
                .map(|pixels| Arc::new(RenderImage::new([image::Frame::new(pixels)])));
            if let Some(old) = std::mem::replace(&mut panel.picture, image) {
                cx.drop_image(old, None);
            }
            panel.shown = Some(request);
            refresh(panel, cx);
        },
    ));
    cx.notify();
}

pub fn choose_species(
    panel: &mut SpeciesPanel,
    species: usize,
    window: &mut Window,
    cx: &mut Context<SpeciesPanel>,
) {
    if panel.species == species {
        return;
    }
    panel.species = species;
    reset(panel, cx);
    propose_name(panel, window, cx);
}

pub fn choose_variant(
    panel: &mut SpeciesPanel,
    variant: usize,
    window: &mut Window,
    cx: &mut Context<SpeciesPanel>,
) {
    panel.variant = variant;
    panel.status = None;
    propose_name(panel, window, cx);
    refresh(panel, cx);
}

pub fn turn(panel: &mut SpeciesPanel, eighths: u32, cx: &mut Context<SpeciesPanel>) {
    panel.side = (panel.side + eighths) % preview::SIDES;
    refresh(panel, cx);
}

/// The species' own parameters.
pub fn reset(panel: &mut SpeciesPanel, cx: &mut Context<SpeciesPanel>) {
    panel.params = SpeciesParams::of(&PRESETS[panel.species]());
    panel.status = None;
    refresh(panel, cx);
}

/// A property editor wrote a value.
pub fn set_param(
    panel: &mut SpeciesPanel,
    name: &str,
    value: Box<dyn Any + Send>,
    cx: &mut Context<SpeciesPanel>,
) {
    let Some(property) = panel
        .params
        .get_properties()
        .into_iter()
        .find(|p| p.name == name)
    else {
        return;
    };
    let before = panel.params.clone();
    (property.setter)(&mut panel.params, value);
    if panel.params != before {
        panel.status = None;
        refresh(panel, cx);
    }
}

/// `<species>_<variant>`, until the user types a name of their own.
pub fn propose_name(panel: &mut SpeciesPanel, window: &mut Window, cx: &mut Context<SpeciesPanel>) {
    if panel.named {
        return;
    }
    let name = format!(
        "{}_{}",
        PRESETS[panel.species]().name,
        VARIANTS[panel.variant]
    );
    panel
        .name
        .update(cx, |input, cx| input.set_value_silent(name, window, cx));
}

/// Writes the plant the parameters now give. A file already there is replaced only when the button said so.
pub fn save(panel: &mut SpeciesPanel, cx: &mut Context<SpeciesPanel>) {
    if panel.saving.is_some() {
        return;
    }
    let Some(project) = engine_state::get_project_path().map(PathBuf::from) else {
        panel.status = Some(Status::Failed(
            t!("PlantSpecies.Save.NoProject").to_string().into(),
        ));
        cx.notify();
        return;
    };
    let folder = panel.folder.read(cx).text().to_string();
    let name = panel.name.read(cx).text().to_string();
    let path = match save::plant_path(&project, &folder, &name) {
        Ok(path) => path,
        Err(problem) => {
            let why = match problem {
                PathProblem::Name => t!("PlantSpecies.Save.BadName"),
                PathProblem::Folder => t!("PlantSpecies.Save.BadFolder"),
            };
            panel.status = Some(Status::Failed(why.to_string().into()));
            cx.notify();
            return;
        }
    };
    let replace = matches!(&panel.status, Some(Status::Exists(at)) if *at == path);
    let wanted = key(panel);
    let (species, seed) = wanted.species();
    let reuse = panel.generated.clone().filter(|g| g.key == wanted);
    panel.status = None;
    panel.saving = Some(cx.in_task(
        TaskDescription::new(
            t!("PlantSpecies.Task.Save", name = name.trim()).to_string(),
            TASKS,
            TaskDuration::Long,
        ),
        move |ctx| {
            let generated = reuse.unwrap_or_else(|| {
                ctx.set_phase("Growing the plant");
                Arc::new(Generated::new(wanted))
            });
            ctx.set_phase("Writing the plant source and its mesh");
            save::write(&generated.source, &path, replace)
                .and_then(|saved| {
                    if let Saved::Written(path) = &saved {
                        save::write_layer(path, species.twig_px)?;
                        ctx.set_phase("Making the leaf and bark textures");
                        let textures = plant_species_gen::generate_textures(&species, seed);
                        materials::write_textures(&textures, path)?;
                        materials::assign(
                            &generated.source,
                            &project,
                            path,
                            &save::mesh_path(path),
                            species.leaf_transmission,
                        )?;
                    }
                    Ok(saved)
                })
                .inspect_err(|why| tracing::error!("plant species: {}: {why}", path.display()))
        },
        |panel, saved, cx| {
            panel.saving = None;
            panel.status = Some(match saved {
                Ok(Saved::Written(path)) => {
                    panel.saved = Some(path.clone());
                    Status::Saved(path)
                }
                Ok(Saved::Exists(path)) => Status::Exists(path),
                Ok(Saved::TooLarge(triangles)) => Status::Failed(
                    t!(
                        "PlantSpecies.Save.TooLarge",
                        value = format!("{:.1}", triangles as f64 / 1e6),
                        limit = MAX_MESH_TRIANGLES / 1_000_000
                    )
                    .to_string()
                    .into(),
                ),
                Err(why) => {
                    Status::Failed(t!("PlantSpecies.Save.Failed", why = why).to_string().into())
                }
            });
            cx.notify();
        },
    ));
    cx.notify();
}

/// Opens the last saved plant in its editor, in the editor's window.
pub fn open_saved(panel: &mut SpeciesPanel, cx: &mut Context<SpeciesPanel>) {
    let (Some(path), Some(main)) = (panel.saved.clone(), panel.main) else {
        return;
    };
    let opened = main.update(cx, |_, window, cx| {
        window.activate_window();
        window.dispatch_action(Box::new(OpenAsset { path }), cx);
    });
    if let Err(error) = opened {
        tracing::warn!("plant species: the editor window is gone: {error}");
    }
}
