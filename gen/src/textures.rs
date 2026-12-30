//! Procedural leaf and bark textures of a species, made with the plant from the same seed (CPU,
//! deterministic, never per frame). Nothing is read or downloaded.
//!
//! **UV layouts** are those of the generator's meshes ([`crate::geom`]). A leaf, needle or scale
//! leaf maps `u` across its width at each height (0 left edge, 0.5 midrib, 1 right edge) and `v`
//! along its length, so its texture is the blade "unwrapped": the veins are drawn in the blade's
//! real shape and then sampled into that square. Bark maps `u` once around a branch and `v` one unit
//! a circumference along it, so its texture tiles in both.
//!
//! **Colour** is calibrated: each colour map's mean linear value (over the leaf's surface, so
//! weighted by its width; over the whole tile for bark) is the species' `leaf_color` or
//! `bark_color`, which is also what readers that sample no texture use. Detail moves texels about
//! that mean only.
//!
//! Colour and transmission maps are sRGB encoded, normal (green toward decreasing `v`, the
//! mesh tangent frame's up) and roughness maps are linear.

use crate::{leaf_outline, BarkStyle, Foliage, Species};

/// The smallest and largest side of a generated texture, pixels. Ten maps of the largest side are
/// at most `10 * 2048 * 2048 * 4` bytes before PNG compression.
pub const MIN_TEXTURE_PX: u32 = 32;
pub const MAX_TEXTURE_PX: u32 = 2048;

/// The side used for a requested size: a power of two within the limits.
pub fn texture_side(requested: u32) -> u32 {
    requested
        .clamp(MIN_TEXTURE_PX, MAX_TEXTURE_PX)
        .next_power_of_two()
}

/// A species' texture settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureSettings {
    /// Side of the leaf maps, pixels (rounded up to a power of two, [`MIN_TEXTURE_PX`] to [`MAX_TEXTURE_PX`]).
    pub leaf_px: u32,
    /// Side of the bark maps, pixels.
    pub bark_px: u32,
    /// How strong the leaf's detail is: veins, tint, damage and relief (1 the species' own, 0 flat).
    pub leaf_strength: f32,
    /// The same for bark.
    pub bark_strength: f32,
}

/// An RGBA8 image, rows from `v = 0` down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// One surface's maps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surface {
    /// sRGB colour.
    pub albedo: Texture,
    /// Tangent-space normal.
    pub normal: Texture,
    /// Roughness in all three colour channels.
    pub roughness: Texture,
}

/// Everything generated for one plant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlantTextures {
    pub leaf_front: Surface,
    pub leaf_back: Surface,
    /// sRGB: the light a leaf passes, as a colour; veins and spots pass less.
    pub leaf_transmission: Texture,
    pub bark: Surface,
}

