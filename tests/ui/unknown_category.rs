use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error("a")]
    #[category(Nope)]
    A,
}

fn main() {}
