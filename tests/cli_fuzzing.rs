//! CLI fuzzing tests using figue's arbitrary helper assertions.

use std::env;
use teamy_git::cli::Cli;

/// Figue reports the root seed on failure. Leave it unset for fresh coverage on every run.
fn replay_seed() -> Option<u64> {
    env::var_os("TEAMY_GIT_FUZZ_SEED").map(|seed| {
        seed.to_str()
            .and_then(|value| value.parse().ok())
            .expect("TEAMY_GIT_FUZZ_SEED must be a decimal u64")
    })
}

#[test]
fn fuzz_cli_args_consistency() {
    if let Err(e) = figue::assert_to_args_consistency::<Cli>(figue::TestToArgsConsistencyConfig {
        root_seed: replay_seed(),
        ..Default::default()
    }) {
        panic!("CLI argument consistency check failed:\n{e}")
    }
}

#[test]
fn fuzz_cli_args_roundtrip() {
    if let Err(e) = figue::assert_to_args_roundtrip::<Cli>(figue::TestToArgsRoundTrip {
        root_seed: replay_seed(),
        ..Default::default()
    }) {
        panic!("CLI argument roundtrip check failed:\n{e}")
    }
}
