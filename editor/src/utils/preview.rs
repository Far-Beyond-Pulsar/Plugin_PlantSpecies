//! A still picture of a generated plant, straight from the source in memory, with the Clade cook's CPU rasteriser
//! (the one behind the Clade editor's whole-tree pictures). Slow for a large tree: in an editor task.

use helio_clade_build::fidelity::{Material, Placement, Plant, Proto, Vertex};
use helio_clade_build::raster::{self, Look, Still};
use helio_clade_format::source::{Affine, PlantSource};

/// Sides the plant can be seen from, an eighth of a turn apart.
pub const SIDES: u32 = 8;
const WIDTH: u32 = 720;
const HEIGHT: u32 = 900;
/// Samples a pixel, each way.
const SAMPLES: u32 = 2;
/// Side 0, and the view slightly from above, as the Clade editor's whole trees are seen.
const YAW: f32 = 0.3;
const PITCH: f32 = 0.1;

/// `outer` after `inner`.
fn compose(outer: &Affine, inner: &Affine) -> Affine {
    std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            (0..3).map(|k| outer[r][k] * inner[k][c]).sum::<f32>()
                + if c == 3 { outer[r][3] } else { 0.0 }
        })
    })
}

/// The source as the rasteriser takes it: its meshes once, and every piece of every placement placed.
fn plant(source: &PlantSource) -> Plant {
    let protos = source
        .meshes
        .iter()
        .map(|mesh| Proto {
            verts: mesh
                .vertices
                .iter()
                .map(|v| Vertex {
                    p: v.position,
                    n: v.normal,
                    uv: v.uv,
                })
                .collect(),
            tris: mesh.triangles.clone(),
            tri_material: mesh.triangle_material.clone(),
        })
        .collect();
    let placements = source
        .placements
        .iter()
        .flat_map(|placed| {
            source.prototypes[placed.prototype as usize]
                .pieces
                .iter()
                .map(move |piece| Placement {
                    proto: piece.mesh,
                    m: compose(&placed.transform, &piece.transform),
                })
        })
        .collect();
    let materials = source
        .materials
        .iter()
        .map(|m| Material {
            tint: m.base_color,
            ..Material::default()
        })
        .collect();
    Plant {
        protos,
        placements,
        materials,
    }
}

/// The plant from side `side`; `None` for one with nothing to draw.
pub fn still(source: &PlantSource, side: u32) -> Option<Still> {
    let plant = plant(source);
    let yaw = YAW + (side % SIDES) as f32 * std::f32::consts::TAU / SIDES as f32;
    let view = raster::fit(&plant, yaw, PITCH, WIDTH, HEIGHT, 0.94)?;
    let materials: Vec<&Material> = plant.materials.iter().collect();
    Some(raster::draw(
        &plant,
        &materials,
        &view,
        WIDTH,
        HEIGHT,
        SAMPLES,
        &Look::default(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use plant_species_gen::geom::apply;

    #[test]
    fn composing_places_a_point_as_applying_both_does() {
        let outer = [
            [0.0, -2.0, 0.0, 1.0],
            [2.0, 0.0, 0.0, 2.0],
            [0.0, 0.0, 2.0, 3.0],
        ];
        let inner = [
            [1.0, 0.0, 0.0, 4.0],
            [0.0, 0.0, -1.0, 5.0],
            [0.0, 1.0, 0.0, 6.0],
        ];
        let p = [0.5, -1.0, 2.0];
        assert_eq!(
            apply(&compose(&outer, &inner), p),
            apply(&outer, apply(&inner, p))
        );
    }

    #[test]
    fn a_generated_species_has_a_picture_from_every_side() {
        let source = plant_species_gen::generate(&plant_species_gen::species::pine(), 1);
        let front = still(&source, 0).unwrap();
        assert_eq!((front.width, front.height), (WIDTH, HEIGHT));
        assert!(
            front.covered() > 1000.0 && front.alpha(0, 0) == 0,
            "{}",
            front.covered()
        );
        assert_ne!(still(&source, 2).unwrap(), front);
    }
}
