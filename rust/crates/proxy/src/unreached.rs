//! The providers no connection could be made to (issue #772).
//!
//! A request learns it by waiting: an address nobody answers at holds it for the whole of a connection's limit. One request may pay that and
//! not every one after it, so the address is remembered here, and the pools ask its rows last: a row that may serve goes first, and a pool with
//! nothing else asks the provider as ever. It is the address that is remembered and not the account: two accounts of one provider are silent
//! together, and the page of a subscription's limits stands there too. Nor does a request find out that the provider is back: a watch of its own
//! tries the address until it takes a connection.

use crate::log::Log;
use crate::provider_request::ProviderRequest;
use crate::proxy::Proxy;
use files::Settings;
use net::Target;
use rules::{CloudProvider, RowWork};
use std::collections::BTreeSet;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The addresses that took no connection when one was last tried.
#[derive(Debug, Default)]
pub struct Unreached {
    places: Mutex<BTreeSet<Target>>,
}

impl Unreached {
    fn places(&self) -> MutexGuard<'_, BTreeSet<Target>> {
        self.places.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// No connection could be made to where `provider` is.
    pub fn note(&self, provider: &CloudProvider) {
        if let Some(place) = ProviderRequest::target_of(provider) {
            self.places().insert(place);
        }
    }

    /// `provider` answered.
    pub fn clear(&self, provider: &CloudProvider) {
        if let Some(place) = ProviderRequest::target_of(provider) {
            self.places().remove(&place);
        }
    }

    /// Whether the last connection to where `provider` is could not be made.
    pub fn holds(&self, provider: &CloudProvider) -> bool {
        let places = self.places();
        !places.is_empty() && ProviderRequest::target_of(provider).is_some_and(|place| places.contains(&place))
    }

    /// The addresses to try again, of those `asked`: one no row goes to any more is forgotten.
    fn of(&self, asked: &BTreeSet<Target>) -> Vec<Target> {
        let mut places = self.places();
        places.retain(|place| asked.contains(place));
        places.iter().cloned().collect()
    }
}

/// Tries each of the addresses until it takes a connection: one thread, one address at a time, and nothing is sent. With none to try it only
/// sleeps.
pub struct UnreachedWatch;

impl UnreachedWatch {
    /// The rest between two rounds.
    const BEAT: Duration = Duration::from_secs(10);

    /// The watch, on a thread of its own: a connection may take its ten seconds.
    pub fn start(proxy: &Arc<Proxy>) {
        let proxy = Arc::clone(proxy);
        let watch = std::thread::Builder::new().name("unreached-watch".into()).spawn(move || {
            while !proxy.drain.is_on() {
                Self::round(&proxy);
                std::thread::sleep(Self::BEAT);
            }
        });
        if let Err(error) = watch {
            Log::line(&format!("caravan-proxy: no thread for the watch of the unreached providers: {error}"));
        }
    }

    /// Every address tried once: one that takes a connection is asked by the next request again. Of settings that have not read since the start nobody
    /// knows the rows, and nothing is forgotten by them. A file that stops reading later leaves its last rows in force (issue #769): the round goes by those.
    fn round(proxy: &Proxy) {
        let settings = proxy.settings.current();
        if settings.unread || !settings.models.sure() {
            return;
        }
        for place in proxy.pools.unreached.of(&Self::asked(&settings)) {
            if proxy.access.dial::<io::Error>(&place, &mut || Ok(())).is_ok() {
                proxy.pools.unreached.places().remove(&place);
            }
        }
    }

    /// Where the pools' rows go.
    fn asked(settings: &Settings) -> BTreeSet<Target> {
        let models = &settings.models;
        let rows = models.file_pools().iter().flat_map(|pool| &pool.rows);
        rows.filter_map(|row| match &row.work {
            RowWork::Account { account, .. } => ProviderRequest::target_of(&models.provider(account)?),
            RowWork::Output(_) | RowWork::Open => None,
        })
        .collect()
    }
}

#[cfg(test)]
mod tests;
