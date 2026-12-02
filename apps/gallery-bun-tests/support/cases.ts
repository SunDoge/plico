type Axes = Record<string, readonly unknown[]>;
type Combination<A extends Axes> = { [K in keyof A]: A[K][number] };

/** Cartesian product for test.each. Reject empty axes so coverage cannot silently disappear. */
export function combinations<const A extends Axes>(axes: A): Combination<A>[] {
  let rows: Record<string, unknown>[] = [{}];
  for (const [name, values] of Object.entries(axes)) {
    if (values.length === 0) throw new Error(`Empty test axis: ${name}`);
    rows = rows.flatMap(row => values.map(value => ({ ...row, [name]: value })));
  }
  return rows as Combination<A>[];
}
