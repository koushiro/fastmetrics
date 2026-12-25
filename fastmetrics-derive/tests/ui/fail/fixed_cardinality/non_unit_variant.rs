use fastmetrics_derive::FixedCardinality;

#[derive(FixedCardinality)]
enum BadEnum {
    Unit,
    Tuple(bool),
}

fn main() {}
