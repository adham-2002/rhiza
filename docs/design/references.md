# Primary references

The uploaded SpiderGit-Plan.md.txt is the product baseline. The following official references anchor workflow structure, status parsing and inventory semantics. Recheck versions and permissions during implementation.

- [Claude Code common workflows](https://code.claude.com/docs/en/common-workflows) — Plan Mode and execution workflow.
- [Claude Code skills](https://code.claude.com/docs/en/skills) — project directories, arguments and manual invocation.
- [Claude Code memory](https://code.claude.com/docs/en/memory) — concise instructions and scoped rules.
- [Git status](https://git-scm.com/docs/git-status) — porcelain v2 fields, stash and NUL delimiters.
- [GitHub repositories](https://docs.github.com/en/rest/repos/repos) — authenticated inventory and creation.
- [GitLab projects](https://docs.gitlab.com/api/projects/) — membership, namespace and project operations.

## Implementation-time checks

- [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) and [updater](https://v2.tauri.app/plugin/updater/).
- [SQLite WAL](https://sqlite.org/wal.html) and [online backup](https://sqlite.org/backup.html).
- [MCP SDKs](https://modelcontextprotocol.io/docs/sdk) and [Inspector](https://modelcontextprotocol.io/docs/tools/inspector).
- [Git push](https://git-scm.com/docs/git-push) and [Git config](https://git-scm.com/docs/git-config).
