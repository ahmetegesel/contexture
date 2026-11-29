// bun run release:archive <triple> <binary> <out>: assembles one platform's release archive
// (support/release.ts) into the folder <out> and records its sum in <out>/SHA256SUMS, as the
// release workflow does for each platform; relative paths read from this folder
import { assemble } from './release';

const [triple, binary, out, ...rest] = process.argv.slice(2);
if (!triple || !binary || !out || rest.length > 0) {
  console.error('usage: bun run release:archive <triple> <binary> <out>');
  process.exit(1);
}
try {
  console.log(assemble(triple, binary, out));
} catch (e) {
  console.error(`release:archive: ${(e as Error).message}`);
  process.exit(1);
}
