const key = 'k';

export const service = {
  [ key ]: (): void => {},
  [ key /* inner */ ]: (): void => {},
  [ 'quoted' ]: function (): void {},
};

export class Keys {
  [ key ](): void {}

  [ key /* inner */ ](): void {}

  [ 'string-key' ](): void {}
}
