//! Build-time interface to Vermod. All backends use the same checked export.
#![forbid(unsafe_code)]
mod audit;
mod check;
mod emit;
mod lower;
mod report;
mod schema;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const LEANOX: &str = "58f7c4283a417af584f0726be14c4af596cbbfee";
const SLEAN: &str = "39aa860554a307b9e7ff6fbfa47a20276d771ef7";
const TOOLCHAIN: &str = "leanprover/lean4:v4.36.0";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Policy {
    no_axioms: bool,
    allow: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    version: u32,
    source: PathBuf,
    toolchain: String,
    exports: Vec<String>,
    proofs: Vec<String>,
    int_bounds: Vec<String>,
    policy: Policy,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    machine_nat_max: Option<String>,
}

fn identifier(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|ch| ch == '_' || unicode_ident::is_xid_start(ch))
        && chars.all(unicode_ident::is_xid_continue)
}

impl Request {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.version == 1,
            "unsupported request version {}",
            self.version
        );
        ensure!(
            self.toolchain == TOOLCHAIN,
            "unsupported toolchain {}",
            self.toolchain
        );
        ensure!(!self.exports.is_empty(), "expected at least one export");
        ensure!(
            self.source
                .to_str()
                .and_then(|s| s.strip_suffix(".lean"))
                .is_some_and(|s| s.split('/').all(identifier)),
            "invalid source path"
        );
        let mut names = HashSet::new();
        for name in self
            .exports
            .iter()
            .chain(&self.proofs)
            .chain(&self.int_bounds)
        {
            ensure!(
                name.split('.').all(identifier),
                "invalid declaration {name}"
            );
            ensure!(names.insert(name), "duplicate declaration {name}");
        }
        names.clear();
        for name in &self.policy.allow {
            ensure!(
                name.split('.').all(identifier) && names.insert(name),
                "invalid or duplicate assumption {name}"
            );
        }
        ensure!(
            !self.int_bounds.is_empty() || !self.proofs.is_empty(),
            "verified modules require a theorem"
        );
        ensure!(
            self.policy.no_axioms == self.policy.allow.is_empty(),
            "choose noAxioms or a nonempty allow list"
        );
        ensure!(
            matches!(
                (self.int_bounds.is_empty(), self.machine_nat_max.as_deref()),
                (true, None) | (false, Some("1073741823" | "4611686018427387903"))
            ),
            "invalid or unsupported machineNatMax"
        );
        Ok(())
    }
}
#[derive(Deserialize)]
struct Record {
    fields: Vec<String>,
    inherited: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    records: BTreeMap<String, Record>,
    inputs: Vec<PathBuf>,
    leanox: String,
    word_size: u32,
    constants: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Rust,
    OxCaml,
    Both,
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
// The version string can stay fixed across development builds. Fingerprint
// the actual generator sources without depending on a consumer's Git HEAD.
fn generator_digest() -> String {
    let mut hash = Sha256::new();
    for source in [
        include_str!("../Cargo.toml"),
        include_str!("lib.rs"),
        include_str!("main.rs"),
        include_str!("audit.rs"),
        include_str!("check.rs"),
        include_str!("schema.rs"),
        include_str!("lower.rs"),
        include_str!("emit.rs"),
        include_str!("report.rs"),
    ] {
        hash.update((source.len() as u64).to_le_bytes());
        hash.update(source.as_bytes());
    }
    format!("{:x}", hash.finalize())
}

fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).with_context(|| format!("reading {}", path.display()))
}
fn resolve(root: &Path, path: &Path) -> Result<PathBuf> {
    ensure!(path.is_relative(), "expected a bundle-relative path");
    let p = root
        .join(path)
        .canonicalize()
        .with_context(|| format!("missing input {}", path.display()))?;
    ensure!(
        p.starts_with(root) && p.is_file(),
        "input outside source bundle: {}",
        path.display()
    );
    Ok(p)
}

