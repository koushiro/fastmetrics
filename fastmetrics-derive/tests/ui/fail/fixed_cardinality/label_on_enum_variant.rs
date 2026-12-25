use fastmetrics_derive::FixedCardinality;

#[derive(FixedCardinality)]
enum BadEnum {
    #[label(skip)]
    A,
}

fn main() {}
