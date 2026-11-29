//! Adversary case of wave 49 unit U1 (`story:probes-answer-without-a-caller`): `run`'s help
//! against what a served run does with the probes' aliases.
//!
//! `/livez` and `/readyz` lie outside `/__spindle/` and are answered as the probes under it:
//! neither recorded nor counted, and answered as probes while the run drains. Three texts of
//! `run --help` still promise every request outside `/__spindle/` the treatment of a model's
//! route: `--observe` ("Record every request the listener answers outside `/__spindle/`"),
//! `--drain` ("every request that arrives outside `/__spindle/` is answered `503` at once") and
//! `--max-connections` ("`503` outside `/__spindle/`"). The unit's cases ask the aliases
//! unrecorded (`health.rs`, `a_probe_alias_is_neither_recorded_nor_counted`) and `/readyz`
//! answered as a probe while stopping (`the_probe_aliases_answer_as_their_routes`); this one asks
//! the help to say so wherever it draws that line.

/// The long help of `run`'s argument `id`.
fn argument_help(id: &str) -> String {
    let cli = <spindle_cli::cli::Cli as clap::CommandFactory>::command();
    let run = cli
        .get_subcommands()
        .find(|command| command.get_name() == "run")
        .expect("the run command");
    let argument = run
        .get_arguments()
        .find(|argument| argument.get_id() == id)
        .unwrap_or_else(|| panic!("run has the argument {id}"));
    argument
        .get_long_help()
        .or_else(|| argument.get_help())
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// Wherever `run --help` says what happens to a request outside `/__spindle/`, it names the
/// aliases `/livez` and `/readyz`, which lie outside it and are answered as the probes are.
#[test]
fn the_run_help_names_the_aliases_wherever_it_draws_the_prefix_line() {
    let cli = <spindle_cli::cli::Cli as clap::CommandFactory>::command();
    let run = cli
        .get_subcommands()
        .find(|command| command.get_name() == "run")
        .expect("the run command");
    let drawing: Vec<String> = run
        .get_arguments()
        .map(|argument| argument.get_id().to_string())
        .filter(|id| argument_help(id).contains("outside `/__spindle/`"))
        .collect();
    assert!(
        drawing.iter().any(|id| id == "observe"),
        "--observe draws the line, so this case asks something: {drawing:?}"
    );
    let silent: Vec<&String> = drawing
        .iter()
        .filter(|id| {
            let help = argument_help(id);
            !(help.contains("/livez") && help.contains("/readyz"))
        })
        .collect();
    assert!(
        silent.is_empty(),
        "these arguments of run say what happens to every request outside `/__spindle/` and do \
         not except /livez and /readyz, which are answered as probes, unrecorded and uncounted: \
         {silent:?}"
    );
}
