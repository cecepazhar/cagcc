//! Generic Pro Licensing & Account client.

use crate::error::CafError;
use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};

/// CAGCC is a personal app with a single user, so this build is always Pro: no account,
/// subscription or licence token. Set to `false` before distributing it to anyone else, together
/// with `OWNER_BUILD` in `frontend/src/lib/ownerBuild.ts`.
pub const OWNER_BUILD: bool = true;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProStatus {
    pub is_pro: bool,
    pub plan: String,
    pub email: Option<String>,
    pub expires_at: Option<String>,
}

/// Compiled-in GCC Ed25519 public key for verifying license tokens.
/// Aligned with production GCC signing key.
pub fn public_key(version: u32) -> Option<VerifyingKey> {
    let compiled = match version {
        1 => option_env!("CATERM_PRO_LICENSE_PUBKEY_V1").or(Some(
            "4aed277ac7b92ee58778d3c5233ebda741c652c753e3dae7127f367dbb58d92f",
        )),
        2 => option_env!("CATERM_PRO_LICENSE_PUBKEY_V2"),
        _ => None,
    };
    #[cfg(debug_assertions)]
    let runtime = std::env::var("CATERM_PRO_LICENSE_PUBKEY").ok();
    #[cfg(not(debug_assertions))]
    let runtime: Option<String> = None;

    let hex_key = compiled.map(str::to_string).or(runtime)?;
    let bytes: [u8; 32] = hex::decode(hex_key.trim()).ok()?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()
}

pub fn key_configured() -> bool {
    public_key(1).is_some()
}

pub fn get_pro_status() -> Result<ProStatus, CafError> {
    Ok(ProStatus {
        is_pro: OWNER_BUILD,
        plan: if OWNER_BUILD { "lifetime" } else { "free" }.to_string(),
        email: None,
        expires_at: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_build_is_pro_without_account_or_expiry() {
        let status = get_pro_status().expect("status");
        assert_eq!(status.is_pro, OWNER_BUILD);
        assert_eq!(status.plan, "lifetime");
        assert!(status.email.is_none() && status.expires_at.is_none());
    }
}
