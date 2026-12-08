# the v0.89.1 five-installed shell-era overlay

The shape a v0.89.1 in-drawer workspace carries once the five shipped shell extensions
(docs-discipline, ast-doc-graph, git, starter-rhythms, toolchain-filters) are installed:
the extension overlay root with its modules, rhythms and install records, and the config
lines the installs wrote. It was generated once from the v0.89.1 tag's own catalog through
this build's installer on a POSIX host, at versions 1.13.0, 1.6.4, 1.1.2, 1.1.2 and 1.1.2.

The Windows shell-era fixture stages this tree instead of running those five installs:
their declared needs (sh, awk, bash, sqlite3) are absent or out of scope on the Windows
runner, and WINDOWS_EXTENSIONS_OUT puts the shell extensions out of scope there. The
format 0 step's Windows branch leaves them uninstalled with their data kept, so the
migration cases need the installed shape without proving an unsupported install.

`extensions/` is copied to the drawer's `.contexture/extensions`, and `config` is written
as the drawer's `.contexture/config`, whose five extension lines the migration reads.
Nothing here is installed by any real installer on Windows, and no product code changes.
