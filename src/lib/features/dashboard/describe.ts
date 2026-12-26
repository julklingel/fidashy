import type { Chart, Filter, Table } from '#lib/api/index.ts';
import type { PointRows } from '#lib/features/chart/drill.ts';
import { describeFilter } from '#lib/features/filter/operators.ts';

interface Limits {
	/** Rows behind points of other charts. */
	focus: PointRows | null;
	/** The point of this chart that limits the others. */
	selected: PointRows | null;
	/** Filters of the dashboard, where they are not on screen anyway. */
	filters?: Filter[];
}

/** Says which rows a chart shows, like “orders, shop is Rome”. */
export function describeChart(
	{ spec }: Chart,
	table: Table | undefined,
	{ focus, selected, filters = [] }: Limits
): string {
	const source = [
		spec.table,
		...(focus ? [`only “${focus.name}”`] : []),
		...[...spec.filters, ...filters].map((filter) => describeFilter(filter, table?.columns ?? []))
	].join(', ');
	return selected ? `Filters by “${selected.name}” (click the chart to undo) · ${source}` : source;
}
