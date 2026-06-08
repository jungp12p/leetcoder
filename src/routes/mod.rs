use axum::{
    routing::{get, post},
    Router,
};

use crate::handlers::{root_handler, greet_user, register_user, login_user, profile_handler};
use sqlx::PgPool;


pub fn create_routes() -> Router<PgPool> {
    Router::new()
        .route("/", get(root_handler))
        .route("/greet", post(greet_user))
        .route("/register", post(register_user))
        .route("/login", post(login_user))
        .route("/profile", get(profile_handler))
}