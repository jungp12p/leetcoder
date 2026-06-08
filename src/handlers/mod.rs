use axum::{Json, extract::State};
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use uuid::Uuid;

use argon2::{
    Argon2,
    PasswordHasher,
    PasswordHash,
    PasswordVerifier,
};

use argon2::password_hash::{SaltString, rand_core::OsRng};

use jsonwebtoken::{
    encode,
    decode,
    Header,
    Validation,
    EncodingKey,
    DecodingKey,
};
use chrono::{Utc, Duration};

/// A simple health check endpoint
#[derive(Serialize)]
pub struct HealthResponse {
    status: String,
}

/// Handler for the root endpoint, returning a structured JSON response.
pub async fn root_handler() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

/// A request to greet a user
#[derive(Deserialize)]
pub struct GreetRequest {
    username: String,
}

#[derive(Serialize)]
pub struct GreetResponse {
    message: String,
}

#[derive(Serialize)]
pub struct ProfileResponse {
    message: String,
}

pub async fn greet_user(
    State(_db): State<PgPool>,
    Json(payload): Json<GreetRequest>,
) -> Json<GreetResponse> {
    Json(GreetResponse {
        message: format!("Hello, {}", payload.username),
    })
}


#[derive(Deserialize)]
pub struct RegisterRequest {
    username: String,
    password: String,
}

#[derive(Serialize)]
pub struct RegisterResponse {
    message: String,
}

/// Handler for registering a new user
pub async fn register_user(
    State(db): State<PgPool>,
    Json(payload): Json<RegisterRequest>,
) -> Json<RegisterResponse> {

    // 1. create user id
    let user_id = Uuid::new_v4();

    // 2. create password salt
    let salt = SaltString::generate(&mut OsRng);

    // 3. hash password
    let argon2 = Argon2::default();

    let password_hash = argon2
        .hash_password(payload.password.as_bytes(), &salt)
        .unwrap()
        .to_string();

    // 4. insert into database
    let result = sqlx::query!(
        r#"
        INSERT INTO users (id, username, password_hash)
        VALUES ($1, $2, $3)
        "#,
        user_id,
        payload.username,
        password_hash
    )
    .execute(&db)
    .await;
    match result {
        Ok(_) => {
            return Json(RegisterResponse {
                message: "User created successfully".to_string(),
            });
        }

        Err(e) => {
            // duplicate username error code in Postgres = 23505
            if let Some(db_error) = e.as_database_error() {
                if db_error.code().as_deref() == Some("23505") {
                    return Json(RegisterResponse {
                        message: "Username already exists".to_string(),
                    });
                }
            }

            println!("DB error: {:?}", e);

            return Json(RegisterResponse {
                message: "Internal server error".to_string(),
            });
        }
    }

    // 5. response already returned from match above
}

const SECRET: &str = "my_secret_key_change_later";

#[derive(Deserialize)]
pub struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    token: String,
}

#[derive(Serialize, Deserialize)]
pub struct Claims {
    sub: String,   // user id or username
    exp: usize,    // expiration timestamp
}

pub async fn login_user(
    State(db): State<PgPool>,
    Json(payload): Json<LoginRequest>,
) -> Json<LoginResponse> {

    let user = sqlx::query!(
        r#"
        SELECT password_hash
        FROM users
        WHERE username = $1
        "#,
        payload.username
    )
    .fetch_one(&db)
    .await;

    let user = match user {
        Ok(u) => u,
        Err(_) => {
            return Json(LoginResponse {
                token: "invalid".to_string(),
            });
        }
    };

    let parsed_hash = PasswordHash::new(&user.password_hash);

    let is_valid = match parsed_hash {
        Ok(hash) => Argon2::default()
            .verify_password(payload.password.as_bytes(), &hash)
            .is_ok(),
        Err(_) => false,
    };

    if !is_valid {
        return Json(LoginResponse {
            token: "invalid".to_string(),
        });
    }

    // Create a JWT token
    let expiration = Utc::now()
        .checked_add_signed(Duration::hours(24))
        .unwrap()
        .timestamp() as usize;

    let claims = Claims {
        sub: payload.username,
        exp: expiration,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .unwrap();

    Json(LoginResponse { token })
}

fn verify_jwt(headers: &HeaderMap) -> Option<String> {
    // Get authorization header
    let token = headers.get("Authorization")?;

    // Convert header to string
    let auth_str = token.to_str().ok()?;

    // Remove "Bearer " prefix
    let token = auth_str.strip_prefix("Bearer ")?;

    // Decode and verify JWT
    let decoded = decode::<Claims>(
        token,
        &DecodingKey::from_secret(SECRET.as_bytes()),
        &Validation::default(),
    ).ok()?;

    Some(decoded.claims.sub)
}

pub async fn profile_handler(headers: HeaderMap,) -> Json<ProfileResponse> {

    let claims = verify_jwt(&headers);

    match claims {
        Some(claims) => Json(ProfileResponse {
            message: format!("Welcome to your profile, {}!", claims),
        }),
        
        None => Json(ProfileResponse {
            message: "Unauthorized".to_string() 
        }),
    }
}

#[derive(Deserialize)]
pub struct CreateProblemRequest {
    title: String,
    description: String,
    difficulty: String,
}

#[derive(Serialize)]
pub struct CreateProblemResponse {
    message: String,
}

pub async fn create_problem(
    State(db): State<PgPool>,
    Json(payload): Json<CreateProblemRequest>,
) -> Json<CreateProblemResponse> {

    sqlx::query!(
        r#"
        INSERT INTO problems (title, description, difficulty)
        VALUES ($1, $2, $3)
        "#,
        payload.title,
        payload.description,
        payload.difficulty
    )
    .execute(&db)
    .await
    .unwrap();

    Json(CreateProblemResponse {
        message: "Problem created successfully".to_string(),
    })
}