fn bridge_path() -> Result<PathBuf> {
    let local = PathBuf::from("_build/vermod-export");
    let path = if let Some(explicit) = env::var_os("VERMOD_BRIDGE") {
        PathBuf::from(explicit)
    } else if local.is_file() {
        local
    } else {
        let path = env::var_os("PATH").unwrap_or_default();
        env::split_paths(&path)
            .map(|dir| dir.join("vermod-export"))
            .find(|file| file.is_file())
            .context("install the vermod opam package or set VERMOD_BRIDGE to the LeanOx bridge")?
    };
    path.canonicalize()
        .with_context(|| format!("locating {}", path.display()))
}

pub struct Build {
    pub backend: Backend,
    pub jobs: usize,
    pub prelude: Option<PathBuf>,
}
impl Default for Build {
    fn default() -> Self {
        Self {
            backend: Backend::Rust,
            jobs: 1,
            prelude: None,
        }
    }
}

impl Build {
    /// The output is a link to an immutable build directory. A failed build
    /// cannot publish a mixed .ml/.mli pair, stale Rust file or stale report.
    pub fn build(&self, root: &Path, manifest: &Path, output: Option<&Path>) -> Result<Value> {
        self.run(root, manifest, output, false)
    }

    fn run(
        &self,
        root: &Path,
        manifest: &Path,
        output: Option<&Path>,
        cargo: bool,
    ) -> Result<Value> {
        ensure!((1..=1024).contains(&self.jobs), "invalid worker count");
        let root = root.canonicalize()?;
        let request_bytes = read(manifest)?;
        let req: Request = serde_json::from_slice(&request_bytes)?;
        req.validate()?;
        let toolchain = root.join("lean-toolchain");
        let tc = read(&toolchain)?;
        ensure!(
            std::str::from_utf8(&tc)?.trim() == req.toolchain,
            "toolchain mismatch"
        );
        let file = resolve(&root, &req.source)?;
        let prelude = self
            .prelude
            .as_ref()
            .map(|p| p.canonicalize())
            .transpose()?;
        let max = req
            .machine_nat_max
            .as_deref()
            .unwrap_or("4611686018427387903");
        let bridge = bridge_path()?;
        let rust = self.backend != Backend::OxCaml;
        let ocaml = self.backend != Backend::Rust;
        let mut tmp = tempfile::Builder::new();
        tmp.prefix(".vermod-");
        let stage = if let Some(dest) = output {
            let parent = dest
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            fs::create_dir_all(parent)?;
            ensure!(
                !dest.exists() || dest.is_symlink(),
                "refusing to replace {}",
                dest.display()
            );
            tmp.tempdir_in(parent)?
        } else {
            tmp.tempdir()?
        };
        let config = json!({"file":file,"root":root,"prelude":prelude,"jobs":self.jobs,"request":req,"ocaml":ocaml});
        let mut child = Command::new(&bridge)
            .current_dir(stage.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&serde_json::to_vec(&config)?)?;
        let result = child.wait_with_output()?;
        ensure!(
            result.status.success(),
            "LeanOx {}: {}",
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        );
        let mut parts = result.stdout.splitn(2, |b| *b == b'\n');
        let meta: Metadata = serde_json::from_slice(parts.next().unwrap())?;
        ensure!(meta.leanox == LEANOX, "LeanOx revision mismatch");
        if ocaml && !req.int_bounds.is_empty() {
            ensure!(
                (meta.word_size == 64 && max == "4611686018427387903")
                    || (meta.word_size == 32 && max == "1073741823"),
                "OxCaml machine profile mismatch"
            );
        }
        let bytes = parts.next().context("missing export")?;
        let checked = check::CheckedEnv::check(bytes, self.jobs, meta.constants)?;
        let module = audit::AuditedModule::audit(&checked, &req)?;
        let plan = lower::LibraryPlan::lower(&module, &meta.records, rust)?;
        let mut artifacts = BTreeMap::new();
        if rust {
            let code = emit::emit(&plan, max)?;
            fs::write(stage.path().join("verified.rs"), code.as_bytes())?;
            artifacts.insert("verified.rs", sha(code.as_bytes()));
        }
        if ocaml {
            for name in ["verified.ml", "verified.mli"] {
                artifacts.insert(name, sha(&read(&stage.path().join(name))?));
            }
        }
        let mut inputs = BTreeMap::new();
        for path in meta
            .inputs
            .iter()
            .chain([&toolchain])
            .chain(prelude.as_ref())
        {
            let rel = if Some(path) == prelude.as_ref() {
                Path::new("@prelude")
            } else {
                path.strip_prefix(&root).with_context(|| {
                    format!("dependency outside source bundle: {}", path.display())
                })?
            };
            inputs.insert(rel, sha(&read(path)?));
            if cargo {
                println!("cargo:rerun-if-changed={}", path.display())
            }
        }
        if cargo {
            println!("cargo:rerun-if-changed={}", bridge.display());
            println!("cargo:rerun-if-changed={}", manifest.display());
        }
        let mut statements = BTreeMap::new();
        for name in req
            .exports
            .iter()
            .chain(&req.proofs)
            .chain(&req.int_bounds)
            .chain(module.assumptions())
        {
            statements.insert(name, report::statement(&checked, name)?);
        }
        let report = json!({"request":req,"requestSha256":sha(&request_bytes),"toolchain":TOOLCHAIN,
            "options":{"fuel":500000,"workers":self.jobs},"inputs":inputs,"exportSha256":sha(bytes),
            "leanox":meta.leanox,"slean":SLEAN,"bridgeSha256":sha(&read(&bridge)?),
            "generator":env!("CARGO_PKG_VERSION"),"generatorSha256":generator_digest(),"schema":plan.schema(),"boundPositions":module.bounds(),
            "assumptions":module.assumptions(),"statements":statements,"artifacts":artifacts});
        if let Some(dest) = output {
            fs::write(
                stage.path().join("report.json"),
                serde_json::to_vec_pretty(&report)?,
            )?;
            publish(stage, dest)?;
        }
        Ok(report)
    }

