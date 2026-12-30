use derive_err::Error;

#[derive(Debug, Error)]
pub enum E {
    #[error("a")]
    #[code(1, help = "Fix it.")]
    A,
}

fn main() {}
