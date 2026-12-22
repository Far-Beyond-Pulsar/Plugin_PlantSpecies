# Plugin_PlantSpecies

Pulsar plugin `pulsar.plant_species`: an editor-only plant species generator.

| Crate | What |
|---|---|
| `.` (`plant_species_plugin`) | the root crate: the descriptor and the one registration, the editor tool |
| `editor/` (`plant_species_editor`) | the species panel and the command "Generate Plant Species" |
| `gen/` (`plant_species_gen`) | the generator: presets, growth, leaf area, deterministic CPU code |

The panel lists the five presets (Norway spruce, Scots pine, English oak, silver birch, heather) and their three
variants, edits height, crown radius, crown base, trunk radius and leaf area index, draws the plant and saves it
as a `.plantsrc` in the project, where the Clade cook picks it up. See Pulsar-Native `.agents/CLADE_PLAN.md`,
section 6.
