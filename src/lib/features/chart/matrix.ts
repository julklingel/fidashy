import type { ChartData, ChartLabel, ChartPoint } from '#lib/api/index.ts';

export interface MatrixSort {
	/** The names of the rows, their totals, or the position of a column. */
	by: 'name' | 'total' | number;
	descending: boolean;
}

/** A row that is on screen: a point, or one of the rows below it. */
export interface MatrixRow {
	point: number;
	detail: number | null;
}

/** The positions of rows in the chosen order. Rows without a value come last. */
export function sorted(
	rows: ChartPoint[],
	totals: (number | null)[] | undefined,
	sort: MatrixSort | null
): number[] {
	const order = rows.map((_, index) => index);
	if (!sort) return order;
	const { by, descending } = sort;
	// The rows already come in the order of their names.
	if (by === 'name') return descending ? order.reverse() : order;
	const valueOf = (row: number) => (by === 'total' ? totals?.[row] : rows[row]?.values[by]) ?? null;
	return order.sort((a, b) => {
		const [first, second] = [valueOf(a), valueOf(b)];
		if (first === null || second === null) return Number(first === null) - Number(second === null);
		return descending ? second - first : first - second;
	});
}

/** Tells an empty cell from the text “null”. Stays the same when the data is read again. */
export const rowKey = (label: ChartLabel) =>
	JSON.stringify(label.type === 'other' ? {} : label.value);

/** The rows in the chosen order, each followed by the rows below it if it is open. */
export function matrixRows(
	{ points, totals }: ChartData,
	sort: MatrixSort | null,
	isOpen: (label: ChartLabel) => boolean
): MatrixRow[] {
	return sorted(points, totals?.points, sort).flatMap((point) => {
		const row = { point, detail: null };
		const { x, details = [] } = points[point]!;
		if (details.length === 0 || !isOpen(x)) return [row];
		const order = sorted(details, totals?.details[point], sort);
		return [row, ...order.map((detail) => ({ point, detail }))];
	});
}
