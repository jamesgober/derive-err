use derive_err::Error;

#[derive(Debug, Error)]
#[namespace("DB")]
#[retired(3)]
pub enum E {
    #[error("a")]
    #[code(1, help = "Fix it.")]
    A,
    #[error("b")]
    #[code(1, help = "Fix it.")]
    B,
    #[error("c")]
    #[code(3, help = "Fix it.")]
    C,
}

fn main() {}
