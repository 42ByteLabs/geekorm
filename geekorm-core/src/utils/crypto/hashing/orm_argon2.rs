//! # GeekORM Argon2 implementation
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};

/// Generate a hash using Argon2
pub(crate) fn generate_hash_argon2(data: String) -> Result<String, crate::Error> {
    // The hasher generates a random salt using the operating system RNG.
    let argon2 = Argon2::default();

    match argon2.hash_password(data.as_bytes()) {
        Ok(hash) => Ok(hash.to_string()),
        Err(e) => Err(crate::Error::HashingError(format!(
            "Error hashing password: {}",
            e
        ))),
    }
}

pub(crate) fn verify_hash_argon2(data: String, hash: String) -> Result<bool, crate::Error> {
    let hasher = PasswordHash::new(&hash)
        .map_err(|e| crate::Error::HashingError(format!("Error parsing password hash: {}", e)))?;
    match Argon2::default().verify_password(data.as_bytes(), &hasher) {
        Ok(_) => Ok(true),
        Err(_) => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hasing_argon2() {
        let clear_text = "super-secret-geekorm-password";
        let cipher_text = generate_hash_argon2(clear_text.to_string()).unwrap();

        // Split out the PHC and make sure it follows the spec
        let comps: Vec<&str> = cipher_text.split('$').collect();
        assert_eq!(comps.len(), 6);
        assert_eq!(comps.get(1).unwrap(), &"argon2id");

        let params: Vec<&str> = comps.get(3).unwrap().split(',').collect();
        for param in params.iter() {
            if param.starts_with("i=") {
                assert_eq!(param, &"i=210000");
            } else if param.starts_with("l=") {
                assert_eq!(param, &"l=32");
            }
        }

        let salt = comps.get(4).unwrap();
        assert!(salt.len() > 12);

        let result = verify_hash_argon2(clear_text.to_string(), cipher_text).unwrap();
        assert_eq!(result, true);
    }

    #[test]
    fn verifies_existing_phc_hash() {
        // Argon2 0.5's reference vector; upgrading must not invalidate stored hashes.
        let hash =
            "$argon2id$v=19$m=256,t=2,p=1$c29tZXNhbHQ$nf65EOgLrQMR/uIPnA4rEsF5h7TKyQwu9U1bMCHGi/4";
        assert!(verify_hash_argon2("password".into(), hash.into()).unwrap());
        assert!(!verify_hash_argon2("wrong-password".into(), hash.into()).unwrap());
        assert!(verify_hash_argon2("password".into(), "invalid hash".into()).is_err());
    }

    #[test]
    fn generates_independent_salts() {
        let first = generate_hash_argon2("password".into()).unwrap();
        let second = generate_hash_argon2("password".into()).unwrap();
        assert_ne!(first.split('$').nth(4), second.split('$').nth(4));
        assert!(verify_hash_argon2("password".into(), first).unwrap());
        assert!(verify_hash_argon2("password".into(), second).unwrap());
    }
}
