use serde_json::Value;

use crate::services::net_guard;

/// Fires the form's callback URL (fire-and-forget). The target is validated
/// first: only http(s), and the host must resolve to public addresses only; the
/// connection is pinned to those addresses and redirects are not followed, so
/// the check cannot be sidestepped by DNS rebinding or a redirect to an
/// internal service.
pub fn fire_webhook(url: String, payload: Value) {
    tokio::spawn(async move {
        let (parsed, addrs) = match net_guard::check_url(&url).await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(error = %e, "Webhook refused");
                return;
            }
        };
        let Some(host) = parsed.host_str().map(str::to_string) else { return };
        let client = match reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(10))
            .resolve_to_addrs(&host, &addrs)
            .build()
        {
            Ok(c) => c,
            Err(e) => {
                tracing::error!(error = %e, "Webhook client could not be built");
                return;
            }
        };
        if let Err(e) = client.post(parsed).json(&payload).send().await {
            tracing::debug!(error = %e, "Webhook delivery failed");
        }
    });
}
