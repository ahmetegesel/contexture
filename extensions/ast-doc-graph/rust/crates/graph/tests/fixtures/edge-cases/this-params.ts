export function withThis(this: Window, a: string): void {}

export function thisOnly(this: Window): void {}

export class WithThis {
  method(this: WithThis, a: string): void {}

  fnProp = function (this: WithThis, b: number): number {
    return b;
  };
}

export const objectWithThis = {
  method(this: { x: number }, a: string): void {},
  fn: function (this: void, b: string): void {},
};

export const fnExpression = function (this: void, c: string): void {};
