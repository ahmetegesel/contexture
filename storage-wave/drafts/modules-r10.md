# corpus draft for workspace/modules/modules-r10: the storage front door reads the declaration

Target: rule entry `workspace/modules/modules-r10` (contract block).

Reason: the storage front door reads and validates the module declaration through the pure core
once per call before any driver runs, and the contract names contract 6 as the one that does not
carry a change log. Only the statement changes; every other field stays as stored.

Exact verb form after landing:

```
ctx docs entry workspace modules contract modules-r10 --stdin=rule < storage-wave/drafts/modules-r10.statement.txt
```

After applying, run `ctx docs audit` and `ctx docs check --since=<base>` from the main checkout.
