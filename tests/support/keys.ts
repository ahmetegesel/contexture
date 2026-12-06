// The one path key normalizer. A path read from the filesystem or from relative() carries the
// host's separator; a record key and every census table spell it with forward slashes. fileKey
// returns that spelling and drops one trailing separator, so the workspace root from
// fileURLToPath reads without Windows's trailing backslash. A root keeps its own separator: a
// drive root and the filesystem root are paths, never the empty string, so hostPath can invert
// them. hostPath returns the host's spelling for a filesystem call, and takes the platform so
// both sides are provable on one machine.
const rootKey = /^(?:\/|[A-Za-z]:\/|\/\/[^/]+\/[^/]+\/)$/;

export const fileKey = (path: string): string => {
  const key = path.replaceAll('\\', '/');
  return rootKey.test(key) ? key : key.replace(/\/$/, '');
};

export const hostPath = (key: string, platform: NodeJS.Platform = process.platform): string =>
  platform === 'win32' ? key.replaceAll('/', '\\') : key;
