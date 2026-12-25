//! Plant species generator (`.agents/CLADE_PLAN.md`, section 6): deterministic CPU growth of a
//! plant into the Clade instanced source ([`helio_clade_format::source::PlantSource`]).
//!
//! A plant is a **skeleton** (trunk and branches swept as bark cones, one prototype placed once)
//! and **twigs** (a stem with its leaves, needles, scale leaves or flowers, a few prototypes per
//! species placed thousands of times). Leaves are their own meshes placed inside the twig
//! prototypes, the structure plant libraries author, so the cook sees what it sees in a scanned
//! asset: cluster prototypes with nested leaf instances.
//!
//! Growth models:
//!
//! - **whorled** ([`Growth::Whorled`], conifers): a monopodial stem with whorls of branches, a
//!   branch angle, droop and upturned tips, and hanging second-order branchlets (a parametric model
//!   in the manner of Weber and Penn 1995);
//! - **colonised** ([`Growth::Colonised`], broadleaves and shrubs): branches grow toward attractor
//!   points that fill the crown envelope (space colonisation, Runions et al. 2007), with a
//!   gravity weight; radii follow the pipe model and are scaled to the preset's trunk radius.
//!
//! The leaf area is a parameter: twigs are placed densely, then thinned in a fixed order to the
//! preset's leaf area index (one-sided leaf area over the crown's ground projection).
//!
//! Same preset and seed, same bytes ([`generate`] is deterministic).

pub mod geom;
pub mod species;
pub mod textures;

use geom::*;
use helio_clade_format::source::{
    Affine, MaterialRole, Piece, Placement, PlantSource, Prototype, SourceMaterial, SourceMesh,
    IDENTITY,
};
pub use species::{preset, Preset, PRESETS};
pub use textures::{generate_textures, PlantTextures, Texture, TextureSettings};

/// The crown's outline: radius share at a share `t` of the crown's height (0 its base, 1 the top).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Envelope {
    /// Narrow cone (spruce).
    Cone,
    /// Flat irregular top (pine).
    Umbrella,
    /// Broad dome (oak).
    Dome,
    /// Narrow egg, widest low (birch).
    Ovoid,
    /// Rounded mound from the ground (heather).
    Mound,
}

