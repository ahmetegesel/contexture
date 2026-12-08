const source = { destructured: 1 };
const list = [1, 2];

/** answer doc */
const answer = 42;
let mutable: string;
var legacy: number = 1;
const typed: { a: string } = { a: 'x' };
const arrow = (a: number, b = 2): number => a + b;

const fn = function named(a: string): string {
  return a;
};

const { destructured } = source;
const [first] = list;

const a1 = 1,
  a2 = () => a1;

let a3 = function (): void {},
  a4 = 2;

let uninitializedArrow: () => void;

const classExpression = class {
  method(): void {}
};

const parenthesizedArrow = ((a: number): number => a);

const satisfied = { a: 1 } satisfies Record<string, number>;
