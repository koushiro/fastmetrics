use fastmetrics_derive::FixedCardinality;

#[derive(FixedCardinality)]
union BadUnion {
    a: bool,
    b: u8,
}

fn main() {}
