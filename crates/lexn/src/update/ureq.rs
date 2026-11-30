//! Built-in HTTPS client (feature `builtin-tls`).

use std::io::Read;
use std::time::Duration;

use anyhow::{Context, Result};

use super::{MAX_RESPONSE_BYTES, TIMEOUT_SECS};

/// `(status, body)`; the body is cut one byte past the size limit.
pub(super) fn get(url: &str, user_agent: &str) -> Result<(u16, Vec<u8>)> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(TIMEOUT_SECS)))
        .user_agent(user_agent)
        .https_only(true)
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent.get(url).call()?;
    let status = response.status().as_u16();
    let mut body = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut body)
        .with_context(|| format!("reading {url}"))?;
    Ok((status, body))
}