impl Envelope {
    pub fn radius_share(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let ellipse =
            |centre: f32, half: f32| (1.0 - ((t - centre) / half).powi(2)).max(0.0).sqrt();
        match self {
            Envelope::Cone => (1.0 - t).powf(0.9).max(0.02),
            Envelope::Umbrella => ellipse(0.6, 0.62),
            Envelope::Dome => ellipse(0.42, 0.6),
            Envelope::Ovoid => ellipse(0.38, 0.64),
            Envelope::Mound => ellipse(0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whorled {
    /// Metres between whorls.
    pub whorl_spacing: f32,
    pub branches_per_whorl: (u32, u32),
    /// First-order branch angle from the stem, degrees.
    pub branch_angle: f32,
    /// How far a branch bends down over its length (radians at the tip).
    pub droop: f32,
    /// How far the last third turns back up (radians).
    pub tip_upturn: f32,
    /// Metres between second-order branchlets along a branch (0: none).
    pub branchlet_spacing: f32,
    /// Branchlet length over the remaining branch length.
    pub branchlet_share: f32,
    /// Branchlets hang by this angle below the branch, radians.
    pub branchlet_hang: f32,
    /// Noise on branch angle and length (share).
    pub irregularity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colonised {
    pub attractors: u32,
    /// Growth step, metres.
    pub step: f32,
    /// Influence and kill distances in steps.
    pub influence: f32,
    pub kill: f32,
    /// Weight of straight down in each growth direction (pendulous twigs).
    pub gravity: f32,
    /// Weight of straight up.
    pub phototropism: f32,
    /// Stems rising from the ground (1: a tree's trunk).
    pub stems: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Growth {
    Whorled(Whorled),
    Colonised(Colonised),
}

/// What a twig carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Foliage {
    /// Flat leaves on petioles along the stem; `lobes` 0 for an entire leaf; `rhombic` for a
    /// triangular-rhombic blade; `tip_cluster` gathers leaves toward the tip.
    Leaves {
        per_twig: (u32, u32),
        length: (f32, f32),
        width: f32,
        lobes: f32,
        rhombic: bool,
        petiole: f32,
        tip_cluster: f32,
    },
    /// Needles all along the shoot (spruce) or as a brush on its last part (pine).
    /// `pointed`: each needle is one triangle instead of a two-triangle blade of the same area.
    Needles {
        per_metre: f32,
        length: (f32, f32),
        width: f32,
        angle: f32,
        brush: f32,
        pointed: bool,
    },
    /// Scale leaves in four rows (heather), with flower racemes on a share of the shoots.
    Scales {
        per_metre: f32,
        length: f32,
        flower_share: f32,
    },
}

/// How a species' bark looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarkStyle {
    /// Deep lengthwise furrows (oak).
    Furrows,
    /// Broad plates (pine).
    Plates,
    /// Small thin flakes (spruce).
    Flakes,
    /// White with dark lenticels (birch).
    Birch,
    /// Thin fibres (heather).
    Fibres,
}

/// Everything a species is generated from.
#[derive(Clone, Debug, PartialEq)]
pub struct Species {
    pub name: &'static str,
    pub height: f32,
    /// Crown base over the height.
    pub crown_base: f32,
    pub crown_radius: f32,
    pub envelope: Envelope,
    pub growth: Growth,
    /// Trunk radius at the base, metres.
    pub trunk_radius: f32,
    pub tip_radius: f32,
    pub twig_length: (f32, f32),
    /// Metres between twig attachments along branches (before thinning).
    pub twig_spacing: f32,
    pub foliage: Foliage,
    /// One-sided leaf area over the crown's ground projection.
    pub leaf_area_index: f32,
    pub bark_color: [f32; 3],
    pub leaf_color: [f32; 3],
    pub flower_color: [f32; 3],
    /// Light a leaf passes over what it reflects (transmittance over reflectance), 0 to 1.
    pub leaf_transmission: f32,
    pub bark: BarkStyle,
    pub texture: TextureSettings,
    /// Twig prototypes generated.
    pub twig_prototypes: u32,
    /// The width under which this plant's twigs are thinned, as a share of the project's setting
    /// (one of `helio_clade_format::thinning::TWIG_PX`), saved in the plant's edit layer. `None`: the
    /// cook's choice.
    pub twig_px: Option<f32>,
}

/// What a generated plant measures (`.agents/CLADE_PLAN.md` 6.3).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Metrics {
    pub height: f32,
    pub crown_base: f32,
    pub crown_radius: f32,
    /// Crown width at 25, 50 and 75% of the crown's height over its largest width.
    pub shape_index: [f32; 3],
    pub leaf_area_index: f32,
    pub drawn_triangles: u64,
    pub stored_triangles: u64,
    pub twigs: u32,
}

const BARK: u32 = 0;
const LEAF: u32 = 1;
const FLOWER: u32 = 2;

/// A skeleton segment.
#[derive(Clone, Copy, Debug)]
struct Seg {
    a: V3,
    b: V3,
    ra: f32,
    rb: f32,
}

/// A twig attachment: where, which way, how large (before thinning).
#[derive(Clone, Copy, Debug)]
struct Attach {
    at: V3,
    dir: V3,
    size: f32,
}

fn sides_for(r: f32) -> u32 {
    if r > 0.12 {
        12
    } else if r > 0.04 {
        8
    } else if r > 0.012 {
        5
    } else {
        3
    }
}

fn grow_whorled(
    sp: &Species,
    w: &Whorled,
    reach_scale: f32,
    rng: &mut Rng,
) -> (Vec<Seg>, Vec<Attach>) {
    let (h, cb) = (sp.height, sp.height * sp.crown_base);
    let mut segs = Vec::new();
    let mut attach = Vec::new();
    // The stem: gentle sway, linear taper.
    let stem_r = |y: f32| {
        sp.tip_radius + (sp.trunk_radius - sp.tip_radius) * (1.0 - y / h).max(0.0).powf(1.2)
    };
    let steps = (h / 0.5).ceil() as u32;
    let sway = [
        rng.range(-1.0, 1.0) * 0.004 * h,
        rng.range(-1.0, 1.0) * 0.004 * h,
    ];
    let stem_at = |y: f32| {
        [
            sway[0] * (y / h * 3.1).sin(),
            y,
            sway[1] * (y / h * 2.3).sin(),
        ]
    };
    for i in 0..steps {
        let (y0, y1) = (
            i as f32 * h / steps as f32,
            (i + 1) as f32 * h / steps as f32,
        );
        segs.push(Seg {
            a: stem_at(y0),
            b: stem_at(y1),
            ra: stem_r(y0),
            rb: stem_r(y1),
        });
    }
    let mut y = cb;
    let mut whorl = 0u32;
    while y < h - 0.25 {
        let t = (y - cb) / (h - cb).max(1e-3);
        let n = w.branches_per_whorl.0
            + (rng.next_u64() % (w.branches_per_whorl.1 - w.branches_per_whorl.0 + 1) as u64)
                as u32;
        let az0 = whorl as f32 * 2.399 + rng.range(0.0, 1.0);
        for k in 0..n {
            let az = az0 + k as f32 / n as f32 * std::f32::consts::TAU + rng.range(-0.25, 0.25);
            let angle = rng.vary(w.branch_angle, w.irregularity * 0.5).to_radians();
            // The length whose drooping reach is the envelope's radius.
            let reach = (angle.sin() * (0.5 * w.droop).cos()).max(0.3);
            let length = rng
                .vary(
                    reach_scale * sp.crown_radius * sp.envelope.radius_share(t) / reach,
                    w.irregularity,
                )
                .max(0.15);
            let out = [az.cos(), 0.0, az.sin()];
            let mut dir = norm(add(scale(out, angle.sin()), [0.0, angle.cos(), 0.0]));
            let mut p = stem_at(y);
            let segments = ((length / 0.25).ceil() as u32).clamp(3, 24);
            let r0 = (stem_r(y) * 0.35).min(0.12).max(sp.tip_radius * 1.5);
            let mut walked = 0.0;
            let mut next_branchlet = w.branchlet_spacing * 0.5;
            let mut next_twig = 0.0f32;
            for s in 0..segments {
                let f = s as f32 / segments as f32;
                let bend = -w.droop / segments as f32
                    + if f > 0.66 {
                        w.tip_upturn * 3.0 / segments as f32
                    } else {
                        0.0
                    };
                let side = norm(cross(dir, [0.0, 1.0, 0.0]));
                dir = norm(rotate(dir, side, -bend));
                let seg = length / segments as f32;
                // The crown's top is the height: a branch reaching it turns level (its twigs reach the rest).
                if p[1] > h - sp.twig_length.1 && dir[1] > 0.0 {
                    dir = norm([dir[0], 0.0, dir[2]]);
                }
                let q = add(p, scale(dir, seg));
                let (ra, rb) = (
                    r0 + (sp.tip_radius - r0) * f,
                    r0 + (sp.tip_radius - r0) * (f + 1.0 / segments as f32),
                );
                segs.push(Seg { a: p, b: q, ra, rb });
                // Branchlets hang to both sides of the branch.
                while w.branchlet_spacing > 0.0 && walked + seg > next_branchlet {
                    let at = add(p, scale(dir, next_branchlet - walked));
                    let remaining = length - next_branchlet;
                    let bl = rng
                        .vary(remaining * w.branchlet_share, w.irregularity)
                        .max(0.08);
                    let lr = if ((next_branchlet / w.branchlet_spacing) as u32).is_multiple_of(2) {
                        1.0
                    } else {
                        -1.0
                    };
                    let bdir = norm(add(
                        add(scale(dir, 0.55), scale(side, lr * 0.75)),
                        [0.0, -w.branchlet_hang.sin(), 0.0],
                    ));
                    let bq = add(at, scale(bdir, bl));
                    segs.push(Seg {
                        a: at,
                        b: bq,
                        ra: rb * 0.5,
                        rb: sp.tip_radius,
                    });
                    let mut u = 0.0;
                    while u < bl {
                        attach.push(Attach {
                            at: add(at, scale(bdir, u)),
                            dir: norm(add(bdir, [0.0, -0.2, 0.0])),
                            size: rng.range(0.8, 1.1),
                        });
                        u += sp.twig_spacing;
                    }
                    next_branchlet += w.branchlet_spacing;
                }
                while walked + seg > next_twig {
                    let at = add(p, scale(dir, next_twig - walked));
                    let lr = if ((next_twig / sp.twig_spacing) as u32).is_multiple_of(2) {
                        1.0
                    } else {
                        -1.0
                    };
                    attach.push(Attach {
                        at,
                        dir: norm(add(dir, scale(side, lr * 0.6))),
                        size: rng.range(0.85, 1.15),
                    });
                    next_twig += sp.twig_spacing;
                }
                walked += seg;
                p = q;
            }
            // The leader's tuft.
            attach.push(Attach {
                at: p,
                dir,
                size: 1.2,
            });
        }
        y += rng.vary(w.whorl_spacing, 0.15);
        whorl += 1;
    }
    // The top of the stem.
    for i in 0..6 {
        attach.push(Attach {
            at: stem_at(h - 0.1 * i as f32),
            dir: norm([rng.range(-0.3, 0.3), 1.0, rng.range(-0.3, 0.3)]),
            size: 1.0,
        });
    }
    (segs, attach)
}

fn grow_colonised(
    sp: &Species,
    c: &Colonised,
    reach_scale: f32,
    rng: &mut Rng,
) -> (Vec<Seg>, Vec<Attach>) {
    let (h, cb) = (sp.height, sp.height * sp.crown_base);
    // Branches end below the height by about a twig, which reaches the rest.
    let top = h - 0.6 * sp.twig_length.1;
    // Attractors fill the envelope.
    let mut points: Vec<V3> = Vec::with_capacity(c.attractors as usize);
    while points.len() < c.attractors as usize {
        let t = rng.f();
        let r = reach_scale * sp.crown_radius * sp.envelope.radius_share(t);
        let (a, d) = (rng.range(0.0, std::f32::consts::TAU), rng.f().sqrt() * r);
        if r > 0.0 {
            points.push([a.cos() * d, cb + t * (top - cb), a.sin() * d]);
        }
    }
    struct Node {
        p: V3,
        parent: usize,
        children: u32,
    }
    let mut nodes: Vec<Node> = Vec::new();
    // Stems: a tree's trunk rises straight to the crown base; a shrub's stems fan out from the base.
    for s in 0..c.stems {
        let base = if c.stems == 1 {
            [0.0, 0.0, 0.0]
        } else {
            let a = s as f32 * 2.399;
            let d = rng.range(0.0, sp.crown_radius * 0.15);
            [a.cos() * d, 0.0, a.sin() * d]
        };
        nodes.push(Node {
            p: base,
            parent: usize::MAX,
            children: 0,
        });
        if c.stems == 1 {
            let mut y = c.step;
            while y < cb + c.step {
                let parent = nodes.len() - 1;
                nodes[parent].children += 1;
                nodes.push(Node {
                    p: [rng.range(-0.02, 0.02), y, rng.range(-0.02, 0.02)],
                    parent,
                    children: 0,
                });
                y += c.step;
            }
        }
    }
    let (di, dk) = (c.influence * c.step, c.kill * c.step);
    let cell = di;
    let mut alive = vec![true; points.len()];
    for _ in 0..600 {
        // A grid over nodes for the nearest-node search.
        let key = |p: V3| {
            [
                (p[0] / cell).floor() as i32,
                (p[1] / cell).floor() as i32,
                (p[2] / cell).floor() as i32,
            ]
        };
        let mut grid: std::collections::HashMap<[i32; 3], Vec<usize>> =
            std::collections::HashMap::new();
        for (i, n) in nodes.iter().enumerate() {
            grid.entry(key(n.p)).or_default().push(i);
        }
        let mut pull: std::collections::BTreeMap<usize, (V3, u32)> =
            std::collections::BTreeMap::new();
        for (pi, p) in points.iter().enumerate() {
            if !alive[pi] {
                continue;
            }
            let k = key(*p);
            let mut best = (di, usize::MAX);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(list) = grid.get(&[k[0] + dx, k[1] + dy, k[2] + dz]) {
                            for &ni in list {
                                let d = len(sub(*p, nodes[ni].p));
                                if d < best.0 {
                                    best = (d, ni);
                                }
                            }
                        }
                    }
                }
            }
            if best.1 != usize::MAX {
                let e = pull.entry(best.1).or_insert(([0.0; 3], 0));
                e.0 = add(e.0, norm(sub(*p, nodes[best.1].p)));
                e.1 += 1;
            }
        }
        if pull.is_empty() {
            // Nothing in reach: the stems' tips grow up until they reach the crown.
            let tips: Vec<usize> = (0..nodes.len())
                .filter(|&i| nodes[i].children == 0)
                .collect();
            if tips.iter().all(|&i| nodes[i].p[1] > top) || alive.iter().all(|a| !a) {
                break;
            }
            for i in tips {
                let p = add(nodes[i].p, [0.0, c.step, 0.0]);
                nodes[i].children += 1;
                nodes.push(Node {
                    p,
                    parent: i,
                    children: 0,
                });
            }
            continue;
        }
        let start = nodes.len();
        for (ni, (dir, _)) in pull {
            let d = norm(add(
                add(norm(dir), [0.0, -c.gravity, 0.0]),
                [0.0, c.phototropism, 0.0],
            ));
            let p = add(nodes[ni].p, scale(d, c.step));
            nodes[ni].children += 1;
            nodes.push(Node {
                p,
                parent: ni,
                children: 0,
            });
        }
        for (pi, p) in points.iter().enumerate() {
            if alive[pi] && nodes[start..].iter().any(|n| len(sub(*p, n.p)) < dk) {
                alive[pi] = false;
            }
        }
        if alive.iter().all(|a| !a) {
            break;
        }
    }
    // Pipe-model radii from the tips down, then scaled so the base matches the preset.
    let mut r = vec![0f32; nodes.len()];
    for i in (0..nodes.len()).rev() {
        if nodes[i].children == 0 {
            r[i] = sp.tip_radius;
        }
        let ri = r[i];
        let parent = nodes[i].parent;
        if parent != usize::MAX {
            r[parent] = (r[parent].powf(2.5) + ri.powf(2.5)).powf(0.4);
        }
    }
    let base_r = (0..nodes.len())
        .filter(|&i| nodes[i].parent == usize::MAX)
        .map(|i| r[i])
        .fold(0.0, f32::max)
        .max(1e-6);
    let k = ((sp.trunk_radius - sp.tip_radius) / (base_r - sp.tip_radius).max(1e-6)).max(0.0);
    for v in r.iter_mut() {
        *v = sp.tip_radius + (*v - sp.tip_radius) * k;
    }
    let mut segs = Vec::new();
    let mut attach = Vec::new();
    for i in 0..nodes.len() {
        let parent = nodes[i].parent;
        if parent == usize::MAX {
            continue;
        }
        segs.push(Seg {
            a: nodes[parent].p,
            b: nodes[i].p,
            ra: r[i].max(r[parent].min(r[i] * 1.6)),
            rb: r[i],
        });
        // Twigs on the thin branches: at every node near the tips and along their segments.
        if r[i] < sp.tip_radius * 4.0 && nodes[i].p[1] > cb * 0.9 {
            let dir = norm(sub(nodes[i].p, nodes[parent].p));
            let n = (c.step / sp.twig_spacing).round().max(1.0) as u32;
            for s in 0..n {
                let at = lerp(nodes[parent].p, nodes[i].p, (s as f32 + 0.5) / n as f32);
                let side = rotate(
                    perpendicular(dir),
                    dir,
                    rng.range(0.0, std::f32::consts::TAU),
                );
                let tdir = norm(add(
                    add(dir, scale(side, 0.8)),
                    [0.0, -c.gravity * 1.5, 0.0],
                ));
                attach.push(Attach {
                    at,
                    dir: tdir,
                    size: rng.range(0.8, 1.15),
                });
            }
        }
    }
    (segs, attach)
}

