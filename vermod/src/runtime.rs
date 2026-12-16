//! A call-by-need evaluator for the private, statically generated program.
//! Suspensions keep unused match arms and recursive hypotheses unevaluated.
use crate::Nat;
use std::{any::Any, cell::LazyCell, rc::Rc};

pub(crate) const MAX_BITS: u64 = 8_000_000;
type Term = &'static E;
type Program = &'static [C];
pub enum E {
    Erased,
    Var(usize),
    Global(usize),
    Number(&'static str),
    Text(&'static str),
    Lam(Term),
    App(Term, Term),
    Field(usize, Term),
}
pub enum C {
    Body(Term),
    Ctor(&'static str, usize, usize),
    Rec(usize, usize, &'static [(&'static str, usize, Term)]),
    Primitive(P),
}
#[derive(Clone, Copy)]
pub enum P {
    Zero,
    Succ,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Beq,
    Ble,
    Pow,
    DecLe,
    DecLt,
    DecEq,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Ite,
    Dite,
    CharNat,
    NatChar,
    CharEq,
    Append,
    Length,
    StringEq,
}

#[derive(Clone)]
pub struct Value(pub(crate) Rc<Node>);
pub(crate) enum Node {
    Data(&'static str, Vec<Value>),
    Nat(Nat),
    Text(String),
    Char(char),
    Host(Rc<()>, Rc<dyn Any>),
    Fun(Box<dyn Fn(Value) -> Value>),
    Delay(LazyCell<Value, Box<dyn FnOnce() -> Value>>),
    Erased,
}

impl Value {
    pub fn erased() -> Self {
        Self(Rc::new(Node::Erased))
    }
    pub fn data(tag: &'static str, fields: Vec<Value>) -> Self {
        Self(Rc::new(Node::Data(tag, fields)))
    }
    pub fn fields(&self) -> (&'static str, &[Value]) {
        let Node::Data(tag, xs) = self.force() else {
            panic!("expected constructor")
        };
        (tag, xs)
    }
    pub(crate) fn nat(n: Nat) -> Self {
        assert!(
            n.bits() <= MAX_BITS,
            "natural number exceeds numeral budget"
        );
        Self(Rc::new(Node::Nat(n)))
    }
    pub(crate) fn number(&self) -> &Nat {
        let Node::Nat(n) = self.force() else {
            panic!("expected Nat")
        };
        n
    }
    pub(crate) fn text(&self) -> &str {
        let Node::Text(s) = self.force() else {
            panic!("expected String")
        };
        s
    }
    pub(crate) fn character(&self) -> char {
        let Node::Char(c) = self.force() else {
            panic!("expected Char")
        };
        *c
    }
    pub(crate) fn function(f: impl Fn(Value) -> Value + 'static) -> Self {
        Self(Rc::new(Node::Fun(Box::new(f))))
    }
    pub(crate) fn apply(&self, x: Value) -> Self {
        let Node::Fun(f) = self.force() else {
            panic!("expected function")
        };
        f(x)
    }
    pub(crate) fn force(&self) -> &Node {
        let mut v = self;
        loop {
            match &*v.0 {
                Node::Delay(thunk) => v = thunk,
                _ => return &v.0,
            }
        }
    }
}

fn apply(mut f: Value, args: impl IntoIterator<Item = Value>) -> Value {
    for arg in args {
        f = f.apply(arg);
    }
    f
}

fn eval(code: Program, e: Term, env: Rc<Vec<Value>>) -> Value {
    match *e {
        E::Erased => Value::erased(),
        E::Number(s) => Value::nat(s.parse().expect("generated numeral")),
        E::Text(s) => Value(Rc::new(Node::Text(s.into()))),
        E::Global(i) => global(code, i, vec![]),
        E::Var(i) => env[env.len() - 1 - i].clone(),
        E::Lam(body) => Value::function(move |arg| {
            let mut xs = env.as_ref().clone();
            xs.push(arg);
            eval(code, body, Rc::new(xs))
        }),
        E::Field(i, x) => eval(code, x, env).fields().1[i].clone(),
        E::App(f, x) => {
            let fun = eval(code, f, env.clone());
            let arg = match x {
                E::Var(_) | E::Erased | E::Lam(_) => eval(code, x, env),
                _ => Value(Rc::new(Node::Delay(LazyCell::new(Box::new(move || {
                    eval(code, x, env)
                }))))),
            };
            fun.apply(arg)
        }
    }
}

pub fn run(code: Program, i: usize, args: Vec<Value>) -> Value {
    global(code, i, args)
}

fn global(code: Program, i: usize, mut args: Vec<Value>) -> Value {
    let arity = match &code[i] {
        C::Body(e) => return apply(eval(code, e, Rc::default()), args),
        C::Ctor(_, params, n) => params + n,
        C::Rec(prefix, indices, _) => prefix + indices + 1,
        C::Primitive(p) => p.arity(),
    };
    if args.len() < arity {
        return Value::function(move |arg| {
            let mut xs = args.clone();
            xs.push(arg);
            global(code, i, xs)
        });
    }
    let rest = args.split_off(arity);
    let result = match &code[i] {
        C::Ctor(tag, params, _) => Value::data(tag, args.split_off(*params)),
        C::Rec(prefix, _, rules) => {
            let major = args.pop().unwrap();
            args.truncate(*prefix);
            let (tag, fields) = match major.force() {
                Node::Nat(n) if n == &Nat::ZERO => ("Nat.zero", vec![]),
                Node::Nat(n) => ("Nat.succ", vec![Value::nat(n - 1u32)]),
                Node::Data(t, xs) => (*t, xs.clone()),
                _ => panic!("invalid major premise"),
            };
            let (_, _, rhs) = rules
                .iter()
                .find(|(t, n, _)| *t == tag && *n == fields.len())
                .expect("no recursor rule for constructor and arity");
            args.extend(fields);
            apply(eval(code, rhs, Rc::default()), args)
        }
        C::Primitive(p) => p.call(&args),
        C::Body(_) => unreachable!(),
    };
    apply(result, rest)
}

pub(crate) fn boolean(b: bool) -> Value {
    Value::data(if b { "Bool.true" } else { "Bool.false" }, vec![])
}
pub(crate) fn truth(v: &Value) -> bool {
    match v.fields() {
        ("Bool.true", []) => true,
        ("Bool.false", []) => false,
        _ => panic!("expected Bool"),
    }
}
fn decision(b: bool) -> Value {
    Value::data("Decidable.intro", vec![boolean(b), Value::erased()])
}

impl P {
    fn arity(self) -> usize {
        use P::*;
        match self {
            Zero => 0,
            Succ | CharNat | NatChar | Length => 1,
            Ite | Dite => 5,
            _ => 2,
        }
    }
    fn call(self, a: &[Value]) -> Value {
        use P::*;
        match self {
            Zero => Value::nat(Nat::ZERO),
            Succ => Value::nat(a[0].number() + 1u32),
            Ite | Dite => {
                let ("Decidable.intro", [b, _]) = a[2].fields() else {
                    panic!("expected Decidable")
                };
                let branch = &a[if truth(b) { 3 } else { 4 }];
                if matches!(self, Dite) {
                    branch.apply(Value::erased())
                } else {
                    branch.clone()
                }
            }
            CharNat => Value::nat((a[0].character() as u32).into()),
            NatChar => {
                let c = u32::try_from(a[0].number())
                    .ok()
                    .and_then(char::from_u32)
                    .unwrap_or('\0');
                Value(Rc::new(Node::Char(c)))
            }
            CharEq => decision(a[0].character() == a[1].character()),
            StringEq => decision(a[0].text() == a[1].text()),
            Append => Value(Rc::new(Node::Text(a[0].text().to_owned() + a[1].text()))),
            Length => Value::nat(a[0].text().chars().count().into()),
            _ => self.binary(a[0].number(), a[1].number()),
        }
    }
    fn binary(self, x: &Nat, y: &Nat) -> Value {
        use P::*;
        Value::nat(match self {
            Add => x + y,
            Sub if x < y => Nat::ZERO,
            Sub => x - y,
            Mul => {
                assert!(
                    x.bits() + y.bits() <= MAX_BITS + 1,
                    "multiplication exceeds numeral budget"
                );
                x * y
            }
            Div if y == &Nat::ZERO => Nat::ZERO,
            Div => x / y,
            Mod if y == &Nat::ZERO => x.clone(),
            Mod => x % y,
            And => x & y,
            Or => x | y,
            Xor => x ^ y,
            Pow => {
                let exponent = u32::try_from(y).expect("power exceeds numeral budget");
                assert!(
                    x.bits() <= 1 || u64::from(exponent) <= MAX_BITS / x.bits(),
                    "power exceeds numeral budget"
                );
                x.pow(exponent)
            }
            Shl if x == &Nat::ZERO => Nat::ZERO,
            Shl => {
                assert!(
                    y <= &Nat::from(MAX_BITS - x.bits()),
                    "shift exceeds numeral budget"
                );
                x << usize::try_from(y).unwrap()
            }
            Shr if y >= &Nat::from(x.bits()) => Nat::ZERO,
            Shr => x >> usize::try_from(y).unwrap(),
            DecLe => return decision(x <= y),
            DecLt => return decision(x < y),
            DecEq => return decision(x == y),
            Beq => return boolean(x == y),
            Ble => return boolean(x <= y),
            _ => unreachable!(),
        })
    }
}
