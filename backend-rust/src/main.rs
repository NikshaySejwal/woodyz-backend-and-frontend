use woodyz_backend_rust::{build_app_router, config::AppConfig, db::DbPool, jobs, state::AppState};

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
    if args.get(1).map(String::as_str) == Some("--job")
        && args.get(2).map(String::as_str) == Some("cleanup")
    {
        let retention_days = std::env::var("APP_AUDIT_RETENTION_DAYS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(365);
        let db = DbPool::from_env().await?;
        let pool = db.get().await?;
        let report = jobs::run_daily_cleanup(&pool, retention_days).await?;
        tracing::info!(
            deleted_audit_events = report.deleted_audit_events,
            deleted_rate_limits = report.deleted_rate_limits,
            deleted_reset_tokens = report.deleted_reset_tokens,
            "daily cleanup finished"
        );
        return Ok(());
    }
    if args.get(1).map(String::as_str) == Some("--bootstrap-admin") {
        let db = DbPool::from_env().await?;
        let pool = db.get().await?;
        let username = jobs::bootstrap_admin_from_env(&pool).await?;
        tracing::info!(%username, "bootstrapped initial admin user");
        return Ok(());
    }

    let cfg = AppConfig::from_env()?;
    let db = DbPool::from_env().await?;
    let state = AppState::new(cfg, db)?;
    let app = build_app_router(state);

    if std::env::var("AWS_LAMBDA_RUNTIME_API").is_ok() {
        lambda_http::run(app).await?;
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
