use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error("a")]
    #[retry_after(secs = 1)]
    A(#[retry_after] std::time::Duration),
}

fn main() {}
