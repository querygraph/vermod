// Exercise the three Rattle bodies and the generated table through the
// same interface. The rank conversions are restricted to four labels.
#[cfg(projected)]
mod policy {
    include!("policy.rs");
}
#[cfg(not(projected))]
mod policy {
    include!("verified.rs");
}
#[cfg(not(projected))]
mod label {
    #[derive(Clone, Copy)]
    pub enum Label {
        Public,
        Internal,
        Sensitive,
        Secret,
    }
}

use policy::{Disclosure::*, Verdict::*};

fn labels(a: u8, b: u8) -> (bool, u8) {
    #[cfg(projected)]
    {
        policy::labels(a, b)
    }
    #[cfg(not(projected))]
    {
        use label::Label::*;
        let levels = [Public, Internal, Sensitive, Secret];
        let (fits, level) = policy::labels(levels[a as usize], levels[b as usize]);
        (fits, level as u8)
    }
}

fn main() {
    for a in 0..4 {
        for b in 0..4 {
            let (fits, rank) = labels(a, b);
            println!("{fits} {rank}");
        }
    }
    for mask in 0..32 {
        let bit = |n: u32| mask & (1 << n) != 0;
        let verdict = policy::verdict(bit(4), bit(3), bit(2), bit(1), bit(0));
        println!(
            "{}",
            match verdict {
                Outside => "Outside",
                Quarantined => "Quarantined",
                Invalid => "Invalid",
                Expired => "Expired",
                Denied => "Denied",
                Visible => "Visible",
            }
        );
    }
    for mask in 0..4 {
        let response = policy::disclosure(mask & 2 != 0, mask & 1 != 0);
        println!(
            "{}",
            match response {
                Suppress => "Suppress",
                Redact => "Redact",
                Reveal => "Reveal",
            }
        );
    }
}
