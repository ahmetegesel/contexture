/** interface doc */
export interface Shape {
  area(): number;
}

export interface Generic<T> extends Shape {
  value: T;
}

interface Local {
  a: string;
}

/** alias doc */
export type Id = string | number;

export type Mapper<T> = (value: T) => T;

type ObjectAlias = {
  a: string;
  b: number;
};

/** enum doc */
export enum Color {
  Red,
  Green,
}

export const enum Direction {
  Up = 1,
  Down,
}

enum LocalEnum {
  A,
}
