import type {
	Aggregate,
	ChartKind,
	ChartSpec,
	Column,
	Filter,
	Grain,
	ShownColumn,
	Table
} from '#lib/api/index.ts';
import { columnTypes } from '#lib/features/catalog/column-type.ts';
import { describeFilter } from '#lib/features/filter/operators.ts';

export type NumberAggregate = Exclude<Aggregate, 'count'>;

export const aggregates: Record<NumberAggregate, string> = {
	sum: 'Total',
	average: 'Average',
	median: 'Median',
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

/** Slices and rings have no axis, and each has a color of its own. */
export const isRound = (kind: ChartKind) => kind === 'pie' || kind === 'radial';

/** Whether there is a point for each value of a column. */
const hasPoints = (kind: ChartKind) => kind !== 'card' && kind !== 'table';

/** The ways in which rows can be combined. Slices only make sense if they add up to a whole. */
export function aggregatesOf(kind: ChartKind): NumberAggregate[] {
	if (kind === 'pie') return ['sum'];
	const all = Object.keys(aggregates) as NumberAggregate[];
	return hasPoints(kind) ? all.filter((aggregate) => aggregate !== 'median') : all;
}

/** More columns than this do not fit on a card. The user can still add them. */
const FIRST_COLUMNS = 8;

/** Starts with numbers summarized, unless adding them up makes little sense. */
export const shownColumn = (column: Column): ShownColumn => ({
	name: column.name,
	summarized: isNumeric(column) && !looksLikeId(column)
});

/** A first chart for a table, which the user then changes. */
export function suggestSpec(table: ChartTable, kind: ChartKind): ChartSpec {
	const { columns } = table;
	const byType = (...types: Column['type'][]) =>
		columns.find((column) => types.includes(column.type) && !looksLikeId(column));
	const time = byType('date', 'timestamp');
	const name = byType('text', 'boolean');
	const isOverTime = kind === 'line' || kind === 'area';
	const x = (isOverTime ? (time ?? name) : (name ?? time)) ?? columns[0];
	const others = columns.filter(
		(column) => (column !== x || !hasPoints(kind)) && !looksLikeId(column)
	);
	const y =
		others.find((column) => column.type === 'decimal') ??
		others.find((column) => column.type === 'integer');
	return normalizeSpec(
		{
			kind,
			table: table.name,
			x: x?.name ?? '',
			grain: null,
			aggregate: y ? 'sum' : 'count',
			y: y?.name ?? null,
			category: null,
			filters: [],
			columns: columns.slice(0, FIRST_COLUMNS).map(shownColumn),
			summaries: ['sum']
		},
		table
	);
}

/** Shows the same data in another way, as far as possible. */
export function changeKind(
	spec: ChartSpec,
	kind: ChartKind,
	table: ChartTable | undefined
): ChartSpec {
	if (!table) return { ...spec, kind };
	const suggestion = suggestSpec(table, kind);
	const { filters } = spec;
	// The rows of a table say nothing about what to combine.
	if (spec.kind === 'table') return { ...suggestion, filters };
	const { columns, summaries } = suggestion;
	return normalizeSpec({ ...spec, kind, x: spec.x || suggestion.x, columns, summaries }, table);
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
	const { kind } = spec;
	const isTable = kind === 'table';
	const x = table?.columns.find((column) => column.name === spec.x);
	const y = isTable ? null : spec.y;
	const [fallback = 'sum', ...others] = aggregatesOf(kind);
	const aggregate =
		spec.aggregate !== 'count' && [fallback, ...others].includes(spec.aggregate)
			? spec.aggregate
			: fallback;
	return {
		...spec,
		x: hasPoints(kind) ? spec.x : '',
		grain: hasPoints(kind) && spec.grain && grainsOf(x).includes(spec.grain) ? spec.grain : null,
		aggregate: y === null ? 'count' : aggregate,
		y,
		category: hasPoints(kind) && !isRound(kind) ? spec.category : null,
		// Without the table, nobody knows which columns are gone.
		columns: isTable
			? spec.columns.filter(
					({ name }) => !table || table.columns.some((column) => column.name === name)
				)
			: [],
		summaries: isTable ? spec.summaries : []
	};
}

/** The choices that no longer fit the table, such as a column that was deleted. */
export function problems(spec: ChartSpec, table: ChartTable | undefined): Set<keyof ChartSpec> {
	const found = new Set<keyof ChartSpec>();
	if (!table) return found.add('table');
	const column = (name: string) => table.columns.find((column) => column.name === name);
	if (hasPoints(spec.kind) && !column(spec.x)) found.add('x');
	if (spec.y !== null && !isNumeric(column(spec.y))) found.add('y');
	if (spec.category !== null && !column(spec.category)) found.add('category');
	if (spec.filters.some((filter) => !column(filter.column))) found.add('filters');
	if (spec.kind === 'table') {
		const isGone = ({ name, summarized }: ShownColumn) =>
			summarized ? !isNumeric(column(name)) : !column(name);
		if (spec.columns.length === 0 || spec.columns.some(isGone)) found.add('columns');
	}
	return found;
}

/** “Total price”, or “Number of rows”. */
export const describeValue = ({ aggregate, y }: ChartSpec) =>
	aggregate === 'count' || y === null ? 'Number of rows' : `${aggregates[aggregate]} ${y}`;

/** The title of a chart that got none from the user, like “Total price by shop and year”. */
export function describeSpec(spec: ChartSpec): string {
	if (spec.kind === 'table') return `Rows of ${spec.table}`;
	if (spec.kind === 'card') return describeValue(spec);
	const by = [spec.x, spec.category].filter((name) => name !== null).join(' and ');
	return `${describeValue(spec)} by ${by}`;
}
