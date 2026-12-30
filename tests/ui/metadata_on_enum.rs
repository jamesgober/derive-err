use derive_err::Error;

#[derive(Debug, Error)]
#[category(Internal)]
pub enum E {
    #[error("a")]
    A,
}

fn main() {}
