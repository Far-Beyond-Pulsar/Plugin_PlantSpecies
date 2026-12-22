# Plugin_PlantSpecies

Pulsar plugin `pulsar.plant_species`: an editor-only plant species generator.

| Crate | What |
|---|---|
| `.` (`plant_species_plugin`) | the root crate: the descriptor and the one registration, the editor tool |
| `editor/` (`plant_species_editor`) | the species panel and the command "Generate Plant Species" |
| `gen/` (`plant_species_gen`) | the generator: presets, growth, leaf area, deterministic CPU code |

The panel lists the five presets (Norway spruce, Scots pine, English oak, silver birch, heather) and their three
variants, edits height, crown radius, crown base, trunk radius and leaf area index, draws the plant and saves it
in the project. See Pulsar-Native `.agents/CLADE_PLAN.md`,
section 6.

**Saving** writes two files under one name:

- `<name>.plantsrc`: the instanced source (exact hierarchy and instances), which the Clade cook reads and the
  Clade editor opens;
- `<name>.mesh`: the whole plant written out, with one material slot a source material (plain colours), written
  by the meshes' own asset write. Place it in a level. Saving again keeps the names, so placed plants update
  and keep their assigned materials.

There is no glTF export and no `.plantgraph` sidecar: the `.plantsrc` already holds the hierarchy and instance
list a sidecar would, and writing the mesh directly needs no import step and no second source format to keep in
step. A plant over 20 million triangles is refused (about 1.8 GB of mesh).