/// The cosine of the sharpest turn one tube takes (60 degrees). Past it the ring between two segments
/// folds triangles inward, so the branch starts a new tube there.
const SHARPEST_TURN: f32 = 0.5;

/// The skeleton's mesh: the segments joined into tubes, every end closed but the stems' bases on the
/// ground (`.agents/CLADE_PLAN.md` 6.3, a manifold skeleton).
fn skeleton(segs: &[Seg]) -> SourceMesh {
    struct Run {
        sides: u32,
        points: Vec<(V3, f32)>,
        dir: V3,
    }
    // Points within 10 micrometres are one.
    let key = |p: V3| p.map(|v| (v * 1e5).round() as i32);
    let starts: std::collections::HashSet<[i32; 3]> = segs.iter().map(|s| key(s.a)).collect();
    let mut seen: std::collections::HashSet<([i32; 3], [i32; 3])> =
        std::collections::HashSet::new();
    let mut open: std::collections::HashMap<[i32; 3], usize> = std::collections::HashMap::new();
    let mut runs: Vec<Run> = Vec::new();
    for s in segs {
        // Space colonisation grows the same node again while the same attractors pull: one tube is
        // enough (two in one place share every edge).
        if !seen.insert((key(s.a), key(s.b))) {
            continue;
        }
        let dir = norm(sub(s.b, s.a));
        let sides = sides_for(s.ra);
        // A segment that starts where an earlier one ends, with that end's radius and side count,
        // continues its tube (the first such segment: a fork's other children start tubes of their own).
        let continued = open.remove(&key(s.a)).filter(|&i| {
            let run = &runs[i];
            let radius = run.points[run.points.len() - 1].1;
            run.sides == sides
                && (radius - s.ra).abs() <= 1e-6 * s.ra.max(1e-6)
                && dot(run.dir, dir) >= SHARPEST_TURN
        });
        let i = continued.unwrap_or_else(|| {
            runs.push(Run {
                sides,
                points: vec![(s.a, s.ra)],
                dir,
            });
            runs.len() - 1
        });
        runs[i].points.push((s.b, s.rb));
        runs[i].dir = dir;
        open.entry(key(s.b)).or_insert(i);
    }
    let mut mesh = MeshBuilder::default();
    for run in &runs {
        let (base, end) = (run.points[0].0, run.points[run.points.len() - 1].0);
        let first = norm(sub(run.points[1].0, base));
        // Stems stand on the ground (y exactly 0) and are open there; a run nothing starts from is a tip.
        mesh.tube(
            &run.points,
            perpendicular(first),
            run.sides,
            base[1] != 0.0,
            !starts.contains(&key(end)),
            BARK,
        );
    }
    mesh.mesh
}