    /// Generate one module for the consuming Cargo package.
    pub fn generate(
        &self,
        root: impl AsRef<Path>,
        manifest: impl AsRef<Path>,
        module: &str,
    ) -> Result<()> {
        ensure!(
            self.backend != Backend::OxCaml,
            "Cargo requires Rust output"
        );
        ensure!(
            !module.is_empty()
                && module
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "invalid module directory"
        );
        println!("cargo:rerun-if-env-changed=VERMOD_BRIDGE");
        if env::var_os("VERMOD_BRIDGE").is_none() {
            println!("cargo:rerun-if-env-changed=PATH");
        }
        let output = PathBuf::from(env::var_os("OUT_DIR").context("missing OUT_DIR")?).join(module);
        self.run(root.as_ref(), manifest.as_ref(), Some(&output), true)?;
        Ok(())
    }
}

#[cfg(unix)]
fn publish(stage: tempfile::TempDir, dest: &Path) -> Result<()> {
    let tmp = tempfile::tempdir_in(stage.path().parent().unwrap())?;
    let link = tmp.path().join("current");
    std::os::unix::fs::symlink(stage.path().file_name().unwrap(), &link)?;
    fs::rename(link, dest)?;
    let _ = stage.keep();
    Ok(())
}

#[cfg(not(unix))]
fn publish(_: tempfile::TempDir, _: &Path) -> Result<()> {
    anyhow::bail!("atomic module publication currently requires Unix")
}

/// Call from build.rs. Include the generated file using
/// include!(concat!(env!("OUT_DIR"), "/module/verified.rs")).
pub fn generate(root: impl AsRef<Path>, manifest: impl AsRef<Path>, module: &str) -> Result<()> {
    Build::default().generate(root, manifest, module)
}
