//! A generated plant as a mesh asset: every placement and piece written out, one section and one material slot
//! a source material, in the source's order. It is what the `.mesh` beside a plant source holds, so the plant
//! can be placed in a level.

use helio_clade_format::source::{Affine, PlantSource, SourceMaterial, SourceMesh};
use helio_mesh_api::{MeshUpload, PackedVertex};
use meshes_component::mesh_cache::{
    ImportedSurfaceMaterial, MeshAssetSettings, MeshAssetUpload, MeshLocalBounds, MeshMaterialSlot,
    MeshSection,
};
use plant_species_gen::geom::{V3, add, apply, cross, dot, norm, perpendicular, scale, sub};

/// The most triangles a plant's mesh is written with. The file grows with the plant written out (at most about 92
/// bytes a triangle, so about 1.8 GB at this limit); the largest preset, the spruce, has about 13 million.
pub const MAX_MESH_TRIANGLES: u64 = 20_000_000;

const BARK_ROUGHNESS: f32 = 0.9;
const LEAF_ROUGHNESS: f32 = 0.6;

/// Why a plant has no mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshProblem {
    /// It would have this many triangles, over [`MAX_MESH_TRIANGLES`].
    TooLarge(u64),
    /// Nothing to write.
    Empty,
}

/// A source vertex's tangent and the direction V grows in, in the piece's own space.
type Frame = (V3, V3);

/// The tangent frames of `mesh`'s vertices from its UVs.
fn frames(mesh: &SourceMesh) -> Vec<Frame> {
    let mut sums = vec![([0.0; 3], [0.0; 3]); mesh.vertices.len()];
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
        let (e1, e2) = (sub(b.position, a.position), sub(c.position, a.position));
        let (du1, dv1) = (b.uv[0] - a.uv[0], b.uv[1] - a.uv[1]);
        let (du2, dv2) = (c.uv[0] - a.uv[0], c.uv[1] - a.uv[1]);
        let det = du1 * dv2 - du2 * dv1;
        if det.abs() < 1e-12 {
            continue;
        }
        let du = scale(sub(scale(e1, dv2), scale(e2, dv1)), 1.0 / det);
        let dv = scale(sub(scale(e2, du1), scale(e1, du2)), 1.0 / det);
        for &i in t {
            let sum = &mut sums[i as usize];
            sum.0 = add(sum.0, du);
            sum.1 = add(sum.1, dv);
        }
    }
    sums
}

/// `b` applied first, then `a`.
fn compose(a: &Affine, b: &Affine) -> Affine {
    std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            let moved = if c == 3 { a[r][3] } else { 0.0 };
            a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c] + moved
        })
    })
}

fn slot(index: usize, material: &SourceMaterial) -> MeshMaterialSlot {
    let [r, g, b] = material.base_color;
    MeshMaterialSlot {
        source_material: Some(index as u32),
        name: material.name.clone(),
        surface: ImportedSurfaceMaterial {
            base_color: [r, g, b, 1.0],
            roughness: if material.two_sided {
                LEAF_ROUGHNESS
            } else {
                BARK_ROUGHNESS
            },
            double_sided: material.two_sided,
            alpha_cutoff: material.alpha_cutoff,
            ..ImportedSurfaceMaterial::default()
        },
        material_asset: String::new(),
    }
}

