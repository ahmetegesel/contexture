/** Exported function doc. */
export function exported(a: string, b: number): string {
  return a + b;
}

/** Default named function doc. */
export default function defaultNamed(x: number): number {
  return x;
}

export default function (y: number): number {
  return y;
}

export default class DefaultClass {
  run(): void {}
}

export default class {
  run(): void {}
}

export default function* defaultGenerator(): Iterable<number> {
  yield 1;
}

export default async function defaultAsync(): Promise<void> {}

export default abstract class DefaultAbstract {
  abstract run(): void;
}

export default interface DefaultInterface {
  a: string;
}

export async function asyncExported(): Promise<void> {}

export function* exportedGenerator(): Iterable<number> {
  yield 1;
}

export class NamedClass {
  run(): void {}
}

export interface ExportedInterface {
  area(): number;
}

export type ExportedAlias = { a: string };

export enum ExportedEnum {
  A,
  B,
}

export const exportedConst = 1;
export let exportedLet = 2;
export var exportedVar = 3;

export const exportedArrow = (a: number): number => a + 1;

export const exportedFunction = function (b: string): string {
  return b;
};

export { exportedConst as renamed };

declare function declaredFunction(a: string): void;
declare const declaredConst: number;
declare class DeclaredClass {
  run(): void;
}
declare interface DeclaredInterface {
  a: string;
}
declare type DeclaredAlias = string;
declare enum DeclaredEnum {
  A,
}

export declare function exportedDeclared(a: string): void;

function decorateAfterExport(...args: unknown[]): unknown {
  return undefined;
}

/** after export doc */
export
@decorateAfterExport
class AfterExportDecorator {
  method(): void {}
}
