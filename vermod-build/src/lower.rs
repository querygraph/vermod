//! Compile executable roots from the audited store into a private static
//! program. Numeric symbols follow discovery order, never store allocation.
use crate::{
    Record,
    audit::AuditedModule,
    check::{CheckedEnv, kernel, open},
    schema::Schema,
};
use anyhow::{Context, Result, bail, ensure};
use slean_kernel::Checker;
use slean_term::{
    decl::{ConstantInfo as Decl, DefinitionSafety},
    *,
};
use std::collections::{BTreeMap, HashMap};

pub(crate) struct LibraryPlan {
    schema: Schema,
    definitions: Vec<String>,
}
impl LibraryPlan {
    pub fn schema(&self) -> &Schema {
        &self.schema
    }
    pub fn definitions(&self) -> &[String] {
        &self.definitions
    }

    pub fn lower(
        module: &AuditedModule<'_>,
        records: &BTreeMap<String, Record>,
        rust: bool,
    ) -> Result<Self> {
        let schema = Schema::derive(module, records)?;
        let env = module.env();
        let mut lower = Lower {
            env,
            tc: env.checker(),
            indices: HashMap::new(),
            work: vec![],
            locals: vec![],
        };
        let mut definitions = vec![];
        if rust {
            for e in &schema.entries {
                lower.reserve(env.id(&e.name)?);
            }
            while let Some(&id) = lower.work.get(definitions.len()) {
                let body = lower
                    .definition(id)
                    .with_context(|| format!("lowering {}", env.name(id)))?;
                definitions.push(body);
            }
        }
        Ok(Self {
            schema,
            definitions,
        })
    }
}

struct Lower<'a> {
    env: &'a CheckedEnv,
    tc: Checker<'a>,
    indices: HashMap<NameId, usize>,
    work: Vec<NameId>,
    locals: Vec<ExprId>,
}

