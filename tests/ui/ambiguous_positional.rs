use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error("{0} {}", 1)]
    A(u8),
}

fn main() {}
