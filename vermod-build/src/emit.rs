use crate::{
    lower::LibraryPlan,
    schema::{Family, Ty},
};
use anyhow::{Result, ensure};
use std::{collections::HashSet, fmt::Write};

fn leaf(name: &str) -> &str {
    name.rsplit('.').next().unwrap()
}
fn ident(name: &str, upper: bool) -> String {
    let mut out = String::new();
    let mut lower = false;
    let mut capitalize = upper;
    for c in leaf(name).chars() {
        match c {
            '_' if upper => capitalize = true,
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' => {
                if !upper && c.is_ascii_uppercase() && lower {
                    out.push('_');
                }
                out.push(if capitalize {
                    c.to_ascii_uppercase()
                } else if upper {
                    c
                } else {
                    c.to_ascii_lowercase()
                });
                lower = c.is_ascii_lowercase() || c.is_ascii_digit();
                capitalize = false;
            }
            _ => write!(out, "_u{:x}_", c as u32).unwrap(),
        }
    }
    if out.is_empty() || out == "_" || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert_str(0, "lean_");
    }
    if matches!(
        out.as_str(),
        "as" | "async"
            | "await"
            | "break"
            | "const"
            | "continue"
            | "crate"
            | "dyn"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "try"
            | "gen"
            | "union"
    ) {
        out.push('_')
    }
    out
}
fn fresh(set: &mut HashSet<String>, symbol: String, lean: &str) -> Result<String> {
    ensure!(
        set.insert(symbol.clone()),
        "colliding Rust name {symbol} for {lean}"
    );
    Ok(symbol)
}
fn params(n: usize, bounds: bool) -> String {
    let bound = if bounds { ": 'static" } else { "" };
    generic((0..n).map(|i| format!("T{i}{bound}")))
}
fn generic(args: impl Iterator<Item = String>) -> String {
    let xs = args.collect::<Vec<_>>();
    if xs.is_empty() {
        String::new()
    } else {
        format!("<{}>", xs.join(","))
    }
}

// A generic parameter in a public function is an identity-bearing handle.
// A field parameter inside the definition of Tree<T> is just T.
fn render(ty: &Ty, family: Option<&Family>, codec: bool) -> String {
    let sub = |t: &Ty| render(t, family, codec);
    let (host, fun) = match ty {
        Ty::TypeSlot => unreachable!("erased slot"),
        Ty::Parameter(i) => {
            return if codec {
                format!("p{i}.clone()")
            } else if family.is_some() {
                format!("T{i}")
            } else {
                format!("Rc<T{i}>")
            };
        }
        Ty::Nat => ("Nat", "nat"),
        Ty::MachineNat => ("MachineNat", "machine"),
        Ty::Bool => ("bool", "bool_"),
        Ty::Char => ("char", "char_"),
        Ty::String => ("String", "string"),
        Ty::Pair(a, b) => {
            return if codec {
                format!("c::pair({},{})", sub(a), sub(b))
            } else {
                format!("({},{})", sub(a), sub(b))
            };
        }
        Ty::Arrow(a, b) => {
            return if codec {
                format!("c::arrow({},{})", sub(a), sub(b))
            } else {
                format!("Rc<dyn Fn({})->{}>", sub(a), sub(b))
            };
        }
        Ty::List(x) | Ty::Array(x) | Ty::Option(x) => {
            let (container, kind) = match ty {
                Ty::List(_) => ("Vec", "list"),
                Ty::Array(_) => ("Vec", "array"),
                _ => ("Option", "option"),
            };
            return if codec {
                format!("c::{kind}({})", sub(x))
            } else {
                format!("{container}<{}>", sub(x))
            };
        }
        Ty::Named(name, args) => {
            let recursive = family.is_some_and(|f| f.members.contains(name));
            let item = if codec {
                format!(
                    "codec_{}({})",
                    ident(name, false),
                    args.iter().map(sub).collect::<Vec<_>>().join(",")
                )
            } else {
                format!("{}{}", ident(name, true), generic(args.iter().map(sub)))
            };
            return match (recursive, codec) {
                (true, true) => format!("c::boxed({item})"),
                (true, false) => format!("Box<{item}>"),
                _ => item,
            };
        }
    };
    if codec {
        format!("c::{fun}()")
    } else {
        host.to_string()
    }
}

