//! The species presets (`.agents/CLADE_PLAN.md` 6.4): the five species the same-map forest
//! lacks. Heights are the reference variants'; the rest is each species' botany stated as
//! parameters. Colours are linear reflectances (albedo), the mean of the textures made from them.
//!
//! Sources:
//! - birch leaf: reflectance 8.8 % and transmittance 6.9 % over 350 to 720 nm without the specular
//!   part, *Betula pendula* sun leaves, "Leaf and Crown Optical Properties of Five Early-, Mid- and
//!   Late-Successional Temperate Tree Species", Forests 10(10):925, 2019. The split into channels
//!   about a green peak is ours.
//! - oak leaf: the same study's *Quercus petraea* (the closest oak measured there): 6.0 % and 5.2 %.
//! - needles and heather leaves: approximate (a few percent to about 10 %, highest in green), no
//!   table was read for them.
//! - birch, pine and spruce bark: inside the ranges of Juola, Hovi and Rautiainen, "Multiangular
//!   spectra of tree bark for common boreal tree species in Europe", Silva Fennica 54(4), 2020
//!   (their ranges cover 400 to 1000 nm, so they bound the values loosely).
//! - oak and heather bark: approximate, no measurement was read.
//! None of these is calibrated against the reference stations' albedo view (6.2).

use crate::{BarkStyle, Colonised, Envelope, Foliage, Growth, Species, TextureSettings, Whorled};

/// A preset by name and its variant seeds (A, B, C).
pub struct Preset {
    pub species: Species,
    pub seeds: [u64; 3],
}

pub fn spruce() -> Species {
    Species {
        name: "picea_abies",
        height: 28.8,
        crown_base: 0.08,
        crown_radius: 3.0,
        envelope: Envelope::Cone,
        growth: Growth::Whorled(Whorled {
            whorl_spacing: 0.55,
            branches_per_whorl: (4, 6),
            branch_angle: 82.0,
            droop: 0.55,
            tip_upturn: 0.35,
            branchlet_spacing: 0.15,
            branchlet_share: 0.45,
            branchlet_hang: 0.9,
            irregularity: 0.2,
        }),
        trunk_radius: 0.28,
        tip_radius: 0.005,
        twig_length: (0.18, 0.3),
        twig_spacing: 0.035,
        foliage: Foliage::Needles {
            per_metre: 440.0,
            length: (0.015, 0.025),
            width: 0.0013,
            angle: 55.0,
            brush: 1.0,
            pointed: true,
        },
        leaf_area_index: 3.0,
        bark_color: [0.10, 0.06, 0.045],
        leaf_color: [0.038, 0.062, 0.030],
        flower_color: [0.0; 3],
        leaf_transmission: 0.5,
        bark: BarkStyle::Flakes,
        texture: TextureSettings {
            leaf_px: 128,
            bark_px: 1024,
            leaf_strength: 1.0,
            bark_strength: 1.0,
        },
        twig_prototypes: 8,
        twig_px: None,
    }
}

pub fn pine() -> Species {
    Species {
        name: "pinus_sylvestris",
        height: 14.6,
        crown_base: 0.6,
        crown_radius: 3.0,
        envelope: Envelope::Umbrella,
        growth: Growth::Whorled(Whorled {
            whorl_spacing: 0.7,
            branches_per_whorl: (3, 5),
            branch_angle: 64.0,
            droop: 0.25,
            tip_upturn: 0.3,
            branchlet_spacing: 0.22,
            branchlet_share: 0.5,
            branchlet_hang: 0.1,
            irregularity: 0.3,
        }),
        trunk_radius: 0.2,
        tip_radius: 0.006,
        twig_length: (0.15, 0.25),
        twig_spacing: 0.04,
        foliage: Foliage::Needles {
            per_metre: 880.0,
            length: (0.04, 0.07),
            width: 0.0015,
            angle: 38.0,
            brush: 0.55,
            pointed: false,
        },
        leaf_area_index: 2.2,
        bark_color: [0.28, 0.12, 0.06],
        leaf_color: [0.050, 0.082, 0.055],
        flower_color: [0.0; 3],
        leaf_transmission: 0.5,
        bark: BarkStyle::Plates,
        texture: TextureSettings {
            leaf_px: 128,
            bark_px: 1024,
            leaf_strength: 1.0,
            bark_strength: 1.0,
        },
        twig_prototypes: 6,
        twig_px: None,
    }
}

