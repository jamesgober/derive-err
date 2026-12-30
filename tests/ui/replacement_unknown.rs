use derive_err::Error;

#[derive(Debug, Error)]
#[namespace("DB")]
pub enum E {
    #[error("a")]
    #[code(1, help = "Fix it.", deprecated = "1.0.0", replacement = 2)]
    A,
}

fn main() {}
