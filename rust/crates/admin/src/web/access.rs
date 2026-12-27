//! Who may call a route of the admin. A session cookie for humans, the fleet token for the machine endpoints.

/// How a route is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// By anyone.
    Public,
    /// With the fleet token.
    Machine,
    /// With the fleet token, as a header or a bearer, or a session: Prometheus sends no cookies.
    Metrics,
    /// With a session.
    Session,
    /// With a session whose account has the admin role.
    Admin,
    /// With a token issued to an agent account.
    Agent,
    /// With the key of a judge, which stands in the text its owner gave it and is good for one round (`nominations::Desk`).
    Judge,
}

/// The tables.
pub struct RouteAccess;

impl RouteAccess {
    const PUBLIC_GET: [&'static str; 12] = [
        "/login",
        "/setup",
        "/favicon.svg",
        "/favicon.ico",
        "/api/auth/me",
        "/health",
        "/api/health",
        "/healthz",
        "/openapi.json",
        "/api/packages",
        // A new machine has no token yet, and neither holds a secret: the program and the script that places it.
        "/scout/install.sh",
        "/scout/bundle.tar.gz",
    ];
    // The cabinet bridge holds no session of the board: its pairing code, or the token minted at the claim, is what opens it.
    const PUBLIC_POST: [&'static str; 3] = ["/api/auth/login", "/api/auth/setup", "/api/cabinet-bridge/session"];
    // `/api/fleet/speed`: the bytes a scout's network gauge pulls (the hardware page's «Замерить»).
    const MACHINE_GET: [&'static str; 7] = [
        "/api/models/download",
        "/api/models/folder",
        "/api/cell-assets",
        "/api/cell-assets/file",
        "/api/cell-assets/engine-id",
        "/api/fleet/cell-start",
        "/api/fleet/speed",
    ];
    const MACHINE_POST: [&'static str; 1] = ["/api/topology/client-heartbeat"];
    /// The way out, and the one question a viewer asks by a `POST`: where a kept build can stand (#753). What it sends beside the build's name is not
    /// read (`BuildPlaces`).
    const VIEWER_POST: [&'static str; 2] = ["/api/auth/logout", "/api/cell-places"];
    const LINE: &'static str = "/api/llama-command-preview";
    const ADMIN_GET: [&'static str; 14] = [
        "/api/agent-proxies/raw",
        "/api/aliases/lines",
        "/api/cell-live",
        "/api/cell-log",
        "/api/cell-talk/message",
        "/api/cloud-accounts/cabinet-pair-status",
        "/api/cloud-accounts/models",
        "/api/cloud-accounts/oauth/status",
        "/api/cloud-accounts/subscription-models",
        "/api/engine-ids/adapter/file",
        "/api/journal",
        "/api/monitor/btop",
        "/api/script-preview",
        "/api/settings/export",
    ];
    const AGENT_ADMIN: [(&'static str, &'static str); 3] =
        [("GET", "/api/auth/agents"), ("POST", "/api/auth/agents"), ("GET", "/api/auth/agent-audit")];
    const AGENT: [(&'static str, &'static str); 38] = [
        ("GET", "/api/agent/me"),
        ("POST", "/api/agent/access-check"),
        ("GET", "/api/agent/aliases/find"),
        ("GET", "/api/agent/engine-ids"),
        ("GET", "/api/agent/engine-ids/adapter/file"),
        ("POST", "/api/agent/engine-ids/put"),
        ("POST", "/api/agent/engine-ids/adapter/save"),
        ("POST", "/api/agent/engine-ids/adapter/review"),
        ("POST", "/api/agent/engine-ids/adapter/revert"),
        ("GET", "/api/agent/nominations"),
        ("POST", "/api/agent/nominations/save"),
        ("POST", "/api/agent/nominations/tasks"),
        ("POST", "/api/agent/nominations/results"),
        ("GET", "/api/agent/weight-endings"),
        ("POST", "/api/agent/weight-endings/save"),
        ("GET", "/api/agent/model-fits"),
        ("POST", "/api/agent/model-fits"),
        ("POST", "/api/agent/aliases/preview"),
        ("POST", "/api/agent/aliases/save"),
        ("POST", "/api/agent/aliases/role/preview"),
        ("POST", "/api/agent/aliases/role"),
        ("GET", "/api/agent/launch-sets/schema"),
        ("POST", "/api/agent/launch-sets/preview"),
        ("POST", "/api/agent/launch-sets/save"),
        ("GET", "/api/agent/catalog"),
        ("POST", "/api/agent/drafts/preview"),
        ("POST", "/api/agent/drafts/save"),
        ("POST", "/api/agent/cells/start"),
        ("POST", "/api/agent/cells/stop"),
        ("POST", "/api/agent/cells/restart"),
        ("GET", "/api/agent/operations"),
        ("GET", "/api/agent/models/search"),
        ("GET", "/api/agent/models/files"),
        ("POST", "/api/agent/models/download"),
        ("GET", "/api/agent/models/downloads"),
        ("POST", "/api/agent/models/download/cancel"),
        ("GET", "/api/agent/models/engine-weights"),
        ("POST", "/api/agent/models/engine-weights/download"),
    ];
    /// The POSTs that edit nothing: the ways out of an account, the settings file taken and loaded, the questions that are a POST because they
    /// carry a body or start a reading of other sites, and the stop of a move, whose source is where it was but when a restart broke the move off
    /// while it was putting the source away. They answer while the settings are unread (`edits`).
    const NO_EDIT_POST: [&'static str; 29] = [
        "/api/auth/logout",
        "/api/auth/sessions/revoke",
        "/api/settings/export",
        "/api/settings/import",
        "/api/agent/access-check",
        "/api/agent/aliases/preview",
        "/api/agent/aliases/role/preview",
        "/api/agent/drafts/preview",
        "/api/agent/launch-sets/preview",
        "/api/aa-scores",
        "/api/aliases/basis",
        "/api/aliases/preview",
        "/api/aliases/role/preview",
        "/api/cell-places",
        "/api/cell-ram-plan",
        "/api/cell-talk",
        "/api/cell-talk/message",
        "/api/cell-talk/message/cancel",
        "/api/consumers/probe",
        "/api/engine-ids/commands/preview",
        "/api/engine-ids/install-brief",
        "/api/engine-ids/preview",
        "/api/engine-moves/preview",
        Self::LINE,
        "/api/model-stores/moves/cancel",
        "/api/parse-extra-args",
        "/api/queue-thresholds/recalc",
        "/api/topology/scout/scan",
        "/api/topology/server-cell/same-assembly",
    ];
    /// The addresses of the judges. Nobody else is let in here: a session and an agent's token open none of them.
    const JUDGE: &'static str = "/api/judge/";
    /// The addresses of the accounts and their passwords.
    const ACCOUNTS: &'static str = "/api/auth/";
    /// The read-only role (`store::auth`): the one this table holds back.
    const VIEWER: &'static str = "viewer";

    /// How `method path` is reached.
    pub fn kind(method: &str, path: &str) -> Access {
        let get = method == "GET";
        let post = method == "POST";
        if (get && Self::PUBLIC_GET.contains(&path)) || (post && Self::PUBLIC_POST.contains(&path)) {
            return Access::Public;
        }
        if (get && Self::MACHINE_GET.contains(&path)) || (post && Self::MACHINE_POST.contains(&path)) {
            return Access::Machine;
        }
        if get && path == "/metrics" {
            return Access::Metrics;
        }
        if Self::AGENT_ADMIN.contains(&(method, path)) {
            return Access::Admin;
        }
        if Self::AGENT.contains(&(method, path)) {
            return Access::Agent;
        }
        if path.starts_with(Self::JUDGE) {
            return Access::Judge;
        }
        Access::Session
    }

    /// Whether a viewer account may call `method path`: it is read-only, and of the reads `ADMIN_GET` holds back some give keys away — the raw routes file
    /// the clients', `/api/settings/export` all of them, the accounts too, the pairing of an account its code — and some a text that may hold one: a
    /// build's log, an adapter's file, a file the caller names (`/api/script-preview`). What a viewer may read has its keys hidden (`ViewerSight`).
    pub fn viewer_may(method: &str, path: &str) -> bool {
        if matches!(Self::kind(method, path), Access::Admin | Access::Agent | Access::Judge) {
            return false;
        }
        (method == "GET" && !Self::ADMIN_GET.contains(&path)) || (method == "POST" && Self::VIEWER_POST.contains(&path))
    }

    /// Whether `method path` asks for something to read: a `GET`, and the line of a build, which is asked for by a `POST` as the build is its body.
    pub fn reads(method: &str, path: &str) -> bool {
        method == "GET" || (method == "POST" && path == Self::LINE)
    }

    /// Whether `method path` is a person's or an agent's edit: any request of theirs that is no GET, unless the table names it. A route the table
    /// does not know yet is an edit. A machine's report, a judge's scores and what a caller without an account sends are none.
    pub fn edits(method: &str, path: &str) -> bool {
        let theirs = !matches!(Self::kind(method, path), Access::Public | Access::Machine | Access::Judge);
        theirs && method != "GET" && !(method == "POST" && Self::NO_EDIT_POST.contains(&path))
    }

    /// Whether `method path` keeps what it is sent in the place of what its sender has read, so that a mark read in the place of a key may come back in it
    /// (`SentBack`): an edit, but for the accounts', whose passwords are read by nobody and may be any words.
    pub fn saves(method: &str, path: &str) -> bool {
        Self::edits(method, path) && !path.starts_with(Self::ACCOUNTS)
    }

    /// Whether an account of `role` may call `method path` once its session is good: a viewer what `viewer_may` lets it, any other
    /// account every route a session reaches. The guard asks it of each request.
    pub fn role_may(role: &str, method: &str, path: &str) -> bool {
        match Self::kind(method, path) {
            Access::Admin => role == "admin",
            Access::Agent | Access::Judge => false,
            _ => role != Self::VIEWER || Self::viewer_may(method, path),
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_route_is_reached_its_way() {
        assert_eq!(RouteAccess::kind("GET", "/health"), Access::Public);
        assert_eq!(RouteAccess::kind("POST", "/health"), Access::Session);
        assert_eq!(RouteAccess::kind("POST", "/api/auth/login"), Access::Public);
        assert_eq!(RouteAccess::kind("POST", "/api/cabinet-bridge/session"), Access::Public);
        assert_eq!(RouteAccess::kind("GET", "/api/cabinet-bridge/session"), Access::Session);
        assert_eq!(RouteAccess::kind("POST", "/api/cloud-accounts/cabinet-session"), Access::Session);
        assert_eq!(RouteAccess::kind("GET", "/api/models/download"), Access::Machine);
        assert_eq!(RouteAccess::kind("GET", "/api/fleet/speed"), Access::Machine);
        assert_eq!(
            RouteAccess::kind("GET", "/api/engines/copies/piece"),
            Access::Session,
            "#715: no scout installs from a copy on the NAS, and none is let in to ask a piece of one"
        );
        assert_eq!(RouteAccess::kind("GET", "/api/fleet/hardware/measure"), Access::Session);
        assert!(RouteAccess::viewer_may("GET", "/api/fleet/hardware/measure"));
        assert!(!RouteAccess::viewer_may("POST", "/api/fleet/hardware/measure"), "a measurement loads the machine: an admin's");
        assert_eq!(RouteAccess::kind("GET", "/metrics"), Access::Metrics);
        assert_eq!(RouteAccess::kind("GET", "/board"), Access::Session);
        assert!(RouteAccess::viewer_may("GET", "/board"));
        assert!(!RouteAccess::viewer_may("GET", "/api/agent-proxies/raw"));
        assert!(!RouteAccess::viewer_may("POST", "/api/x"));
        assert!(RouteAccess::viewer_may("POST", "/api/auth/logout"));
        assert_eq!(RouteAccess::kind("POST", "/api/model-runner-warning"), Access::Session);
        assert!(!RouteAccess::viewer_may("POST", "/api/model-runner-warning"));
    }

    /// A judge's key opens the judges' addresses and nothing else, and nobody else's way in opens those. What the owner does with the judges is an edit.
    #[test]
    fn a_judge_is_let_in_by_its_key_alone() {
        for (method, path) in [
            ("POST", "/api/judge/start"),
            ("GET", "/api/judge/answers"),
            ("POST", "/api/judge/scores"),
            ("GET", "/api/judge/of-tomorrow"),
        ] {
            assert_eq!(RouteAccess::kind(method, path), Access::Judge, "{method} {path}");
            assert!(!RouteAccess::edits(method, path), "a score is no edit of a person's, {path}");
            assert!(!RouteAccess::saves(method, path), "{path}");
            for role in ["admin", "viewer", ""] {
                assert!(!RouteAccess::role_may(role, method, path), "negative: {role} scores nothing here, {path}");
            }
            assert!(!RouteAccess::viewer_may(method, path), "{path}");
        }
        for path in ["/api/judges", "/api/nominations/judges/give", "/api/nominations/judges/names", "/api/agent/judge/start"] {
            assert_eq!(RouteAccess::kind("POST", path), Access::Session, "negative: {path}");
            assert!(RouteAccess::edits("POST", path) && !RouteAccess::viewer_may("POST", path), "{path}");
        }
    }

    #[test]
    fn an_edit_is_every_write_the_table_does_not_name() {
        for path in RouteAccess::NO_EDIT_POST {
            assert!(!RouteAccess::edits("POST", path), "{path}");
            assert!(RouteAccess::edits("DELETE", path), "negative: named for a POST alone, {path}");
        }
        for (method, path) in [
            ("POST", "/api/models/gc"),
            ("POST", "/api/model-stores/move"),
            ("POST", "/api/topology/server-cell/save-config"),
            ("POST", "/api/engine-moves/remove"),
            ("POST", "/api/agent/drafts/save"),
            ("DELETE", "/api/model-fits"),
            ("POST", "/api/some-route-of-tomorrow"),
        ] {
            assert!(RouteAccess::edits(method, path), "{method} {path}");
        }
        for (method, path) in [
            ("GET", "/api/topology"),
            ("GET", "/api/models/unused"),
            ("POST", "/api/auth/login"),
            ("POST", "/api/topology/client-heartbeat"),
            ("GET", "/api/fleet/cell-start"),
        ] {
            assert!(!RouteAccess::edits(method, path), "negative: {method} {path}");
        }
    }

    #[test]
    fn a_role_may_what_the_table_lets_it() {
        assert!(RouteAccess::role_may("viewer", "GET", "/board"));
        assert!(RouteAccess::role_may("viewer", "POST", "/api/auth/logout"));
        assert!(RouteAccess::role_may("viewer", "POST", "/api/cell-places"), "where a kept build can stand is read");
        assert!(
            !RouteAccess::role_may("viewer", "POST", "/api/cell-ram-plan"),
            "negative: the plan of settings of its own is not"
        );
        assert!(!RouteAccess::role_may("viewer", "POST", "/api/aliases/put"), "negative: a viewer writes nothing");
        assert!(!RouteAccess::role_may("viewer", "GET", "/api/agent-proxies/raw"), "negative: nor reads the clients' keys");
        assert!(!RouteAccess::role_may("viewer", "GET", "/api/cell-talk/message"), "negative: nor another's talk with a model");
        assert!(RouteAccess::role_may("admin", "POST", "/api/aliases/put"));
        assert!(RouteAccess::role_may("admin", "GET", "/api/agent-proxies/raw"));
        for (method, path) in [("GET", "/api/settings/export"), ("POST", "/api/settings/export"), ("GET", "/api/script-preview")]
        {
            assert!(
                !RouteAccess::role_may("viewer", method, path),
                "negative: nor takes the settings file or a script's text, {method} {path}"
            );
            assert!(RouteAccess::role_may("admin", method, path), "{method} {path}");
        }
    }
}