fn emit_family(
    out: &mut String,
    name: &str,
    f: &Family,
    symbols: &mut HashSet<String>,
    derive: bool,
) -> Result<()> {
    let id = fresh(symbols, ident(name, true), name)?;
    ensure!(
        !id.strip_prefix('T')
            .is_some_and(|s| s.parse::<usize>().is_ok()),
        "reserved generic name {id}"
    );
    let func = fresh(symbols, format!("codec_{}", ident(name, false)), name)?;
    let n = f.parameters;
    let ty = format!("{id}{}", params(n, false));
    let mut variants = HashSet::new();
    let mut enc = vec![];
    let mut dec = vec![];
    if derive {
        writeln!(out, "#[derive(Clone,Debug,PartialEq,Eq)]")?;
    }
    writeln!(
        out,
        "pub {} {ty} {{",
        if f.labels.is_some() { "struct" } else { "enum" }
    )?;
    for ctor in &f.constructors {
        let tag = &ctor.name;
        let mut fields = HashSet::new();
        let labels = if let Some(labels) = &f.labels {
            labels
                .iter()
                .map(|l| fresh(&mut fields, ident(l, false), l))
                .collect::<Result<Vec<_>>>()?
        } else {
            vec![]
        };
        let mut args = vec![];
        let mut payload = vec![];
        let mut encoded = vec![];
        let mut decoded = vec![];
        let mut types = vec![];
        for (i, field) in ctor.fields.iter().enumerate() {
            let t = render(field, Some(f), false);
            let codec = render(field, Some(f), true);
            let var = format!("x{i}");
            let prefix = if f.labels.is_some() {
                format!("{}: ", labels[i])
            } else {
                String::new()
            };
            args.push(format!("{prefix}{var}"));
            payload.push(var.clone());
            encoded.push(format!("{codec}.encode({var})"));
            decoded.push(format!("{prefix}{codec}.decode({var})"));
            types.push(if f.labels.is_some() {
                format!("pub {prefix}{t}")
            } else {
                t
            });
        }
        let shape = if f.labels.is_some() {
            writeln!(out, "{}", types.join(","))?;
            (id.clone(), "{", "}")
        } else {
            let v = fresh(&mut variants, ident(tag, true), tag)?;
            let (l, r) = if types.is_empty() {
                ("", "")
            } else {
                ("(", ")")
            };
            writeln!(out, "{v}{l}{}{r},", types.join(","))?;
            (format!("{id}::{v}"), l, r)
        };
        let (head, l, r) = shape;
        let pattern = format!("{head}{l}{}{r}", args.join(","));
        let body = format!("__Value::data({tag:?},vec![{}])", encoded.join(","));
        enc.push(if f.constructors.len() == 1 {
            format!("{{let {pattern}=v; {body}}}")
        } else {
            format!("{pattern} => {body}")
        });
        dec.push(format!(
            "({tag:?},[{}]) => {head}{l}{}{r}",
            payload.join(","),
            decoded.join(",")
        ));
    }
    writeln!(out, "}}")?;
    let args = (0..n)
        .map(|i| format!("p{i}:c::Codec<T{i}>"))
        .collect::<Vec<_>>()
        .join(",");
    writeln!(
        out,
        "fn {func}{}({args})->c::Codec<{ty}> {{",
        params(n, true)
    )?;
    writeln!(out, "c::Codec::new({{")?;
    for i in 0..n {
        writeln!(out, "let p{i}=p{i}.clone();")?;
    }
    if enc.len() == 1 {
        writeln!(out, "move |v|{} }},", enc[0])?;
    } else {
        writeln!(out, "move |v|match v{{ {} }} }},", enc.join(",\n"))?;
    }
    writeln!(
        out,
        "move |v|match v.fields() {{ {}, _=>panic!(\"invalid {id} constructor or arity\") }}) }}",
        dec.join(",\n")
    )?;
    Ok(())
}

fn has_arrow(t: &Ty) -> bool {
    match t {
        Ty::Arrow(..) => true,
        Ty::Named(_, args) => args.iter().any(has_arrow),
        Ty::Pair(a, b) => has_arrow(a) || has_arrow(b),
        Ty::List(x) | Ty::Array(x) | Ty::Option(x) => has_arrow(x),
        _ => false,
    }
}

pub fn emit(plan: &LibraryPlan, max: &str) -> Result<String> {
    let schema = plan.schema();
    let mut out = format!(
        "// Generated by Vermod.\n#[allow(unused_imports,non_camel_case_types,non_snake_case,clippy::type_complexity)]\nmod __vermod {{\nuse ::vermod::{{codec as c,runtime::{{self as vm,Value as __Value}}}};\nuse ::std::rc::Rc;\npub use ::vermod::Nat;\npub type MachineNat=::vermod::MachineNat<{max}>;\nstatic CODE:&[vm::C]={{ use vm::{{C,E,P}}; &[\n{}\n] }};\n",
        plan.definitions().join(",\n")
    );
    let mut symbols: HashSet<_> = "Rc CODE Nat MachineNat Vec Box Option String c vm"
        .split_whitespace()
        .map(String::from)
        .collect();
    let derive = !schema.families.values().any(|f| {
        f.constructors
            .iter()
            .any(|c| c.fields.iter().any(has_arrow))
    });
    for (name, f) in &schema.families {
        emit_family(&mut out, name, f, &mut symbols, derive)?;
    }
    for (i, entry) in schema.entries.iter().enumerate() {
        let id = fresh(&mut symbols, ident(&entry.name, false), &entry.name)?;
        let mut args = vec![];
        let mut values = vec![];
        let mut n = 0;
        for (j, t) in entry.args.iter().enumerate() {
            if matches!(t, Ty::TypeSlot) {
                n += 1;
                values.push("__Value::erased()".into());
            } else {
                args.push(format!("x{j}: {}", render(t, None, false)));
                values.push(format!("{}.encode(x{j})", render(t, None, true)));
            }
        }
        writeln!(
            out,
            "pub fn {id}{}({})->{} {{",
            params(n, true),
            args.join(","),
            render(&entry.result, None, false)
        )?;
        for j in 0..n {
            writeln!(
                out,
                "#[allow(unused_variables)] let p{j}=c::opaque::<T{j}>();"
            )?;
        }
        writeln!(
            out,
            "{}.decode(&vm::run(CODE,{i},vec![{}]))\n}}",
            render(&entry.result, None, true),
            values.join(",")
        )?;
    }
    out.push_str("}\npub use self::__vermod::*;\n");
    Ok(out)
}
