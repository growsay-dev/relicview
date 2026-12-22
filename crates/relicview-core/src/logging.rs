use tracing_subscriber::EnvFilter;

/// Log to stderr, so stdout stays clean for CLI output that may be piped.
/// `RUST_LOG` overrides `default_filter` when set.
pub fn init(default_filter: &str) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| default_filter.into());
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
}
