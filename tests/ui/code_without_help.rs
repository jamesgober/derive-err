use derive_err::Error;

#[derive(Debug, Error)]
#[namespace("DB")]
pub enum E {
    #[error("a")]
    #[code(1)]
    A,
}

fn main() {}