/// A twig's transform, kept above the ground: one that would reach below it grows upward instead,
/// and is raised by whatever still shows below. `points` are the twig's vertices in its own space,
/// `reach` the furthest of them from its origin.
fn rest_on_ground(at: V3, dir: V3, roll: f32, size: f32, points: &[V3], reach: f32) -> Affine {
    let grown = frame(at, dir, roll, size);
    let lowest = |m: &Affine| {
        points
            .iter()
            .map(|&p| apply(m, p)[1])
            .fold(f32::MAX, f32::min)
    };
    if at[1] - reach * size >= 0.0 || lowest(&grown) >= 0.0 {
        return grown;
    }
    let mut raised = frame(at, [dir[0], dir[1].abs(), dir[2]], roll, size);
    raised[1][3] -= lowest(&raised).min(0.0);
    raised
}

/// The leaf outline (half-width over length at `t`).
pub(crate) fn leaf_outline(lobes: f32, rhombic: bool) -> impl Fn(f32) -> f32 {
    move |t: f32| {
        let base = if rhombic {
            (if t < 0.3 { t / 0.3 } else { (1.0 - t) / 0.7 }) * 0.42
        } else {
            (std::f32::consts::PI * t).sin().powf(0.75) * 0.3
        };
        let lobe = if lobes > 0.0 {
            0.72 + 0.28 * (std::f32::consts::TAU * lobes * t).cos().abs()
        } else {
            1.0
        };
        (base * lobe).max(0.0)
    }
}

