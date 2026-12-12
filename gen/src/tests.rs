use super::*;

/// The same preset and seed give the same bytes; another seed gives another plant.
#[test]
fn generation_is_deterministic() {
    let sp = species::heather();
    let a = generate(&sp, 1).encode().unwrap();
    assert_eq!(a, generate(&sp, 1).encode().unwrap());
    assert_ne!(a, generate(&sp, 2).encode().unwrap());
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
            assert!(rel(m.height, sp.height) <= 0.10, "{} height {} against {}", sp.name, m.height, sp.height);
            assert!(rel(m.crown_radius, sp.crown_radius) <= 0.10, "{} crown radius {} against {}", sp.name, m.crown_radius, sp.crown_radius);
            assert!(rel(m.leaf_area_index, sp.leaf_area_index) <= 0.15, "{} leaf area index {} against {}", sp.name, m.leaf_area_index, sp.leaf_area_index);
        }
    }
}

#[test]
fn envelopes_are_bounded_shares() {
    for e in [Envelope::Cone, Envelope::Umbrella, Envelope::Dome, Envelope::Ovoid, Envelope::Mound] {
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
    let out = std::path::PathBuf::from(std::env::var("PLANT_SPECIES_OUT").expect("PLANT_SPECIES_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    for f in PRESETS {
        let sp = f();
        let p = preset(sp.name).unwrap();
        for (v, seed) in ["A", "B", "C"].iter().zip(p.seeds) {
            let t = std::time::Instant::now();
            let src = generate(&sp, seed);
            let m = measure(&src);
            let bytes = src.encode().unwrap();
            let path = out.join(format!("{}_{v}.{}", sp.name, helio_clade_format::source::EXTENSION));
            let tmp = path.with_extension("plantsrc.tmp");
            std::fs::write(&tmp, &bytes).unwrap();
            std::fs::rename(&tmp, &path).unwrap();
            println!("SPECIES {} {v}: {m:?}; {} meshes, {} prototypes, {} bytes, {:.1} s", sp.name, src.meshes.len(), src.prototypes.len(), bytes.len(), t.elapsed().as_secs_f32());
        }
    }
}
