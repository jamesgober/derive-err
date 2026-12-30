use derive_err::Error;

#[derive(Debug, Error)]
#[namespace("1DB")]
pub enum E {
    #[error("a")]
    A,
}

fn main() {}
