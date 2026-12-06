use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, LineEnding};
use rsa::sha2::Sha256;
use rsa::traits::PublicKeyParts;
use rsa::{BoxedUint, PrivateKey, PublicKey};
use serde_json::{Value, json};

/// A freshly generated RS256 key: the PKCS#8 PEM to store and its public JWK.
pub struct GeneratedKey {
    pub private_pem: String,
    pub public_jwk: Value,
}

pub fn generate(kid: &str) -> Result<GeneratedKey, String> {
    let mut rng = getrandom4::SysRng;
    let key = PrivateKey::new(&mut rng, 2048).map_err(|error| error.to_string())?;
    let private_pem = key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|error| error.to_string())?
        .to_string();

    Ok(GeneratedKey {
        public_jwk: public_jwk(key.as_public_key(), kid),
        private_pem,
    })
}

pub fn public_jwk(key: &PublicKey, kid: &str) -> Value {
    json!({
        "kty": "RSA",
        "alg": "RS256",
        "use": "sig",
        "kid": kid,
        "n": URL_SAFE_NO_PAD.encode(key.n_bytes()),
        "e": URL_SAFE_NO_PAD.encode(key.e_bytes()),
    })
}

/// Signs `claims` as a compact RS256 JWS with the `kid` header.
pub fn sign(private_pem: &str, kid: &str, claims: &Value) -> Result<String, String> {
    let key = PrivateKey::from_pkcs8_pem(private_pem).map_err(|error| error.to_string())?;
    let header = json!({ "alg": "RS256", "typ": "JWT", "kid": kid });
    let signing_input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let signature = key
        .pkcs1v15_sign::<Sha256>(signing_input.as_bytes())
        .map_err(|error| error.to_string())?;

    Ok(format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

/// The claims of a compact JWS without checking its signature, only to find which key to
/// verify it with; never trust them before [`verify`] succeeds.
pub fn claims_unverified(token: &str) -> Result<Value, String> {
    let encoded = token.split('.').nth(1).ok_or("malformed token")?;
    decode_segment(encoded)
}

/// Verifies an RS256 signature against one of `jwks` (matched by `kid` when present) and
/// returns the claims. Callers check `iss`, `aud`, `exp` and the rest.
pub fn verify(token: &str, jwks: &Value) -> Result<Value, String> {
    let mut parts = token.split('.');
    let (Some(header_part), Some(claims_part), Some(signature_part), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err("malformed token".into());
    };

    let header = decode_segment(header_part)?;
    if header["alg"] != "RS256" {
        return Err("only RS256 tokens are accepted".into());
    }
    let kid = header["kid"].as_str();
    let keys = jwks["keys"].as_array().ok_or("the key set has no keys")?;
    let jwk = keys
        .iter()
        .find(|key| kid.is_none() || key["kid"].as_str() == kid)
        .ok_or("no key matches the token's kid")?;

    let signature = URL_SAFE_NO_PAD
        .decode(signature_part)
        .map_err(|_| "the signature isn't base64url")?;
    rsa_key(jwk)?
        .pkcs1v15_verify::<Sha256>(format!("{header_part}.{claims_part}").as_bytes(), &signature)
        .map_err(|_| "the signature doesn't verify".to_owned())?;

    decode_segment(claims_part)
}

fn rsa_key(jwk: &Value) -> Result<PublicKey, String> {
    let decode = |field: &str| -> Result<Vec<u8>, String> {
        URL_SAFE_NO_PAD
            .decode(jwk[field].as_str().ok_or(format!("the key has no {field}"))?)
            .map_err(|_| format!("the key's {field} isn't base64url"))
    };
    let n = BoxedUint::from_be_slice_vartime(&decode("n")?);
    let e = BoxedUint::from_be_slice_vartime(&decode("e")?);

    PublicKey::new(n, e).map_err(|error| error.to_string())
}

fn decode_segment(segment: &str) -> Result<Value, String> {
    let bytes = URL_SAFE_NO_PAD
        .decode(segment)
        .map_err(|_| "a token segment isn't base64url")?;
    serde_json::from_slice(&bytes).map_err(|_| "a token segment isn't JSON".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_tokens_verify_against_their_jwk_and_reject_tampering() {
        let key = generate("k1").expect("key generates");
        let token = sign(&key.private_pem, "k1", &json!({ "sub": "42" })).expect("token signs");
        let jwks = json!({ "keys": [key.public_jwk] });

        assert_eq!(verify(&token, &jwks).expect("verifies")["sub"], "42");

        let mut parts: Vec<&str> = token.split('.').collect();
        let forged = URL_SAFE_NO_PAD.encode(json!({ "sub": "1" }).to_string());
        parts[1] = &forged;
        assert!(verify(&parts.join("."), &jwks).is_err());
    }
}
