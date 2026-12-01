use super::exceptions::UserError;
use super::models::User;
use anyhow::Error;
use argon2::{
    Argon2, password_hash::{self, PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use sqlx::PgPool;
use uuid::Uuid;
use serde::{Serialize, Deserialize};
use jsonwebtoken::{
    decode, encode, DecodingKey, EncodingKey, Header, Validation
};
use std::time::{SystemTime, UNIX_EPOCH};
use crate::configs::db::db;
use super::schema::{SignUpRequest, LoginResponse, LoginRequest, RefreshRequest};
use super::jwt::{jwt, TokenType};

impl User {
    pub async fn password_hash(password: &str) -> Result<String, Error> {
        let hashing: PasswordHash = Argon2::default().hash_password(password.as_bytes())?;
        Ok(hashing.to_string())
    }

    pub async fn verify_password(db: &PgPool, email: &str, password: &str) -> Result<User, UserError>{
        // NOTE => check the user already exists or nor
        let user_details: User = User::check_user(db, email).await?;

        let hash = PasswordHash::new(&user_details.password_hash)
            .map_err(|_| UserError::WrongPassword)?;

        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .map_err(|_| UserError::WrongPassword)?;
        Ok(user_details)
    }

    pub async fn check_user(db: &PgPool, email: &str) -> Result<User, UserError> {
        let user = sqlx::query_as("SELECT * FROM users WHERE email = $1 AND is_active IS true AND deleted_at IS NULL")
            .bind(email)
            .fetch_optional(db)
            .await?
            .ok_or(UserError::UserNotFound)?;
        Ok(user)
    }

    pub async fn create_user(db: &PgPool, user: &SignUpRequest) -> Result<User, UserError>{
        let hash_password = Self::password_hash(&user.password)
            .await
            .map_err(|e| UserError::Internal(e.to_string()))?;
        // hash user password
        let result = sqlx::query_as(
            "INSERT INTO users (first_name, last_name, email, password_hash)
            VALUES ($1, $2, $3, $4) RETURNING *",
        )
        .bind(&user.first_name)
        .bind(&user.last_name)
        .bind(&user.email)
        .bind(&hash_password)
        .fetch_one(db)
        .await;
        
        match result {
            Ok(new_user) => Ok(new_user),
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Err(UserError::EmailTaken),
            Err(e) => Err(UserError::Database(e)),
        }
    }



    pub async fn sign_up(db: &PgPool, user: &SignUpRequest) -> Result<LoginResponse, UserError> {
        // validate the user exists (no `?`: "not found" is the good case here)
        let fetch_user = Self::check_user(db, &user.email).await;
        if fetch_user.is_ok() {
            return Err(UserError::EmailTaken);
        }

        let user_details = Self::create_user(db, user).await?;

        let access_token = jwt()
            .issue_token(&user_details.id, TokenType::Access)
            .map_err(|e| UserError::Internal(e.to_string()))?;
        let refresh_token = jwt()
            .issue_token(&user_details.id, TokenType::Refresh)
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(LoginResponse::new(access_token, refresh_token, jwt().access_ttl()))
    }

    pub async fn login(db: &PgPool, user: &LoginRequest) -> Result<LoginResponse, UserError> {
        let user_details = match Self::verify_password(db, &user.email, &user.password).await {
            Ok(u) => u,
            Err(_) => return Err(UserError::WrongPassword),
        };

        let access_token = jwt()
            .issue_token(&user_details.id, TokenType::Access)
            .map_err(|e| UserError::Internal(e.to_string()))?;
        let refresh_token = jwt()
            .issue_token(&user_details.id, TokenType::Refresh)
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(LoginResponse::new(access_token, refresh_token, jwt().access_ttl()))

    }

    pub async fn refresh(db: &PgPool, body: &RefreshRequest) -> Result<LoginResponse, UserError> {
        // 1. signature + expiry check (any failure → 401, details not leaked)
        let claims = jwt()
            .verify_token(&body.refresh_token)
            .map_err(|_| UserError::InvalidToken)?;

        // 2. an access token must not be usable as a refresh token
        if claims.typ != TokenType::Refresh {
            return Err(UserError::InvalidToken);
        }

        // 3. the user may have been deactivated/deleted since the token was issued
        let user: User = sqlx::query_as(
            "SELECT * FROM users WHERE id = $1 AND is_active IS true AND deleted_at IS NULL",
        )
        .bind(claims.sub)
        .fetch_optional(db)
        .await?
        .ok_or(UserError::InvalidToken)?;

        // 4. rotation: hand out a brand-new pair
        let access_token = jwt()
            .issue_token(&user.id, TokenType::Access)
            .map_err(|e| UserError::Internal(e.to_string()))?;
        let refresh_token = jwt()
            .issue_token(&user.id, TokenType::Refresh)
            .map_err(|e| UserError::Internal(e.to_string()))?;

        Ok(LoginResponse::new(access_token, refresh_token, jwt().access_ttl()))
    }
}
