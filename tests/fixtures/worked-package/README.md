# worked-package: the module authoring guide's example

This package is the worked example of `docs/modules.md`. It is a feature package
with one module, the notes module, and it shows the whole authoring path end to
end:

- `manifest`: the package manifest (summary, package version, feature kind, the
  `sh` need of its install lifecycle program, one module part);
- `.contexture/extensions/modules/notes/module`: the module manifest (summary,
  version, the three command lines, the install lifecycle line, and the
  description block);
- `.contexture/extensions/modules/notes/help/`: one help file per command;
- `.contexture/extensions/modules/notes/laws`: the law fragment the compose
  merges into `@laws`;
- `.contexture/extensions/modules/notes/data`: the module's data declaration for
  its own store (the key pattern; the namespace is the folder name and the root,
  suffix, and fields take the core defaults);
- `.contexture/extensions/modules/notes/declarations/note`: the module's shipped
  container declaration, which the installer writes as the reserved `_decl/note`
  record of the notes namespace and the verbs' `ctx _data record-write` calls check
  against;
- `.contexture/extensions/modules/notes/install`: the install program the
  lifecycle line names, which seeds one welcome note through the module's own
  verb and never overwrites a present one;
- `.contexture/extensions/modules/notes/scripts/`: the private implementation
  `notes` and the three programs `put`, `show`, and `keys` the manifest
  declares. The implementation reaches the module's own store through
  `ctx _data`, the private doorway a module's programs use; it sources no
  storage library and names no driver or storage path;
- `tests/notes.test.ts`: the test, a vitest file, which stages the shipped base
  in a sandbox, copies this package into the sandbox's catalog, installs it
  there through `ctx package install` with its package root path, exercises
  the verbs over the store, and proves the uninstall asks for the notes,
  keeps them on `--keep-data`, and the re-install brings the module back
  over them.

The package root carries no install or uninstall script: `ctx package install`
and `ctx package uninstall` take its root, and the module's declared lifecycle
line runs its install program.

The test belongs to the `packages` vitest project, which also proves the
package installer; run it from the repository's `tests/` folder:

```sh
bun run test:packages
```

The package never installs from this repository: it is authoring material, not
a catalog entry.
