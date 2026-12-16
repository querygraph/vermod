//! Paired converters shared by generated modules. Generic witnesses live in
//! the call that made them and travel with any returned callback.
use crate::{
    MachineNat, Nat,
    runtime::{Node, Value, boolean, truth},
};
use std::rc::Rc;

pub struct Codec<T> {
    into: Rc<dyn Fn(T) -> Value>,
    out: Rc<dyn Fn(&Value) -> T>,
}
impl<T> Clone for Codec<T> {
    fn clone(&self) -> Self {
        Self {
            into: self.into.clone(),
            out: self.out.clone(),
        }
    }
}
impl<T> Codec<T> {
    pub fn new(
        encode: impl Fn(T) -> Value + 'static,
        decode: impl Fn(&Value) -> T + 'static,
    ) -> Self {
        Self {
            into: Rc::new(encode),
            out: Rc::new(decode),
        }
    }
    pub fn encode(&self, x: T) -> Value {
        (self.into)(x)
    }
    pub fn decode(&self, v: &Value) -> T {
        (self.out)(v)
    }
}

pub fn opaque<T: 'static>() -> Codec<Rc<T>> {
    let token = Rc::new(());
    let key = token.clone();
    Codec::new(
        move |x: Rc<T>| Value(Rc::new(Node::Host(key.clone(), x))),
        move |v| {
            let Node::Host(k, x) = v.force() else {
                panic!("expected generic payload")
            };
            assert!(Rc::ptr_eq(k, &token), "wrong generic parameter");
            x.clone().downcast().expect("wrong payload type")
        },
    )
}
pub fn nat() -> Codec<Nat> {
    Codec::new(Value::nat, |v| v.number().clone())
}
pub fn machine<const MAX: u64>() -> Codec<MachineNat<MAX>> {
    Codec::new(
        |x: MachineNat<MAX>| Value::nat(x.get().into()),
        |v| {
            let n = u64::try_from(v.number()).expect("Nat does not fit u64");
            MachineNat::new(n).expect("Nat outside machine profile")
        },
    )
}
pub fn bool_() -> Codec<bool> {
    Codec::new(boolean, truth)
}
pub fn char_() -> Codec<char> {
    Codec::new(|c| Value(Rc::new(Node::Char(c))), Value::character)
}
pub fn string() -> Codec<String> {
    Codec::new(|s| Value(Rc::new(Node::Text(s))), |v| v.text().to_owned())
}

pub fn pair<A: 'static, B: 'static>(a: Codec<A>, b: Codec<B>) -> Codec<(A, B)> {
    Codec::new(
        move |(x, y)| Value::data("Prod.mk", vec![(a.into)(x), (b.into)(y)]),
        move |v| {
            let ("Prod.mk", [x, y]) = v.fields() else {
                panic!("expected Prod")
            };
            ((a.out)(x), (b.out)(y))
        },
    )
}
pub fn option<T: 'static>(c: Codec<T>) -> Codec<Option<T>> {
    Codec::new(
        move |opt| match opt {
            None => Value::data("Option.none", vec![]),
            Some(x) => Value::data("Option.some", vec![(c.into)(x)]),
        },
        move |v| match v.fields() {
            ("Option.none", []) => None,
            ("Option.some", [x]) => Some((c.out)(x)),
            _ => panic!("expected Option"),
        },
    )
}
pub fn boxed<T: 'static>(c: Codec<T>) -> Codec<Box<T>> {
    Codec::new(move |x: Box<T>| (c.into)(*x), move |v| Box::new((c.out)(v)))
}
pub fn list<T: 'static>(c: Codec<T>) -> Codec<Vec<T>> {
    Codec::new(
        move |xs: Vec<T>| {
            xs.into_iter()
                .rev()
                .fold(Value::data("List.nil", vec![]), |tail, x| {
                    Value::data("List.cons", vec![(c.into)(x), tail])
                })
        },
        move |mut v| {
            let mut result = vec![];
            loop {
                match v.fields() {
                    ("List.nil", []) => return result,
                    ("List.cons", [x, tail]) => {
                        result.push((c.out)(x));
                        v = tail;
                    }
                    _ => panic!("expected List"),
                }
            }
        },
    )
}
pub fn array<T: 'static>(c: Codec<T>) -> Codec<Vec<T>> {
    let xs = list(c);
    Codec::new(
        move |v| Value::data("Array.mk", vec![(xs.into)(v)]),
        move |v| {
            let ("Array.mk", [items]) = v.fields() else {
                panic!("expected Array")
            };
            (xs.out)(items)
        },
    )
}
pub fn arrow<A: 'static, B: 'static>(a: Codec<A>, b: Codec<B>) -> Codec<Rc<dyn Fn(A) -> B>> {
    Codec::new(
        move |f: Rc<dyn Fn(A) -> B>| {
            let (decode, encode) = (a.out.clone(), b.into.clone());
            Value::function(move |x| encode(f(decode(&x))))
        },
        move |v| {
            let (encode, decode, f) = (a.into.clone(), b.out.clone(), v.clone());
            Rc::new(move |x| decode(&f.apply(encode(x)))) as Rc<dyn Fn(A) -> B>
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_parameters_and_calls() {
        let a = opaque::<u32>();
        let b = opaque::<u32>();
        let x = Rc::new(42);
        let v = a.encode(x.clone());
        assert!(Rc::ptr_eq(&a.decode(&v), &x));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| b.decode(&v))).is_err());
    }
    #[test]
    fn rejects_bad_values() {
        for v in [
            Value::data("Option.some", vec![]),
            Value::data("Other.none", vec![]),
            Value::data("Option.some", vec![boolean(false)]),
        ] {
            assert!(
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| option(nat()).decode(&v)))
                    .is_err()
            );
        }
    }
}
