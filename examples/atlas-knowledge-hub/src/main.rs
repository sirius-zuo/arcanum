use anyhow::{Context, Result};
use atlas::demo::HttpModelProbe;
use atlas::samples::load_manifest;
use atlas::{assemble_app, build_state, Settings};
use std::path::Path;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    let _telemetry = arcanum_telemetry::init(arcanum_telemetry::TelemetryConfig::from_env());
    let settings = Settings::from_env()?;
    let state = Arc::new(build_state(settings).await?);
    let probe = Arc::new(HttpModelProbe::new()?);
    let s = &state.settings;
    let manifest = Arc::new(load_manifest(Path::new("samples")).context("load samples")?);

    std::fs::write(".arcanum-dev-key", &state.admin_key).context("write .arcanum-dev-key")?;

    let mcp = arcanum_mcp::McpServer::new(state.mcp.clone(), s.mcp_port);
    tokio::spawn(async move {
        if let Err(e) = mcp.start().await {
            eprintln!("MCP server stopped: {e}");
        }
    });

    let app = assemble_app(state.clone(), manifest, probe);
    // IPv6 literals need brackets in a socket address and in a URL.
    let shown = if s.host.contains(':') && !s.host.starts_with('[') {
        format!("[{}]", s.host)
    } else {
        s.host.clone()
    };
    let listener = tokio::net::TcpListener::bind(format!("{}:{}", shown, s.port))
        .await
        .with_context(|| format!("bind port {}", s.port))?;

    let ui = if Path::new(atlas::UI_DIST).is_dir() {
        format!("http://localhost:{}/", s.port)
    } else {
        "run make dev: http://localhost:5173".to_string()
    };
    println!("Atlas Knowledge Hub");
    println!("  API:      http://{}:{}", shown, s.port);
    println!("  UI:       {ui}");
    println!(
        "  Bind:     {} (set ATLAS_HOST to widen; MCP binds all interfaces)",
        s.host
    );
    println!("  MCP:      http://localhost:{}/mcp", s.mcp_port);
    let models = state.engine.models();
    println!(
        "  Model profile: {}",
        models.profile.as_deref().unwrap_or("custom")
    );
    for (role, route) in [
        ("Embedding", &models.embedding),
        ("Enrichment", &models.enrichment),
    ] {
        if let Some(route) = route {
            println!("  {role}: {} ({})", route.model, route.provider);
        }
    }
    for g in &state.generators {
        let mut marks = vec![];
        if g.is_default {
            marks.push("default");
        }
        if state.judge.as_deref() == Some(g.name.as_str()) {
            marks.push("judge");
        }
        let marks = if marks.is_empty() {
            String::new()
        } else {
            format!(" [{}]", marks.join(", "))
        };
        println!(
            "  Generator {} ({}, {}){marks}",
            g.name, g.protocol, g.model
        );
    }
    println!("  API key (admin, dev): {}", state.admin_key);

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
