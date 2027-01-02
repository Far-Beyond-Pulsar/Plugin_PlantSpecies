# Plant Species

Grow plants from species presets and place them in your level: Norway spruce, Scots pine, English oak, silver birch and heather, with bark and leaf textures made for each.

## Getting started

1. Open your project in the Pulsar editor.
2. Open **Plant Species** from the Tools menu or its status bar button (or run the command "Generate Plant Species").
3. Pick a species and variant, adjust it, and save it in the project.
4. Place the saved `.mesh` file in a level.

## What you need

- [Pulsar-Native](https://github.com/Far-Beyond-Pulsar/Pulsar-Native). The plugin comes with its source (`plugins/vendor/plant_species`), so there is nothing else to download. It is on by default. To turn it off for a project, add `"pulsar.plant_species" = false` under `[plugins]` in the project's `Pulsar.toml`.
- The meshes plugin.
- Optional: the materials plugin, for bark and leaf materials on the saved mesh.

## Using the panel

The panel lists the five presets (Norway spruce, Scots pine, English oak, silver birch, heather) and their three
variants, edits height, crown radius, crown base, trunk radius and leaf area index, draws the plant and saves it
in the project.

**Textures.** The generator also makes leaf and bark textures from the plant's species and seed (CPU,
deterministic): leaf front and back (colour, normal, roughness), leaf transmission, and tileable bark (colour,
normal, roughness). The mean linear colour of each colour map is the species' calibrated colour (sources in
`gen/src/species.rs`). Size (32 to 2048 px, default per species) and detail strength are panel parameters.

**Saving** writes two files under one name, the textures in `<name>_textures/`, and, with the materials plugin,
a bark and a leaf `.material` on the mesh's empty slots (an existing material or assignment is kept):

- `<name>.plantsrc`: the instanced source (exact hierarchy and instances), which the Clade cook reads and the
  Clade editor opens;
- `<name>.mesh`: the whole plant written out, with one material slot a source material, written
  by the meshes' own asset write. Place it in a level. Saving again keeps the names, so placed plants update
  and keep their assigned materials.

A species with a cook override of its own (silver birch: a thinner twig thinning width) also gets
`<name>.plantedit`, unless one is already there.

There is no glTF export and no `.plantgraph` sidecar: the `.plantsrc` already holds the hierarchy and instance
list a sidecar would, and writing the mesh directly needs no import step and no second source format to keep in
step. A plant over 20 million triangles is refused (about 1.8 GB of mesh).

## For developers

Pulsar-Native vendors this repository as a git submodule at `plugins/vendor/plant_species`. It builds only inside a Pulsar-Native checkout. It is editor-only: a game links none of it. The plant format is described in Pulsar-Native `.agents/CLADE_PLAN.md`, section 6.

| Crate | What |
|---|---|
| `.` (`plant_species_plugin`) | the root crate: the descriptor and the one registration, the editor tool |
| `editor/` (`plant_species_editor`) | the species panel and the command "Generate Plant Species" |
| `gen/` (`plant_species_gen`) | the generator: presets, growth, leaf area, deterministic CPU code |

To look at the generated textures:

```
cargo run -p plant_species_gen --example plant_textures -- <folder> [species]
```
