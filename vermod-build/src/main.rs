use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use vermod_build::{Backend, Build};

const HELP: &str = "vermod init DIR
vermod check REQUEST [--root DIR] [--prelude FILE] [--backend rust|oxcaml|both] [-j N]
vermod build REQUEST --out LINK [--root DIR] [--prelude FILE] [--backend rust|oxcaml|both] [-j N]
vermod antt check --client recall.ml [--rust FILE] [--oxcaml FILE] [-j N]
vermod antt build --client recall.ml --out LINK [--rust FILE] [--oxcaml FILE] [-j N]
vermod compare REPORT.json REPORT.json
Install vermod-export via opam or set VERMOD_BRIDGE to its absolute path.";

fn init(dir: &Path) -> Result<()> {
    fs::create_dir(dir).context("init requires a new directory")?;
    for (name, s) in [
        (
            "lean-toolchain",
            include_str!("../../shared/lean-toolchain"),
        ),
        ("Rule.lean", include_str!("../../examples/Rule.lean")),
        ("module.json", include_str!("../../examples/module.json")),
    ] {
        fs::write(dir.join(name), s)?;
    }
    Ok(())
}

fn compare(a: &str, b: &str) -> Result<()> {
    let left: Value = serde_json::from_slice(&fs::read(a)?)?;
    let right: Value = serde_json::from_slice(&fs::read(b)?)?;
    for k in [
        "request",
        "requestSha256",
        "inputs",
        "exportSha256",
        "schema",
        "boundPositions",
        "assumptions",
        "statements",
    ] {
        let v = left.get(k).with_context(|| format!("missing {k} in {a}"))?;
        ensure!(
            !v.is_null() && Some(v) == right.get(k),
            "reports disagree on {k}"
        );
    }
    println!("Same inputs, export, schema, bounds, assumptions and checked statements.");
    Ok(())
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_default();
    if matches!(command.as_str(), "" | "--help" | "-h") {
        println!("{HELP}");
        return Ok(());
    }
    if command == "antt" {
        let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bridge/vermod-antt");
        let tool = env::var_os("VERMOD_ANTT")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                if local.is_file() {
                    local
                } else {
                    PathBuf::from("vermod-antt")
                }
            });
        let status = std::process::Command::new(tool)
            .args(args)
            .status()
            .context("install vermod-antt or set VERMOD_ANTT to its full path")?;
        std::process::exit(status.code().unwrap_or(1));
    }
    let first = args.next().context(HELP)?;
    if command == "init" {
        ensure!(args.next().is_none(), HELP);
        return init(Path::new(&first));
    }
    if command == "compare" {
        let other = args.next().context(HELP)?;
        ensure!(args.next().is_none(), HELP);
        return compare(&first, &other);
    }
    ensure!(matches!(command.as_str(), "build" | "check"), HELP);
    let mut builder = Build::default();
    let mut output = None;
    let mut root = PathBuf::from(".");
    while let Some(key) = args.next() {
        let value = args.next().context(HELP)?;
        match key.as_str() {
            "--root" => root = PathBuf::from(value),
            "--prelude" => builder.prelude = Some(PathBuf::from(value)),
            "--out" => output = Some(PathBuf::from(value)),
            "-j" => builder.jobs = value.parse()?,
            "--backend" => {
                builder.backend = match value.as_str() {
                    "rust" => Backend::Rust,
                    "oxcaml" => Backend::OxCaml,
                    "both" => Backend::Both,
                    _ => bail!(HELP),
                }
            }
            _ => bail!(HELP),
        }
    }
    ensure!((command == "build") == output.is_some(), HELP);
    let report = builder.build(&root, Path::new(&first), output.as_deref())?;
    if let Some(dest) = output {
        println!("{} {}", dest.display(), report["artifacts"]);
        eprintln!("assumptions {}", report["assumptions"]);
    } else {
        println!("{}", serde_json::to_string_pretty(&report)?);
    }
    Ok(())
}
