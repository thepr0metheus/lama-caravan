//! Where a `llama.cpp` tree keeps its server: the build of before (the update job's checkout, `~/llama.cpp`) and a version folder its
//! package installs (`~/engines/llama-server/<version>`, engines/llama-server/engine.toml) alike — a checkout with its build in `build/`.
//! One fact for the controller, which names the server of a tree (`LlamaServerRunner::server_binary`) and starts a version's trial on it,
//! and for the scout, which runs and reads it (`LlamaServers`). It is the engine's own fact, named in the program because the package
//! format has no field for where a version's server lies in its folder: the start line (`start.command`, #229) will say it, and this goes
//! with it.

/// A `llama.cpp` tree.
pub struct LlamaTree;

/// A version folder of PrismML's package (engines/prism): the release's archive unpacked, its one top folder `llama-<release>` holding the
/// server with its own ggml beside it — the layout of every release of the fork, the pinned one and those of `[[newer]]`.
pub struct PrismTree;

impl PrismTree {
    /// The top folder of the release, as a shell's glob finds it in a version folder.
    pub const TOP: &'static str = "llama-*";
    /// The prefix of that folder's name.
    pub const TOP_PREFIX: &'static str = "llama-";
    /// The server, in the top folder: llama.cpp's own server, by its own name.
    pub const SERVER: &'static str = LlamaTree::SERVER_NAME;

    /// The shell words that start the server of the version folder at `home` — a path, or a shell's word for one: into the release's
    /// top folder, its own libraries first on the loader's path, the server exec'd.
    pub fn exec(home: &str) -> String {
        format!("cd {}/{} && LD_LIBRARY_PATH=\"$PWD\" exec ./{}", home.trim_end_matches('/'), Self::TOP, Self::SERVER)
    }
}

impl LlamaTree {
    /// The server's own file name, in a tree's build and in a release of a fork alike: what a start line of llama.cpp runs, and what the
    /// controller looks for in one.
    pub const SERVER_NAME: &'static str = "llama-server";
    /// The server, below the tree.
    pub const SERVER: &'static str = "build/bin/llama-server";

    /// The server of the tree at `home`: a path as the machine of `home` reads it, a shell's word for a home as well.
    pub fn server(home: &str) -> String {
        format!("{}/{}", home.trim_end_matches('/'), Self::SERVER)
    }
}

#[cfg(test)]
mod tests {
    use super::LlamaTree;

    #[test]
    fn the_server_of_a_tree_is_below_its_build() {
        assert_eq!(
            LlamaTree::server("/home/u/engines/llama-server/v1.1.0"),
            "/home/u/engines/llama-server/v1.1.0/build/bin/llama-server"
        );
        assert_eq!(
            LlamaTree::server("/home/u/llama.cpp/"),
            "/home/u/llama.cpp/build/bin/llama-server",
            "one slash, whatever the home ends with"
        );
        assert_eq!(
            LlamaTree::server("{{ENGINE_HOME}}"),
            "{{ENGINE_HOME}}/build/bin/llama-server",
            "a mark for a home is a home too"
        );
    }

    #[test]
    fn prism_s_server_starts_in_the_release_s_top_folder_with_its_own_libraries() {
        assert_eq!(
            super::PrismTree::exec("{{ENGINE_HOME}}/"),
            "cd {{ENGINE_HOME}}/llama-* && LD_LIBRARY_PATH=\"$PWD\" exec ./llama-server"
        );
    }
}
