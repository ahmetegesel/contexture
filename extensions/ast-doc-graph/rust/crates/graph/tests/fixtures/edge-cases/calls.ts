function inner(): number {
  return 1;
}

function compute(): number {
  return 2;
}

function computeDefault(): number {
  return 3;
}

function bodyCall(): void {}

const obj = { deep: { chain: (): void => {} } };
const optional: { method?: () => void; [key: string]: unknown } = {};

class Caller extends Base {
  run(): void {
    super.run();
    this.helper();
    outer(1);
  }

  #private(): void {
    this.#private();
  }
}

class Constructed {
  constructor() {
    setup();
    this.init();
  }

  init(): void {}
}

function outer(a: number): number {
  inner();
  this.method();
  obj.deep.chain();
  obj . spaced . chain ( );
  obj['computed']();
  getObj().method();
  new Thing().start();
  optional?.method();
  optional?.[key]();
  fn?.();
  (obj.method)();
  obj.method!();
  Math.max(1, Math.min(2, 3));
  console.log(obj.thing());
  foo.bar.baz();
  (foo.bar).baz();
  foo()();
  tag`template`;
  func<string>('x');
  import('module');
  new (getClass())();
  outer(inner());
  return a;
}

const arrowCall = (): number => compute() + compute();

function nestedHost(): void {
  function inside(): void {
    hidden();
  }
  inside();
}

function defaultsCall(a: number = computeDefault()): void {
  bodyCall();
}
