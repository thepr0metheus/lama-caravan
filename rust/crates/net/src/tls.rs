//! The roots a provider's certificate is checked against, and a socket turned into a TLS connection.

use crate::stream::Stream;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Why no TLS could be set up. The words go to the journal; a client is told the caravan's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsError(pub String);

/// The certificates this machine trusts, as a TLS client's settings.
#[derive(Debug, Clone)]
pub struct TrustedRoots {
    config: Arc<ClientConfig>,
    said: String,
}

impl TrustedRoots {
    /// The roots of `file` when it is given (`SSL_CERT_FILE`, as OpenSSL reads it), else the ones the system itself trusts. None found is
    /// an error: a provider's certificate is never taken unchecked.
    pub fn read(file: Option<PathBuf>) -> Result<Self, TlsError> {
        match file {
            Some(file) => RootFiles(vec![file]).read(),
            None => SystemRoots::read(),
        }
    }

    /// What was found and where, for the words of a start.
    pub fn said(&self) -> &str {
        &self.said
    }

    fn of(roots: RootCertStore, said: String) -> Result<Self, TlsError> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|error| TlsError(error.to_string()))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(Self { config: Arc::new(config), said })
    }

    /// `socket` as a TLS connection to `host`, its handshake done. `look_around` runs each time a read of the handshake has waited its turn:
    /// it says whether to go on.
    pub fn wrap<E: From<io::Error>>(
        &self,
        mut socket: TcpStream,
        host: &str,
        look_around: &mut dyn FnMut() -> Result<(), E>,
    ) -> Result<Stream, E> {
        let name = ServerName::try_from(host.to_string()).map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
        let mut connection = ClientConnection::new(Arc::clone(&self.config), name).map_err(io::Error::other)?;
        while connection.is_handshaking() {
            match connection.complete_io(&mut socket) {
                Ok(_) => {}
                Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => look_around()?,
                Err(error) => return Err(error.into()),
            }
        }
        Ok(Stream::Tls(Box::new(StreamOwned::new(connection, socket))))
    }
}

/// Files of certificates, the first that holds one giving the whole trust: `SSL_CERT_FILE` alone, or the files a system keeps.
struct RootFiles(Vec<PathBuf>);

impl RootFiles {
    fn read(&self) -> Result<TrustedRoots, TlsError> {
        let mut roots = RootCertStore::empty();
        for path in self.0.iter().filter(|path| path.exists()) {
            Self::add_file(&mut roots, path)?;
            if !roots.is_empty() {
                let said = format!("{} trusted certificates from {}", roots.len(), path.display());
                return TrustedRoots::of(roots, said);
            }
        }
        Err(TlsError(format!("no trusted certificates in {:?}", self.0)))
    }

    fn add_file(roots: &mut RootCertStore, path: &Path) -> Result<(), TlsError> {
        let certificates =
            CertificateDer::pem_file_iter(path).map_err(|error| TlsError(format!("{}: {error}", path.display())))?;
        // A certificate of a file that does not parse is no reason to refuse the rest of the file: system bundles hold odd ones.
        roots.add_parsable_certificates(certificates.flatten());
        Ok(())
    }
}

/// The roots the system itself trusts, when no file is named: each system keeps them in its own place, and a build reads its system's.
/// The caravan ships no root of its own: a machine is trusted to trust what its owner made it trust.
struct SystemRoots;

