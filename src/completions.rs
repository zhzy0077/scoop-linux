use crate::{buckets::Buckets, cli::Cli, config::Config, state};
use anyhow::{Context, Result, bail};
use clap::CommandFactory;
use std::{env, fs, io::Write, path::PathBuf};

/// Install the fish completion script.
pub fn install(shell: &str) -> Result<()> {
    if shell != "fish" {
        bail!("unsupported shell: {shell} (only fish is supported)");
    }
    let mut command = Cli::command();
    let mut script = Vec::new();
    clap_complete::generate(
        clap_complete::Shell::Fish,
        &mut command,
        "scoop",
        &mut script,
    );
    script.extend_from_slice(FISH_DYNAMIC_RULES.as_bytes());
    let path = fish_script_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, &script)?;
    println!("fish completions installed: {}", path.display());
    Ok(())
}

fn fish_script_path() -> Result<PathBuf> {
    #[allow(deprecated)]
    let home = env::home_dir()
        .filter(|path| path.is_absolute())
        .context("an absolute home directory is required")?;
    let config_home = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    Ok(config_home.join("fish/completions/scoop.fish"))
}

// Commands and options are fixed, so the generated part of the script is
// written once and never refreshed. Values are completed on every <tab> by
// callbacks into the binary, exactly like fish's own dnf.fish: local state
// changes (bucket updates, installs) need no script changes.
const FISH_DYNAMIC_RULES: &str = r#"
# Dynamic value completion: candidates are provided by the scoop binary itself.
complete -c scoop -n '__fish_seen_subcommand_from install download depends info cat home' -f -a '(scoop __complete apps)'
complete -c scoop -n '__fish_seen_subcommand_from uninstall update hold unhold reset cleanup prefix' -f -a '(scoop __complete installed)'
complete -c scoop -n '__fish_seen_subcommand_from cache; and __fish_seen_subcommand_from show rm' -f -a '(scoop __complete installed)'
complete -c scoop -n '__fish_seen_subcommand_from bucket; and __fish_seen_subcommand_from rm' -f -a '(scoop __complete buckets)'
"#;

/// Print completion candidates for the hidden `__complete` callback. Fast and
/// side-effect free: reads local state only, never mutates or recovers.
pub fn complete(config: &Config, what: &str) -> Result<()> {
    let names: Vec<String> = match what {
        "apps" => available(config)?,
        "installed" => installed(config)?,
        "buckets" => Buckets::new(&config.root).names()?,
        _ => bail!("unknown completion source: {what}"),
    };
    let mut out = std::io::stdout().lock();
    for name in names {
        if let Err(error) = writeln!(out, "{name}")
            && error.kind() != std::io::ErrorKind::BrokenPipe
        {
            return Err(error.into());
        }
    }
    Ok(())
}

fn available(config: &Config) -> Result<Vec<String>> {
    let buckets = Buckets::new(&config.root);
    let mut names = Vec::new();
    for bucket in buckets.names()? {
        for path in buckets.manifests(&bucket)? {
            if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                names.push(stem.to_owned());
            }
        }
    }
    names.sort();
    names.dedup();
    Ok(names)
}

fn installed(config: &Config) -> Result<Vec<String>> {
    Ok(state::installed(config)?
        .into_iter()
        .map(|(app, _, _)| app)
        .collect())
}
