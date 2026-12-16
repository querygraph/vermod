#![forbid(unsafe_code)]
macro_rules! verified {
    ($name:ident) => {
        pub mod $name {
            include!(concat!(
                env!("OUT_DIR"),
                "/",
                stringify!($name),
                "/verified.rs"
            ));
        }
    };
}
verified!(quota);
verified!(access);
verified!(scheduler);
verified!(generic);
verified!(steps);
verified!(extra);
