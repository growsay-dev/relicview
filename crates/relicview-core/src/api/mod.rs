//! HTTP clients for external web APIs.

mod drops;
mod http;
mod warframestat;

pub use drops::{DropDataClient, parse_all};
pub use warframestat::WarframeStatClient;
