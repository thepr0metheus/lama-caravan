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
    const VIEWER_POST: [&'static str; 1] = ["/api/auth/logout"];
    const ADMIN_GET: [&'static str; 5] =
        ["/api/agent-proxies/raw", "/api/aliases/lines", "/api/cell-live", "/api/cell-talk/message", "/api/journal"];
    const AGENT_ADMIN: [(&'static str, &'static str); 3] =
        [("GET", "/api/auth/agents"), ("POST", "/api/auth/agents"), ("GET", "/api/auth/agent-audit")];
    const AGENT: [(&'static str, &'static str); 34] = [
        ("GET", "/api/agent/me"),
        ("POST", "/api/agent/access-check"),
        ("GET", "/api/agent/aliases/find"),
        ("GET", "/api/agent/engine-ids"),
        ("GET", "/api/agent/engine-ids/adapter/file"),
        ("POST", "/api/agent/engine-ids/put"),
        ("POST", "/api/agent/engine-ids/adapter/save"),
        ("POST", "/api/agent/engine-ids/adapter/review"),
        ("POST", "/api/agent/engine-ids/adapter/revert"),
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
        Access::Session
    }

    /// Whether a viewer account may call `method path`: it is read-only, and the raw routes file holds the clients' keys.
    pub fn viewer_may(method: &str, path: &str) -> bool {
        if matches!(Self::kind(method, path), Access::Admin | Access::Agent) {
            return false;
        }
        (method == "GET" && !Self::ADMIN_GET.contains(&path)) || (method == "POST" && Self::VIEWER_POST.contains(&path))
    }

    /// Whether an account of `role` may call `method path` once its session is good: a viewer what `viewer_may` lets it, any other
    /// account every route a session reaches. The guard asks it of each request, and an answer that tells its reader whether it may
    /// write asks the same (issue #226), so the two cannot part.
    pub fn role_may(role: &str, method: &str, path: &str) -> bool {
        match Self::kind(method, path) {
            Access::Admin => role == "admin",
            Access::Agent => false,
            _ => role != Self::VIEWER || Self::viewer_may(method, path),
        }
    }
}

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

    #[test]
    fn a_role_may_what_the_table_lets_it() {
        assert!(RouteAccess::role_may("viewer", "GET", "/board"));
        assert!(RouteAccess::role_may("viewer", "POST", "/api/auth/logout"));
        assert!(!RouteAccess::role_may("viewer", "POST", "/api/comments/add"), "negative: a viewer writes nothing");
        assert!(!RouteAccess::role_may("viewer", "GET", "/api/agent-proxies/raw"), "negative: nor reads the clients' keys");
        assert!(!RouteAccess::role_may("viewer", "GET", "/api/cell-talk/message"), "negative: nor another's talk with a model");
        assert!(RouteAccess::role_may("admin", "POST", "/api/comments/add"));
        assert!(RouteAccess::role_may("admin", "GET", "/api/agent-proxies/raw"));
    }
}
