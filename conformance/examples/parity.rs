//! Receive calls only. The shared runner retains every expected value.
use serde_json::{Value as V, json};
use std::io;
use vermod_conformance::{access::*, quota};

fn array(v: &V) -> &[V] {
    v.as_array().expect("array")
}
fn machine(v: &V) -> quota::MachineNat {
    v.as_str().unwrap().parse().unwrap()
}
fn nat(v: &V) -> Nat {
    vermod::parse_nat(v.as_str().unwrap()).unwrap()
}
fn request(v: &V) -> Request {
    let [role, locked] = array(v) else {
        panic!("Request")
    };
    Request {
        role: match role.as_str() {
            Some("reader") => Role::Reader,
            Some("editor") => Role::Editor,
            _ => panic!("Role"),
        },
        locked: locked.as_bool().unwrap(),
    }
}
fn rule(v: &V) -> Rule {
    match array(v) {
        [tag, r] if tag == "single" => Rule::Single(request(r)),
        [tag, x, y] if tag == "both" => Rule::Both(Box::new(rule(x)), Box::new(rule(y))),
        _ => panic!("Rule"),
    }
}
fn ticket(v: &V) -> Option<Nat> {
    match array(v) {
        [tag] if tag == "none" => None,
        [tag, n] if tag == "some" => Some(nat(n)),
        _ => panic!("Option Nat"),
    }
}
fn req(r: Request) -> V {
    json!([
        match r.role {
            Role::Reader => "reader",
            Role::Editor => "editor",
        },
        r.locked
    ])
}
fn tree(r: Rule) -> V {
    match r {
        Rule::Single(x) => json!(["single", req(x)]),
        Rule::Both(x, y) => json!(["both", tree(*x), tree(*y)]),
    }
}
fn observe(name: &str, args: &[V]) -> V {
    match (name, args) {
        ("grant", [n, g]) => json!(quota::grant(machine(n), machine(g)).get().to_string()),
        ("Access.canEdit", [r]) => json!(can_edit(request(r))),
        ("Access.review", [r, n]) => match review(request(r), nat(n)) {
            Decision::Denied => json!(["denied"]),
            Decision::Granted(r, n) => json!(["granted", req(r), n.to_string()]),
        },
        ("Access.approvedTicket", [r, n]) => match approved_ticket(request(r), ticket(n)) {
            None => json!(["none"]),
            Some(n) => json!(["some", n.to_string()]),
        },
        ("Access.permits", [r]) => json!(permits(rule(r))),
        ("Access.requireEditor", [x, y]) => tree(require_editor(rule(x), request(y))),
        _ => panic!("unknown entry or argument count for {name}"),
    }
}
fn main() {
    let mut count = 0;
    for line in io::stdin().lines() {
        count += 1;
        let row: V = serde_json::from_str(&line.unwrap()).unwrap();
        let [entry, args] = array(&row) else {
            panic!("row {count}")
        };
        let actual = observe(entry.as_str().unwrap(), array(args));
        println!("{actual}");
    }
    assert!(count > 0, "empty fixture");
}
