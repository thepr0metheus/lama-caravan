"""The files a cell runs on a machine, wherever the repository keeps them: the caravan's own `cells/`, and the files an engine's package
hands a scout beside its description (`engines/<id>/`, its `[assets]`, docs/engine-packages.md). The controller serves both under one
name each, and the scout lays both side by side in `$HOME`; a guard that reads a cell's files reads both through here, so a file that
moved into its package does not drop out of its checks.
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class CellFiles:
    """Every file a cell may run, by the repository's place of it."""

    CELLS = ROOT / "cells"
    ENGINES = ROOT / "engines"
    #: The description of a package is no file of a cell.
    DESCRIPTION = "engine.toml"

    @classmethod
    def all(cls, *suffixes):
        """The cells' files and the packages' own, ending in one of `suffixes` (any, when none is named), in the repository's order: a
        hidden one and Python's cache are nobody's."""
        shared = sorted(path for path in cls.CELLS.iterdir() if path.is_file()) if cls.CELLS.is_dir() else []
        own = sorted(path for path in cls.ENGINES.glob("*/*") if path.is_file() and path.name != cls.DESCRIPTION)
        return [path for path in shared + own if not path.name.startswith(".") and (not suffixes or path.suffix in suffixes)]

    #: A cell server: the HTTP server a cell runs, a `CellServer` of cells/cell_base.py.
    SERVER = "_server.py"

    @classmethod
    def servers(cls):
        """The cell servers, wherever the repository keeps them: cells/ and the packages' folders (LFM2.5-Audio's and whisper's moved
        into their packages, #229). A guard that read cells/ alone would let a server that moved drop out of it in silence."""
        return [path for path in cls.all(".py") if path.name.endswith(cls.SERVER)]

    @classmethod
    def named(cls, name):
        """Where the file a scout knows as `name` lives in the repository; None when nowhere, or in two places (one name is one file in
        a scout's `$HOME`)."""
        found = [path for path in cls.all() if path.name == name]
        return found[0] if len(found) == 1 else None

    @classmethod
    def importable(cls):
        """Every folder that holds a cell server on `sys.path`, after what is there: a test imports a server by its name wherever the
        repository keeps it (cells/, or its package's folder), and the server imports cell_base.py of cells/, which the test put first."""
        for folder in sorted({path.parent for path in cls.servers()} - {cls.CELLS}):
            if str(folder) not in sys.path:
                sys.path.append(str(folder))