#[cfg(not(target_os = "macos"))]
impl SystemRoots {
    /// Where a system keeps them: Debian's file, Red Hat's, and the one of Alpine and the BSDs.
    const FILES: [&'static str; 3] =
        ["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/cert.pem"];

    fn read() -> Result<TrustedRoots, TlsError> {
        RootFiles(Self::FILES.iter().map(PathBuf::from).collect()).read()
    }
}

#[cfg(target_os = "macos")]
impl SystemRoots {
    /// macOS keeps them in the trust settings of its keychains, the user's over the administrator's over the system's, and Safari and the
    /// system's curl read them there. Its file `/etc/ssl/cert.pem` is a fixed list that a root trusted later never joins: read alone, it
    /// took a controller's certificate, issued under a root only the user's keychain trusted, for one of an unknown issuer (issue #116).
    ///
    /// rustls-native-certs reads the trust settings once, here, into roots that rustls checks as it does a file's: one check on every
    /// system, and a handshake that waits on nothing but its socket. It reads `SSL_CERT_DIR` itself, as OpenSSL does, and a folder named
    /// there stands in for the keychains: the words say so. `SSL_CERT_FILE`, which it reads too, the callers take first
    /// ([`TrustedRoots::read`]).
    fn read() -> Result<TrustedRoots, TlsError> {
        let answer = rustls_native_certs::load_native_certs();
        let named = std::env::var_os("SSL_CERT_DIR")
            .filter(|folders| std::env::split_paths(folders).any(|folder| folder != Path::new("")));
        let from = match named {
            Some(folders) => format!("SSL_CERT_DIR {}, read by rustls-native-certs in place of the keychains", folders.display()),
            None => Keychains::FROM.to_string(),
        };
        Keychains { from, trusted: answer.certs, unread: answer.errors.iter().map(ToString::to_string).collect() }.roots()
    }
}

/// What macOS's keychains said they trust for TLS: the certificates, and what could not be read. Built for macOS, and for the tests of
/// every system: the rule that their answer is the whole trust is then held in CI too.
#[cfg(any(target_os = "macos", test))]
struct Keychains {
    /// Where they were read from, for the words of a start.
    from: String,
    /// The certificates trusted as roots for TLS.
    trusted: Vec<CertificateDer<'static>>,
    /// What could not be read, in the system's words: a keychain's trust settings that did not open, or a certificate's.
    unread: Vec<String>,
}

#[cfg(any(target_os = "macos", test))]
impl Keychains {
    const FROM: &'static str = "the keychains of macOS (user, admin, system)";

    /// The roots they trust. None is an error that names what was not read: a keychain that did not open is no keychain that trusts nothing.
    fn roots(self) -> Result<TrustedRoots, TlsError> {
        let mut roots = RootCertStore::empty();
        // A certificate that does not parse is no reason to refuse the rest, as in a file.
        roots.add_parsable_certificates(self.trusted);
        let unread = match self.unread.is_empty() {
            true => String::new(),
            false => format!("; not read: {}", self.unread.join("; ")),
        };
        if roots.is_empty() {
            return Err(TlsError(format!("no trusted certificates in {}{unread}", self.from)));
        }
        let said = format!("{} trusted certificates from {}{unread}", roots.len(), self.from);
        TrustedRoots::of(roots, said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Base64Std, Dial};
    use ring::pkcs8::Document;
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
    use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
    use rustls::{ServerConfig, ServerConnection};
    use std::net::TcpListener;
    use std::time::Duration;

    /// A certificate that stands for any: only that it parses is read here. Its key was thrown away when it was made.
    const CERTIFICATE: &str = "\
-----BEGIN CERTIFICATE-----
MIIBljCCATugAwIBAgIUeTzzjLmrt+ETNl9IErdqoo6XZcswCgYIKoZIzj0EAwIw
HzEdMBsGA1UEAwwUdGhlIG5ldCBjcmF0ZSdzIHRlc3QwIBcNMjYxMTAxMTU1NTA0
WhgPMjEyNjEwMDgxNTU1MDRaMB8xHTAbBgNVBAMMFHRoZSBuZXQgY3JhdGUncyB0
ZXN0MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEonn2HGWtLtPmQVgvuqEhLF7G
phzqeIUY2rMp8VYI5mk1zu24sYyGPro9i2ze2b+OdzpbhP5NrDqS30GzSlXvJKNT
MFEwHQYDVR0OBBYEFDicGcrOG5Wye6Otdzgzr2ePj6IHMB8GA1UdIwQYMBaAFDic
GcrOG5Wye6Otdzgzr2ePj6IHMA8GA1UdEwEB/wQFMAMBAf8wCgYIKoZIzj0EAwID
SQAwRgIhAN/c4js+ZIWtsZ82H7LmUe5ncOERG5ZRE/95C5Z1sHkbAiEA0XyRE8Al
qM1PX3AMklJo3IIKhJiITyp5Nou1pcTkeQA=
-----END CERTIFICATE-----
";

    fn file_with(name: &str, text: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("caravan-net-{}-{name}", std::process::id()));
        std::fs::write(&path, text).unwrap();
        path
    }

