//! A species' main parameters, as reflected properties, and the [`Species`] they give.

use engine_class_derive::engine_class;
use plant_species_gen::Species;
use plant_species_gen::textures::{MAX_TEXTURE_PX, MIN_TEXTURE_PX, texture_side};

/// What the panel changes about a preset. Lengths as they are read: the crown's base in percent of the height,
/// the trunk's radius in centimetres.
#[engine_class(no_register, clone, debug)]
#[derive(PartialEq)]
pub struct SpeciesParams {
    #[property]
    pub height: f32,
    #[property]
    pub crown_radius: f32,
    #[property]
    pub crown_base_percent: f32,
    #[property]
    pub trunk_radius_cm: f32,
    #[property]
    pub leaf_area_index: f32,
    #[property]
    pub leaf_texture_px: f32,
    #[property]
    pub bark_texture_px: f32,
    #[property]
    pub leaf_detail_percent: f32,
    #[property]
    pub bark_detail_percent: f32,
}

impl Default for SpeciesParams {
    fn default() -> Self {
        Self::of(&plant_species_gen::species::spruce())
    }
}

/// To the three decimals the editors show, so that an untouched field reads back as it was.
fn shown(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

/// The values a field of `preset` is held to (in the field's unit). The generator's work grows with the plant's
/// size, so sizes stay near the species' own.
pub fn range(preset: &Species, field: &str) -> (f32, f32) {
    let around = |v: f32, lo: f32, hi: f32| (shown(v * lo), shown(v * hi));
    match field {
        "height" => around(preset.height, 0.5, 1.5),
        "crown_radius" => around(preset.crown_radius, 0.5, 1.5),
        "crown_base_percent" => (0.0, 70.0),
        "trunk_radius_cm" => around(preset.trunk_radius * 100.0, 0.5, 2.0),
        "leaf_area_index" => around(preset.leaf_area_index, 0.25, 1.5),
        "leaf_texture_px" | "bark_texture_px" => (MIN_TEXTURE_PX as f32, MAX_TEXTURE_PX as f32),
        "leaf_detail_percent" | "bark_detail_percent" => (0.0, 200.0),
        _ => (f32::MIN, f32::MAX),
    }
}

impl SpeciesParams {
    pub fn of(species: &Species) -> Self {
        Self {
            height: shown(species.height),
            crown_radius: shown(species.crown_radius),
            crown_base_percent: shown(species.crown_base * 100.0),
            trunk_radius_cm: shown(species.trunk_radius * 100.0),
            leaf_area_index: shown(species.leaf_area_index),
            leaf_texture_px: species.texture.leaf_px as f32,
            bark_texture_px: species.texture.bark_px as f32,
            leaf_detail_percent: shown(species.texture.leaf_strength * 100.0),
            bark_detail_percent: shown(species.texture.bark_strength * 100.0),
        }
    }

    /// `preset` with these parameters, each held to its [`range`]. An untouched field is the preset's own value,
    /// to the bit, so an untouched plant is the preset's.
    pub fn applied(&self, preset: &Species) -> Species {
        let own = Self::of(preset);
        let changed = |typed: f32, own: f32, field: &str| {
            let (lo, hi) = range(preset, field);
            (typed != own && typed.is_finite()).then(|| typed.clamp(lo, hi))
        };
        let mut species = preset.clone();
        if let Some(v) = changed(self.height, own.height, "height") {
            species.height = v;
        }
        if let Some(v) = changed(self.crown_radius, own.crown_radius, "crown_radius") {
            species.crown_radius = v;
        }
        if let Some(v) = changed(
            self.crown_base_percent,
            own.crown_base_percent,
            "crown_base_percent",
        ) {
            species.crown_base = v / 100.0;
        }
        if let Some(v) = changed(self.trunk_radius_cm, own.trunk_radius_cm, "trunk_radius_cm") {
            species.trunk_radius = v / 100.0;
        }
        if let Some(v) = changed(self.leaf_area_index, own.leaf_area_index, "leaf_area_index") {
            species.leaf_area_index = v;
        }
        if let Some(v) = changed(self.leaf_texture_px, own.leaf_texture_px, "leaf_texture_px") {
            species.texture.leaf_px = texture_side(v as u32);
        }
        if let Some(v) = changed(self.bark_texture_px, own.bark_texture_px, "bark_texture_px") {
            species.texture.bark_px = texture_side(v as u32);
        }
        if let Some(v) = changed(
            self.leaf_detail_percent,
            own.leaf_detail_percent,
            "leaf_detail_percent",
        ) {
            species.texture.leaf_strength = v / 100.0;
        }
        if let Some(v) = changed(
            self.bark_detail_percent,
            own.bark_detail_percent,
            "bark_detail_percent",
        ) {
            species.texture.bark_strength = v / 100.0;
        }
        species
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plant_species_gen::PRESETS;
    use pulsar_reflection::EngineClass as _;

    #[test]
    fn untouched_parameters_give_the_preset_itself() {
        for preset in PRESETS.iter().map(|f| f()) {
            assert_eq!(SpeciesParams::of(&preset).applied(&preset), preset);
        }
    }

    #[test]
    fn a_change_is_applied_and_held_to_the_species_range() {
        let oak = plant_species_gen::species::oak();
        let mut params = SpeciesParams::of(&oak);
        params.crown_base_percent = 40.0;
        params.height = 10_000.0;
        params.crown_radius = f32::NAN;
        let species = params.applied(&oak);
        assert_eq!(species.crown_base, 0.4);
        assert_eq!(species.height, range(&oak, "height").1);
        assert_eq!(species.crown_radius, oak.crown_radius);
    }

    #[test]
    fn every_parameter_is_a_reflected_property_with_a_range() {
        let spruce = plant_species_gen::species::spruce();
        let names: Vec<_> = SpeciesParams::of(&spruce)
            .get_properties()
            .iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(
            names,
            [
                "height",
                "crown_radius",
                "crown_base_percent",
                "trunk_radius_cm",
                "leaf_area_index",
                "leaf_texture_px",
                "bark_texture_px",
                "leaf_detail_percent",
                "bark_detail_percent"
            ]
        );
        for name in names {
            let (lo, hi) = range(&spruce, name);
            assert!(lo < hi && hi < f32::MAX, "{name}");
        }
    }
}
