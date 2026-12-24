#[tokio::main]
async fn main() -> anyhow::Result<()> {
    plantilla_app::platform::server::run().await
}
