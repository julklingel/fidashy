import type {
	Aggregate,
	ChartKind,
	ChartSpec,
	Column,
	Filter,
	Grain,
	Table
} from '#lib/api/index.ts';
import { columnTypes } from '#lib/features/catalog/column-type.ts';
import { describeFilter } from '#lib/features/filter/operators.ts';

export const aggregates: Record<Exclude<Aggregate, 'count'>, string> = {
	sum: 'Total',
	average: 'Average',
	min: 'Lowest',
	max: 'Highest'
};

export const grains: Record<Grain, string> = {
	minute: 'Minute',
	hour: 'Hour',
	day: 'Day',
	week: 'Week',
	month: 'Month',
	quarter: 'Quarter',
	year: 'Year',
	decade: 'Decade',
	century: 'Century'
};

/** What a chart has to know about a table. */
export type ChartTable = Pick<Table, 'name' | 'columns'>;

const isNumeric = (column: Column | undefined) => !!column && columnTypes[column.type].numeric;
const isTime = (column: Column | undefined) =>
	column?.type === 'date' || column?.type === 'timestamp';

/** The columns that can be summed up or averaged. */
export const numericColumns = (table: ChartTable) => table.columns.filter(isNumeric);

/** How the dates of a column can be grouped. Empty if it has no dates. */
export function grainsOf(column: Column | undefined): Grain[] {
	if (!isTime(column)) return [];
	const forDates: Grain[] = ['day', 'week', 'month', 'quarter', 'year'];
	return column?.type === 'date' ? forDates : ['minute', 'hour', ...forDates];
}

/** Whether parts can be added up to a whole. Averages and extremes cannot. */
export const isAdditive = ({ aggregate }: ChartSpec) =>
	aggregate === 'sum' || aggregate === 'count';

/** Whether a name looks like it identifies rows, which makes little sense to add up. */
const looksLikeId = ({ name }: Column) => /(^|[^\p{L}])(id|nr|no|key)$|[a-z]Id$/iu.test(name);

/** A first chart for a table, which the user then changes. */
export function suggestSpec(table: ChartTable, kind: ChartKind): ChartSpec {
	const { columns } = table;
	const byType = (...types: Column['type'][]) =>
		columns.find((column) => types.includes(column.type) && !looksLikeId(column));
	const time = byType('date', 'timestamp');
	const name = byType('text', 'boolean');
	const x = (kind === 'line' ? (time ?? name) : (name ?? time)) ?? columns[0];
	const others = columns.filter((column) => column !== x && !looksLikeId(column));
	const y =
		others.find((column) => column.type === 'decimal') ??
		others.find((column) => column.type === 'integer');
	return {
		kind,
		table: table.name,
		x: x?.name ?? '',
		grain: null,
		aggregate: y ? 'sum' : 'count',
		y: y?.name ?? null,
		category: null,
		filters: []
	};
}

/** Adds filters from outside the chart, such as those of its dashboard, unless it has them already. */
export function withFilters(spec: ChartSpec, filters: Filter[]): ChartSpec {
	const known = new Map(spec.filters.map((filter) => [describeFilter(filter, []), filter]));
	for (const filter of filters) {
		const key = describeFilter(filter, []);
		if (!known.has(key)) known.set(key, filter);
	}
	return known.size > spec.filters.length ? { ...spec, filters: [...known.values()] } : spec;
}

/** Removes choices that do not apply to the kind of chart or to its columns. */
export function normalizeSpec(spec: ChartSpec, table: ChartTable | undefined): ChartSpec {
	const isPie = spec.kind === 'pie';
	const x = table?.columns.find((column) => column.name === spec.x);
	const grain = spec.grain && grainsOf(x).includes(spec.grain) ? spec.grain : null;
	const aggregate =
		spec.y === null ? 'count' : isPie || spec.aggregate === 'count' ? 'sum' : spec.aggregate;
	return { ...spec, grain, aggregate, category: isPie ? null : spec.category };
}

/** The choices that no longer fit the table, such as a column that was deleted. */
export function problems(spec: ChartSpec, table: ChartTable | undefined): Set<keyof ChartSpec> {
	const found = new Set<keyof ChartSpec>();
	if (!table) return found.add('table');
	const column = (name: string) => table.columns.find((column) => column.name === name);
	if (!column(spec.x)) found.add('x');
	if (spec.y !== null && !isNumeric(column(spec.y))) found.add('y');
	if (spec.category !== null && !column(spec.category)) found.add('category');
	if (spec.filters.some((filter) => !column(filter.column))) found.add('filters');
	return found;
}

/** “Total price”, or “Number of rows”. */
export const describeValue = ({ aggregate, y }: ChartSpec) =>
	aggregate === 'count' || y === null ? 'Number of rows' : `${aggregates[aggregate]} ${y}`;

/** The title of a chart that got none from the user, like “Total price by shop and year”. */
export function describeSpec(spec: ChartSpec): string {
	const by = [spec.x, spec.category].filter((name) => name !== null).join(' and ');
	return `${describeValue(spec)} by ${by}`;
}
