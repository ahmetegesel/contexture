export function noParams(): void {}

export function oneParam(a: string): string {
  return a;
}

export function defaults(a: string = 'x', b = 2): void {}

export function rest(...items: number[]): number {
  return items.length;
}

export function optional(a?: string): void {}

export function destructured({ a, b }: { a: string; b: number }): void {}

export function union(
  a: string | number,
  b: Array<{ x: number }>,
): Map<string, number> {
  return new Map();
}

export function generic<T>(a: T): T {
  return a;
}

export const short = (a: number) => a;

export const typedVar: (a: number) => number = (a) => a;

export function comments(a: string /* first */, b: number): void {}

export function newlines(
  a: string,
  b: number,
): void {}

export function trailingComma(
  a: string,
  b: number,
): void {}

export function noReturnType(a: string) {}

export function overloaded(a: string): string;
export function overloaded(a: number): number;
export function overloaded(a: string | number): string | number {
  return a;
}

export function commentedReturn(): /* c */ number {
  return 1;
}

const commentedType: /* c */ string = 'x';

type CommentedAlias = /* c */ string;

export async function asyncSignature(a: Promise<string>): Promise<number> {
  return a.then((value) => value.length);
}

export function* generatorSignature(): Iterable<number> {
  yield 1;
}

export const blockBody = function (a: string): string {
  return a;
};
