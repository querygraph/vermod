use std::{env, path::PathBuf};
use vermod_build::{Build, generate};

fn main() {
    println!("cargo:rerun-if-env-changed=LEANOX_ROOT");
    let leanox = PathBuf::from(env::var_os("LEANOX_ROOT").expect("use make conformance"));
    for module in ["Quota", "Access", "Scheduler"] {
        let build = Build {
            prelude: (module == "Scheduler").then(|| PathBuf::from("../_build/scheduler.ndjson")),
            ..Build::default()
        };
        build
            .generate(
                "../shared",
                format!("../shared/vermod/requests/{module}.json"),
                &module.to_lowercase(),
            )
            .unwrap();
    }
    for module in ["generic", "steps"] {
        generate(&leanox, format!("requests/{module}.json"), module).unwrap();
    }
    generate(".", "extra.json", "extra").unwrap();
}
