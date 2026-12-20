use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use orqio_core::AppError;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiErrorBody {
    pub error: ApiErrorDetail,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiErrorDetail {
    pub code: String,
    pub message: String,
}

pub struct ApiError(pub AppError);

impl From<AppError> for ApiError {
    fn from(value: AppError) -> Self {
        Self(value)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match &self.0 {
            AppError::Validation(m) => (StatusCode::BAD_REQUEST, "validation_error", m.clone()),
            AppError::Unauthorized(m) => (StatusCode::UNAUTHORIZED, "unauthorized", m.clone()),
            AppError::Forbidden(m) => (StatusCode::FORBIDDEN, "forbidden", m.clone()),
            AppError::NotFound(m) => (StatusCode::NOT_FOUND, "not_found", m.clone()),
            AppError::Conflict(m) => (StatusCode::CONFLICT, "conflict", m.clone()),
            AppError::RateLimited(m) => {
                (StatusCode::TOO_MANY_REQUESTS, "rate_limited", m.clone())
            }
            AppError::Provider {
                code,
                message,
                permanent,
            } => {
                let st = if *permanent {
                    StatusCode::BAD_REQUEST
                } else {
                    StatusCode::BAD_GATEWAY
                };
                let c = code.clone();
                return (
                    st,
                    Json(ApiErrorBody {
                        error: ApiErrorDetail {
                            code: c,
                            message: message.clone(),
                        },
                    }),
                )
                    .into_response();
            }
            AppError::Config(m) | AppError::Crypto(m) | AppError::Database(m) | AppError::Internal(m) => {
                tracing::error!(error = %m, "Internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "An internal error occurred".to_string(),
                )
            }
        };

        (
            status,
            Json(ApiErrorBody {
                error: ApiErrorDetail {
                    code: code.to_string(),
                    message,
                },
            }),
        )
            .into_response()
    }
}
