//! The commands of the `tern-wingman` program (cli/), kept in a library so the tests can run them as a person's shell does.
pub mod cli;

/// The plugin package this program writes (`plugin write`) and `doctor` compares the installed one with.
pub const PLUGIN_FILES: &[(&str, &str)] = &[
    ("plugin.toml", include_str!("../plugin/plugin.toml")),
    ("host.luau", include_str!("../plugin/host.luau")),
    ("window.luau", include_str!("../plugin/window.luau")),
    ("sidebar.luau", include_str!("../plugin/sidebar.luau")),
    ("sidebar.css", include_str!("../plugin/sidebar.css")),
];
