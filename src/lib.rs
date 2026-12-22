//! Plant species (`pulsar.plant_species`): the plugin's root crate, the one place it registers what it contributes.
//!
//! An editor tool: a status bar button and Tools menu entry that open the species panel (`plant_species_editor`),
//! also reachable as the command "Generate Plant Species". The generator is `plant_species_gen`; a game links
//! none of this.

// The plugin's descriptor (`pulsar-plugin.toml`): linking this crate installs it.
pulsar_plugins::installed!("pulsar-plugin.toml", build);

/// Everything the plugin registers.
pub fn build(p: &mut pulsar_plugins::PluginBuilder) {
    p.add(ui_shell::editor_tools::EditorToolRegistration {
        origin: p.origin(),
        id: "tool.plant_species",
        label: plant_species_editor::tool_label,
        icon: ui::IconName::Leaf,
        order: 60,
        open: plant_species_editor::open,
        is_open: Some(plant_species_editor::is_open),
        init: Some(plant_species_editor::init),
    });
}

pub use plant_species_editor;

// The plugin as a library of its own, loaded by the editor from `plugins/editor`
// (`cargo build -p <this package> --release --features dll`).
#[cfg(feature = "dll")]
plugin_editor_api::export_library_plugin!();

#[cfg(test)]
mod tests {
    #[test]
    fn its_one_registration_is_the_tool_and_resolves_to_the_plugin() {
        let ours: Vec<_> = pulsar_plugins::contributions()
            .into_iter()
            .filter(|s| s.origin == pulsar_plugins::origin!())
            .collect();
        assert!(ours.iter().any(|s| s.category == "editor.tool"), "{ours:?}");
        for summary in &ours {
            assert_eq!(
                pulsar_plugins::plugin_of(summary.origin).map(|p| p.id.as_str()),
                Some("pulsar.plant_species"),
                "{summary:?}"
            );
        }
    }
}
