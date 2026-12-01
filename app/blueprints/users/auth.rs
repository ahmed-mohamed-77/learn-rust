use axum::{extract::FromRequestParts, http::{header::AUTHORIZATION, request::Parts}};
use uuid::Uuid;
use super::exceptions::UserError;
use super::jwt::{jwt, TokenType};


pub struct AuthUser {
    pub user_id: Uuid,
}






