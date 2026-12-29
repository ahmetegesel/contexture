# corpus draft for the workspace the-engine contract rules: the storage front door and the built in-process driver

Target entities (rule entries of the `contract` block, applied through ctx docs entry after landing):

- `workspace/the-engine/the-engine-r19`
- `workspace/the-engine/the-engine-r-kvr01`
- `workspace/the-engine/the-engine-r21`
- `workspace/the-engine/the-engine-r24`
- `workspace/the-engine/the-engine-r25`
- `workspace/the-engine/the-engine-r27`
- `workspace/the-engine/the-engine-r15`
- `workspace/the-engine/the-engine-r-helpm`

Reason: the storage library's front door now owns the key and value gate, declaration
validation, exact search, health verdict, driver selection precedence and overrides, the
capability handshake, the storage moving freeze, and the help mode refusal; a failed read is
carried as a refusal by every job family and the shared loop stops a job that asks again for an
answered lack; the core posix file
driver is called in process by name with no placed file opened, checked, or started (no base
mirror and no script exception; a missing extension driver refuses path-free), and only an
extension driver is a started child on every system with
its payload on the stdin pipe, never replacing the host's standard input; an anchor that names
no runnable binary is no reason to refuse a record read or write, while the anchor stays named
where something is started (an extension driver's tools, the move, and a hook's way back). The rules name the
storage front door (keeping the resolver shell and its `driver-resolver: ERROR:` label where the
bytes keep them), the contract 6 card and descriptor version `6.0.0`, and the behavior test's 96
unconditional plus 8 conditional store.cond steps (104 declared). The shared loop opens the
storage once for the workspace and calls the front door in process through the opened storage
values. Only each rule's statement changes; every other field stays as stored.

Exact verb forms after landing (read the stored rule whole first with `ctx docs get` if needed):

```
ctx docs entry workspace the-engine contract the-engine-r19 --stdin=rule < storage-wave/drafts/the-engine-r19.statement.txt
ctx docs entry workspace the-engine contract the-engine-r-kvr01 --stdin=rule < storage-wave/drafts/the-engine-r-kvr01.statement.txt
ctx docs entry workspace the-engine contract the-engine-r21 --stdin=rule < storage-wave/drafts/the-engine-r21.statement.txt
ctx docs entry workspace the-engine contract the-engine-r24 --stdin=rule < storage-wave/drafts/the-engine-r24.statement.txt
ctx docs entry workspace the-engine contract the-engine-r25 --stdin=rule < storage-wave/drafts/the-engine-r25.statement.txt
ctx docs entry workspace the-engine contract the-engine-r27 --stdin=rule < storage-wave/drafts/the-engine-r27.statement.txt
ctx docs entry workspace the-engine contract the-engine-r15 --stdin=rule < storage-wave/drafts/the-engine-r15.statement.txt
ctx docs entry workspace the-engine contract the-engine-r-helpm --stdin=rule < storage-wave/drafts/the-engine-r-helpm.statement.txt
```

After applying, run `ctx docs audit` and `ctx docs check --since=<base>` from the main checkout.