/// The twig prototypes: per prototype a stem mesh and leaf meshes placed along it. Returns the
/// meshes (appended to `meshes`) and each prototype's pieces, with the prototype's length.
fn twig_prototypes(
    sp: &Species,
    rng: &mut Rng,
    meshes: &mut Vec<SourceMesh>,
) -> Vec<(Prototype, f32)> {
    // Shared leaf meshes (three shapes) for leafy species.
    let leaf_meshes: Vec<u32> = match sp.foliage {
        Foliage::Leaves {
            length,
            width,
            lobes,
            rhombic,
            ..
        } => (0..3)
            .map(|i| {
                let mut b = MeshBuilder::default();
                let l = length.0 + (length.1 - length.0) * i as f32 / 2.0;
                let outline = leaf_outline(lobes, rhombic);
                let w = width / 0.3;
                // Flat (no fold): a folded leaf simplified in its plane keeps its summed coverage but not
                // its coverage from each side, and the plant drifts in area (CLADE_PLAN, M8).
                b.leaf(l, &move |t| outline(t) * w, 8, 0.0, LEAF);
                meshes.push(b.mesh);
                meshes.len() as u32 - 1
            })
            .collect(),
        Foliage::Needles {
            length,
            width,
            pointed,
            ..
        } => (0..3)
            .map(|i| {
                let mut b = MeshBuilder::default();
                b.needle(
                    length.0 + (length.1 - length.0) * i as f32 / 2.0,
                    width,
                    pointed,
                    LEAF,
                );
                meshes.push(b.mesh);
                meshes.len() as u32 - 1
            })
            .collect(),
        Foliage::Scales { length, .. } => {
            let mut b = MeshBuilder::default();
            b.leaf(
                length,
                &|t| (std::f32::consts::PI * t).sin() * 0.35,
                2,
                0.0,
                LEAF,
            );
            meshes.push(b.mesh);
            let mut f = MeshBuilder::default();
            f.blob([0.0, 0.0, 0.0], 0.0022, FLOWER);
            meshes.push(f.mesh);
            vec![meshes.len() as u32 - 2, meshes.len() as u32 - 1]
        }
    };
    (0..sp.twig_prototypes)
        .map(|i| {
            let length = rng.range(sp.twig_length.0, sp.twig_length.1);
            let mut stem = MeshBuilder::default();
            let bend = rng.range(-0.25, 0.25);
            let stem_pts: Vec<V3> = (0..=4)
                .map(|s| {
                    let t = s as f32 / 4.0;
                    [bend * length * t * t * 0.3, length * t, 0.0]
                })
                .collect();
            let r0 = sp.tip_radius.min(0.004);
            // One closed tube to a point.
            let points: Vec<(V3, f32)> = stem_pts
                .iter()
                .enumerate()
                .map(|(s, &p)| (p, r0 * (1.0 - s as f32 * 0.2)))
                .collect();
            stem.tube(&points, [1.0, 0.0, 0.0], 3, true, true, BARK);
            meshes.push(stem.mesh);
            let mut pieces = vec![Piece {
                mesh: meshes.len() as u32 - 1,
                transform: IDENTITY,
            }];
            let stem_at = |t: f32| [bend * length * t * t * 0.3, length * t, 0.0];
            match sp.foliage {
                Foliage::Leaves {
                    per_twig,
                    petiole,
                    tip_cluster,
                    ..
                } => {
                    let n =
                        per_twig.0 + (rng.next_u64() % (per_twig.1 - per_twig.0 + 1) as u64) as u32;
                    for k in 0..n {
                        let t = (0.25 + 0.75 * (k as f32 + 0.5) / n as f32)
                            .powf(1.0 - tip_cluster * 0.7);
                        let roll = k as f32 * 2.4 + rng.range(-0.3, 0.3);
                        let out = [roll.cos(), 0.0, roll.sin()];
                        // Leaf blade: out from the stem and forward, its face turned up toward the light.
                        let dir = norm(add(scale(out, 0.8), [0.0, 0.6, 0.0]));
                        let at = add(stem_at(t), scale(dir, petiole));
                        let y = dir;
                        let up = [0.0, 1.0, 0.0];
                        let x = norm(cross(y, up));
                        let x = if len(x) < 0.5 { perpendicular(y) } else { x };
                        let x = rotate(x, y, rng.range(-0.4, 0.4));
                        let z = cross(x, y);
                        let s = rng.range(0.85, 1.15);
                        let m: Affine = [
                            [x[0] * s, y[0] * s, z[0] * s, at[0]],
                            [x[1] * s, y[1] * s, z[1] * s, at[1]],
                            [x[2] * s, y[2] * s, z[2] * s, at[2]],
                        ];
                        pieces.push(Piece {
                            mesh: leaf_meshes[(k + i) as usize % leaf_meshes.len()],
                            transform: m,
                        });
                    }
                }
                Foliage::Needles {
                    per_metre,
                    angle,
                    brush,
                    ..
                } => {
                    let n = (per_metre * length).round().max(4.0) as u32;
                    for k in 0..n {
                        let t = (1.0 - brush) + brush * (k as f32 + 0.5) / n as f32;
                        let roll = k as f32 * 2.399;
                        let out = [roll.cos(), 0.0, roll.sin()];
                        let a = rng.vary(angle, 0.15).to_radians();
                        let dir = norm(add(scale(out, a.sin()), [0.0, a.cos(), 0.0]));
                        pieces.push(Piece {
                            mesh: leaf_meshes[k as usize % leaf_meshes.len()],
                            transform: frame(stem_at(t), dir, roll, rng.range(0.85, 1.1)),
                        });
                    }
                }
                Foliage::Scales {
                    per_metre,
                    flower_share,
                    ..
                } => {
                    let n = (per_metre * length).round().max(4.0) as u32;
                    let flowering = (i as f32 + 0.5) / sp.twig_prototypes as f32 <= flower_share;
                    for k in 0..n {
                        let t = 0.1 + 0.9 * (k as f32 + 0.5) / n as f32;
                        let roll =
                            (k % 4) as f32 * std::f32::consts::FRAC_PI_2 + (k / 4) as f32 * 0.3;
                        let out = [roll.cos(), 0.0, roll.sin()];
                        let dir = norm(add(scale(out, 0.45), [0.0, 1.0, 0.0]));
                        let flower = flowering && t > 0.45 && k % 2 == 0;
                        let mesh = if flower {
                            leaf_meshes[1]
                        } else {
                            leaf_meshes[0]
                        };
                        let at = if flower {
                            add(stem_at(t), scale(out, 0.003))
                        } else {
                            stem_at(t)
                        };
                        pieces.push(Piece {
                            mesh,
                            transform: frame(at, dir, roll, 1.0),
                        });
                    }
                }
            }
            (Prototype { pieces }, length)
        })
        .collect()
}

