#![cfg_attr(test, expect(clippy::disallowed_methods))]

use super::*;
use helio_clade_build::cook::{cook_asset_with, CookOptions};

/// The same preset and seed give the same bytes; another seed gives another plant.
#[test]
fn generation_is_deterministic() {
    for f in PRESETS {
        let sp = f();
        let a = generate(&sp, 1).encode().unwrap();
        assert_eq!(a, generate(&sp, 1).encode().unwrap(), "{}", sp.name);
        assert_ne!(a, generate(&sp, 2).encode().unwrap(), "{}", sp.name);
    }
}

/// Birch alone asks for thinner twig thinning, at a width the edit layer accepts.
#[test]
fn only_birch_overrides_the_twig_width() {
    for f in PRESETS {
        let sp = f();
        assert_eq!(
            sp.twig_px,
            (sp.name == "betula_pendula").then_some(0.5),
            "{}",
            sp.name
        );
        if let Some(px) = sp.twig_px {
            assert!(helio_clade_format::thinning::TWIG_PX.contains(&px));
        }
    }
}

/// Every variant draws no more than its species' bound at full detail.
#[test]
fn triangle_counts_are_under_their_bounds() {
    let bounds: [(&str, u64); 5] = [
        ("picea_abies", 8_500_000),
        ("pinus_sylvestris", 3_300_000),
        ("quercus_robur", 5_000_000),
        ("betula_pendula", 4_000_000),
        ("calluna_vulgaris", 2_000_000),
    ];
    for (sp, seed, src) in variants() {
        let bound = bounds.iter().find(|b| b.0 == sp.name).unwrap().1;
        assert!(
            src.drawn_triangles() <= bound,
            "{} seed {seed}: {} triangles over {bound}",
            sp.name,
            src.drawn_triangles()
        );
    }
}

/// Spruce's needle is one triangle covering what the two-triangle blade covers, still a needle to the
/// cook (length at least six times its mean width); pine keeps the blade.
#[test]
fn a_pointed_needle_covers_what_the_blade_covers() {
    let (length, width) = (0.02, 0.0013);
    let needle = |pointed| {
        let mut b = MeshBuilder::default();
        b.needle(length, width, pointed, LEAF);
        b.mesh
    };
    let (blade, spike) = (needle(false), needle(true));
    assert_eq!((blade.triangles.len(), spike.triangles.len()), (2, 1));
    assert!((area(&spike, LEAF) / area(&blade, LEAF) - 1.0).abs() < 1e-5);
    assert!(length >= 6.0 * area(&spike, LEAF) / length);
    for (sp, per_needle) in [(species::spruce(), 1), (species::pine(), 2)] {
        let src = generate(&sp, 1);
        for mesh in &src.meshes[1..] {
            if mesh.triangle_material.iter().all(|&m| m == LEAF) {
                assert_eq!(mesh.triangles.len(), per_needle, "{}", sp.name);
            }
        }
    }
}

/// Every preset's variants meet the plan's species metrics (6.3): height and crown radius within
/// 10% of the preset, leaf area index within 15%, and a valid source.
#[test]
fn presets_meet_their_metrics() {
    for f in PRESETS {
        let sp = f();
        let p = preset(sp.name).unwrap();
        for seed in p.seeds {
            let src = generate(&sp, seed);
            src.validate().unwrap();
            let m = measure(&src);
            let rel = |a: f32, b: f32| (a / b - 1.0).abs();
            assert!(
                rel(m.height, sp.height) <= 0.10,
                "{} height {} against {}",
                sp.name,
                m.height,
                sp.height
            );
            assert!(
                rel(m.crown_radius, sp.crown_radius) <= 0.10,
                "{} crown radius {} against {}",
                sp.name,
                m.crown_radius,
                sp.crown_radius
            );
            assert!(
                rel(m.leaf_area_index, sp.leaf_area_index) <= 0.15,
                "{} leaf area index {} against {}",
                sp.name,
                m.leaf_area_index,
                sp.leaf_area_index
            );
        }
    }
}

#[test]
fn envelopes_are_bounded_shares() {
    for e in [
        Envelope::Cone,
        Envelope::Umbrella,
        Envelope::Dome,
        Envelope::Ovoid,
        Envelope::Mound,
    ] {
        for k in 0..=20 {
            let r = e.radius_share(k as f32 / 20.0);
            assert!((0.0..=1.0).contains(&r), "{e:?} {r}");
        }
    }
}

