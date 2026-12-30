# corpus draft for the engine and record task rules: hooks told in process

Target entities (applied through ctx docs verbs after landing):

- `workspace/the-engine/the-engine-r-tasks` (contract rule, repo workspace, doc the-engine, rule slug the-engine-r-tasks)
- `workspace/the-record/the-record-r-task1` (contract rule, repo workspace, doc the-record, rule slug the-record-r-task1)

Reason: the command line's own verbs now tell their hook points in process through the engine's
hook runner (`ctx_engine::hooks::tell_in_process`), converting point and pair bytes with
`String::from_utf8_lossy` and running each bound hook program as a child on a null standard
input; `ctx_loop::hooks::tell` remains for external apps and our harness but no engine verb calls
it. The two rules' task-landing clause names the old loop telling, so their statements and
evidence change to the engine's in-process telling; every other field stays as stored.

Suggested verb forms after landing (read the stored rules whole first with `ctx docs get`):

```
ctx docs entry workspace the-engine contract the-engine-r-tasks \
  --stdin=rule < storage-wave/drafts/the-engine-r-tasks.statement.txt \
  --evidence="ctx_core::job::Job; ctx_core::tasks; ctx_engine::hooks::tell_in_process; decide_task_add; decide_task_update; decide_task_start; decide_task_complete; decide_task_reopen; decide_task_drop; decide_task_list; decide_task_show; Function::TaskAdd; Function::TaskUpdate; Function::TaskStart; Function::TaskComplete; Function::TaskReopen; Function::TaskDrop; Function::TaskList; Function::TaskGet"

ctx docs entry workspace the-record contract the-record-r-task1 \
  --stdin=rule < storage-wave/drafts/the-record-r-task1.statement.txt \
  --evidence="ctx_core::tasks; ctx_engine::hooks::tell_in_process; ctx_core::job::Job; TaskAdd; TaskUpdate; TaskStart; TaskComplete; TaskReopen; TaskDrop; TaskList; TaskShow; task.get"
```

The replacement statements are in the two `.statement.txt` files beside this draft.
