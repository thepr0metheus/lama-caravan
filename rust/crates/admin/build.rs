//! The engines' catalog, compiled into the controller (docs/engine-packages.md): every `engines/<id>/engine.toml` of the repository,
//! named by its folder, and the files of each folder beside it, which the controller hands a scout before a cell of that engine starts
//! (`[assets]`). A release then carries exactly the catalog its tests read, and the program names no engine to find one: a folder added
//! to `engines/` is in the next build. This only finds the files; the program reads them (`PackageShelf`), so the format has one reader.
//! A folder of the catalog without its description stops the build: a catalog one engine short is not a catalog.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// The catalog's folder at the root of the repository, and what it holds.
struct Catalog {
    root: PathBuf,
}

impl Catalog {
    /// The description in each folder.
    const FILE: &'static str = "engine.toml";
    /// Where the program finds the list of descriptions: `include!` of this file in `OUT_DIR`.
    const LIST: &'static str = "engine_packages.rs";
    /// Where it finds the list of the folders' other files.
    const FILES: &'static str = "engine_files.rs";

    /// (folder, description) of every package, in the order of the folders' names: a listing comes in the file system's order, and two
    /// builds of one commit must read one catalog. A file beside the folders is no package and is not one.
    fn packages(&self) -> Result<Vec<(String, PathBuf)>, String> {
        let listing = fs::read_dir(&self.root)
            .map_err(|error| format!("{}: {error}: the controller compiles the engines' catalog in", self.root.display()))?;
        let mut packages = Vec::new();
        for entry in listing {
            let path = entry.map_err(|error| format!("{}: {error}", self.root.display()))?.path();
            if !path.is_dir() {
                continue;
            }
            let name = Self::name(&path)?;
            let file = path.join(Self::FILE);
            if !file.is_file() {
                return Err(format!(
                    "{}: no {}: a folder of the catalog is one engine's description",
                    path.display(),
                    Self::FILE
                ));
            }
            packages.push((name, file));
        }
        packages.sort();
        Ok(packages)
    }

    fn name(path: &Path) -> Result<String, String> {
        path.file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string)
            .ok_or_else(|| format!("{}: a name the catalog cannot be given as text", path.display()))
    }

    /// What a package's folder may hold beside its files and is nobody's: Python's cache of a wrapper a test imported.
    const CACHE: &'static str = "__pycache__";

    /// (folder, file, path) of every file of every package folder but its description, in the order of their names. A hidden one (a
    /// file manager's `.DS_Store`) and Python's cache are nobody's; another folder inside a package's folder stops the build: a scout lays
    /// the files of a cell side by side in its `$HOME`, one name each.
    fn files(packages: &[(String, PathBuf)]) -> Result<Vec<(String, String, PathBuf)>, String> {
        let mut found = Vec::new();
        for (folder, description) in packages {
            let at = description.parent().ok_or_else(|| format!("{}: no folder", description.display()))?;
            let listing = fs::read_dir(at).map_err(|error| format!("{}: {error}", at.display()))?;
            let mut names = Vec::new();
            for entry in listing {
                let path = entry.map_err(|error| format!("{}: {error}", at.display()))?.path();
                let name = Self::name(&path)?;
                if name == Self::FILE || name == Self::CACHE || name.starts_with('.') {
                    continue;
                }
                if !fs::symlink_metadata(&path).is_ok_and(|file| file.is_file()) {
                    return Err(format!(
                        "{}: a package's folder holds its description and the files of its cells, no folder",
                        path.display()
                    ));
                }
                names.push((name, path));
            }
            names.sort();
            found.extend(names.into_iter().map(|(name, path)| (folder.clone(), name, path)));
        }
        Ok(found)
    }

    /// A path as the compiler is to be given it, in a string literal: `{:?}` escapes what a literal must.
    fn literal(file: &Path) -> Result<String, String> {
        let path = fs::canonicalize(file).map_err(|error| format!("{}: {error}", file.display()))?;
        let path = path.to_str().ok_or_else(|| format!("{}: a path the compiler cannot be given as text", path.display()))?;
        Ok(format!("{path:?}"))
    }

    /// The list as Rust: `&[("<folder>", include_str!("<file>")), …]`. `include_str!` makes each description a dependency of the crate.
    fn source(packages: &[(String, PathBuf)]) -> Result<String, String> {
        let mut out = String::from("&[\n");
        for (name, file) in packages {
            out.push_str(&format!("    ({name:?}, include_str!({})),\n", Self::literal(file)?));
        }
        out.push(']');
        Ok(out)
    }

    /// The folders' files as Rust: `&[("<folder>", "<name>", include_bytes!("<file>")), …]`.
    fn files_source(files: &[(String, String, PathBuf)]) -> Result<String, String> {
        let mut out = String::from("&[\n");
        for (folder, name, file) in files {
            out.push_str(&format!("    ({folder:?}, {name:?}, include_bytes!({})),\n", Self::literal(file)?));
        }
        out.push(']');
        Ok(out)
    }
}

fn main() -> Result<(), String> {
    let manifest = env::var_os("CARGO_MANIFEST_DIR").ok_or("cargo names no CARGO_MANIFEST_DIR")?;
    let out = env::var_os("OUT_DIR").ok_or("cargo names no OUT_DIR")?;
    let catalog = Catalog { root: Path::new(&manifest).join("../../../engines") };
    let packages = catalog.packages()?;
    for (name, text) in
        [(Catalog::LIST, Catalog::source(&packages)?), (Catalog::FILES, Catalog::files_source(&Catalog::files(&packages)?)?)]
    {
        let list = Path::new(&out).join(name);
        fs::write(&list, text).map_err(|error| format!("{}: {error}", list.display()))?;
    }
    // cargo reads a build script's directives from its standard output. A folder named here is watched whole: a package or a file of one
    // added or removed builds again, and a file edited is a dependency of its own already.
    let mut said = io::stdout().lock();
    writeln!(said, "cargo::rerun-if-changed={}", catalog.root.display()).map_err(|error| error.to_string())?;
    writeln!(said, "cargo::rerun-if-changed=build.rs").map_err(|error| error.to_string())
}
