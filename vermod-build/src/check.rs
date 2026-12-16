//! There is no unchecked way to obtain a CheckedEnv, including for tests.
use anyhow::{Result, anyhow, ensure};
use slean_kernel::{Checker, Env};
use slean_term::{decl::ConstantInfo, *};
use std::collections::{BTreeMap, HashMap};

pub(crate) struct CheckedEnv {
    store: Frozen,
    env: Env,
    names: BTreeMap<String, NameId>,
}

impl CheckedEnv {
    pub fn check(bytes: &[u8], jobs: usize, constants: usize) -> Result<Self> {
        ensure!(jobs > 0, "missing checker workers");
        let export = slean_ndjson::read_bytes(bytes, jobs)?;
        ensure!(
            !export.decls.is_empty()
                && export.cold.is_none()
                && export.renovation.is_empty()
                && export.mdata_types.is_empty()
                && export
                    .meta
                    .as_ref()
                    .is_some_and(|meta| meta.lean_version == "4.36.0"),
            "incomplete or incompatible Lean 4.36.0 export"
        );
        let store = export.store;
        slean_kernel::check_export(&store, &export.decls, jobs)
            .map_err(|e| anyhow!("slean {:?}: {e}", e.error.failure))?;
        let env = slean_kernel::build_env(&store, &export.decls).map_err(|e| anyhow!("{e}"))?;
        ensure!(
            env.len() == constants,
            "incomplete export: expected {constants} constants, got {}",
            env.len()
        );
        let mut names = BTreeMap::new();
        for d in env.iter() {
            let id = d.info.name();
            let name = qualified(&store, id);
            ensure!(
                !d.info.is_unsafe() && !d.info.value().is_some_and(|v| v.is_none()),
                "unsafe or missing body for {name}"
            );
            ensure!(
                names.insert(name.clone(), id).is_none(),
                "ambiguous name {name}"
            );
        }
        Ok(Self { store, env, names })
    }

    pub fn store(&self) -> &Frozen {
        &self.store
    }
    pub fn checker(&self) -> Checker<'_> {
        Checker::new(&self.store, &self.env)
    }
    pub fn entries(&self) -> impl Iterator<Item = (&str, &ConstantInfo)> {
        self.names
            .iter()
            .map(|(name, id)| (name.as_str(), &self.env.get(*id).unwrap().info))
    }
    pub fn id(&self, name: &str) -> Result<NameId> {
        self.names
            .get(name)
            .copied()
            .ok_or_else(|| anyhow!("unknown compiled declaration {name}"))
    }
    pub fn decl(&self, id: NameId) -> Result<&ConstantInfo> {
        self.env
            .get(id)
            .map(|e| &e.info)
            .ok_or_else(|| anyhow!("missing dependency {}", self.name(id)))
    }
    pub fn name(&self, id: NameId) -> String {
        qualified(&self.store, id)
    }
}

// Distinguish a single quoted string component from two path components,
// and a numeric component from a string of digits.
pub fn qualified(st: &impl Terms, mut id: NameId) -> String {
    let mut parts = vec![];
    loop {
        match st.name_view(id) {
            NameView::Anonymous => break,
            NameView::Str(parent, s) => {
                let s = st.str(s);
                parts.push(
                    if s.is_empty()
                        || s.contains(['.', '«', '»'])
                        || s.as_bytes()[0].is_ascii_digit()
                    {
                        format!("«{}»", s.replace('\\', "\\\\").replace('»', "\\u00bb"))
                    } else {
                        s.to_owned()
                    },
                );
                id = parent;
            }
            NameView::Num(parent, i) => {
                parts.push(i.to_string());
                id = parent;
            }
        }
    }
    parts.reverse();
    parts.join(".")
}

pub fn kernel<T>(r: slean_kernel::R<T>) -> Result<T> {
    r.map_err(|e| anyhow!("slean {:?}: {e}", e.failure))
}

// Open the body of one outermost binder with a closed local. Preserve DAG
// sharing and account for the depth at each occurrence, including let types.
pub fn open(tc: &mut Checker<'_>, body: ExprId, local: ExprId) -> ExprId {
    fn go(
        st: &mut Local<'_>,
        e: ExprId,
        x: ExprId,
        depth: u32,
        memo: &mut HashMap<(ExprId, u32), ExprId>,
    ) -> ExprId {
        use ExprView::*;
        if st.expr(e).loose_bvar_range() <= depth {
            return e;
        }
        if let Some(v) = memo.get(&(e, depth)) {
            return *v;
        }
        let view = st.expr_view(e);
        let mut sub = |t, d| go(st, t, x, depth + d, memo);
        let node = match view {
            BVar(i) if i == depth => return x,
            BVar(i) => BVar(i - 1),
            App(f, a) => App(sub(f, 0), sub(a, 0)),
            Lam(n, t, b, k) => Lam(n, sub(t, 0), sub(b, 1), k),
            Pi(n, t, b, k) => Pi(n, sub(t, 0), sub(b, 1), k),
            Let(n, t, v, b, k) => Let(n, sub(t, 0), sub(v, 0), sub(b, 1), k),
            Proj(n, i, t) => Proj(n, i, sub(t, 0)),
            MData(m, t) => MData(m, sub(t, 0)),
            _ => unreachable!("no loose variable"),
        };
        let out = st.intern_expr(node);
        memo.insert((e, depth), out);
        out
    }
    go(&mut tc.st, body, local, 0, &mut HashMap::new())
}
