//! Saves every preset's textures as PNG files, to look at them:
//! `cargo run -p plant_species_gen --example plant_textures -- <folder> [species]`
//! (variant A's seed; `<folder>/<species>/<map>.png`).

#![expect(clippy::disallowed_methods)]

use plant_species_gen::{generate_textures, preset, PRESETS};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(
        args.next()
            .ok_or("usage: plant_textures <folder> [species]")?,
    );
    let only = args.next();
    for f in PRESETS {
        let species = f();
        if only.as_deref().is_some_and(|name| name != species.name) {
            continue;
        }
        let seed = preset(species.name).ok_or("not a preset")?.seeds[0];
        let folder = out.join(species.name);
        std::fs::create_dir_all(&folder)?;
        for (name, texture) in generate_textures(&species, seed).files() {
            let image =
                image::RgbaImage::from_raw(texture.width, texture.height, texture.rgba.clone())
                    .ok_or("bad image")?;
            image.save(folder.join(name))?;
        }
        println!("{}", folder.display());
    }
    Ok(())
}
