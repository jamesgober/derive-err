use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error("a")]
    #[category(Internal)]
    #[category(Unknown)]
    A,
}

fn main() {}
