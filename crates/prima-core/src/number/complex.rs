use super::Number;

/// The payload of [`Number::Complex`] (`re + im·i`), boxed as a unit so `Number` stays 16 bytes
/// (spec §6.1): two inline `Box` fields would be a 16-byte payload with no spare niche, forcing the
/// enum tag out to 24 bytes. Boxed, the largest remaining variant is `Real` (16 bytes), whose spare
/// discriminants host the `Number` tag for free.
#[derive(Debug, Clone, PartialEq)]
pub struct Complex {
    pub re: Number,
    pub im: Number,
}
