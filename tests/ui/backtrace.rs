use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error("a")]
    A(#[backtrace] u8),
}

fn main() {}
