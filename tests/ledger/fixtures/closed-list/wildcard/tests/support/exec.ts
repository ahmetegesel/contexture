// The closed-list wildcard fixture's minimal product doorway: the scanner marks launch as a
// starting root.
export function launch(_cmd: string, _args: readonly string[], _options: Record<string, unknown> = {}): Promise<unknown> {
  return Promise.resolve(null);
}
