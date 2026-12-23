//! Saving a generated plant in the project, through `engine_fs`: its plant source (`<name>.plantsrc`) and beside
//! it the mesh that is placed in a level (`<name>.mesh`, written by the meshes' own asset write).
//!
//! Both are assets the user asks for, one pair a save, under the same names every time, so saving again replaces
//! them and placed plants take the new geometry (their materials and asset settings are carried over). Their
//! sizes are bounded: the source by the format (`helio_clade_format::source::MAX_SOURCE_BYTES`, which encoding
//! refuses to pass), the mesh by [`MAX_MESH_TRIANGLES`](super::mesh::MAX_MESH_TRIANGLES).

use std::path::{Path, PathBuf};

use engine_fs::virtual_fs;
use helio_clade_build::layer::{self, Layer, Overrides};
use helio_clade_format::source::{EXTENSION, PlantSource};
use meshes_component::mesh_cache;

use super::mesh::{self, MeshProblem};

/// The mesh's extension.
const MESH_EXTENSION: &str = "mesh";

/// Why a folder or a name cannot be a plant's place in the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathProblem {
    Name,
    Folder,
}

fn plain(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && !part
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
}

/// `<project>/<folder>/<name>.plantsrc`; `folder` is relative to the project (empty: its root).
pub fn plant_path(project: &Path, folder: &str, name: &str) -> Result<PathBuf, PathProblem> {
    let name = name.trim();
    if !plain(name) {
        return Err(PathProblem::Name);
    }
    let mut path = project.to_path_buf();
    let folder = folder.trim().trim_end_matches(['/', '\\']);
    if !folder.is_empty() {
        for part in folder.split(['/', '\\']) {
            if !plain(part) {
                return Err(PathProblem::Folder);
            }
            path.push(part);
        }
    }
    path.push(format!("{name}.{EXTENSION}"));
    Ok(path)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    /// The source's path; the mesh is beside it.
    Written(PathBuf),
    /// A source or mesh of this name is there and was not to be replaced.
    Exists(PathBuf),
    /// The plant's mesh would have this many triangles, over the limit. Nothing was written.
    TooLarge(u64),
}

/// The mesh a plant source at `path` is saved with.
pub fn mesh_path(path: &Path) -> PathBuf {
    path.with_extension(MESH_EXTENSION)
}

