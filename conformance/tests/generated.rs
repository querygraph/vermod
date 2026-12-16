use std::{rc::Rc, thread};
use vermod::Nat;
use vermod_conformance::{access, extra, generic::*, quota, scheduler, steps::*};

#[test]
fn integers_and_nested_data() {
    let max = quota::MachineNat::MAX;
    let n = quota::MachineNat::new(max).unwrap();
    assert_eq!(quota::grant(n, n), n);
    assert!(quota::MachineNat::new(max + 1).is_err());
    for s in ["-1", "01", "+1", " 2", "0.1", ""] {
        assert!(s.parse::<quota::MachineNat>().is_err());
        assert!(vermod::parse_nat(s).is_err());
    }
    assert!(String::from_utf8(vec![0xff]).is_err());
    assert!(char::from_u32(0xd800).is_none());
    let big = Nat::from(1u32) << 100usize;
    assert_eq!(
        extra::arithmetic(big.clone(), Nat::ZERO),
        (big.clone(), (Nat::ZERO, big.clone()))
    );
    assert_eq!(
        extra::arithmetic(3u32.into(), 7u32.into()),
        (Nat::ZERO, (Nat::ZERO, 3u32.into()))
    );
    let pairs = vec![
        (big.clone(), "é".to_string()),
        (big.clone(), "e\u{301}".to_string()),
        (big.clone(), "é".to_string()),
    ];
    let chars = vec!['🦀', '\0', 'β'];
    assert_eq!(
        extra::passthrough(pairs.clone(), chars.clone()),
        (pairs, chars)
    );
    assert_eq!(
        extra::choose(false, Rc::new(|_| panic!("unselected branch")), big.clone()),
        big
    );
    assert_eq!(
        extra::choose(true, Rc::new(extra::bump), big.clone()),
        &big + 1u32
    );
    let huge = Nat::from(1u32) << 8_000_000usize;
    assert!(std::panic::catch_unwind(|| extra::bump(huge)).is_err());
}

#[test]
fn recursive_types() {
    let n = Nat::from(1u32) << 100usize;
    let items = Items::Cons(Box::new(Item::Atom(n.clone())), Box::new(Items::Empty));
    assert_eq!(wrap(items.clone()), Item::Group(Box::new(items)));
    let x = Tree::Leaf(n.clone());
    assert_eq!(
        combine(x.clone(), x.clone()),
        Tree::Fork(Box::new(x.clone()), Box::new(x))
    );
    let flags = Tree::Leaf(true);
    assert_eq!(
        swap(annotate(flags.clone(), n.clone())),
        Tagged {
            value: n.clone(),
            tag: flags
        }
    );
    assert_eq!(unbox(Boxed::Box(n.clone())), n);
    let pair = even_step(odd_step(EvenSteps::Zero));
    assert_eq!(even_length(even_step(odd_step(pair))), 4u32.into());
}

#[test]
fn callbacks() {
    assert_eq!(absent::<String>(), None);
    let digits = compose::<i32, String, usize>(
        Rc::new(|s| Rc::new(s.len())),
        Rc::new(|x| Rc::new(x.to_string())),
    )
    .unwrap();
    let joined = fold_pair::<String, char>(
        Rc::new(|s| Rc::new(move |x| Rc::new(format!("{s}{x}")))),
        Rc::new(String::from("a")),
        Rc::new('b'),
        Rc::new('c'),
    );
    assert_eq!(&*joined, "abc");
    assert_eq!(*digits(Rc::new(42)), 2);
    assert_eq!(*digits(Rc::new(100)), 3);
}

#[test]
fn parallel_identity() {
    struct Payload(u32);
    thread::scope(|scope| {
        for i in 0..8 {
            scope.spawn(move || {
                for j in 0..32 {
                    let k = i * 32 + j;
                    let cell = Rc::new(Payload(k));
                    let Tree::Fork(a, b) = duplicate(Tree::Leaf(cell.clone())) else {
                        panic!()
                    };
                    let (Tree::Leaf(a), Tree::Leaf(b)) = (*a, *b) else {
                        panic!()
                    };
                    assert!(Rc::ptr_eq(&a, &b) && Rc::ptr_eq(&b, &cell));
                    let (x, y) = exchange(a, Rc::new(format!("{k}")));
                    assert_eq!(*x, y.0.to_string());
                    assert!(Rc::ptr_eq(&mark(true, y).value, &cell));
                    let r = access::Request {
                        role: access::Role::Editor,
                        locked: k % 2 == 0,
                    };
                    assert_eq!(access::can_edit(r), k % 2 == 1);
                    let n = quota::MachineNat::new(k.into()).unwrap();
                    assert_eq!(quota::grant(n, n), n);
                }
            });
        }
    })
}

type Chunk = (usize, usize, usize);
fn schedule(n: usize, g: usize, workers: usize) -> Option<Vec<Chunk>> {
    if g == 0 {
        return None;
    }
    let count = usize::try_from(scheduler::chunks(n.into(), g.into())).unwrap();
    let mut spans = vec![(0, 0, 0); count];
    thread::scope(|scope| {
        let jobs = (0..workers)
            .map(|id| {
                scope.spawn(move || {
                    (id..count)
                        .step_by(workers)
                        .map(|k| {
                            let (lo, hi) = scheduler::bounds(n.into(), g.into(), k.into());
                            let (a, b) =
                                (usize::try_from(lo).unwrap(), usize::try_from(hi).unwrap());
                            (k, (a, b, (a + 1..=b).sum()))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>();
        for handle in jobs {
            for (k, chunk) in handle.join().unwrap() {
                spans[k] = chunk;
            }
        }
    });
    Some(spans)
}

#[test]
fn partition() {
    for workers in [1, 8] {
        assert_eq!(
            schedule(10, 4, workers),
            Some(vec![(0, 4, 10), (4, 8, 26), (8, 10, 19)])
        );
        assert_eq!(schedule(10, 0, workers), None);
        assert_eq!(schedule(0, 1, workers), Some(vec![]));
        assert_eq!(schedule(1, 1, workers), Some(vec![(0, 1, 1)]));
        assert_eq!(schedule(10, 100, workers), Some(vec![(0, 10, 55)]));
    }
}
