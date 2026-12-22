//! Saving a generated plant as a plant source in the project, through `engine_fs`.
//!
//! The file is an asset the user asks for, one a save, and its size is bounded by the format
//! (`helio_clade_format::source::MAX_SOURCE_BYTES`, which encoding refuses to pass).

use std::path::{Path, PathBuf};

use engine_fs::virtual_fs;
use helio_clade_format::source::{EXTENSION, PlantSource};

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
    Written(PathBuf),
    /// A file is there and was not to be replaced.
    Exists(PathBuf),
}

/// Writes `source` to `path`, all or nothing.
pub fn write(source: &PlantSource, path: &Path, replace: bool) -> Result<Saved, String> {
    if !replace && virtual_fs::exists(path).map_err(|e| e.to_string())? {
        return Ok(Saved::Exists(path.to_path_buf()));
    }
    let bytes = source.encode().map_err(|e| e.to_string())?;
    if let Some(folder) = path.parent() {
        virtual_fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    virtual_fs::write_file_atomically(path, &bytes).map_err(|e| e.to_string())?;
    Ok(Saved::Written(path.to_path_buf()))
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

    #[test]
    fn a_saved_plant_reads_back_and_is_not_replaced_unasked() {
        let project = tempfile::tempdir().unwrap();
        let path = plant_path(project.path(), "vegetation", "pine_A").unwrap();
        let first = plant_species_gen::generate(&plant_species_gen::species::pine(), 1);
        let other = plant_species_gen::generate(&plant_species_gen::species::pine(), 2);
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