    /// The roots of a file of `name`'s own: tests run side by side, and a file written while another reads it holds nothing yet.
    fn roots(name: &str) -> TrustedRoots {
        TrustedRoots::read(Some(file_with(name, CERTIFICATE))).unwrap()
    }

    #[test]
    fn a_file_with_a_certificate_says_how_many_and_where() {
        let path = file_with("one.pem", CERTIFICATE);
        let found = TrustedRoots::read(Some(path.clone())).unwrap();
        assert_eq!(found.said(), format!("1 trusted certificates from {}", path.display()));
    }

    #[test]
    fn a_file_that_holds_none_is_no_trust() {
        let empty = file_with("empty.pem", "no certificate in here");
        let said = TrustedRoots::read(Some(empty.clone())).unwrap_err();
        assert!(said.0.contains(&empty.display().to_string()), "{said:?}");
        let gone = std::env::temp_dir().join("caravan-net-no-such-file");
        assert!(TrustedRoots::read(Some(gone)).is_err());
    }

    /// A socket to a listener that accepted it, and the other end.
    fn pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (far, _) = listener.accept().unwrap();
        (near, far)
    }

    #[test]
    fn a_provider_that_keeps_silent_gives_the_caller_its_turn_each_wait() {
        let (near, _far) = pair();
        near.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        let mut turns = 0;
        let said = roots("silent.pem").wrap::<io::Error>(near, "localhost", &mut || {
            turns += 1;
            if turns < 2 { Ok(()) } else { Err(io::Error::other("enough")) }
        });
        assert_eq!(said.unwrap_err().to_string(), "enough");
        assert_eq!(turns, 2);
    }

    /// Issue #761: a provider that takes a connection and says nothing of the handshake held its request for good.
    #[test]
    fn a_provider_that_keeps_silent_is_left_at_the_limit_of_its_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let dial = Dial { turn: Duration::from_millis(20), limit: Duration::from_millis(60) };
        let mut turns = 0;
        let said = dial.secured::<io::Error>(&roots("limit.pem"), "127.0.0.1", port, &mut || {
            turns += 1;
            if turns < 50 { Ok(()) } else { Err(io::Error::other("nobody stopped it")) }
        });
        assert_eq!(said.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert_eq!(turns, 2, "the third wait is the last");
    }

    #[test]
    fn a_provider_that_closes_at_once_is_a_failure_and_no_wait() {
        let (near, far) = pair();
        drop(far);
        let mut turns = 0;
        let said = roots("closes.pem").wrap::<io::Error>(near, "localhost", &mut || {
            turns += 1;
            Ok(())
        });
        assert!(said.is_err());
        assert_eq!(turns, 0);
    }

