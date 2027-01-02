//! A saved plant's textures and materials: the generated maps as PNG files in `<name>_textures/` beside the
//! plant, and the materials made from them on the mesh's empty slots.
//!
//! The materials are made by whatever import companion the materials plugin registers ([`COMPANION`]), from the
//! same neutral description an imported model has, so this plugin knows nothing of material graphs. Without
//! that plugin the textures are written and the mesh keeps its plain colours.
//!
//! The files are the user's, rewritten under the same names on every save: ten maps of at most
//! `plant_species_gen::textures::MAX_TEXTURE_PX` a side. A material that exists is kept as it is (it may have
//! been edited), and so is a material already assigned to a slot.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use engine_fs::virtual_fs;
use helio_clade_format::source::{MaterialRole, PlantSource};
use meshes_component::mesh_cache;
use plant_species_gen::{PlantTextures, Texture};
use plugin_editor_api::{SourceFactors, SourceImage, SourceImageRole, SourceSurface};

/// The import companion that makes materials from a surface's images.
const COMPANION: &str = "pulsar.shader.material_from_images";

/// The folder of a plant's textures.
pub fn textures_folder(plant: &Path) -> PathBuf {
    let stem = plant.file_stem().unwrap_or_default().to_string_lossy();
    plant.with_file_name(format!("{stem}_textures"))
}

fn png(texture: &Texture) -> Result<Vec<u8>, String> {
    let image = image::RgbaImage::from_raw(texture.width, texture.height, texture.rgba.clone())
        .ok_or("a texture of the wrong size")?;
    let mut bytes = Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(bytes.into_inner())
}

/// Writes every map into [`textures_folder`].
pub fn write_textures(textures: &PlantTextures, plant: &Path) -> Result<(), String> {
    let folder = textures_folder(plant);
    virtual_fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    for (name, texture) in textures.files() {
        virtual_fs::write_file_atomically(&folder.join(name), &png(texture)?)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// What the mesh's slots look like to a material maker: the bark and the leaves with their maps (a flower has
/// none). The maps hold the colour, so the factors are white.
///
/// The underside's maps are written but not named here: a material has one set for both sides.
pub fn surfaces(source: &PlantSource, plant: &Path, leaf_transmission: f32) -> Vec<SourceSurface> {
    let folder = textures_folder(plant);
    source
        .materials
        .iter()
        .enumerate()
        .filter_map(|(slot, material)| {
            let prefix = match material.role {
                MaterialRole::Solid => "bark",
                // The leaves are the source's first foliage material; what follows is flowers.
                MaterialRole::Foliage if slot == 1 => "leaf_front",
                MaterialRole::Foliage => return None,
            };
            let image = |role, map: &str| {
                SourceImage::new(role, folder.join(format!("{prefix}_{map}.png")))
            };
            Some(SourceSurface {
                slot: slot as u32,
                name: material.name.clone(),
                images: vec![
                    image(SourceImageRole::BaseColor, "albedo"),
                    image(SourceImageRole::Normal, "normal"),
                    image(SourceImageRole::Roughness, "roughness"),
                ],
                factors: Some(SourceFactors {
                    double_sided: material.two_sided,
                    transmission: if material.two_sided {
                        leaf_transmission
                    } else {
                        0.0
                    },
                    ..SourceFactors::default()
                }),
                double_sided: false,
                vertex_colors: false,
            })
        })
        .collect()
}

/// Makes the materials of the plant saved at `plant` (its mesh at `mesh`) and puts them on the slots that have
/// none.
pub fn assign(
    source: &PlantSource,
    project: &Path,
    plant: &Path,
    mesh: &Path,
    leaf_transmission: f32,
) -> Result<(), String> {
    let surfaces = surfaces(source, plant, leaf_transmission);
    let mut missing = Vec::new();
    let (_, assignments) = asset_import::companion::run_companions(
        &[COMPANION.to_string()],
        project,
        plant,
        mesh,
        &surfaces,
        &mut missing,
    );
    for what in missing {
        tracing::warn!("plant species: a material was not made: {what}");
    }
    if assignments.is_empty() {
        return Ok(());
    }
    let bytes = virtual_fs::read_file(mesh).map_err(|e| e.to_string())?;
    let asset = mesh_cache::decode_asset(&bytes)
        .ok_or("the saved mesh does not read back")?
        .0;
    let mut materials: Vec<String> = asset
        .material_slots
        .iter()
        .map(|slot| slot.material_asset.clone())
        .collect();
    for (slot, path) in assignments {
        if let Some(assigned) = materials.get_mut(slot as usize)
            && assigned.is_empty()
        {
            *assigned = path;
        }
    }
    mesh_cache::set_default_materials(mesh, &materials)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_are_written_beside_the_plant_and_the_surfaces_name_them() {
        let project = tempfile::tempdir().unwrap();
        let plant = project.path().join("heather_A.plantsrc");
        let mut species = plant_species_gen::species::heather();
        species.leaf_area_index *= 0.2;
        species.texture.bark_px = 64;
        let source = plant_species_gen::generate(&species, 1);
        let textures = plant_species_gen::generate_textures(&species, 1);
        write_textures(&textures, &plant).unwrap();

        let folder = project.path().join("heather_A_textures");
        for (name, texture) in textures.files() {
            let read = image::load_from_memory(&virtual_fs::read_file(&folder.join(name)).unwrap())
                .unwrap();
            assert_eq!(read.into_rgba8().into_raw(), texture.rgba, "{name}");
        }
        let surfaces = surfaces(&source, &plant, species.leaf_transmission);
        assert_eq!(surfaces.iter().map(|s| s.slot).collect::<Vec<_>>(), [0, 1]);
        for surface in &surfaces {
            assert!(
                surface
                    .images
                    .iter()
                    .all(|i| virtual_fs::exists(&i.path).unwrap()),
                "{}",
                surface.name
            );
        }
    }
}
