function decorate(...args: unknown[]): unknown {
  return undefined;
}

class Base {
  helper(value: number): number {
    return value;
  }

  run(): void {}
}

/** Box class doc. */
export class Box<T> extends Base {
  /** field doc */
  field = 1;

  arrow = (x: number): number => this.helper(x);

  fn = function (y: number): number {
    return y;
  };

  /** method doc */
  method(a: string = 'x', ...rest: number[]): void {
    this.helper(1);
    new Box().method('');
  }

  static staticMethod(): number {
    return 1;
  }

  async asyncMethod(): Promise<void> {
    await this.helper(2);
  }

  *gen(): Iterable<number> {
    yield 1;
  }

  get value(): number {
    return 1;
  }

  set value(next: number) {}

  #privateMethod(): void {
    this.#privateMethod();
  }

  [computed](): void {}

  'string-key'(): void {}

  42(): void {}

  private param = (): void => {};

  ['computed-field'] = (): void => {};

  #privateField = (): void => {};

  'quoted-field' = function (): void {};

  accessor auto = (): void => {};

  init = setupInitial();

  static {
    setupStatic();
  }

  [getKey()](): void {}

  constructor(private dep: Dep) {
    this.helper(3);
    dep.load();
  }

  overload(a: string): string;
  overload(a: number): number;
  overload(a: string | number): string | number {
    return a;
  }
}

export abstract class AbstractBox {
  abstract run(a: string): void;

  concrete(): void {}
}

@decorate
export class Decorated {
  @decorate
  method(): void {}

  @decorate
  prop = (): void => {};
}
