//! The same telescope and family descriptions drive the report, Rust types
//! and both directions of conversion.
use crate::{
    Record,
    audit::AuditedModule,
    check::{CheckedEnv, kernel, open, qualified},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use slean_kernel::Checker;
use slean_term::{decl::ConstantInfo as Decl, *};
use std::collections::{BTreeMap, HashSet};

#[derive(Serialize, Debug, Clone)]
pub enum Ty {
    TypeSlot,
    Parameter(usize),
    Nat,
    MachineNat,
    Bool,
    Char,
    String,
    Pair(Box<Ty>, Box<Ty>),
    Arrow(Box<Ty>, Box<Ty>),
    Option(Box<Ty>),
    List(Box<Ty>),
    Array(Box<Ty>),
    Named(String, Vec<Ty>),
}
#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub args: Vec<Ty>,
    pub result: Ty,
}
#[derive(Serialize)]
pub struct Constructor {
    pub name: String,
    pub fields: Vec<Ty>,
}
#[derive(Serialize)]
pub struct Family {
    pub members: Vec<String>,
    pub parameters: usize,
    pub labels: Option<Vec<String>>,
    pub constructors: Vec<Constructor>,
}
#[derive(Default, Serialize)]
pub struct Schema {
    pub entries: Vec<Entry>,
    pub families: BTreeMap<String, Family>,
}

struct Builder<'a> {
    tc: Checker<'a>,
    env: &'a CheckedEnv,
    records: &'a BTreeMap<String, Record>,
    schema: Schema,
    pending: HashSet<NameId>,
}

fn positive(st: &impl Terms, u: LevelId) -> bool {
    match st.level_view(u) {
        LevelView::Succ(_) => true,
        LevelView::Max(x, y) => positive(st, x) || positive(st, y),
        LevelView::IMax(_, y) => positive(st, y),
        _ => false,
    }
}

impl Schema {
    pub fn derive(module: &AuditedModule<'_>, records: &BTreeMap<String, Record>) -> Result<Self> {
        let env = module.env();
        let mut b = Builder {
            env,
            records,
            tc: env.checker(),
            schema: Self::default(),
            pending: HashSet::new(),
        };
        for name in &module.request().exports {
            let decl = env.decl(env.id(name)?)?;
            let (xs, ty) = b.telescope(decl.cval().ty)?;
            let mut params = vec![];
            let mut args = vec![];
            for (x, dom) in xs {
                if b.is_type(dom) {
                    params.push(x);
                    args.push(Ty::TypeSlot);
                } else {
                    args.push(
                        b.ty(dom, &params, &[])
                            .with_context(|| format!("unsupported argument of {name}"))?,
                    );
                }
            }
            let mut result = b
                .ty(ty, &params, &[])
                .with_context(|| format!("unsupported result of {name}"))?;
            if module.bounds().contains_key(name) {
                ensure!(
                    args.iter().all(|t| matches!(t, Ty::Nat)) && matches!(result, Ty::Nat),
                    "invalid machine signature {name}"
                );
                args.fill(Ty::MachineNat);
                result = Ty::MachineNat;
            }
            b.schema.entries.push(Entry {
                name: name.clone(),
                args,
                result,
            });
        }
        Ok(b.schema)
    }
}

