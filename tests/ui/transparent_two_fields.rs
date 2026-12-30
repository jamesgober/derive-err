use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error(transparent)]
    A(std::io::Error, u8),
}

fn main() {}
