//! The proxy's start: its settings from the environment, then the listener.

use proxy::config::ProxyConfig;
use proxy::listener::Listener;
use proxy::log::Log;
use proxy::places::PlacesWatch;
use proxy::pool_watch::PoolWatch;
use proxy::proxy::Proxy;
use proxy::unreached::UnreachedWatch;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    // First, before any thread starts: the controller's SIGTERM asks this process to finish what it answers and leave, and every thread
    // started from here holds it back for the one that waits for it (Drain::leave_when_told).
    let held = os::Signals::hold_terminate();
    let config = match ProxyConfig::from_lookup(|name| std::env::var(name).ok()) {
        Ok(config) => config,
        Err(words) => {
            Log::line(&format!("caravan-proxy: {words}"));
            return ExitCode::from(2);
        }
    };
    let proxy = Arc::new(Proxy::new(config));
    match held {
        Ok(()) => proxy.drain.leave_when_told(),
        Err(error) => Log::line(&format!("caravan-proxy: SIGTERM cannot be held back ({error}): it ends this process at once")),
    }
    match Listener::open(Arc::clone(&proxy)) {
        Ok(listener) => {
            proxy.start_state_writer();
            PoolWatch::start(&proxy);
            PlacesWatch::start(&proxy);
            UnreachedWatch::start(&proxy);
            proxy.access.keep_sign_ins();
            let left = listener.serve();
            // With the process goes what it alone knows.
            proxy.access.save_sign_ins();
            left
        }
        Err(words) => {
            Log::line(&format!("caravan-proxy: {words}"));
            ExitCode::from(1)
        }
    }
}
