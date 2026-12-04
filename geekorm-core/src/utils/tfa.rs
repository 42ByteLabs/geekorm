//! # Two Factor Authentication
//!
//! ```rust
//! # #[cfg(feature = "two-factor-auth")] {
//! use geekorm::prelude::*;
//!
//! let tfa = TwoFactorAuth::new();
//!
//! let code = tfa.generate_current().unwrap();
//! # assert_eq!(code.len(), 6);
//!
//! let value: Value = tfa.into();
//! # assert!(matches!(value, geekorm::Value::Json(_)));
//!
//! let totp2: TwoFactorAuth = value.into();
//! # }
//! ```

use crate::Value;
use std::fmt::Display;
use totp_rs::{Algorithm, Builder, Totp};

/// Two Factor Authentication
#[derive(Debug, Clone, serde::Serialize)]
pub struct TwoFactorAuth {
    totp: Totp,
}

impl TwoFactorAuth {
    /// Create a new TwoFactorAuth
    ///
    /// If `qr` feature is enabled, it will use the `KONARR_TFA_ISSUER` and `KONARR_TFA_ACCOUNT_NAME` environment variables
    pub fn new() -> Self {
        #[cfg(feature = "two-factor-auth-qr")]
        let issuer = match std::env::var("GEEKORM_TFA_ISSUER") {
            Ok(issuer) => Some(issuer),
            Err(_) => Some(env!("CARGO_PKG_NAME").to_string()),
        };
        #[cfg(feature = "two-factor-auth-qr")]
        let account_name = match std::env::var("GEEKORM_TFA_ACCOUNT_NAME") {
            Ok(account_name) => account_name,
            Err(_) => env!("CARGO_PKG_NAME").to_string(),
        };

        let builder = Builder::new().with_algorithm(Algorithm::SHA256);
        #[cfg(feature = "two-factor-auth-qr")]
        let builder = builder.with_issuer(issuer).with_account_name(account_name);

        Self {
            totp: builder.build_noncompliant(),
        }
    }

    /// Create a new TwoFactorAuth with an issuer and account name
    #[cfg(feature = "two-factor-auth-qr")]
    pub fn new_with_issuer(issuer: impl Into<String>, account_name: impl Into<String>) -> Self {
        Self {
            totp: Builder::new()
                .with_algorithm(Algorithm::SHA256)
                .with_issuer(Some(issuer.into()))
                .with_account_name(account_name.into())
                .build_noncompliant(),
        }
    }

    /// Generate a new TOTP
    pub fn generate_current(&self) -> Result<String, crate::Error> {
        Ok(self.totp.generate_current().to_string())
    }

    /// Check the one-time passcode is valid
    pub fn check<'a>(&self, code: impl Into<&'a str>) -> Result<bool, crate::Error> {
        Ok(self.totp.check_current(code.into()).is_some())
    }
}

impl Display for TwoFactorAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "TwoFactorAuth({}, {}, {})",
            self.totp.algorithm(),
            self.totp.skew(),
            self.totp.step()
        )
    }
}

impl From<TwoFactorAuth> for Value {
    fn from(value: TwoFactorAuth) -> Self {
        serde_json::to_vec(&value.totp)
            .map(Value::Json)
            .unwrap_or(Value::Null)
    }
}

impl From<&TwoFactorAuth> for Value {
    fn from(value: &TwoFactorAuth) -> Self {
        serde_json::to_vec(&value.totp)
            .map(Value::Json)
            .unwrap_or(Value::Null)
    }
}

impl From<Value> for TwoFactorAuth {
    fn from(value: Value) -> Self {
        match value {
            Value::Blob(s) | Value::Json(s) => serde_json::from_slice(&s).unwrap(),
            Value::Text(t) => serde_json::from_str(&t).unwrap(),
            _ => {
                panic!("Error parsing unknown type")
            }
        }
    }
}

