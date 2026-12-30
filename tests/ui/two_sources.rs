use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error("a")]
    A(#[source] std::io::Error, #[source] std::fmt::Error),
}

fn main() {}
