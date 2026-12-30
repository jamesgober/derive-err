use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error("a")]
    #[severity(25)]
    A,
}

fn main() {}
