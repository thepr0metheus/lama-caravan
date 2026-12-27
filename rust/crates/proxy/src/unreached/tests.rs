//! The addresses that take no connection: what is remembered of them, and how the watch finds one that is back.

use super::*;
use crate::config::ProxyConfig;
use serde_json::json;
use std::io::{ErrorKind, Read};
use std::net::TcpListener;
use std::path::PathBuf;

fn provider(account: &str, base_url: &str) -> CloudProvider {
    let account = account.to_string();
    CloudProvider {
        account_id: account.clone(),
        credential_account_id: account.clone(),
        usage_account_id: account,
        kind: "custom".to_string(),
        subscription: false,
        anthropic: false,
        base_url: base_url.to_string(),
        oauth: false,
        token_url: String::new(),
        client_id: String::new(),
    }
}

/// A proxy over a data folder of the test's own: a pool of one row, whose account stands at `port`. The clients' file is not there until it is written.
struct Over {
    folder: PathBuf,
    proxy: Proxy,
    provider: CloudProvider,
}

impl Over {
    fn new(name: &str, port: u16) -> Self {
        let folder = std::env::temp_dir().join(format!("caravan-unreached-{name}-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("config")).unwrap();
        let config = ProxyConfig::from_lookup(|said| match said {
            "CARAVAN_DATA_DIR" => Some(folder.to_string_lossy().into_owned()),
            "CARAVAN_RUST_ENTRY_PORT" => Some("1".to_string()),
            _ => None,
        });
        let base_url = format!("http://127.0.0.1:{port}/v1");
        let over = Self { proxy: Proxy::new(config.unwrap()), provider: provider("key", &base_url), folder };
        over.rows(&json!([{"id": "a", "accountId": "key", "model": "m"}]));
        over
    }

    fn clients(&self) {
        std::fs::write(self.folder.join("config/agent-proxies.json"), json!({"routes": []}).to_string()).unwrap();
    }

    fn rows(&self, rows: &serde_json::Value) {
        let account =
            json!({"id": "key", "name": "key", "type": "custom", "baseUrl": self.provider.base_url, "authMode": "apiKey"});
        self.cloud(&json!({"accounts": [account], "pools": [{"id": "p", "name": "p", "steps": rows}]}).to_string());
    }

    fn cloud(&self, said: &str) {
        std::fs::write(self.folder.join("config/cloud-providers.json"), said).unwrap();
        // The settings are read again when a file's time moves: two writes of one test are two moments.
        std::thread::sleep(Duration::from_millis(20));
    }

    fn holds(&self) -> bool {
        self.proxy.pools.unreached.holds(&self.provider)
    }
}

impl Drop for Over {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.folder));
    }
}

/// An address that takes connections, and says whether one came.
struct Near(TcpListener);

impl Near {
    fn new() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        Self(listener)
    }

    fn port(&self) -> u16 {
        self.0.local_addr().unwrap().port()
    }

    fn came(&self) -> bool {
        match self.0.accept() {
            Ok(_) => true,
            Err(error) => {
                assert_eq!(error.kind(), ErrorKind::WouldBlock);
                false
            }
        }
    }
}

#[test]
fn an_address_is_remembered_and_not_an_account() {
    let unreached = Unreached::default();
    let (one, two) = (provider("one", "https://api.example/v1"), provider("two", "https://API.example:443/other"));
    assert!(!unreached.holds(&one), "nothing is known of an address nobody tried");
    unreached.note(&one);
    assert!(unreached.holds(&one) && unreached.holds(&two), "two accounts of one provider are silent together");
    for elsewhere in ["http://api.example/v1", "https://api.example:8443/v1", "https://other.example/v1", "no address"] {
        assert!(!unreached.holds(&provider("three", elsewhere)), "negative: {elsewhere}");
    }
    unreached.clear(&two);
    assert!(!unreached.holds(&one), "either account's answer is the address's");
}

/// What a provider got that came back to an address nobody stood at. None where somebody else took the port between the two: other tests run beside this one.
fn sent_to_one_that_is_back() -> Option<Vec<u8>> {
    let nobody = crate::refused::Refused::new();
    let place = nobody.address();
    assert_eq!(std::net::TcpStream::connect(place).unwrap_err().kind(), ErrorKind::ConnectionRefused);
    let over = Over::new("back", place.port());
    over.clients();
    over.proxy.pools.unreached.note(&over.provider);
    UnreachedWatch::round(&over.proxy);
    assert!(over.holds(), "nobody listens there yet");
    drop(nobody);
    let listener = match TcpListener::bind(place) {
        Err(taken) if taken.kind() == ErrorKind::AddrInUse => return None,
        bound => bound.unwrap(),
    };
    UnreachedWatch::round(&over.proxy);
    assert!(!over.holds(), "the address takes a connection: the next request goes there as before");
    let (mut near, _) = listener.accept().unwrap();
    let mut sent = Vec::new();
    near.read_to_end(&mut sent).unwrap();
    Some(sent)
}

#[test]
fn the_watch_finds_a_provider_that_is_back_and_sends_it_nothing() {
    let sent = (0..5).find_map(|_| sent_to_one_that_is_back()).expect("its port was taken five times");
    assert!(sent.is_empty(), "no request was spent on it: {sent:?}");
}

#[test]
fn an_address_no_row_goes_to_is_forgotten_and_not_tried() {
    let near = Near::new();
    let over = Over::new("forgotten", near.port());
    over.clients();
    over.rows(&json!([{"id": "a"}]));
    over.proxy.pools.unreached.note(&over.provider);
    UnreachedWatch::round(&over.proxy);
    assert!(!over.holds(), "the pool has no row of that account any more");
    assert!(!near.came(), "and nobody connected");
}

/// Which rows there are nobody knows while one of the two files has not read since the start.
#[test]
fn a_start_that_does_not_read_the_rows_forgets_no_address() {
    let near = Near::new();
    let (no_clients, no_pools) = (Over::new("no-clients", near.port()), Over::new("no-pools", near.port()));
    no_pools.clients();
    no_pools.cloud("{");
    for (over, file) in [(no_clients, "the clients' file"), (no_pools, "the pools' file")] {
        over.proxy.pools.unreached.note(&over.provider);
        UnreachedWatch::round(&over.proxy);
        assert!(over.holds(), "{file} has not read yet");
        assert!(!near.came(), "{file}: and nobody connected");
    }
}

/// What a file said last is in force while it does not read (issue #769): the requests go by its rows, and so does the watch.
#[test]
fn the_rows_a_file_said_last_are_tried_while_it_does_not_read() {
    let near = Near::new();
    let over = Over::new("last-rows", near.port());
    over.clients();
    UnreachedWatch::round(&over.proxy);
    over.cloud("{");
    over.proxy.pools.unreached.note(&over.provider);
    UnreachedWatch::round(&over.proxy);
    assert!(near.came() && !over.holds(), "the provider is back, and the next request goes there as before");
}
