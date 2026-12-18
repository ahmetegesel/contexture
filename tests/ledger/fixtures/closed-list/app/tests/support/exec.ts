// The closed-list fixture's minimal product doorway: the scanner marks launch and exec as
// starting roots, and the wrapper helper below reaches launch through unit.ts.
export function launch(_cmd: string, _args: readonly string[], _options: Record<string, unknown> = {}): Promise<unknown> {
  return Promise.resolve(null);
}

export function exec(_cmd: string, _args: readonly string[], _options: Record<string, unknown> = {}): Promise<unknown> {
  return launch(_cmd, _args, _options);
}