/// Writes `source` to `path` and its mesh beside it. Nothing is written when either is refused.
pub fn write(source: &PlantSource, path: &Path, replace: bool) -> Result<Saved, String> {
    let beside = mesh_path(path);
    if !replace
        && (virtual_fs::exists(path).map_err(|e| e.to_string())?
            || virtual_fs::exists(&beside).map_err(|e| e.to_string())?)
    {
        return Ok(Saved::Exists(path.to_path_buf()));
    }
    let upload = match mesh::flatten(source) {
        Ok(upload) => upload,
        Err(MeshProblem::TooLarge(triangles)) => return Ok(Saved::TooLarge(triangles)),
        Err(MeshProblem::Empty) => return Err("the plant has no triangles".to_string()),
    };
    let bytes = source.encode().map_err(|e| e.to_string())?;
    if let Some(folder) = path.parent() {
        virtual_fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    // The source first: whatever reads the new mesh finds the source it was made from.
    virtual_fs::write_file_atomically(path, &bytes).map_err(|e| e.to_string())?;
    mesh_cache::write_mesh_asset(upload, &beside)?;
    Ok(Saved::Written(path.to_path_buf()))
}

/// Writes the species' own cook overrides as the plant's edit layer, `<name>.plantedit` beside the
/// source at `path`. A layer that is already there is the user's and is left as it is. Its size is
/// bounded by the format (`layer::MAX_EDIT_BYTES`).
pub fn write_layer(path: &Path, twig_px: Option<f32>) -> Result<(), String> {
    let Some(twig_px) = twig_px else {
        return Ok(());
    };
    let beside = path.with_extension(layer::EXTENSION);
    if virtual_fs::exists(&beside).map_err(|e| e.to_string())? {
        return Ok(());
    }
    let layer = Layer {
        overrides: Overrides {
            twig_px: Some(twig_px),
            ..Overrides::NONE
        },
        ..Layer::default()
    };
    virtual_fs::write_file_atomically(&beside, &layer::encode(&layer)?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plant_stays_inside_the_project() {
        let project = Path::new("project");
        assert_eq!(
            plant_path(project, "vegetation/oak/", " oak_A ").unwrap(),
            project
                .join("vegetation")
                .join("oak")
                .join("oak_A.plantsrc")
        );
        assert_eq!(
            plant_path(project, "", "oak").unwrap(),
            project.join("oak.plantsrc")
        );
        for folder in ["..", "a/../..", "/etc", "C:\\x", "a//b"] {
            assert_eq!(
                plant_path(project, folder, "oak"),
                Err(PathProblem::Folder),
                "{folder}"
            );
        }
        for name in ["", "  ", "a/b", "..", ".hidden", "a:b"] {
            assert_eq!(
                plant_path(project, "v", name),
                Err(PathProblem::Name),
                "{name:?}"
            );
        }
    }

    /// A small plant: the heather with a fraction of its leaves.
    fn small(seed: u64) -> PlantSource {
        let mut species = plant_species_gen::species::heather();
        species.leaf_area_index *= 0.2;
        plant_species_gen::generate(&species, seed)
    }

    /// The box of every vertex of the plant written out.
    fn extent(source: &PlantSource) -> ([f32; 3], [f32; 3]) {
        use plant_species_gen::geom::apply;
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for placement in &source.placements {
            for piece in &source.prototypes[placement.prototype as usize].pieces {
                for v in &source.meshes[piece.mesh as usize].vertices {
                    let p = apply(&placement.transform, apply(&piece.transform, v.position));
                    for axis in 0..3 {
                        min[axis] = min[axis].min(p[axis]);
                        max[axis] = max[axis].max(p[axis]);
                    }
                }
            }
        }
        (min, max)
    }

    fn mesh_at(path: &Path) -> mesh_cache::MeshAssetUpload {
        let bytes = virtual_fs::read_file(&mesh_path(path)).unwrap();
        mesh_cache::decode_asset(&bytes).unwrap().0
    }

    /// Generate, save, load the mesh: the source's triangles, bounds and materials.
    #[test]
    fn a_saved_plant_has_a_mesh_that_matches_it() {
        let project = tempfile::tempdir().unwrap();
        let path = plant_path(project.path(), "vegetation", "heather_A").unwrap();
        let source = small(1);
        assert_eq!(
            write(&source, &path, false),
            Ok(Saved::Written(path.clone()))
        );
        assert_eq!(
            mesh_path(&path),
            project.path().join("vegetation").join("heather_A.mesh")
        );
        let asset = mesh_at(&path);

        assert_eq!(
            asset.geometry.indices.len() as u64,
            source.drawn_triangles() * 3
        );
        let (min, max) = extent(&source);
        for axis in 0..3 {
            assert!((asset.bounds.min[axis] - min[axis]).abs() < 1e-4);
            assert!((asset.bounds.max[axis] - max[axis]).abs() < 1e-4);
        }

        let names: Vec<_> = asset
            .material_slots
            .iter()
            .map(|s| s.name.clone())
            .collect();
        let wanted: Vec<_> = source.materials.iter().map(|m| m.name.clone()).collect();
        assert_eq!(names, wanted);
        for (slot, material) in asset.material_slots.iter().zip(&source.materials) {
            assert_eq!(slot.surface.base_color[..3], material.base_color);
            assert_eq!(slot.surface.double_sided, material.two_sided);
        }
        // Each section holds its own material's triangles.
        for section in &asset.sections {
            let material = section.material_slot;
            let drawn: u64 = source
                .placements
                .iter()
                .flat_map(|p| &source.prototypes[p.prototype as usize].pieces)
                .map(|pc| {
                    let mesh = &source.meshes[pc.mesh as usize];
                    mesh.triangle_material
                        .iter()
                        .filter(|&&m| m == material)
                        .count() as u64
                })
                .sum();
            assert_eq!(u64::from(section.index_count), drawn * 3);
        }
        assert_eq!(
            asset.sections.iter().map(|s| s.index_count).sum::<u32>() as usize,
            asset.geometry.indices.len()
        );
    }

    /// Saving again keeps the names, so placed plants update, and keeps what was assigned on the mesh.
    #[test]
    fn saving_again_replaces_the_mesh_and_keeps_its_materials() {
        let project = tempfile::tempdir().unwrap();
        let path = plant_path(project.path(), "vegetation", "heather_A").unwrap();
        write(&small(1), &path, false).unwrap();
        let slots = mesh_at(&path).material_slots.len();
        let mut assigned = vec![String::new(); slots];
        assigned[0] = "materials/bark.mat".to_string();
        mesh_cache::set_default_materials(&mesh_path(&path), &assigned).unwrap();

        let other = small(2);
        assert_eq!(write(&other, &path, true), Ok(Saved::Written(path.clone())));
        let asset = mesh_at(&path);
        assert_eq!(
            asset.geometry.indices.len() as u64,
            other.drawn_triangles() * 3
        );
        assert_eq!(asset.material_slots[0].material_asset, "materials/bark.mat");
    }

    #[test]
    fn a_species_override_is_saved_once_and_never_over_an_edit_layer() {
        let project = tempfile::tempdir().unwrap();
        let path = plant_path(project.path(), "", "birch").unwrap();
        let beside = path.with_extension("plantedit");

        write_layer(&path, None).unwrap();
        assert!(!virtual_fs::exists(&beside).unwrap());

        write_layer(&path, Some(0.75)).unwrap();
        let read = || layer::decode(&virtual_fs::read_file(&beside).unwrap()).unwrap();
        assert_eq!(read().overrides.twig_px, Some(0.75));

        write_layer(&path, Some(0.5)).unwrap();
        assert_eq!(read().overrides.twig_px, Some(0.75));
    }

    #[test]
    fn a_mesh_with_the_name_is_not_replaced_unasked() {
        let project = tempfile::tempdir().unwrap();
        let path = plant_path(project.path(), "", "tree").unwrap();
        virtual_fs::write_file(&mesh_path(&path), b"someone's model").unwrap();
        assert_eq!(
            write(&small(1), &path, false),
            Ok(Saved::Exists(path.clone()))
        );
        assert!(!virtual_fs::exists(&path).unwrap());
    }

    #[test]
    fn a_saved_plant_reads_back_and_is_not_replaced_unasked() {
        let project = tempfile::tempdir().unwrap();
        let path = plant_path(project.path(), "vegetation", "pine_A").unwrap();
        let first = small(1);
        let other = small(2);
        let read = || PlantSource::decode(&virtual_fs::read_file(&path).unwrap()).unwrap();

        assert_eq!(
            write(&first, &path, false),
            Ok(Saved::Written(path.clone()))
        );
        assert_eq!(read(), first);
        assert_eq!(write(&other, &path, false), Ok(Saved::Exists(path.clone())));
        assert_eq!(read(), first);
        assert_eq!(write(&other, &path, true), Ok(Saved::Written(path.clone())));
        assert_eq!(read(), other);
    }
}
