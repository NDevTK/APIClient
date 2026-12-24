//! The random key of each engine instance (solver/env_record.h's ENV_RANDOM_KEY), from which every random value a page reads is
//! drawn (core/crypto/random_source.h). Each is the system's own randomness, so no two instances draw the same values: a page
//! that encrypts in two of them never uses one initialization vector twice.

const SIZE: usize = 32;

/// One instance's random key. It has no `Debug`, so no log can state it.
pub struct RandomKey([u8; SIZE]);

impl RandomKey {
    pub fn draw() -> RandomKey {
        let mut key = [0; SIZE];
        apiclient_sandbox::platform::fill_random(&mut key);
        RandomKey(key)
    }

    /// The key's line of the environment an instance adopts.
    pub fn line(&self) -> String {
        let hex: String = self.0.iter().map(|b| format!("{b:02x}")).collect();
        format!("random-key 0 {hex}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_stated_as_64_hexadecimal_digits() {
        let line = RandomKey([0x5a; SIZE]).line();
        assert_eq!(line, format!("random-key 0 {}\n", "5a".repeat(SIZE)));
        assert_ne!(RandomKey::draw().line(), RandomKey::draw().line());
    }
}