impl PlantTextures {
    /// Every map with the file name it is saved as (without folder).
    pub fn files(&self) -> [(&'static str, &Texture); 10] {
        [
            ("leaf_front_albedo.png", &self.leaf_front.albedo),
            ("leaf_front_normal.png", &self.leaf_front.normal),
            ("leaf_front_roughness.png", &self.leaf_front.roughness),
            ("leaf_back_albedo.png", &self.leaf_back.albedo),
            ("leaf_back_normal.png", &self.leaf_back.normal),
            ("leaf_back_roughness.png", &self.leaf_back.roughness),
            ("leaf_transmission.png", &self.leaf_transmission),
            ("bark_albedo.png", &self.bark.albedo),
            ("bark_normal.png", &self.bark.normal),
            ("bark_roughness.png", &self.bark.roughness),
        ]
    }
}

/// The underside of a leaf reflects more and more evenly than the top (waxy cuticle above, open
/// spongy tissue below). Approximate.
const BACK_OF_FRONT: [f32; 3] = [1.35, 1.25, 1.5];

/// The linear target colour of the leaf's underside.
pub fn leaf_back_color(sp: &Species) -> [f32; 3] {
    std::array::from_fn(|k| (sp.leaf_color[k] * BACK_OF_FRONT[k]).min(1.0))
}

/// The linear target colour of the light passing through a leaf.
pub fn leaf_transmission_color(sp: &Species) -> [f32; 3] {
    std::array::from_fn(|k| (sp.leaf_color[k] * sp.leaf_transmission).min(1.0))
}

/// The half-width of a species' leaf over its length at `v` along it (the mesh's own shape).
pub fn leaf_half_width(sp: &Species, v: f32) -> f32 {
    match sp.foliage {
        Foliage::Leaves {
            width,
            lobes,
            rhombic,
            ..
        } => leaf_outline(lobes, rhombic)(v) * width / 0.3,
        Foliage::Needles { length, width, .. } => {
            let mean = 0.5 * (length.0 + length.1);
            0.5 * width / mean.max(1e-6) * (1.0 - 0.7 * v)
        }
        Foliage::Scales { .. } => (std::f32::consts::PI * v).sin() * 0.35,
    }
}

/// The weight of a leaf texture's row `j` of `height` in the leaf's mean colour: its width there.
pub fn leaf_row_weight(sp: &Species, j: u32, height: u32) -> f32 {
    leaf_half_width(sp, (j as f32 + 0.5) / height as f32).max(1e-4)
}

// ----- noise (periodic, integer hashed) -----

fn hash(x: i32, y: i32, seed: u64) -> u32 {
    let mut z =
        seed ^ ((x as u32 as u64) << 32 | y as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 32) as u32
}

fn unit(x: i32, y: i32, seed: u64) -> f32 {
    (hash(x, y, seed) >> 8) as f32 / (1u32 << 24) as f32
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise in -1..1 over `(x, y)` in cells, repeating every `(px, py)` cells.
fn value(x: f32, y: f32, px: i32, py: i32, seed: u64) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(0.0, 1.0, x - x0), smooth(0.0, 1.0, y - y0));
    let at = |dx: i32, dy: i32| {
        unit(
            (x0 as i32 + dx).rem_euclid(px),
            (y0 as i32 + dy).rem_euclid(py),
            seed,
        )
    };
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    (top + (low - top) * fy) * 2.0 - 1.0
}

/// Three octaves of [`value`] over the unit tile with `(nx, ny)` cells at the coarsest, -1..1.
fn fbm(u: f32, v: f32, nx: i32, ny: i32, seed: u64) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.57;
    for o in 0..3 {
        let k = 1 << o;
        sum += amp
            * value(
                u * (nx * k) as f32,
                v * (ny * k) as f32,
                nx * k,
                ny * k,
                seed ^ o as u64,
            );
        amp *= 0.5;
    }
    sum
}

