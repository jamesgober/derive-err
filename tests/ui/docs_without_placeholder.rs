use derive_err::Error;

#[derive(Debug, Error)]
#[namespace("DB")]
#[docs("https://example.com")]
pub enum E {
    #[error("a")]
    A,
}

fn main() {}
