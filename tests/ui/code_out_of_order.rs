use derive_err::Error;

#[derive(Debug, Error)]
#[namespace("DB")]
pub enum E {
    #[error("a")]
    #[code(1, help = "Fix it.", name = A)]
    A,
}

fn main() {}
