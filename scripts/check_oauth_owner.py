#!/usr/bin/env python3
"""The credential document has one owner: rust/crates/files/src/credential_vault.rs and the folder of its parts.

It alone renews OAuth tokens: refresh tokens rotate, so two renewal implementations destroy each other's copy.

A program has one vault: a new sign-in the disk did not take waits in the memory of the vault that asked for it (issue #772), and a second vault of the same program would not know
of it. So `CredentialVault::over` is called in two places, one a program; a test makes as many as it needs.

It alone writes the document (provider-secrets.json). A writer that read the document, changed one entry and wrote all of it back without the vault's lock put a spent refresh
token back whenever a renewal landed in between: the board's "set key" did that until 2026-10-07, and the subscription then needed a new login. So outside the owner, a call
that writes to anything naming the secrets' file is a failure.

What it cannot see: a path carried through a variable. The settings restore takes the file's path from a table, and writes through `CredentialVault`.
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _rust_source import RustSource  # noqa: E402


class OAuthOwnerGuard:
    OWNER = "rust/crates/files/src/credential_vault"
    MAKERS = ("rust/crates/admin/src/app.rs", "rust/crates/proxy/src/provider_access.rs")
    MAKES = re.compile(r"\bCredentialVault::over\(")
    RENEWS = re.compile(r'"grant_type",\s*"refresh_token"|grant_type=refresh_token')
    NAMES = r"(?:provider_secrets_file|secrets_file|PROVIDER_SECRETS_FILE)"
    WRITES = re.compile(rf"(?:\b(?:write|remove_file|rename|copy|create)\([^;]*{NAMES})|(?:{NAMES}[^;]*\.(?:write|replace)\()")

    def owns(self, rel):
        return rel == f"{self.OWNER}.rs" or rel.startswith(f"{self.OWNER}/")

    def check(self):
        renewals, writes, vaults = [], [], []
        for rel, lines in RustSource.files():
            for number, line in enumerate(lines, 1):
                if self.RENEWS.search(line):
                    renewals.append((rel, number))
                if not self.owns(rel) and self.WRITES.search(line):
                    writes.append((rel, number))
                if self.MAKES.search(line):
                    vaults.append((rel, number))
        errors = []
        if not renewals or not all(self.owns(rel) for rel, _ in renewals):
            errors.append(f"OAuth renewal must live only in {self.OWNER}; found {renewals}")
        if writes:
            errors.append(f"the credential document is written only by {self.OWNER}; found writes at {writes}")
        if tuple(sorted(rel for rel, _ in vaults)) != self.MAKERS:
            errors.append(f"a program makes one vault, in {' and '.join(self.MAKERS)}; found {vaults}")
        return errors


if __name__ == "__main__":
    errors = OAuthOwnerGuard().check()
    print("credential document owner: " + ("FAILED: " + "; ".join(errors) if errors else "OK — one renewal, one writer, one vault a program"))
    sys.exit(bool(errors))
