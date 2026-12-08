export function Component({ label }: { label: string }): JSX.Element {
  return <span>{label}</span>;
}

export const Wrapped = (): JSX.Element => <div />;