/// Generates `sp` from `seed` into the instanced source.
pub fn generate(sp: &Species, seed: u64) -> PlantSource {
    let mut rng = Rng::new(seed ^ fnv(sp.name));
    // Grown twice from the same draws: the second time with branch reach scaled so the crown
    // radius as grown (the twigs' reach included) is the preset's.
    let grow = |scale: f32, rng: &mut Rng| match &sp.growth {
        Growth::Whorled(w) => grow_whorled(sp, w, scale, rng),
        Growth::Colonised(c) => grow_colonised(sp, c, scale, rng),
    };
    let first = grow(1.0, &mut rng.clone());
    let scale = (sp.crown_radius / grown_crown_radius(sp, &first.1)).clamp(0.6, 1.6);
    let (segs, attach) = grow(scale, &mut rng);
    let mut materials = vec![
        SourceMaterial {
            name: format!("{}_bark", sp.name),
            role: MaterialRole::Solid,
            albedo: String::new(),
            base_color: sp.bark_color,
            alpha_cutoff: None,
            two_sided: false,
            opacity: None,
        },
        SourceMaterial {
            name: format!("{}_leaf", sp.name),
            role: MaterialRole::Foliage,
            albedo: String::new(),
            base_color: sp.leaf_color,
            alpha_cutoff: None,
            two_sided: true,
            opacity: None,
        },
    ];
    if matches!(sp.foliage, Foliage::Scales { .. }) {
        materials.push(SourceMaterial {
            name: format!("{}_flower", sp.name),
            role: MaterialRole::Foliage,
            albedo: String::new(),
            base_color: sp.flower_color,
            alpha_cutoff: None,
            two_sided: true,
            opacity: None,
        });
    }
    let mut meshes = vec![skeleton(&segs)];
    let twigs = twig_prototypes(sp, &mut rng, &mut meshes);
    let mut prototypes = vec![Prototype {
        pieces: vec![Piece {
            mesh: 0,
            transform: IDENTITY,
        }],
    }];
    let first_twig = prototypes.len() as u32;
    let twig_area: Vec<f32> = twigs
        .iter()
        .map(|(p, _)| {
            p.pieces
                .iter()
                .map(|pc| {
                    let m = &meshes[pc.mesh as usize];
                    let s = max_scale(&pc.transform);
                    (area(m, LEAF) + area(m, FLOWER)) * s * s
                })
                .sum()
        })
        .collect();
    prototypes.extend(twigs.iter().map(|(p, _)| p.clone()));
    // Each twig's vertices in its own space, and the furthest from its origin.
    let twig_points: Vec<(Vec<V3>, f32)> = twigs
        .iter()
        .map(|(p, _)| {
            let points: Vec<V3> = p
                .pieces
                .iter()
                .flat_map(|pc| {
                    meshes[pc.mesh as usize]
                        .vertices
                        .iter()
                        .map(move |v| apply(&pc.transform, v.position))
                })
                .collect();
            let reach = points.iter().map(|&p| len(p)).fold(0.0, f32::max);
            (points, reach)
        })
        .collect();
    // Every attachment a twig, then thinned in a fixed order to the leaf area index.
    let mut candidates: Vec<(u64, Placement, f32)> = attach
        .iter()
        .map(|a| {
            let k = (rng.next_u64() % twigs.len() as u64) as u32;
            let s = a.size * rng.range(0.9, 1.1);
            let order = rng.next_u64();
            let (points, reach) = &twig_points[k as usize];
            let transform = rest_on_ground(
                a.at,
                a.dir,
                rng.range(0.0, std::f32::consts::TAU),
                s,
                points,
                *reach,
            );
            (
                order,
                Placement {
                    prototype: first_twig + k,
                    transform,
                },
                twig_area[k as usize] * s * s,
            )
        })
        .collect();
    candidates.sort_by_key(|c| c.0);
    // The crown as grown (the 99th percentile of the attachments' distance from the axis, plus half
    // a twig): the leaf area index is measured against the crown the plant has.
    let crown_radius = grown_crown_radius(sp, &attach);
    let crown_area = std::f32::consts::PI * crown_radius * crown_radius;
    let target = sp.leaf_area_index * crown_area;
    let mut placements = vec![Placement {
        prototype: 0,
        transform: IDENTITY,
    }];
    let mut leaf = 0.0;
    for (_, p, a) in candidates {
        if leaf >= target {
            break;
        }
        leaf += a;
        placements.push(p);
    }
    PlantSource {
        materials,
        meshes,
        prototypes,
        placements,
    }
}

