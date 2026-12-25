use super::*;
use crate::{species, PRESETS};

/// A species with small maps, so the tests stay quick.
fn small(mut sp: Species) -> Species {
    sp.texture.leaf_px = 128;
    sp.texture.bark_px = 128;
    sp
}

#[test]
fn textures_are_deterministic_and_follow_the_seed() {
    for f in PRESETS {
        let sp = small(f());
        let a = generate_textures(&sp, 1);
        assert_eq!(a, generate_textures(&sp, 1), "{}", sp.name);
        assert_ne!(a.bark, generate_textures(&sp, 2).bark, "{}", sp.name);
        assert_ne!(
            a.leaf_front,
            generate_textures(&sp, 2).leaf_front,
            "{}",
            sp.name
        );
    }
}

#[test]
fn sizes_are_powers_of_two_within_the_limits() {
    assert_eq!(texture_side(0), MIN_TEXTURE_PX);
    assert_eq!(texture_side(300), 512);
    assert_eq!(texture_side(u32::MAX), MAX_TEXTURE_PX);
    let mut sp = species::heather();
    sp.texture.leaf_px = 1;
    sp.texture.bark_px = 100;
    let t = generate_textures(&sp, 1);
    assert_eq!((t.leaf_front.albedo.width, t.bark.albedo.width), (32, 128));
    for (name, texture) in t.files() {
        assert_eq!(
            texture.rgba.len(),
            (texture.width * texture.height * 4) as usize,
            "{name}"
        );
    }
}

/// The mean linear colour, rows weighted by `weight`.
fn mean(t: &Texture, weight: &dyn Fn(u32) -> f32) -> [f32; 3] {
    let mut sum = [0f64; 3];
    let mut total = 0f64;
    for (j, row) in t.rgba.chunks_exact(t.width as usize * 4).enumerate() {
        let w = f64::from(weight(j as u32));
        for texel in row.chunks_exact(4) {
            total += w;
            for k in 0..3 {
                sum[k] += w * f64::from(decode_srgb(texel[k]));
            }
        }
    }
    sum.map(|s| (s / total) as f32)
}

/// The plan's 6.3: mean albedo within 0.01 of the calibrated target, at any detail strength.
#[test]
fn mean_colour_is_the_species_target() {
    for f in PRESETS {
        for strength in [0.0, 1.0, 2.0] {
            let mut sp = small(f());
            sp.texture.leaf_strength = strength;
            sp.texture.bark_strength = strength;
            let t = generate_textures(&sp, 3);
            let h = t.leaf_front.albedo.height;
            let leaf = |j| leaf_row_weight(&sp, j, h);
            for (name, found, target) in [
                ("front", mean(&t.leaf_front.albedo, &leaf), sp.leaf_color),
                (
                    "back",
                    mean(&t.leaf_back.albedo, &leaf),
                    leaf_back_color(&sp),
                ),
                (
                    "through",
                    mean(&t.leaf_transmission, &leaf),
                    leaf_transmission_color(&sp),
                ),
                ("bark", mean(&t.bark.albedo, &|_| 1.0), sp.bark_color),
            ] {
                for k in 0..3 {
                    assert!(
                        (found[k] - target[k]).abs() <= 0.01,
                        "{} {name} at {strength}: {found:?} against {target:?}",
                        sp.name
                    );
                }
            }
        }
    }
}

#[test]
fn normals_are_unit_and_outward_and_roughness_is_in_range() {
    for f in PRESETS {
        let t = generate_textures(&small(f()), 1);
        for map in [&t.leaf_front.normal, &t.leaf_back.normal, &t.bark.normal] {
            for p in map.rgba.chunks_exact(4) {
                let n: [f32; 3] = std::array::from_fn(|k| p[k] as f32 / 255.0 * 2.0 - 1.0);
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((len - 1.0).abs() < 0.02 && n[2] > 0.0, "{n:?}");
            }
        }
        for map in [
            &t.leaf_front.roughness,
            &t.leaf_back.roughness,
            &t.bark.roughness,
        ] {
            assert!(map.rgba.chunks_exact(4).all(|p| p[0] >= byte(0.3)));
        }
    }
}

/// The bark tile's two opposite edges are no further apart than two neighbouring lines inside it.
#[test]
fn bark_tiles_both_ways() {
    for f in PRESETS {
        let sp = small(f());
        let t = generate_textures(&sp, 1);
        for map in [&t.bark.albedo, &t.bark.normal, &t.bark.roughness] {
            let n = map.width as usize;
            let at = |i: usize, j: usize, k: usize| f32::from(map.rgba[(j * n + i) * 4 + k]);
            let column = |a: usize, b: usize| {
                (0..n)
                    .flat_map(|j| (0..3).map(move |k| (j, k)))
                    .map(|(j, k)| (at(a, j, k) - at(b, j, k)).abs())
                    .sum::<f32>()
            };
            let row = |a: usize, b: usize| {
                (0..n)
                    .flat_map(|i| (0..3).map(move |k| (i, k)))
                    .map(|(i, k)| (at(i, a, k) - at(i, b, k)).abs())
                    .sum::<f32>()
            };
            let inside_columns = (1..n).map(|i| column(i - 1, i)).fold(0.0, f32::max);
            let inside_rows = (1..n).map(|j| row(j - 1, j)).fold(0.0, f32::max);
            assert!(
                column(n - 1, 0) <= 1.25 * inside_columns,
                "{} columns",
                sp.name
            );
            assert!(row(n - 1, 0) <= 1.25 * inside_rows, "{} rows", sp.name);
        }
    }
}

/// The height field behind the tile is periodic, not only close at the seam.
#[test]
fn bark_texels_repeat_every_tile() {
    for style in [
        BarkStyle::Furrows,
        BarkStyle::Plates,
        BarkStyle::Flakes,
        BarkStyle::Birch,
        BarkStyle::Fibres,
    ] {
        for k in 0..16 {
            // Exact in binary, so adding a whole tile loses nothing.
            let (u, v) = (k as f32 / 16.0, ((k * 7) % 16) as f32 / 16.0);
            let here = bark_texel(style, u, v, 1.0, 9);
            for (du, dv) in [(1.0, 0.0), (0.0, 1.0)] {
                let there = bark_texel(style, u + du, v + dv, 1.0, 9);
                assert!(
                    (here.1 - there.1).abs() < 1e-4 && (here.2 - there.2).abs() < 1e-4,
                    "{style:?} at {u} {v}: {here:?} {there:?}"
                );
                assert!(
                    (0..3).all(|c| (here.0[c] - there.0[c]).abs() < 1e-3),
                    "{style:?} at {u} {v}"
                );
            }
        }
    }
}
