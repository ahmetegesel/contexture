// The one path key normalizer. A path read from the filesystem or from relative() carries the
// host's separator; a record key and every census table spell it with forward slashes. fileKey
// returns that spelling and drops one trailing separator, so the workspace root from
// fileURLToPath reads without Windows's trailing backslash. hostPath returns the host's spelling
// for a filesystem call, and takes the platform so both sides are provable on one machine.
export const fileKey = (path: string): string => path.replaceAll('\\', '/').replace(/\/$/, '');

export const hostPath = (key: string, platform: NodeJS.Platform = process.platform): string =>
  platform === 'win32' ? key.replaceAll('/', '\\') : key;
