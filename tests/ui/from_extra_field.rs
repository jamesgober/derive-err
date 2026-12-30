use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error("a")]
    A(#[from] std::io::Error, u8),
}

fn main() {}
