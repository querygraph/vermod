use crate::{Request, check::CheckedEnv};
use anyhow::{Result, anyhow, bail, ensure};
use slean_term::{decl::ConstantInfo as Decl, *};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub(crate) struct AuditedModule<'a> {
    env: &'a CheckedEnv,
    request: &'a Request,
    assumptions: BTreeSet<String>,
    bounds: BTreeMap<String, usize>,
}
impl<'a> AuditedModule<'a> {
    pub fn env(&self) -> &'a CheckedEnv {
        self.env
    }
    pub fn request(&self) -> &Request {
        self.request
    }
    pub fn assumptions(&self) -> &BTreeSet<String> {
        &self.assumptions
    }
    pub fn bounds(&self) -> &BTreeMap<String, usize> {
        &self.bounds
    }

    pub fn audit(env: &'a CheckedEnv, request: &'a Request) -> Result<Self> {
        let policy = &request.policy;
        if policy.no_axioms {
            for (name, decl) in env.entries() {
                ensure!(!assumption(decl, name), "disallowed axiom {name}");
            }
        }
        let mut statements = Walk::new(env);
        let mut dependencies = Walk::new(env);
        for name in request.proofs.iter().chain(&request.int_bounds) {
            let id = env.id(name)?;
            let Decl::Thm(thm) = env.decl(id)? else {
                bail!("expected a theorem: {name}");
            };
            statements.refs(thm.cval.ty)?;
            dependencies.work.push(id);
        }
        let mentions = statements.run(true)?;
        for name in &request.exports {
            let id = env.id(name)?;
            ensure!(
                matches!(env.decl(id)?, Decl::Defn(_)),
                "expected an executable definition: {name}"
            );
            ensure!(
                mentions.contains(&id),
                "no required theorem mentions {name}"
            );
            dependencies.work.push(id);
        }
        let mut assumptions = BTreeSet::new();
        for id in dependencies.run(false)? {
            let name = env.name(id);
            if assumption(env.decl(id)?, &name) {
                assumptions.insert(name);
            }
        }
        for name in &assumptions {
            ensure!(
                policy.allow.contains(name),
                "verified module depends on axiom {name}"
            );
        }
        let mut bounds = BTreeMap::new();
        for proof in &request.int_bounds {
            let ty = env.decl(env.id(proof)?)?.cval().ty;
            let (name, i) = bound(env, &request.exports, ty)
                .ok_or_else(|| anyhow!("expected a universal Nat.le bound on an entry: {proof}"))?;
            ensure!(
                bounds.insert(name.clone(), i).is_none(),
                "duplicate bound for {name}"
            );
        }
        Ok(Self {
            env,
            request,
            assumptions,
            bounds,
        })
    }
}

fn assumption(decl: &Decl, name: &str) -> bool {
    matches!(decl, Decl::Axiom(_)) || (matches!(decl, Decl::Quot(_)) && name == "Quot.sound")
}

struct Walk<'a> {
    env: &'a CheckedEnv,
    work: Vec<NameId>,
    nodes: HashSet<ExprId>,
}
impl<'a> Walk<'a> {
    fn new(env: &'a CheckedEnv) -> Self {
        Self {
            env,
            work: vec![],
            nodes: HashSet::new(),
        }
    }
    fn refs(&mut self, root: ExprId) -> Result<()> {
        use ExprView::*;
        let mut todo = vec![root];
        while let Some(t) = todo.pop() {
            if !self.nodes.insert(t) {
                continue;
            }
            match self.env.store().expr_view(t) {
                App(a, b) | Lam(_, a, b, _) | Pi(_, a, b, _) => todo.extend([a, b]),
                Let(_, ty, v, b, _) => todo.extend([ty, v, b]),
                Proj(n, _, v) => {
                    self.work.push(n);
                    todo.push(v);
                }
                Const(n, _) => self.work.push(n),
                NatSmall(_) | NatBig(_) => self.work.push(self.env.id("Nat")?),
                Str(_) => self.work.push(self.env.id("String")?),
                MData(_, v) => todo.push(v),
                Sort(_) | BVar(_) => (),
                _ => bail!("open declaration in export"),
            }
        }
        Ok(())
    }
    fn run(mut self, statements: bool) -> Result<HashSet<NameId>> {
        let mut seen = HashSet::new();
        while let Some(id) = self.work.pop() {
            if !seen.insert(id) {
                continue;
            }
            let d = self.env.decl(id)?;
            if statements && !matches!(d, Decl::Defn(_)) {
                continue;
            }
            self.refs(d.cval().ty)?;
            if let Some(body) = d.value() {
                self.refs(body)?;
            }
            if let Decl::Rec(r) = d {
                for rule in &r.rules {
                    self.refs(rule.rhs)?;
                }
            }
        }
        Ok(seen)
    }
}

fn bound(env: &CheckedEnv, exports: &[String], mut ty: ExprId) -> Option<(String, usize)> {
    use ExprView::*;
    let st = env.store();
    let nat = Const(env.id("Nat").ok()?, LevelsId::EMPTY);
    let mut n = 0;
    while let Pi(_, dom, body, _) = st.expr_view(ty) {
        if st.expr_view(dom) != nat {
            return None;
        }
        n += 1;
        ty = body;
    }
    let mut sides = vec![];
    let le = st.app_spine(ty, &mut sides);
    if st.expr_view(le) != Const(env.id("Nat.le").ok()?, LevelsId::EMPTY) {
        return None;
    }
    let [lhs, rhs] = sides[..] else { return None };
    let BVar(i) = st.expr_view(rhs) else {
        return None;
    };
    if i >= n {
        return None;
    }
    let mut args = vec![];
    let Const(id, LevelsId::EMPTY) = st.expr_view(st.app_spine(lhs, &mut args)) else {
        return None;
    };
    let name = env.name(id);
    if !exports.contains(&name)
        || !args
            .iter()
            .map(|x| st.expr_view(*x))
            .eq((0..n).rev().map(BVar))
    {
        return None;
    }
    let mut sig = env.decl(id).ok()?.cval().ty;
    for _ in 0..n {
        let Pi(_, dom, body, _) = st.expr_view(sig) else {
            return None;
        };
        if st.expr_view(dom) != nat {
            return None;
        }
        sig = body;
    }
    (st.expr_view(sig) == nat).then_some((name, (n - 1 - i) as usize))
}