impl<'de> serde::de::Deserialize<'de> for TwoFactorAuth {
    fn deserialize<D>(deserializer: D) -> Result<TwoFactorAuth, D::Error>
    where
        D: serde::de::Deserializer<'de>,
    {
        /// Custom vistor for TOTP
        pub struct TFAVisitor;

        impl<'de> serde::de::Visitor<'de> for TFAVisitor {
            type Value = TwoFactorAuth;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a TwoFactorAuth struct")
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                serde_json::from_str(value).map_err(serde::de::Error::custom)
            }

            fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let mut value: serde_json::Value = serde::de::Deserialize::deserialize(
                    serde::de::value::MapAccessDeserializer::new(map),
                )?;
                // Serde wraps TwoFactorAuth in `totp`, while database values are flat.
                if let Some(totp) = value.get_mut("totp") {
                    value = totp.take();
                }
                // totp-rs 6 expects base32 in JSON; existing databases contain bytes.
                if let Some(secret) = value.get_mut("secret")
                    && secret.is_array()
                {
                    let bytes: Vec<u8> =
                        serde_json::from_value(secret.take()).map_err(serde::de::Error::custom)?;
                    *secret = serde_json::Value::String(totp_rs::Secret::from(bytes).to_base32());
                }
                let totp = serde_json::from_value(value).map_err(serde::de::Error::custom)?;

                Ok(TwoFactorAuth { totp })
            }

            fn visit_seq<A>(self, seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let v: Vec<u8> = serde::de::Deserialize::deserialize(
                    serde::de::value::SeqAccessDeserializer::new(seq),
                )?;
                self.visit_bytes(&v)
            }

            fn visit_bytes<E>(self, value: &[u8]) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                serde_json::from_slice(value).map_err(serde::de::Error::custom)
            }
        }

        deserializer.deserialize_struct("TwoFactorAuth", &["totp"], TFAVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_and_checks_tokens() {
        let tfa = TwoFactorAuth::new();
        let code = tfa.generate_current().unwrap();
        assert_eq!(code.len(), 6);
        assert!(tfa.check(code.as_str()).unwrap());
        assert!(!tfa.check("invalid").unwrap());
        assert!(!tfa.check("").unwrap());
        assert_eq!(tfa.to_string(), "TwoFactorAuth(SHA256, 1, 30)");
    }

    #[test]
    fn stored_value_round_trip() {
        let tfa = TwoFactorAuth::new();
        let value = Value::from(&tfa);
        assert!(matches!(value, Value::Json(_)));
        let restored = TwoFactorAuth::from(value);
        assert_eq!(tfa.totp, restored.totp);
        let json = serde_json::to_string(&tfa).unwrap();
        let restored: TwoFactorAuth = serde_json::from_str(&json).unwrap();
        assert_eq!(tfa.totp, restored.totp);
    }

    #[test]
    fn reads_legacy_secret_bytes() {
        // totp-rs 5 serialized the secret as an array, not a base32 string.
        let legacy = serde_json::json!({
            "algorithm": "SHA256",
            "digits": 6,
            "skew": 1,
            "step": 30,
            "secret": b"12345678901234567890123456789012".to_vec(),
            "issuer": "GeekORM",
            "account_name": "test"
        });
        let tfa: TwoFactorAuth = serde_json::from_value(legacy).unwrap();
        // RFC 6238 SHA256 vector at timestamp 59, truncated to six digits.
        assert_eq!(tfa.totp.generate(59).to_string(), "119246");
    }

    #[cfg(feature = "two-factor-auth-qr")]
    #[test]
    fn preserves_issuer_and_account_name() {
        let tfa = TwoFactorAuth::new_with_issuer("GeekORM", "test");
        assert_eq!(tfa.totp.issuer(), Some("GeekORM"));
        assert_eq!(tfa.totp.account_name(), "test");
        let restored = TwoFactorAuth::from(Value::from(&tfa));
        assert_eq!(tfa.totp, restored.totp);
    }
}
