const spreadSource = {
  other: (): number => 1,
};

const key = 'computed-key';

/** service doc */
export const service = {
  /** load doc */
  load(a: string): number {
    return this.parse(a);
  },
  parse: (b: string): number => b.length,
  run: function (c: number): number {
    return c;
  },
  value: 1,
  nested: {
    inner(): void {},
  },
  get computed(): number {
    return 1;
  },
  [key]: (d: number): number => d,
  'quoted-key': function (): void {},
  ...spreadSource,
};

let mutableService = {
  arrow: () => helper(),
};

var oldService = {
  method() {
    return 1;
  },
};

const frozen = { a: 1 } as const;

const anonymous = {
  first: 1,
  second: 2,
};