    #[test]
    fn a_name_that_is_no_name_is_refused_before_anything_is_sent() {
        let (near, _far) = pair();
        let said = roots("no-name.pem").wrap::<io::Error>(near, "not a name!", &mut || Ok(()));
        assert_eq!(said.unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }

    /// A root made for one test, the certificate of `localhost` it signed, and that certificate's key: each test that needs them makes
    /// them anew, so no private key is kept in this file. The public copy takes the file to GitHub, whose scanner of secrets may take a
    /// key it finds for a leak (issue #543). The root's own key signs the two and goes at the end of [`TestRoot::new`]: nothing else is
    /// signed under it.
    struct TestRoot {
        /// The root as a file of certificates holds it: what a machine is told to trust.
        pem: String,
        /// The certificate of `localhost` the root signed: what the test's server proves itself with.
        localhost: CertificateDer<'static>,
        /// Its key. The type prints none, a failing test's words included: its `Debug` says "[secret key elided]".
        key: PrivateKeyDer<'static>,
    }

    impl TestRoot {
        /// The root's name: its subject, and the issuer of `localhost`'s certificate, by which webpki finds the root.
        const NAME: &'static str = "net crate test root";

        fn new() -> Self {
            let random = SystemRandom::new();
            let (_, root_key) = Self::key(&random);
            let (pkcs8, localhost_key) = Self::key(&random);
            let sign = |part: Vec<u8>| Der::signed(&part, root_key.sign(&random, &part).unwrap().as_ref());
            let root = sign(Der::to_be_signed(1, Self::NAME, root_key.public_key().as_ref(), &Der::authority()));
            let localhost =
                sign(Der::to_be_signed(2, "localhost", localhost_key.public_key().as_ref(), &Der::dns_name("localhost")));
            Self {
                pem: Der::pem(&root),
                localhost: CertificateDer::from(localhost),
                key: PrivateKeyDer::from(PrivatePkcs8KeyDer::from(pkcs8.as_ref().to_vec())),
            }
        }

        /// A key of P-256 for ECDSA over SHA-256, the kind these tests' certificates always had: PKCS#8 for rustls, and the pair that signs.
        fn key(random: &SystemRandom) -> (Document, EcdsaKeyPair) {
            let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, random).unwrap();
            let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), random).unwrap();
            (pkcs8, pair)
        }

        /// A server of one handshake that proves itself with [`TestRoot::localhost`]; its port.
        fn server(&self) -> u16 {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let config = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(vec![self.localhost.clone()], self.key.clone_key())
                .unwrap();
            std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut connection = ServerConnection::new(Arc::new(config)).unwrap();
                // A client that refuses the certificate ends the handshake with an alert, and the server's part ends with it.
                while connection.is_handshaking() && connection.complete_io(&mut socket).is_ok() {}
            });
            port
        }

        /// The handshake with such a server, as `roots` trust it: what a scout's pairing does first with its controller.
        fn handshake(&self, roots: &TrustedRoots) -> io::Result<Stream> {
            let socket = TcpStream::connect(("127.0.0.1", self.server()))?;
            socket.set_read_timeout(Some(Duration::from_secs(5)))?;
            roots.wrap::<io::Error>(socket, "localhost", &mut || Err(io::Error::other("the test's server kept silent")))
        }
    }

    /// DER (X.690), as much of it as the two certificates of [`TestRoot`] take: an element is its tag, its length and its content. The
    /// fields come in the order RFC 5280 (4.1) gives them, and webpki reads them in each handshake here: a field written wrong fails
    /// those tests.
    struct Der;

    impl Der {
        // The object identifiers the certificates name, each whole in DER (tag 6, length, value), its dotted form beside it.
        const COMMON_NAME: &'static [u8] = &[0x06, 0x03, 0x55, 0x04, 0x03]; // 2.5.4.3
        const BASIC_CONSTRAINTS: &'static [u8] = &[0x06, 0x03, 0x55, 0x1d, 0x13]; // 2.5.29.19
        const SUBJECT_ALT_NAME: &'static [u8] = &[0x06, 0x03, 0x55, 0x1d, 0x11]; // 2.5.29.17
        const EC_PUBLIC_KEY: &'static [u8] = &[0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01]; // 1.2.840.10045.2.1
        const P256: &'static [u8] = &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07]; // 1.2.840.10045.3.1.7
        const ECDSA_WITH_SHA256: &'static [u8] = &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02]; // 1.2.840.10045.4.3.2
        /// The boolean true: an extension that is critical, a certificate that is an authority.
        const TRUE: &'static [u8] = &[0x01, 0x01, 0xff];

        /// One element. Its length takes the fewest bytes, as DER asks: one under 128, else their count and then them. Two bytes at
        /// most, so content to 64 KiB: a certificate here takes under 1 KiB.
        fn element(tag: u8, content: &[u8]) -> Vec<u8> {
            let mut out = match u16::try_from(content.len()).unwrap().to_be_bytes() {
                [0, short @ 0..0x80] => vec![tag, short],
                [0, long] => vec![tag, 0x81, long],
                [high, low] => vec![tag, 0x82, high, low],
            };
            out.extend_from_slice(content);
            out
        }

        fn sequence(elements: &[&[u8]]) -> Vec<u8> {
            Self::element(0x30, &elements.concat())
        }

        /// Whole bytes as a bit string: first the count of bits left unused at its end, none.
        fn bit_string(bytes: &[u8]) -> Vec<u8> {
            let mut content = vec![0];
            content.extend_from_slice(bytes);
            Self::element(0x03, &content)
        }

        /// A name of one common name, as the subject and the issuer are written.
        fn name(common_name: &str) -> Vec<u8> {
            let attribute = Self::sequence(&[Self::COMMON_NAME, &Self::element(0x0c, common_name.as_bytes())]);
            Self::sequence(&[&Self::element(0x31, &attribute)])
        }

        /// The part of a certificate that the root signs: `subject` and its `public_key`, under the root's name.
        fn to_be_signed(serial: u8, subject: &str, public_key: &[u8], extension: &[u8]) -> Vec<u8> {
            Self::sequence(&[
                // version: v3, written 2. Only v3 carries extensions, and webpki takes a server's certificate of no other.
                &Self::element(0xa0, &Self::element(0x02, &[2])),
                // serialNumber: tells apart the certificates one issuer signs. One byte, so under 128: DER reads a higher first
                // byte as a negative number.
                &Self::element(0x02, &[serial]),
                // signature: how the root signs, ECDSA on P-256 over SHA-256 as ring does. It is written again outside the signed
                // part, and webpki holds the two the same.
                &Self::sequence(&[Self::ECDSA_WITH_SHA256]),
                // issuer: the root's name, in both certificates. webpki finds a certificate's root by these bytes.
                &Self::name(TestRoot::NAME),
                // validity: from 1970-01-01 00:00:00, where the time rustls checks a certificate by (`UnixTime`) begins, to
                // 9999-12-31 23:59:59, the date RFC 5280 (4.1.2.5) gives a certificate with no end. Both ends are fixed, not read
                // off a clock: the date a machine shows fails no test.
                &Self::sequence(&[&Self::element(0x17, b"700101000000Z"), &Self::element(0x18, b"99991231235959Z")]),
                // subject: whose key the certificate carries.
                &Self::name(subject),
                // subjectPublicKeyInfo: that key, a point of the curve P-256 as ring gives it.
                &Self::sequence(&[&Self::sequence(&[Self::EC_PUBLIC_KEY, Self::P256]), &Self::bit_string(public_key)]),
                // extensions: the one each certificate needs, [`Der::authority`] or [`Der::dns_name`].
                &Self::element(0xa3, &Self::sequence(&[extension])),
            ])
        }

        /// The root's extension: basicConstraints, critical, cA true: it may sign others. webpki needs no more of a root it is told
        /// to trust than its name and its key; OpenSSL takes no root without this.
        fn authority() -> Vec<u8> {
            Self::sequence(&[Self::BASIC_CONSTRAINTS, Self::TRUE, &Self::element(0x04, &Self::sequence(&[Self::TRUE]))])
        }

        /// The extension of `localhost`'s certificate: subjectAltName, the DNS name `name` the server speaks for. webpki checks the
        /// name a client asked for against this alone, never against the subject.
        fn dns_name(name: &str) -> Vec<u8> {
            Self::sequence(&[
                Self::SUBJECT_ALT_NAME,
                &Self::element(0x04, &Self::sequence(&[&Self::element(0x82, name.as_bytes())])),
            ])
        }

        /// The certificate: the signed part, the algorithm again, and the root's signature over the signed part.
        fn signed(to_be_signed: &[u8], signature: &[u8]) -> Vec<u8> {
            Self::sequence(&[to_be_signed, &Self::sequence(&[Self::ECDSA_WITH_SHA256]), &Self::bit_string(signature)])
        }

        /// A certificate as a file of them holds it (RFC 7468): base64 in lines of 64 between the two lines that name it.
        fn pem(der: &[u8]) -> String {
            let base64 = Base64Std::encode(der);
            let lines: Vec<&str> = base64.as_bytes().chunks(64).map(|line| std::str::from_utf8(line).unwrap()).collect();
            format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", lines.join("\n"))
        }
    }

    /// The roots of the keychains' answer that trusts `pem` alone.
    fn keychains_trusting(pem: &str) -> TrustedRoots {
        let trusted = vec![CertificateDer::from_pem_slice(pem.as_bytes()).unwrap()];
        Keychains { from: Keychains::FROM.to_string(), trusted, unread: Vec::new() }.roots().unwrap()
    }

    #[test]
    fn a_root_only_the_keychains_trust_lets_the_handshake_through_and_without_it_the_issuer_is_unknown() {
        let root = TestRoot::new();
        root.handshake(&keychains_trusting(&root.pem)).unwrap();
        let refused = root.handshake(&keychains_trusting(CERTIFICATE)).unwrap_err();
        assert!(refused.to_string().contains("UnknownIssuer"), "{refused}");
    }

    #[test]
    fn a_file_named_is_the_whole_trust_on_every_system() {
        let root = TestRoot::new();
        root.handshake(&TrustedRoots::read(Some(file_with("test-root.pem", &root.pem))).unwrap()).unwrap();
        let refused = root.handshake(&roots("not-the-root.pem")).unwrap_err();
        assert!(refused.to_string().contains("UnknownIssuer"), "{refused}");
    }

    #[test]
    fn the_first_file_that_holds_a_certificate_is_the_whole_trust_and_the_ones_after_it_are_not_read() {
        let root = TestRoot::new();
        let missing = std::env::temp_dir().join("caravan-net-no-such-file");
        let empty = file_with("first-empty.pem", "no certificate in here");
        let first = file_with("first-holds.pem", CERTIFICATE);
        let after = file_with("after-holds.pem", &root.pem);
        let found = RootFiles(vec![missing, empty, first.clone(), after]).read().unwrap();
        assert_eq!(found.said(), format!("1 trusted certificates from {}", first.display()));
        assert!(root.handshake(&found).is_err(), "the root of the file after it was trusted too");
    }

    #[test]
    fn keychains_that_trust_nothing_are_no_trust_and_say_what_was_not_read() {
        let unread = vec!["failed to load admin trust settings: denied".to_string()];
        let said = Keychains { from: Keychains::FROM.to_string(), trusted: Vec::new(), unread }.roots().unwrap_err();
        assert_eq!(
            said.0,
            "no trusted certificates in the keychains of macOS (user, admin, system); not read: failed to load admin trust settings: denied"
        );
    }

    #[test]
    fn a_keychain_that_did_not_open_is_named_beside_what_the_others_trust() {
        let root = TestRoot::new();
        let trusted = vec![CertificateDer::from_pem_slice(root.pem.as_bytes()).unwrap()];
        let unread = vec!["failed to load user trust settings: denied".to_string()];
        let found = Keychains { from: Keychains::FROM.to_string(), trusted, unread }.roots().unwrap();
        assert_eq!(
            found.said(),
            "1 trusted certificates from the keychains of macOS (user, admin, system); not read: failed to load user trust settings: denied"
        );
        root.handshake(&found).unwrap();
    }

    /// The machine's own keychains: every Mac trusts Apple's roots in them, whatever its owner added.
    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_the_system_s_own_roots_are_its_keychains_and_not_the_file_it_never_updates() {
        let found = TrustedRoots::read(None).unwrap();
        assert!(found.said().contains("keychains"), "{}", found.said());
        assert!(!found.said().contains("/etc/ssl/cert.pem"), "{}", found.said());
    }

    /// The machine's own files: found or not, the words name the list a Linux machine keeps.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn elsewhere_the_system_s_own_roots_are_the_first_of_its_files() {
        let said = match TrustedRoots::read(None) {
            Ok(found) => found.said().to_string(),
            Err(error) => error.0,
        };
        assert!(SystemRoots::FILES.iter().any(|file| said.contains(file)), "{said}");
    }
}
