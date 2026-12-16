//! Stable statement encoding, independent of store IDs, local binder spelling
//! and declaration-local universe names.
use crate::check::CheckedEnv;
use anyhow::{Result, bail};
use serde_json::{Value, json};
use slean_term::*;
use std::collections::HashMap;

struct Statement<'a> {
    env: &'a CheckedEnv,
    params: &'a [NameId],
    ids: HashMap<ExprId, usize>,
    nodes: Vec<Value>,
}
impl Statement<'_> {
    fn level(&self, id: LevelId) -> Value {
        use LevelView::*;
        match self.env.store().level_view(id) {
            Zero => json!(0),
            Param(n) => json!(["param", self.params.iter().position(|p| *p == n).unwrap()]),
            Succ(u) => json!(["succ", self.level(u)]),
            Max(u, v) => json!(["max", self.level(u), self.level(v)]),
            IMax(u, v) => json!(["imax", self.level(u), self.level(v)]),
            MVar(_) => unreachable!(),
        }
    }
    fn term(&mut self, e: ExprId) -> Result<usize> {
        use ExprView::*;
        if let Some(i) = self.ids.get(&e) {
            return Ok(*i);
        }
        let st = self.env.store();
        let node = match st.expr_view(e) {
            BVar(i) => json!(["var", i]),
            Sort(u) => json!(["sort", self.level(u)]),
            Const(n, us) => json!([
                "const",
                self.env.name(n),
                st.levels(us)
                    .iter()
                    .map(|u| self.level(*u))
                    .collect::<Vec<_>>()
            ]),
            App(a, b) => json!(["app", self.term(a)?, self.term(b)?]),
            Lam(_, a, b, k) => json!(["lam", k as u8, self.term(a)?, self.term(b)?]),
            Pi(_, a, b, k) => json!(["pi", k as u8, self.term(a)?, self.term(b)?]),
            Let(_, t, v, b, nd) => json!(["let", nd, self.term(t)?, self.term(v)?, self.term(b)?]),
            Proj(n, i, x) => json!(["proj", self.env.name(n), i, self.term(x)?]),
            Str(s) => json!(["str", st.str(s)]),
            NatSmall(n) => json!(["nat", n.to_string()]),
            NatBig(n) => json!(["nat", st.nat(n).to_string()]),
            _ => bail!("unsupported statement node"),
        };
        let i = self.nodes.len();
        self.nodes.push(node);
        self.ids.insert(e, i);
        Ok(i)
    }
}
pub fn statement(env: &CheckedEnv, name: &str) -> Result<Value> {
    let d = env.decl(env.id(name)?)?.cval();
    let mut s = Statement {
        env,
        params: &d.level_params,
        ids: HashMap::new(),
        nodes: vec![],
    };
    let root = s.term(d.ty)?;
    Ok(json!({"universes":s.params.len(),"root":root,"nodes":s.nodes}))
}
