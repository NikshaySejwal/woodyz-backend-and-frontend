use lambda_http::{lambda_runtime, request::LambdaRequest, service_fn, Adapter, LambdaEvent};
use serde_json::{json, Value};
use tower::ServiceExt;
use woodyz_backend_rust::{
    build_app_router,
    config::AppConfig,
    dao::{Dao, DbBackend},
    jobs,
    state::AppState,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--migrate") {
        let dao = Dao::from_env().await?;
        let Some(db) = dao.postgres_pool() else {
            tracing::info!("DB_BACKEND=dynamodb does not require SQL migrations");
            return Ok(());
        };
        let pool = db.get().await?;
        let report = jobs::run_migrations(&pool).await?;
        tracing::info!(
            executed = report.executed,
            skipped_existing = report.skipped_existing,
            "SQL migrations finished"
        );
        return Ok(());
    }
    if args.get(1).map(String::as_str) == Some("--job")
        && args.get(2).map(String::as_str) == Some("cleanup")
    {
        let retention_days = std::env::var("APP_AUDIT_RETENTION_DAYS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(365);
        let dao = Dao::from_env().await?;
        let report = jobs::run_daily_cleanup(&dao, retention_days).await?;
        tracing::info!(
            deleted_audit_events = report.deleted_audit_events,
            deleted_rate_limits = report.deleted_rate_limits,
            deleted_reset_tokens = report.deleted_reset_tokens,
            "daily cleanup finished"
        );
        return Ok(());
    }
    if args.get(1).map(String::as_str) == Some("--bootstrap-admin") {
        let dao = Dao::from_env().await?;
        let username = jobs::bootstrap_admin_from_env(&dao).await?;
        tracing::info!(%username, "bootstrapped initial admin user");
        return Ok(());
    }

    let cfg = AppConfig::from_env()?;
    let retention_days = cfg.audit_retention_days;
    let dao = Dao::from_env().await?;
    tracing::info!(backend = %dao.backend().as_str(), "initialized DAO");
    if dao.backend() == DbBackend::DynamoDb {
        tracing::info!(
            "DynamoDB TTL handles rate_limits, reset tokens, and audit retention automatically"
        );
    }
    let state = AppState::new(cfg, dao.clone())?;
    let app = build_app_router(state);

    if std::env::var("AWS_LAMBDA_RUNTIME_API").is_ok() {
        lambda_runtime::run(service_fn(move |event: LambdaEvent<Value>| {
            let app = app.clone();
            let dao = dao.clone();
            async move {
                if event.payload.get("job").and_then(Value::as_str) == Some("cleanup") {
                    let report = jobs::run_daily_cleanup(&dao, retention_days).await?;
                    return Ok::<Value, lambda_runtime::Error>(json!({
                        "job": "cleanup",
                        "deletedAuditEvents": report.deleted_audit_events,
                        "deletedRateLimits": report.deleted_rate_limits,
                        "deletedResetTokens": report.deleted_reset_tokens,
                    }));
                }
                let http_req: LambdaRequest = serde_json::from_value(event.payload)?;
                let resp = Adapter::from(app)
                    .oneshot(LambdaEvent::new(http_req, event.context))
                    .await?;
                Ok(serde_json::to_value(resp)?)
            }
        }))
        .await?;
    } else {
        let port: u16 = std::env::var("PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8080);
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        tracing::info!(%addr, "listening locally");
        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, app).await?;
    }

    Ok(())
}