/// The nearest and second nearest jittered point's distance (in cells) and the nearest cell's hash,
/// over `(x, y)` in cells repeating every `(px, py)`.
fn cells(x: f32, y: f32, px: i32, py: i32, seed: u64) -> (f32, f32, u32) {
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let (mut f1, mut f2, mut id) = (f32::MAX, f32::MAX, 0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (i, j) = (cx + dx, cy + dy);
            let (wi, wj) = (i.rem_euclid(px), j.rem_euclid(py));
            let p = [
                i as f32 + unit(wi, wj, seed),
                j as f32 + unit(wi, wj, seed ^ 0x51),
            ];
            let d = ((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt();
            if d < f1 {
                (f2, f1, id) = (f1, d, hash(wi, wj, seed ^ 0xC3));
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2, id)
}

// ----- encoding -----

/// Linear to sRGB byte.
pub fn encode_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

/// sRGB byte to linear.
pub fn decode_srgb(v: u8) -> f32 {
    let s = v as f32 / 255.0;
    if s <= 0.040_45 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// `target` times each texel's `detail`, scaled so that the weighted mean is exactly `target`.
fn calibrated(
    w: u32,
    h: u32,
    detail: &[[f32; 3]],
    target: [f32; 3],
    weight: &dyn Fn(u32) -> f32,
) -> Texture {
    let mut sum = [0f64; 3];
    let mut total = 0f64;
    for (j, row) in detail.chunks_exact(w as usize).enumerate() {
        let wj = f64::from(weight(j as u32));
        total += wj * f64::from(w);
        for t in row {
            for k in 0..3 {
                sum[k] += wj * f64::from(t[k]);
            }
        }
    }
    let gain: [f32; 3] = std::array::from_fn(|k| (total / sum[k].max(1e-9)) as f32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for t in detail {
        for k in 0..3 {
            rgba.push(encode_srgb(target[k] * t[k] * gain[k]));
        }
        rgba.push(255);
    }
    Texture {
        width: w,
        height: h,
        rgba,
    }
}

fn grey(w: u32, h: u32, values: impl Iterator<Item = f32>) -> Texture {
    let rgba = values
        .flat_map(|v| {
            let b = byte(v);
            [b, b, b, 255]
        })
        .collect();
    Texture {
        width: w,
        height: h,
        rgba,
    }
}

fn encode_normal(du: f32, dv: f32) -> [u8; 4] {
    // Green is up the image (decreasing v), so a height rising with v leans it up.
    let n = [-du, dv, 1.0f32];
    let l = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
    [
        byte(0.5 + 0.5 * n[0] / l),
        byte(0.5 + 0.5 * n[1] / l),
        byte(0.5 + 0.5 / l),
        255,
    ]
}

/// The normal map of a height field: `step_u(j)` and `step_v` are the distances between texels in
/// the height's units; `wrap` for tiles.
fn normals(
    w: u32,
    h: u32,
    height: &[f32],
    step_u: &dyn Fn(u32) -> f32,
    step_v: f32,
    wrap: bool,
) -> Texture {
    let index = |i: i64, j: i64| {
        let fold = |x: i64, n: i64| {
            if wrap {
                x.rem_euclid(n)
            } else {
                x.clamp(0, n - 1)
            }
        };
        (fold(j, i64::from(h)) * i64::from(w) + fold(i, i64::from(w))) as usize
    };
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for j in 0..i64::from(h) {
        let su = step_u(j as u32);
        for i in 0..i64::from(w) {
            let du = (height[index(i + 1, j)] - height[index(i - 1, j)]) / (2.0 * su);
            let dv = (height[index(i, j + 1)] - height[index(i, j - 1)]) / (2.0 * step_v);
            rgba.extend_from_slice(&encode_normal(du, dv));
        }
    }
    Texture {
        width: w,
        height: h,
        rgba,
    }
}

// ----- leaves -----

struct LeafTexel {
    vein: f32,
    damage: f32,
    margin: f32,
    mottle: f32,
    grain: f32,
}

fn leaf_texel(sp: &Species, u: f32, v: f32, seed: u64) -> LeafTexel {
    let hw = leaf_half_width(sp, v).max(1e-4);
    // The point on the blade, in leaf lengths.
    let x = (u - 0.5) * 2.0 * hw;
    let edge = (u - 0.5).abs() * 2.0;
    let mottle = fbm(u, v, 5, 7, seed ^ 1);
    let grain = fbm(u, v, 40, 40, seed ^ 2);
    let broad = matches!(sp.foliage, Foliage::Leaves { .. });
    let vein = match sp.foliage {
        Foliage::Leaves { lobes, .. } => {
            let midrib_w = 0.014 * (1.0 - 0.7 * v) + 0.002;
            let midrib = 1.0 - smooth(midrib_w * 0.4, midrib_w, x.abs());
            // Pinnate veins leave the midrib upward and curve toward the tip.
            let spacing = if lobes > 0.0 { 0.5 / lobes } else { 0.11 };
            let s = v - x.abs() * 0.9 - x * x * 1.2;
            let k = (s / spacing).round();
            let d = (s - k * spacing).abs() * 0.74;
            let width = 0.0065 * (1.0 - 0.7 * edge) + 0.0008;
            let start = k * spacing;
            let secondary = if (0.03..0.93).contains(&start) {
                (1.0 - smooth(width * 0.4, width, d)) * (1.0 - smooth(0.85, 1.0, edge))
            } else {
                0.0
            };
            // Fine netted veins.
            let (f1, f2, _) = cells(x * 34.0, v * 34.0, 4096, 4096, seed ^ 3);
            let net = (1.0 - smooth(0.0, 0.16, f2 - f1)) * 0.35;
            midrib.max(secondary * 0.8).max(net)
        }
        // A needle: a midrib groove between two pale lines of pores.
        Foliage::Needles { .. } => {
            let mid = 1.0 - smooth(0.03, 0.12, edge);
            let lines = 1.0 - smooth(0.08, 0.18, (edge - 0.55).abs());
            mid.max(lines * 0.8)
        }
        Foliage::Scales { .. } => 1.0 - smooth(0.05, 0.25, edge),
    };
    // Slight damage: a few small spots, and here and there a browned margin or tip.
    let spot_scale = if broad { 6.0 } else { 3.0 };
    let (f1, _, id) = cells(u * spot_scale, v * spot_scale * 2.0, 64, 64, seed ^ 4);
    let spot = if id.is_multiple_of(9) {
        1.0 - smooth(0.06, 0.2, f1 + 0.05 * grain)
    } else {
        0.0
    };
    let tip = smooth(0.95, 1.0, v + 0.03 * mottle);
    let damage = spot.max(tip * 0.7);
    let margin = if broad {
        smooth(0.78, 1.0, edge + 0.12 * fbm(u, v, 9, 13, seed ^ 5))
    } else {
        0.0
    };
    LeafTexel {
        vein,
        damage,
        margin,
        mottle,
        grain,
    }
}

fn tint(base: [f32; 3], toward: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| base[k] * (1.0 + (toward[k] - 1.0) * t))
}

fn leaf_maps(sp: &Species, side: u32, strength: f32, seed: u64) -> (Surface, Surface, Texture) {
    let (w, h) = (side, side);
    let texels: Vec<LeafTexel> = (0..h)
        .flat_map(|j| (0..w).map(move |i| (i, j)))
        .map(|(i, j)| {
            leaf_texel(
                sp,
                (i as f32 + 0.5) / w as f32,
                (j as f32 + 0.5) / h as f32,
                seed,
            )
        })
        .collect();
    let s = strength.clamp(0.0, 2.0);
    let weight = |j: u32| leaf_row_weight(sp, j, h);
    let colour = |t: &LeafTexel, back: bool| {
        let lum = 1.0 + s * (0.10 * t.mottle + 0.04 * t.grain);
        let mut c = [lum.max(0.1); 3];
        // Veins are paler and yellower, more so from below.
        c = tint(
            c,
            [1.5, 1.35, 1.1],
            t.vein * s * if back { 1.0 } else { 0.7 },
        );
        c = tint(c, [1.6, 1.1, 0.55], t.margin * s * 0.5);
        tint(c, [1.9, 0.75, 0.45], t.damage * s * 0.8)
    };
    let albedo = |back: bool, target: [f32; 3]| {
        let detail: Vec<[f32; 3]> = texels.iter().map(|t| colour(t, back)).collect();
        calibrated(w, h, &detail, target, &weight)
    };
    let relief = 0.0035 * s;
    let step_u =
        |j: u32| 2.0 * leaf_half_width(sp, (j as f32 + 0.5) / h as f32).max(0.02) / w as f32;
    let normal = |back: bool| {
        // Veins sink into the top and stand out below.
        let sign = if back { 1.0 } else { -1.0 };
        let height: Vec<f32> = texels
            .iter()
            .map(|t| relief * (sign * t.vein + 0.15 * t.grain))
            .collect();
        normals(w, h, &height, &step_u, 1.0 / h as f32, false)
    };
    let roughness = |back: bool| {
        let base = if back { 0.75 } else { 0.5 };
        grey(
            w,
            h,
            texels.iter().map(|t| {
                (base + s * (0.08 * t.vein + 0.05 * t.grain + 0.2 * t.damage)).clamp(0.3, 1.0)
            }),
        )
    };
    let front = Surface {
        albedo: albedo(false, sp.leaf_color),
        normal: normal(false),
        roughness: roughness(false),
    };
    let back = Surface {
        albedo: albedo(true, leaf_back_color(sp)),
        normal: normal(true),
        roughness: roughness(true),
    };
    let through: Vec<[f32; 3]> = texels
        .iter()
        .map(|t| {
            let lum = (1.0 + s * (0.10 * t.mottle - 0.5 * t.vein - 0.6 * t.damage)).max(0.05);
            [lum; 3]
        })
        .collect();
    let transmission = calibrated(w, h, &through, leaf_transmission_color(sp), &weight);
    (front, back, transmission)
}

// ----- bark -----

/// One bark texel: colour multiplier, height in tile units, roughness.
fn bark_texel(style: BarkStyle, u: f32, v: f32, s: f32, seed: u64) -> ([f32; 3], f32, f32) {
    let grain = fbm(u, v, 48, 48, seed ^ 11);
    let warp = fbm(u, v, 4, 4, seed ^ 12);
    let blotch = fbm(u, v, 3, 5, seed ^ 13);
    let lum = |m: f32| [m.max(0.05); 3];
    match style {
        // Deep furrows running along the trunk between long ridges.
        BarkStyle::Furrows => {
            let (f1, f2, id) = cells(u * 11.0 + 0.7 * warp, v * 3.0 + 0.4 * grain, 11, 3, seed);
            let ridge = smooth(0.0, 0.35, f2 - f1);
            let tone = ((id >> 8) & 0xff) as f32 / 255.0 - 0.5;
            let c =
                lum(1.0 + s * (0.55 * (ridge - 0.7) + 0.2 * tone + 0.15 * grain + 0.1 * blotch));
            let height = s * (0.03 * ridge + 0.004 * grain - 0.004 * f1);
            (c, height, 0.88 + 0.08 * (1.0 - ridge) * s)
        }
        // Broad plates separated by dark cracks, their colour varying from plate to plate.
        BarkStyle::Plates => {
            let (f1, f2, id) = cells(u * 6.0 + 0.6 * warp, v * 4.0 + 0.6 * blotch, 6, 4, seed);
            let plate = smooth(0.0, 0.12, f2 - f1);
            let tone = ((id >> 8) & 0xff) as f32 / 255.0 - 0.5;
            let m = 1.0 + s * (0.7 * (plate - 0.85) + 0.3 * tone + 0.2 * grain);
            let c = tint(lum(m), [1.25, 0.95, 0.75], s * (tone + 0.5) * plate);
            let height = s * (0.022 * plate + 0.006 * grain - 0.005 * f1);
            (c, height, 0.82 + 0.12 * (1.0 - plate) * s)
        }
        // Small thin flakes, each lifting at its lower edge.
        BarkStyle::Flakes => {
            let y = v * 15.0 + 0.5 * warp;
            let (f1, f2, id) = cells(u * 13.0 + 0.5 * blotch, y, 13, 15, seed);
            let flake = smooth(0.0, 0.18, f2 - f1);
            let tone = ((id >> 8) & 0xff) as f32 / 255.0 - 0.5;
            let c = lum(1.0 + s * (0.45 * (flake - 0.8) + 0.35 * tone + 0.2 * grain));
            let height = s * (0.01 * flake * (1.0 - 0.6 * f1) + 0.003 * grain);
            (c, height, 0.86 + 0.08 * (1.0 - flake) * s)
        }
        // White paper with short dark lenticels across the trunk, thin peeling lines and a few
        // dark rough patches.
        BarkStyle::Birch => {
            let peel = fbm(u, v, 2, 24, seed ^ 14);
            let (cu, cv) = (u * 7.0, v * 22.0);
            let (i, j) = (cu.floor() as i32, cv.floor() as i32);
            let mut lenticel = 0f32;
            for di in -1..=1 {
                let (wi, wj) = ((i + di).rem_euclid(7), j.rem_euclid(22));
                if unit(wi, wj, seed ^ 15) < 0.6 {
                    let cx = (i + di) as f32 + unit(wi, wj, seed ^ 16);
                    let cy = j as f32 + 0.3 + 0.4 * unit(wi, wj, seed ^ 17);
                    let half = 0.2 + 0.5 * unit(wi, wj, seed ^ 18);
                    let d = (((cu - cx) / half).powi(2) + ((cv - cy) / 0.17).powi(2)).sqrt();
                    lenticel = lenticel.max(1.0 - smooth(0.7, 1.0, d + 0.25 * grain));
                }
            }
            let (f1, _, id) = cells(u * 4.0 + 0.5 * warp, v * 3.0 + 0.5 * grain, 4, 3, seed ^ 19);
            let patch = if id.is_multiple_of(5) {
                1.0 - smooth(0.18, 0.36, f1 + 0.1 * grain)
            } else {
                0.0
            };
            let m = 1.0 + s * (0.06 * blotch + 0.05 * grain + 0.07 * peel);
            let mut c = lum(m);
            c = tint(c, [0.22, 0.20, 0.19], (lenticel * s).min(1.0));
            c = tint(c, [0.12, 0.11, 0.11], (patch * s).min(1.0));
            let height = s * (0.003 * peel - 0.006 * lenticel + 0.014 * patch * (1.0 + grain));
            (
                c,
                height,
                (0.6 + s * (0.25 * lenticel + 0.3 * patch)).min(1.0),
            )
        }
        // Thin fibrous bark of a woody shrub stem.
        BarkStyle::Fibres => {
            let fibre = fbm(u + 0.02 * warp, v, 32, 3, seed ^ 20);
            let c = lum(1.0 + s * (0.5 * fibre + 0.15 * grain + 0.1 * blotch));
            (c, s * (0.012 * fibre + 0.002 * grain), 0.9)
        }
    }
}

fn bark_maps(sp: &Species, side: u32, strength: f32, seed: u64) -> Surface {
    let (w, h) = (side, side);
    let s = strength.clamp(0.0, 2.0);
    let (mut colour, mut height, mut rough) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..h {
        for i in 0..w {
            let (c, z, r) = bark_texel(sp.bark, i as f32 / w as f32, j as f32 / h as f32, s, seed);
            colour.push(c);
            height.push(z);
            rough.push(r);
        }
    }
    Surface {
        albedo: calibrated(w, h, &colour, sp.bark_color, &|_| 1.0),
        normal: normals(w, h, &height, &|_| 1.0 / w as f32, 1.0 / h as f32, true),
        roughness: grey(w, h, rough.into_iter()),
    }
}

/// The textures of `sp` for the plant grown from `seed`. Same species and seed, same bytes.
pub fn generate_textures(sp: &Species, seed: u64) -> PlantTextures {
    let seed = seed ^ crate::fnv(sp.name) ^ 0x7E87;
    let t = sp.texture;
    let (leaf_front, leaf_back, leaf_transmission) =
        leaf_maps(sp, texture_side(t.leaf_px), t.leaf_strength, seed ^ 0x1EAF);
    let bark = bark_maps(sp, texture_side(t.bark_px), t.bark_strength, seed ^ 0xBA2C);
    PlantTextures {
        leaf_front,
        leaf_back,
        leaf_transmission,
        bark,
    }
}

#[cfg(test)]
mod tests;