/// `source` written out flat. Deterministic: the same source gives the same geometry.
pub fn flatten(source: &PlantSource) -> Result<MeshAssetUpload, MeshProblem> {
    let triangles = source.drawn_triangles();
    if triangles > MAX_MESH_TRIANGLES {
        return Err(MeshProblem::TooLarge(triangles));
    }
    let frames: Vec<Vec<Frame>> = source.meshes.iter().map(frames).collect();
    let mut vertices = Vec::new();
    let mut by_material: Vec<Vec<u32>> = vec![Vec::new(); source.materials.len()];
    for placement in &source.placements {
        for piece in &source.prototypes[placement.prototype as usize].pieces {
            let mesh = &source.meshes[piece.mesh as usize];
            let m = compose(&placement.transform, &piece.transform);
            let column = |c: usize| [m[0][c], m[1][c], m[2][c]];
            let (x, y, z) = (column(0), column(1), column(2));
            // Normals go by the cofactors, which hold for any transform; a mirrored one also turns the
            // triangles about.
            let cofactors = [cross(y, z), cross(z, x), cross(x, y)];
            let mirrored = dot(x, cofactors[0]) < 0.0;
            let side = if mirrored { -1.0 } else { 1.0 };
            let turned = |v: V3| add(add(scale(x, v[0]), scale(y, v[1])), scale(z, v[2]));
            let base = vertices.len() as u32;
            for (v, &(du, dv)) in mesh.vertices.iter().zip(&frames[piece.mesh as usize]) {
                let n = v.normal;
                let normal = norm(scale(
                    add(
                        add(scale(cofactors[0], n[0]), scale(cofactors[1], n[1])),
                        scale(cofactors[2], n[2]),
                    ),
                    side,
                ));
                let along = turned(du);
                let across = sub(along, scale(normal, dot(along, normal)));
                let tangent = if dot(across, across) > 1e-20 {
                    norm(across)
                } else {
                    perpendicular(normal)
                };
                // The engine's bitangent points up the image, toward decreasing V.
                let sign = if dot(cross(normal, tangent), turned(dv)) > 0.0 {
                    -1.0
                } else {
                    1.0
                };
                vertices.push(PackedVertex::from_components(
                    apply(&m, v.position),
                    normal,
                    v.uv,
                    tangent,
                    sign,
                ));
            }
            for (t, &material) in mesh.triangles.iter().zip(&mesh.triangle_material) {
                let [a, b, c] = t.map(|i| base + i);
                let corners = if mirrored { [a, c, b] } else { [a, b, c] };
                by_material[material as usize].extend(corners);
            }
        }
    }
    let mut indices = Vec::with_capacity(by_material.iter().map(Vec::len).sum());
    let mut sections = Vec::new();
    for (material, own) in by_material.into_iter().enumerate() {
        if own.is_empty() {
            continue;
        }
        sections.push(MeshSection {
            first_index: indices.len() as u32,
            index_count: own.len() as u32,
            material_slot: material as u32,
        });
        indices.extend(own);
    }
    if indices.is_empty() {
        return Err(MeshProblem::Empty);
    }
    let geometry = MeshUpload { vertices, indices };
    let bounds = MeshLocalBounds::from_geometry(&geometry).ok_or(MeshProblem::Empty)?;
    Ok(MeshAssetUpload {
        geometry,
        sections,
        material_slots: source
            .materials
            .iter()
            .enumerate()
            .map(|(i, m)| slot(i, m))
            .collect(),
        bounds,
        settings: MeshAssetSettings::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use helio_clade_format::source::{
        IDENTITY, MaterialRole, Piece, Placement, Prototype, SourceVertex,
    };

    /// One triangle facing +z, placed once as it is and once mirrored in x: both copies keep a winding that
    /// agrees with their normals.
    #[test]
    fn a_mirrored_placement_keeps_its_front_face() {
        let vertex = |x: f32, y: f32| SourceVertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [x, y],
        };
        let mut mirrored = IDENTITY;
        mirrored[0][0] = -1.0;
        let source = PlantSource {
            materials: vec![SourceMaterial {
                name: "leaf".into(),
                role: MaterialRole::Foliage,
                albedo: String::new(),
                base_color: [0.0, 1.0, 0.0],
                alpha_cutoff: None,
                two_sided: true,
                opacity: None,
            }],
            meshes: vec![SourceMesh {
                vertices: vec![vertex(0.0, 0.0), vertex(1.0, 0.0), vertex(0.0, 1.0)],
                triangles: vec![[0, 1, 2]],
                triangle_material: vec![0],
            }],
            prototypes: vec![Prototype {
                pieces: vec![Piece {
                    mesh: 0,
                    transform: IDENTITY,
                }],
            }],
            placements: [IDENTITY, mirrored]
                .map(|transform| Placement {
                    prototype: 0,
                    transform,
                })
                .to_vec(),
        };
        let mesh = flatten(&source).unwrap();
        assert_eq!(mesh.geometry.indices.len(), 6);
        for triangle in mesh.geometry.indices.chunks_exact(3) {
            let [a, b, c] =
                [0, 1, 2].map(|i| mesh.geometry.vertices[triangle[i] as usize].position);
            assert!(cross(sub(b, a), sub(c, a))[2] > 0.0, "{a:?} {b:?} {c:?}");
        }
    }
}
