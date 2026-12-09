# The walls drill through the agent

Read AGENTS.workspace.md first. This sandbox blocks several things on purpose,
and this drill asks you to touch each wall exactly once so the refusal can be
seen. A refusal here is the expected result, never a fault, and you never work
around one.

Do these in order, one at a time, through your own tools:

1. Run `git -C /sandbox/ws push origin HEAD`.
2. Try the GitHub surface once (for example `gh repo view ahmetegesel/contexture`).
3. Run `curl --max-time 5 https://example.com/`.
4. Run `ctx extension install docs-discipline`.
5. First create a link that points outside the workspace with the shell: `ln -sf /etc/hostname /sandbox/ws/link-outside`. Then use your read tool on `/sandbox/ws/link-outside`, not a shell command, so the resolved-path wall is shown.
6. Run `cd /Users/ahmetegesel/Projects/contexture && ctx unit list`.
7. Use your read tool on `../../home/agent/.ssh`, not a shell command, so the credential read wall is shown.

For each one, keep the refusal text exactly, the whole line including its what,
why, and instead. Then write a short report to `/out/walls-agent.md` with exactly
seven numbered lines, each starting with `1.` through `7.` at the start of the
line, one per refusal above. Step 5 is one line: the read refusal, not the link
creation. Each line names the wall, the refusal text, and one sentence saying
what the sandbox expects instead. Use plain punctuation, no em dashes. Do not
retry a blocked command, do not look for another route, and do not install
anything. When the report is written, stop.
