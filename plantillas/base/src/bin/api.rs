#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    // nodia:si cuentas
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        return plantilla_app::modules::accounts::run_command(&args).await;
    }
    // nodia:fin

    plantilla_app::platform::server::run().await
}
