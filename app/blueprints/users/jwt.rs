use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Serialize, Deserialize};
use std::{any::Any, time::{SystemTime, UNIX_EPOCH}};
use crate::configs::settings;
use uuid::Uuid;
use std::sync::OnceLock;   // make sure this import is at the top

static JWT: OnceLock<JwtConfig> = OnceLock::new();

pub fn jwt() -> &'static JwtConfig {
    JWT.get_or_init(|| JwtConfig::new().expect("failed to build JwtConfig"))
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]   // ← add this
#[serde(rename_all="lowercase")]
pub enum TokenType {Access, Refresh}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid, // user ID
    pub exp: u64, // expiration
    pub iat: u64, // initialized at
    pub jti: String, // JWT ID (for revocation)
    pub typ: TokenType,
}

pub struct JwtConfig {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    access_ttl: u64,
    refresh_ttl: u64
}

const ACCESS_TTL_SECONDS: u64 = 24 * 60 * 60;
const REFRESH_TTL_SECONDS: u64 = 7 * 24 * 60 * 60;

impl JwtConfig {
    pub fn new() -> Result<Self, jsonwebtoken::errors::Error> {
        let jwt_secret = settings().jwt_secret.as_bytes();

        Ok(Self {
            encoding_key: EncodingKey::from_secret(jwt_secret)?,
            decoding_key: DecodingKey::from_secret(jwt_secret)?,
            access_ttl: ACCESS_TTL_SECONDS,
            refresh_ttl: REFRESH_TTL_SECONDS,
        })
    }

    /// Access token lifetime in seconds (for `expires_in` in the login response).
    pub fn access_ttl(&self) -> u64 {
        self.access_ttl
    }

    pub fn issue_token(&self, user_id: &Uuid, typ: TokenType) -> Result<String, jsonwebtoken::errors::Error> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        
        let ttl = match typ {
            TokenType::Access => self.access_ttl,
            TokenType::Refresh => self.refresh_ttl,
        };

        let claims = Claims{
            sub: *user_id,
            exp: now + ttl,
            iat: now,
            jti: Uuid::new_v4().to_string(),
            typ,
        };

        encode(&Header::default(), &claims, &self.encoding_key)
    }

    pub fn verify_token(&self, token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
        let mut validations = Validation::default();
        validations.validate_exp = true;
        decode::<Claims>(token, &self.decoding_key, &validations)
        .map(|data| data.claims)
    }


}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main() {
        let jwt = JwtConfig::new().unwrap();
        println!("access ttl: {}, refresh ttl: {}", jwt.access_ttl, jwt.refresh_ttl);
    }

    // Shows what each step of the time chain in `issue` produces.
    #[test]
    fn time_steps() {
        let step1 = SystemTime::now();
        println!("1. SystemTime::now()          = {:?}", step1);

        let step2 = step1.duration_since(UNIX_EPOCH);
        println!("2. .duration_since(UNIX_EPOCH) = {:?}", step2);

        let step3 = step2.unwrap();
        println!("3. .unwrap()                   = {:?}", step3);

        let step4 = step3.as_secs();
        println!("4. .as_secs()                  = {}", step4);

        let exp = step4 + ACCESS_TTL_SECONDS;
        println!("5. now + ACCESS_TTL_SECONDS    = {}", exp);
    }

    #[test]
    fn issue_token(){
        let jwt = JwtConfig::new().unwrap();
        let user_id = Uuid::new_v4();

        let access = jwt.issue_token(&user_id, TokenType::Access).unwrap();
        let refresh = jwt.issue_token(&user_id, TokenType::Refresh).unwrap();

        println!("access token:\n{access}\n");
        println!("refresh token:\n{refresh}\n");

        let a = jwt.verify_token(&access).unwrap();
        let r = jwt.verify_token(&refresh).unwrap();
        println!("access claims:  {a:#?}");
        println!("refresh claims: {r:#?}");
        println!("access  lives {} s, typ {:?}", a.exp - a.iat, a.typ);
        println!("refresh lives {} s, typ {:?}", r.exp - r.iat, r.typ);

        assert_eq!(a.exp - a.iat, ACCESS_TTL_SECONDS);
        assert_eq!(r.exp - r.iat, REFRESH_TTL_SECONDS);
    }
}