pub fn oak() -> Species {
    Species {
        name: "quercus_robur",
        height: 17.8,
        crown_base: 0.3,
        crown_radius: 6.5,
        envelope: Envelope::Dome,
        growth: Growth::Colonised(Colonised {
            attractors: 2600,
            step: 0.35,
            influence: 8.0,
            kill: 2.0,
            gravity: 0.05,
            phototropism: 0.05,
            stems: 1,
        }),
        trunk_radius: 0.38,
        // 8 mm: at 6 mm three of 16 hand-over views miss the Clade gate's colour floor (13 of 16), at 8 mm all pass.
        tip_radius: 0.008,
        twig_length: (0.2, 0.35),
        twig_spacing: 0.05,
        foliage: Foliage::Leaves {
            per_twig: (6, 9),
            length: (0.08, 0.13),
            width: 0.32,
            lobes: 4.5,
            rhombic: false,
            petiole: 0.01,
            tip_cluster: 0.8,
        },
        leaf_area_index: 4.0,
        bark_color: [0.11, 0.10, 0.09],
        leaf_color: [0.045, 0.072, 0.028],
        flower_color: [0.0; 3],
        leaf_transmission: 0.87,
        bark: BarkStyle::Furrows,
        texture: TextureSettings {
            leaf_px: 512,
            bark_px: 1024,
            leaf_strength: 1.0,
            bark_strength: 1.0,
        },
        twig_prototypes: 10,
        twig_px: None,
    }
}

pub fn birch() -> Species {
    Species {
        name: "betula_pendula",
        height: 15.6,
        crown_base: 0.35,
        crown_radius: 3.2,
        envelope: Envelope::Ovoid,
        growth: Growth::Colonised(Colonised {
            attractors: 4000,
            step: 0.25,
            influence: 8.0,
            kill: 2.0,
            gravity: 0.22,
            phototropism: 0.12,
            stems: 1,
        }),
        trunk_radius: 0.18,
        tip_radius: 0.004,
        twig_length: (0.3, 0.6),
        twig_spacing: 0.04,
        foliage: Foliage::Leaves {
            per_twig: (8, 14),
            length: (0.035, 0.065),
            width: 0.3,
            lobes: 0.0,
            rhombic: true,
            petiole: 0.02,
            tip_cluster: 0.1,
        },
        leaf_area_index: 3.0,
        bark_color: [0.50, 0.50, 0.47],
        leaf_color: [0.068, 0.104, 0.042],
        flower_color: [0.0; 3],
        leaf_transmission: 0.79,
        bark: BarkStyle::Birch,
        texture: TextureSettings {
            leaf_px: 512,
            bark_px: 1024,
            leaf_strength: 1.0,
            bark_strength: 1.0,
        },
        twig_prototypes: 10,
        // Its white bark: widened twigs move it into more pixels. At 25% of the hand-over distance views miss
        // the colour floor unless twigs are thinned at 0.5 (6 of 16 pass at 0.75, 16 of 16 at 0.5).
        twig_px: Some(0.5),
    }
}

pub fn heather() -> Species {
    Species {
        name: "calluna_vulgaris",
        height: 0.61,
        crown_base: 0.0,
        crown_radius: 0.45,
        envelope: Envelope::Mound,
        growth: Growth::Colonised(Colonised {
            attractors: 1400,
            step: 0.025,
            influence: 6.0,
            kill: 1.5,
            gravity: 0.0,
            phototropism: 0.2,
            stems: 14,
        }),
        trunk_radius: 0.008,
        tip_radius: 0.0012,
        twig_length: (0.05, 0.12),
        twig_spacing: 0.008,
        foliage: Foliage::Scales {
            per_metre: 600.0,
            length: 0.003,
            flower_share: 0.5,
        },
        leaf_area_index: 2.5,
        bark_color: [0.05, 0.035, 0.025],
        leaf_color: [0.03, 0.05, 0.025],
        flower_color: [0.32, 0.10, 0.28],
        leaf_transmission: 0.4,
        bark: BarkStyle::Fibres,
        texture: TextureSettings {
            leaf_px: 64,
            bark_px: 256,
            leaf_strength: 1.0,
            bark_strength: 1.0,
        },
        twig_prototypes: 8,
        twig_px: None,
    }
}

/// Every preset, in the plan's order, each with its three variant seeds.
pub const PRESETS: [fn() -> Species; 5] = [spruce, pine, oak, birch, heather];

pub fn preset(name: &str) -> Option<Preset> {
    PRESETS
        .iter()
        .map(|f| f())
        .find(|s| s.name == name)
        .map(|species| {
            let base = crate::fnv(species.name);
            Preset {
                species,
                seeds: [base ^ 0xA, base ^ 0xB, base ^ 0xC],
            }
        })
}