impl Lower<'_> {
    fn reserve(&mut self, id: NameId) -> usize {
        *self.indices.entry(id).or_insert_with(|| {
            let i = self.work.len();
            self.work.push(id);
            i
        })
    }
    fn definition(&mut self, id: NameId) -> Result<String> {
        let name = self.env.name(id);
        let decl = self.env.decl(id)?;
        let primitive = match decl {
            Decl::Axiom(_) => bail!("executable dependency on axiom {name}"),
            Decl::Defn(d) if d.safety != DefinitionSafety::Safe => {
                bail!("partial definition {name}")
            }
            Decl::Defn(_) | Decl::Opaque(_) | Decl::Ctor(_) => primitive(&name),
            _ => None,
        };
        if let Some(p) = primitive {
            return Ok(format!("C::Primitive(P::{p})"));
        }
        match decl {
            Decl::Defn(d) => Ok(format!("C::Body(&{})", self.expr(d.value)?)),
            Decl::Ctor(c) => {
                let parent = self.env.name(c.induct);
                ensure!(
                    !matches!(parent.as_str(), "Char" | "String"),
                    "unsupported construction of {parent}"
                );
                Ok(format!(
                    "C::Ctor({name:?},{},{})",
                    c.num_params, c.num_fields
                ))
            }
            Decl::Rec(r) => {
                let prefix = r.num_params + r.num_motives + r.num_minors;
                let mut cases = vec![];
                for rule in &r.rules {
                    let Decl::Ctor(ctor) = self.env.decl(rule.ctor)? else {
                        bail!("invalid rule in {name}")
                    };
                    let owner = self.env.name(ctor.induct);
                    ensure!(
                        !matches!(owner.as_str(), "Char" | "String"),
                        "unsupported elimination of {owner}"
                    );
                    let mut ty = self.env.decl(ctor.induct)?.cval().ty;
                    while let ExprView::Pi(_, _, b, _) = self.tc.st.expr_view(ty) {
                        ty = b;
                    }
                    ensure!(
                        !matches!(self.tc.st.expr_view(ty), ExprView::Sort(LevelId::ZERO)),
                        "unsupported proof elimination {name}"
                    );
                    cases.push(format!(
                        "({:?},{},&{})",
                        self.env.name(rule.ctor),
                        rule.nfields,
                        self.expr(rule.rhs)?
                    ));
                }
                ensure!(!cases.is_empty(), "empty elimination {name}");
                Ok(format!(
                    "C::Rec({prefix},{},&[{}])",
                    r.num_indices,
                    cases.join(",")
                ))
            }
            _ => bail!("no executable implementation for {name}"),
        }
    }

    fn erased(&mut self, e: ExprId) -> Result<bool> {
        let ty = kernel(self.tc.infer(e))?;
        if kernel(self.tc.is_prop(ty))? {
            return Ok(true);
        }
        let mut ty = ty;
        loop {
            ty = kernel(self.tc.whnf(ty))?;
            match self.tc.st.expr_view(ty) {
                ExprView::Sort(_) => return Ok(true),
                ExprView::Pi(n, t, b, k) => {
                    let x = self.tc.mk_local_decl(n, t, k);
                    ty = open(&mut self.tc, b, x);
                }
                _ => return Ok(false),
            }
        }
    }

    fn expr(&mut self, e: ExprId) -> Result<String> {
        use ExprView::*;
        let st = &self.tc.st;
        match st.expr_view(e) {
            Pi(..) | Sort(_) => return Ok("E::Erased".into()),
            NatSmall(n) => return Ok(format!("E::Number(\"{n}\")")),
            NatBig(n) => return Ok(format!("E::Number(\"{}\")", st.nat(n))),
            Str(s) => return Ok(format!("E::Text({:?})", st.str(s))),
            _ => (),
        }
        if self.erased(e)? {
            return Ok("E::Erased".into());
        }
        Ok(match self.tc.st.expr_view(e) {
            FVar(_) => {
                let offset = self
                    .locals
                    .iter()
                    .rev()
                    .position(|x| *x == e)
                    .context("unbound variable")?;
                format!("E::Var({offset})")
            }
            Const(id, _) => format!("E::Global({})", self.reserve(id)),
            App(f, x) => format!("E::App(&{},&{})", self.expr(f)?, self.expr(x)?),
            Lam(n, t, b, k) => {
                let x = self.tc.mk_local_decl(n, t, k);
                let body = open(&mut self.tc, b, x);
                self.locals.push(x);
                let body = self.expr(body)?;
                self.locals.pop();
                format!("E::Lam(&{body})")
            }
            Let(n, t, v, b, _) => {
                let x = self.tc.mk_let_decl(n, t, v);
                let body = open(&mut self.tc, b, x);
                self.locals.push(x);
                let body = self.expr(body)?;
                self.locals.pop();
                format!("E::App(&E::Lam(&{body}),&{})", self.expr(v)?)
            }
            Proj(id, i, x) => {
                let name = self.env.name(id);
                ensure!(
                    !matches!(name.as_str(), "String" | "Char"),
                    "unsupported projection from {name}"
                );
                format!("E::Field({i},&{})", self.expr(x)?)
            }
            MData(_, x) => self.expr(x)?,
            _ => bail!("invalid executable term {}", self.tc.pp(e)),
        })
    }
}

// Only entries whose Init definitions are pinned by the bridge.
fn primitive(name: &str) -> Option<&'static str> {
    Some(match name {
        "Nat.zero" => "Zero",
        "Nat.succ" => "Succ",
        "Nat.add" => "Add",
        "Nat.sub" => "Sub",
        "Nat.mul" => "Mul",
        "Nat.div" => "Div",
        "Nat.mod" => "Mod",
        "Nat.beq" => "Beq",
        "Nat.ble" => "Ble",
        "Nat.pow" => "Pow",
        "Nat.decLe" => "DecLe",
        "Nat.decLt" => "DecLt",
        "Nat.decEq" | "instDecidableEqNat" => "DecEq",
        "Nat.land" => "And",
        "Nat.lor" => "Or",
        "Nat.xor" => "Xor",
        "Nat.shiftLeft" => "Shl",
        "Nat.shiftRight" => "Shr",
        "ite" => "Ite",
        "dite" => "Dite",
        "Char.toNat" => "CharNat",
        "Char.ofNat" => "NatChar",
        "instDecidableEqChar" => "CharEq",
        "String.append" | "String.Internal.append" => "Append",
        "String.Internal.length" => "Length",
        "String.decEq" | "instDecidableEqString" => "StringEq",
        _ => return None,
    })
}
