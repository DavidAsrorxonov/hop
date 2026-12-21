pub mod error;
pub mod model;
pub mod name;
pub mod resolve;
pub mod store;
pub mod sync;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_set() {
        assert!(!VERSION.is_empty())
    }
}
