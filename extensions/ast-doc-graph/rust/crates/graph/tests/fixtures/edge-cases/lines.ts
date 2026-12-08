/** exported doc */
export
function multiLineExported(
  a: string,
): void {}

const multiArrow = (
  a: number,
): number => a;

class Lines {
  method(
    a: string,
  ): void {}

  prop = (
    a: number,
  ): number => a;

  constructor(
    private dep: Dep,
  ) {}
}

/** decorated doc */
@decorate
export class DecoratedLines {
  /** method doc */
  @decorate
  method(): void {}
}

const sameLine = (): void => {};
const twoLines = (): number => {
  return 1;
};