/// The crown radius as grown: the 99th percentile of the distance from the axis of each twig's
/// point three quarters along it.
fn grown_crown_radius(sp: &Species, attach: &[Attach]) -> f32 {
    let reach = 0.75 * 0.5 * (sp.twig_length.0 + sp.twig_length.1);
    let mut radial: Vec<f32> = attach
        .iter()
        .map(|a| {
            let p = add(a.at, scale(a.dir, reach * a.size));
            (p[0] * p[0] + p[2] * p[2]).sqrt()
        })
        .collect();
    if radial.is_empty() {
        return sp.crown_radius;
    }
    let k = ((radial.len() - 1) as f32 * 0.99) as usize;
    *radial.select_nth_unstable_by(k, f32::total_cmp).1
}

fn fnv(s: &str) -> u64 {
    helio_clade_format::fnv1a64(s.as_bytes())
}

/// Measures a generated plant (6.3): the crown from its foliage, the leaf area from its leaves.
pub fn measure(src: &PlantSource) -> Metrics {
    let foliage: Vec<bool> = src
        .materials
        .iter()
        .map(|m| m.role == MaterialRole::Foliage)
        .collect();
    let mut m = Metrics {
        drawn_triangles: src.drawn_triangles(),
        stored_triangles: src.stored_triangles(),
        ..Metrics::default()
    };
    let mut points: Vec<V3> = Vec::new();
    let mut top = 0f32;
    let mut leaf_area = 0f64;
    for pl in &src.placements {
        for pc in &src.prototypes[pl.prototype as usize].pieces {
            let mesh = &src.meshes[pc.mesh as usize];
            let leafy = mesh.triangle_material.iter().any(|&t| foliage[t as usize]);
            let s = max_scale(&pl.transform) * max_scale(&pc.transform);
            for v in &mesh.vertices {
                let p = apply(&pl.transform, apply(&pc.transform, v.position));
                top = top.max(p[1]);
                if leafy {
                    points.push(p);
                }
            }
            if leafy {
                for (k, f) in foliage.iter().enumerate() {
                    if *f {
                        leaf_area += (area(mesh, k as u32) * s * s) as f64;
                    }
                }
            }
        }
        if pl.prototype != 0 {
            m.twigs += 1;
        }
    }
    m.height = top;
    m.crown_base = points.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let radial = |p: &V3| (p[0] * p[0] + p[2] * p[2]).sqrt();
    // The crown radius: the 99th percentile of the foliage's distance from the axis (one stray twig
    // does not set it).
    let mut d: Vec<f32> = points.iter().map(radial).collect();
    if !d.is_empty() {
        let k = ((d.len() - 1) as f32 * 0.99) as usize;
        m.crown_radius = *d.select_nth_unstable_by(k, f32::total_cmp).1;
    }
    let crown_h = (m.height - m.crown_base).max(1e-3);
    let mut widths = [0f32; 20];
    for p in &points {
        let b = (((p[1] - m.crown_base) / crown_h * 20.0) as usize).min(19);
        widths[b] = widths[b].max(radial(p));
    }
    let max_w = widths.iter().cloned().fold(0.0, f32::max).max(1e-6);
    m.shape_index = [widths[5] / max_w, widths[10] / max_w, widths[15] / max_w];
    m.leaf_area_index =
        (leaf_area / (std::f64::consts::PI * (m.crown_radius as f64).powi(2)).max(1e-9)) as f32;
    m
}

#[cfg(test)]
mod tests;