type Telescope = (Vec<(ExprId, ExprId)>, ExprId);
impl Builder<'_> {
    fn is_type(&self, e: ExprId) -> bool {
        matches!(self.tc.st.expr_view(e), ExprView::Sort(u) if positive(&self.tc.st,u))
    }

    fn telescope(&mut self, mut ty: ExprId) -> Result<Telescope> {
        let mut binders = vec![];
        loop {
            ty = kernel(self.tc.whnf(ty))?;
            let ExprView::Pi(n, dom, body, k) = self.tc.st.expr_view(ty) else {
                break;
            };
            let dom = kernel(self.tc.whnf(dom))?;
            let x = self.tc.mk_local_decl(n, dom, k);
            binders.push((x, dom));
            ty = open(&mut self.tc, body, x);
        }
        Ok((binders, ty))
    }

    fn ty(&mut self, ty: ExprId, params: &[ExprId], group: &[NameId]) -> Result<Ty> {
        let ty = kernel(self.tc.whnf(ty))?;
        if let Some(i) = params.iter().position(|x| *x == ty) {
            return Ok(Ty::Parameter(i));
        }
        if let ExprView::Pi(_, domain, body, _) = self.tc.st.expr_view(ty) {
            ensure!(
                self.tc.st.expr(body).loose_bvar_range() == 0,
                "dependent callback"
            );
            return Ok(Ty::Arrow(
                Box::new(self.ty(domain, params, group)?),
                Box::new(self.ty(body, params, group)?),
            ));
        }
        let mut args = vec![];
        let head = self.tc.st.app_spine(ty, &mut args);
        let ExprView::Const(id, _) = self.tc.st.expr_view(head) else {
            bail!("unsupported type {}", self.tc.pp(ty))
        };
        let name = qualified(&self.tc.st, id);
        ensure!(!kernel(self.tc.is_prop(ty))?, "proposition {name}");
        if group.contains(&id) {
            ensure!(args == params, "nonuniform application {name}");
            return Ok(Ty::Named(
                name,
                (0..params.len()).map(Ty::Parameter).collect(),
            ));
        }
        let mut arg = |x| self.ty(x, params, group).map(Box::new);
        Ok(match (name.as_str(), args.as_slice()) {
            ("Nat", []) => Ty::Nat,
            ("Bool", []) => Ty::Bool,
            ("Char", []) => Ty::Char,
            ("String", []) => Ty::String,
            ("Prod", [x, y]) => Ty::Pair(arg(*x)?, arg(*y)?),
            ("Option", [x]) => Ty::Option(arg(*x)?),
            ("List", [x]) => Ty::List(arg(*x)?),
            ("Array", [x]) => Ty::Array(arg(*x)?),
            _ => {
                if !self.schema.families.contains_key(&name) {
                    self.family(id)?;
                }
                ensure!(
                    self.schema.families[&name].parameters == args.len(),
                    "wrong arity for {name}"
                );
                Ty::Named(
                    name,
                    args.into_iter()
                        .map(|a| self.ty(a, params, group))
                        .collect::<Result<_>>()?,
                )
            }
        })
    }

    fn family(&mut self, id: NameId) -> Result<()> {
        let Decl::Induct(i) = self.env.decl(id)? else {
            bail!("expected inductive {}", self.env.name(id))
        };
        let arity = i.num_params as usize;
        let members = i.all.iter().map(|m| self.env.name(*m)).collect::<Vec<_>>();
        ensure!(
            i.all.contains(&id) && i.all.iter().all(|m| self.pending.insert(*m)),
            "unsupported nested family {members:?}"
        );
        for &member in &i.all {
            let name = self.env.name(member);
            let Decl::Induct(s) = self.env.decl(member)? else {
                bail!("invalid family member {name}")
            };
            ensure!(
                s.num_indices == 0
                    && s.num_params == i.num_params
                    && !s.ctors.is_empty()
                    && s.all == i.all,
                "unsupported member {name} of {}",
                self.env.name(id)
            );
            let (params, sort) = self.telescope(s.cval.ty)?;
            ensure!(
                params.len() == arity && params.iter().all(|(_, d)| self.is_type(*d)),
                "expected type parameters for {name}"
            );
            ensure!(self.is_type(sort), "unsupported universe for {name}");
            let mut constructors = vec![];
            for &cid in &s.ctors {
                let Decl::Ctor(c) = self.env.decl(cid)? else {
                    bail!("missing constructor of {name}")
                };
                let (xs, _) = self.telescope(c.cval.ty)?;
                ensure!(
                    c.induct == member
                        && c.num_params == s.num_params
                        && xs.len() == arity + c.num_fields as usize,
                    "inconsistent constructor for {name}"
                );
                let params = xs[..arity].iter().map(|(x, _)| *x).collect::<Vec<_>>();
                let fields = xs[arity..]
                    .iter()
                    .map(|(_, dom)| self.ty(*dom, &params, &i.all))
                    .collect::<Result<_>>()?;
                constructors.push(Constructor {
                    name: self.env.name(cid),
                    fields,
                });
            }
            let labels = if let Some(record) = self.records.get(&name) {
                ensure!(
                    !record.inherited
                        && constructors.len() == 1
                        && !record.fields.is_empty()
                        && record.fields.len() == constructors[0].fields.len(),
                    "unsupported structure {name}"
                );
                Some(record.fields.clone())
            } else {
                None
            };
            self.schema.families.insert(
                name,
                Family {
                    members: members.clone(),
                    parameters: arity,
                    labels,
                    constructors,
                },
            );
        }
        for m in &i.all {
            self.pending.remove(m);
        }
        Ok(())
    }
}
