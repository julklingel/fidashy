import type { ChartData } from '#lib/api/index.ts';

export interface MatrixSort {
	/** The names of the rows, their totals, or the position of a column. */
	by: 'name' | 'total' | number;
	descending: boolean;
}

/** The positions of the rows in the chosen order. Rows without a value come last. */
export function sortedRows({ points, totals }: ChartData, sort: MatrixSort | null): number[] {
	const order = points.map((_, index) => index);
	if (!sort) return order;
	const { by, descending } = sort;
	// The rows already come in the order of their names.
	if (by === 'name') return descending ? order.reverse() : order;
	const valueOf = (row: number) =>
		(by === 'total' ? totals?.points[row] : points[row]?.values[by]) ?? null;
	return order.sort((a, b) => {
		const [first, second] = [valueOf(a), valueOf(b)];
		if (first === null || second === null) return Number(first === null) - Number(second === null);
		return descending ? second - first : first - second;
	});
}
