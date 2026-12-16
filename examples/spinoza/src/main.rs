//! Observe the checked Lean decisions and the published TypeSec router.
use serde_json::{Value, json};
use std::{io, sync::Arc};
use typesec_agent::interop::ToolCallRequest;
use typesec_core::policy::RequestContext;
use typesec_memory::{InMemoryStore, Label, MemoryError, MemoryVault, agent::MemoryToolRouter};
use typesec_rbac::RbacEngine;

pub mod labels {
    include!(concat!(env!("SPINOZA_OUT"), "/Labels/verified.rs"));
}
pub mod visibility {
    include!(concat!(env!("SPINOZA_OUT"), "/Visibility/verified.rs"));
}

fn laws() {
    use Label::*;
    let levels = [Public, Internal, Sensitive, Secret];
    for (i, a) in levels.iter().copied().enumerate() {
        for (j, b) in levels.iter().copied().enumerate() {
            let within = labels::within_limit(i.into(), j.into());
            let joined = labels::join_label(i.into(), j.into());
            assert_eq!(within, a <= b);
            assert_eq!(levels[usize::try_from(&joined).unwrap()], a.join(b));
            println!("{within} {joined}");
        }
    }
    for mask in 0..32 {
        let bit = |n: u32| mask & (1 << n) != 0;
        let verdict = visibility::check_record(bit(4), bit(3), bit(2), bit(1), bit(0));
        println!("{verdict:?}");
    }
    for within in [false, true] {
        for report in [false, true] {
            println!("{:?}", visibility::disclose(within, report));
        }
    }
}

// The router has no limit argument. Exercise the typed vault directly.
fn one_slot(engine: &RbacEngine) {
    use typesec_core::{
        CanRead, CanWrite, Capability,
        policy::mint_capability,
        secure_value::{Internal, Public},
    };
    use typesec_memory::{
        MemoryContent, MemoryDraft, MemoryKind, MemorySpace, Provenance, RecallQuery,
    };

    let space = MemorySpace::new("user:alice", "profile");
    let write: Capability<CanWrite, MemorySpace> =
        mint_capability(engine, "agent:keeper", &space).unwrap();
    let read: Capability<CanRead, MemorySpace> =
        mint_capability(engine, "agent:reader", &space).unwrap();
    let vault = MemoryVault::new(InMemoryStore::new());
    let save = |text: &str, label| {
        let draft = MemoryDraft::new(
            MemoryKind::Profile,
            MemoryContent::text(text),
            Provenance::Operator,
        )
        .with_label(label);
        vault.remember(&space, &write, draft).unwrap()
    };
    let b = save("B: pistachio", Label::Public);
    let a = save("A: pistachio", Label::Internal);
    let ctx = RequestContext::default();
    let mut query = RecallQuery::text("pistachio");
    let all = vault
        .recall::<Internal>(&space, &read, query.clone(), &ctx)
        .unwrap();
    assert_eq!(all.hits.len(), 2);
    assert_eq!(all.hits[0].id, a);
    assert_eq!(all.hits[1].id, b);

    query.limit = Some(1);
    let result = vault.recall::<Public>(&space, &read, query, &ctx).unwrap();
    assert!(result.redacted.is_empty());
    assert_eq!(result.hits.len(), 1);
    assert_eq!(result.hits[0].id, b);
    println!("{}", result.hits[0].content.text);
}

fn main() {
    let engine = RbacEngine::from_yaml(&std::fs::read_to_string("policy.yaml").unwrap()).unwrap();
    match std::env::args().nth(1).as_deref() {
        Some("--laws") => return laws(),
        Some("--limit") => return one_slot(&engine),
        None => (),
        _ => panic!("expected --laws, --limit or requests on stdin"),
    }
    let router = MemoryToolRouter::new(MemoryVault::new(InMemoryStore::new()), Arc::new(engine));
    let ctx = RequestContext::default();
    for line in io::stdin().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let subject = row["subject"].as_str().unwrap();
        let call = ToolCallRequest::new(row["tool"].as_str().unwrap(), row["args"].clone());
        let result = match router.handle(subject, &call, &ctx) {
            Ok(reply) => reply,
            Err(MemoryError::PolicyDenied { .. }) => json!({"denied": true}),
            Err(error) => panic!("{error}"),
        };
        println!("{result}");
    }
}