/// Writes every preset's three variants to `PLANT_SPECIES_OUT` (`<name>_<A|B|C>.plantsrc`) and
/// prints their metrics. Ignored: it writes outside the repository.
#[test]
#[ignore = "writes plants to PLANT_SPECIES_OUT"]
fn write_presets() {
    let out =
        std::path::PathBuf::from(std::env::var("PLANT_SPECIES_OUT").expect("PLANT_SPECIES_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    for f in PRESETS {
        let sp = f();
        let p = preset(sp.name).unwrap();
        for (v, seed) in ["A", "B", "C"].iter().zip(p.seeds) {
            let t = std::time::Instant::now();
            let src = generate(&sp, seed);
            let m = measure(&src);
            let bytes = src.encode().unwrap();
            let path = out.join(format!(
                "{}_{v}.{}",
                sp.name,
                helio_clade_format::source::EXTENSION
            ));
            let tmp = path.with_extension("plantsrc.tmp");
            std::fs::write(&tmp, &bytes).unwrap();
            std::fs::rename(&tmp, &path).unwrap();
            println!(
                "SPECIES {} {v}: {m:?}; {} meshes, {} prototypes, {} bytes, {:.1} s",
                sp.name,
                src.meshes.len(),
                src.prototypes.len(),
                bytes.len(),
                t.elapsed().as_secs_f32()
            );
        }
    }
}

/// Every variant of every preset.
fn variants() -> impl Iterator<Item = (Species, u64, PlantSource)> {
    PRESETS.iter().flat_map(|f| {
        let sp = f();
        preset(sp.name)
            .unwrap()
            .seeds
            .into_iter()
            .map(move |seed| (sp.clone(), seed, generate(&sp, seed)))
    })
}

/// The bark (the skeleton and every twig's stem) is manifold: every edge joins two triangles that
/// run along it in opposite directions, and the only open edges are the stems' bases on the ground.
/// No triangle is degenerate, and each faces the way its vertex normals do (outward).
#[test]
fn bark_is_closed_manifold_and_faces_outward() {
    for (sp, seed, src) in variants() {
        for (m, mesh) in src.meshes.iter().enumerate() {
            let name = format!("{} seed {seed} mesh {m}", sp.name);
            // Vertices at one position are one (a uv seam or a cap repeats them).
            let mut ids = std::collections::HashMap::new();
            let weld: Vec<u32> = mesh
                .vertices
                .iter()
                .map(|v| {
                    let next = ids.len() as u32;
                    *ids.entry(v.position.map(f32::to_bits)).or_insert(next)
                })
                .collect();
            // Edge -> (triangles on it, their directions summed, the higher end's height).
            let mut edges: std::collections::HashMap<(u32, u32), (u32, i32, f32)> =
                std::collections::HashMap::new();
            for (t, &material) in mesh.triangles.iter().zip(&mesh.triangle_material) {
                if material != BARK {
                    continue;
                }
                let v = t.map(|i| mesh.vertices[i as usize]);
                let face = cross(
                    sub(v[1].position, v[0].position),
                    sub(v[2].position, v[0].position),
                );
                assert!(len(face) > 1e-12, "{name}: degenerate triangle {t:?}");
                let normal = add(add(v[0].normal, v[1].normal), v[2].normal);
                assert!(
                    dot(face, normal) > 0.0,
                    "{name}: triangle {t:?} faces inward"
                );
                for k in 0..3 {
                    let (i, j) = (t[k] as usize, t[(k + 1) % 3] as usize);
                    let (a, b) = (weld[i], weld[j]);
                    let edge = edges.entry((a.min(b), a.max(b))).or_insert((0, 0, 0.0));
                    edge.0 += 1;
                    edge.1 += if a < b { 1 } else { -1 };
                    edge.2 = mesh.vertices[i].position[1]
                        .abs()
                        .max(mesh.vertices[j].position[1].abs());
                }
            }
            for (&edge, &(count, turn, height)) in &edges {
                match count {
                    // Only the skeleton stands on the ground.
                    1 => assert!(
                        m == 0 && height <= sp.trunk_radius,
                        "{name}: open edge {edge:?} at height {height}"
                    ),
                    2 => assert_eq!(
                        turn, 0,
                        "{name}: edge {edge:?} has both triangles wound one way"
                    ),
                    _ => panic!("{name}: edge {edge:?} is in {count} triangles"),
                }
            }
        }
    }
}

/// No twig reaches below the ground, and the skeleton only by its buried stem bases.
#[test]
fn plants_stay_above_the_ground() {
    for (sp, seed, src) in variants() {
        for pl in &src.placements {
            let floor = if pl.prototype == 0 {
                -sp.trunk_radius
            } else {
                -1e-5
            };
            for pc in &src.prototypes[pl.prototype as usize].pieces {
                for v in &src.meshes[pc.mesh as usize].vertices {
                    let y = apply(&pl.transform, apply(&pc.transform, v.position))[1];
                    assert!(
                        y >= floor,
                        "{} seed {seed}: a vertex at height {y}",
                        sp.name
                    );
                }
            }
        }
    }
}

/// Each species' crown shape index (width at 25, 50 and 75% of the crown's height over its largest)
/// is within its range in every variant. The targets are the mean of the three variants as generated:
/// 10% either way, but 12% for heather's top, whose own variants differ by more than 10%.
#[test]
fn crown_shape_index_is_within_its_species_range() {
    let targets: [(&str, [f32; 3], [f32; 3]); 5] = [
        ("picea_abies", [0.851, 0.627, 0.364], [0.1, 0.1, 0.1]),
        ("pinus_sylvestris", [0.549, 0.786, 0.959], [0.1, 0.1, 0.1]),
        ("quercus_robur", [0.958, 0.989, 0.812], [0.1, 0.1, 0.1]),
        ("betula_pendula", [0.945, 0.950, 0.760], [0.1, 0.1, 0.1]),
        ("calluna_vulgaris", [0.939, 0.878, 0.681], [0.1, 0.1, 0.12]),
    ];
    for (sp, seed, src) in variants() {
        let (_, target, within) = targets.iter().find(|t| t.0 == sp.name).unwrap();
        let shape = measure(&src).shape_index;
        for k in 0..3 {
            assert!(
                (shape[k] / target[k] - 1.0).abs() <= within[k],
                "{} seed {seed}: shape index {shape:?} against {target:?}",
                sp.name
            );
        }
    }
}

/// The cook keeps the plant's triangles at its finest level, the skeleton's among them; the total is
/// within 5% of what the species drew before its skeleton was closed, and the cooked file is within
/// the per-asset budget (encoding refuses a larger one).
#[test]
fn cooked_triangle_count_is_within_its_budget() {
    // Variant A, drawn triangles; a one-triangle needle counted as the two-triangle blade it replaced.
    let drawn: [(&str, u64); 5] = [
        ("picea_abies", 13_035_276),
        ("pinus_sylvestris", 2_800_774),
        ("quercus_robur", 4_100_080),
        ("betula_pendula", 3_516_008),
        ("calluna_vulgaris", 1_584_290),
    ];
    // Without the picture acceptance and the tuning: neither changes the finest level.
    let options = CookOptions {
        acceptance: None,
        tune_plant: false,
    };
    for (name, expected) in drawn {
        let found = preset(name).unwrap();
        let src = generate(&found.species, found.seeds[0]);
        let cooked = cook_asset_with(&src, 0, &options);
        assert_eq!(cooked.drawn_triangles(), src.drawn_triangles(), "{name}");
        let skeleton: usize = cooked.prototypes[0]
            .pieces
            .iter()
            .map(|pc| cooked.meshes[pc.mesh as usize].levels[0].triangles.len())
            .sum();
        assert_eq!(skeleton, src.meshes[0].triangles.len(), "{name}: skeleton");
        let pointed: u64 = src
            .placements
            .iter()
            .flat_map(|pl| &src.prototypes[pl.prototype as usize].pieces)
            .map(|pc| &src.meshes[pc.mesh as usize])
            .filter(|m| m.triangles.len() == 1 && m.triangle_material[0] == LEAF)
            .count() as u64;
        let share = (cooked.drawn_triangles() + pointed) as f64 / expected as f64;
        assert!(
            (share - 1.0).abs() <= 0.05,
            "{name}: {} triangles against {expected}",
            cooked.drawn_triangles()
        );
        cooked.encode().unwrap();
    }
}

/// Every foliage mesh of every preset has levels of four triangles or fewer that keep most of its
/// area, so no level has to be grown far to stand for it, and no simplified level covers much more
/// than the mesh. A needle of one or two triangles has no level below itself.
#[test]
fn leaf_levels_keep_their_area() {
    use helio_clade_build::fidelity::{Proto, Vertex};
    use helio_clade_build::leaf::levels;
    for (sp, seed, src) in variants() {
        for mesh in &src.meshes[1..] {
            if !mesh.triangle_material.iter().all(|&m| m == LEAF) || mesh.triangles.len() < 4 {
                continue;
            }
            let piece = Proto {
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
            };
            let a0 = area(mesh, LEAF);
            let chain = levels(&piece, true);
            let mut best = 0.0f32;
            for level in &chain {
                let share = level.area / a0;
                assert!(
                    share <= 1.1,
                    "{} seed {seed}: {} triangles cover {share} of the leaf",
                    sp.name,
                    level.proto.tris.len()
                );
                if (2..=4).contains(&level.proto.tris.len()) {
                    best = best.max(share);
                }
            }
            // At least 0.6: grown by at most 1.3 to give the area back.
            assert!(
                best >= 0.6,
                "{} seed {seed}: levels {:?}",
                sp.name,
                chain
                    .iter()
                    .map(|l| (l.proto.tris.len(), l.area / a0))
                    .collect::<Vec<_>>()
            );
        }
    }
}
