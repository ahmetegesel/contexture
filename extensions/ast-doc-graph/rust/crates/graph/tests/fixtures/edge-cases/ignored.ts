import { readFile } from 'node:fs';

export * from './other';
export { readFile };
export as namespace Ignored;

declare module 'mod' {
  export function inside(): void;
}

declare namespace DeclaredNamespace {
  function nested(): void;
}

namespace RuntimeNamespace {
  export const x = 1;
}

if (true) {
  function blockFunction(): void {}
}

for (const _item of []) {
  function loopFunction(): void {}
}

switch (1) {
  default:
    function switchFunction(): void {}
}
