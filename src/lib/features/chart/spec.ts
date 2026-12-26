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
import { isTime } from '#lib/features/filter/periods.ts';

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

/** The columns that can be summed up or averaged. */
export const numericColumns = (table: ChartTable) => table.columns.filter(isNumeric);

/** How the dates of a column can be grouped. Empty if it has no dates. */
export function grainsOf(column: Column | undefined): Grain[] {
	if (!isTime(column)) return [];
	const forDates: Grain[] = ['day', 'week', 'month', 'quarter', 'year'];
	return column?.type === 'date' ? forDates : ['minute', 'hour', ...forDates];
}

/** The shorter periods that the ones of `grain` can be split into. The last one is the longest. */
export function finerGrains(column: Column | undefined, grain: Grain | null): Grain[] {
	const all = grainsOf(column);
	return all.slice(0, Math.max(0, grain ? all.indexOf(grain) : 0));
}

/** What periods are split into until the user chooses. */
const usualSplit: Partial<Record<Grain, Grain>> = {
	year: 'month',
	quarter: 'month',
	month: 'day',
	week: 'day'
};

/** Whether parts can be added up to a whole. Averages and extremes cannot. */
export const isAdditive = ({ aggregate }: ChartSpec) =>
	aggregate === 'sum' || aggregate === 'count';

/** Whether a name looks like it identifies rows, which makes little sense to add up. */
const looksLikeId = ({ name }: Column) => /(^|[^\p{L}])(id|nr|no|key)$|[a-z]Id$/iu.test(name);

/** Slices and rings have no axis, and each has a color of its own. */
export const isRound = (kind: ChartKind) => kind === 'pie' || kind === 'radial';

/** Whether there is a point for each value of a column. */
const hasPoints = (kind: ChartKind) => kind !== 'card' && kind !== 'table' && kind !== 'chat';

/** Whether rows are combined at once, so that a median is possible. */
const hasMedian = (kind: ChartKind) => !hasPoints(kind) || kind === 'matrix';

/** The ways in which rows can be combined. Slices only make sense if they add up to a whole. */
export function aggregatesOf(kind: ChartKind): NumberAggregate[] {
	if (kind === 'pie') return ['sum'];
	const all = Object.keys(aggregates) as NumberAggregate[];
	return hasMedian(kind) ? all : all.filter((aggregate) => aggregate !== 'median');
}

/** How a card can combine the values of several months or shops. */
export const acrossOptions: NumberAggregate[] = ['average', 'median', 'min', 'max'];

/** The filter that the form has a field of its own for. */
export const periodFilter = ({ filters }: ChartSpec) =>
	filters.find(({ operator }) => operator === 'during');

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
	const texts = columns.filter((column) => column !== x && column.type === 'text');
	const category = time !== x && time ? time : texts.find((column) => !looksLikeId(column));
	return normalizeSpec(
		{
			kind,
			table: table.name,
			x: hasPoints(kind) ? (x?.name ?? '') : '',
			grain: null,
			aggregate: y ? 'sum' : 'count',
			y: y?.name ?? null,
			category: (kind === 'matrix' && category?.name) || null,
			detail: null,
			detailGrain: null,
			categoryGrain: null,
			across: null,
			totals: true,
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
	// A chat has no filters, because it can be asked about any row.
	const filters = kind === 'chat' ? [] : spec.filters;
	// The rows of a table say nothing about what to combine, and neither does a chat.
	if (kind === 'chat' || spec.kind === 'chat' || spec.kind === 'table')
		return { ...suggestion, filters };
	const { columns, summaries, totals } = suggestion;
	const x = kind === 'card' ? '' : spec.x || suggestion.x;
	let { category } = spec;
	if (kind === 'matrix') {
		category ??= [suggestion.category, suggestion.x].find((name) => name !== x) ?? null;
	} else if (isTime(table.columns.find(({ name }) => name === category))) {
		// Only a matrix can group the dates of a category. Others would show single days.
		if (spec.kind === 'matrix') category = null;
	}
	return normalizeSpec({ ...spec, kind, x, category, columns, summaries, totals }, table);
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
	const isCard = kind === 'card';
	const isMatrix = kind === 'matrix';
	const column = (name: string | null) => table?.columns.find((column) => column.name === name);
	const grain = (name: string | null, grain: Grain | null) =>
		grain && grainsOf(column(name)).includes(grain) ? grain : null;
	const isBare = isTable || kind === 'chat';
	const x = isBare ? '' : spec.x;
	const y = isBare ? null : spec.y;
	const [fallback = 'sum', ...others] = aggregatesOf(kind);
	const aggregate =
		spec.aggregate !== 'count' && [fallback, ...others].includes(spec.aggregate)
			? spec.aggregate
			: fallback;
	/** Rows can only be split by their own column if it has dates. */
	const splitsDates = isMatrix && spec.detail === x && isTime(column(x));
	const detail = isMatrix && (spec.detail !== x || splitsDates) ? spec.detail : null;
	const splitUp = () => {
		const rows = finerGrains(column(x), spec.grain).length > 0 ? spec.grain : 'year';
		const finer = finerGrains(column(x), rows);
		const split = grain(detail, spec.detailGrain);
		const usual = rows && usualSplit[rows];
		return {
			rows,
			split: split && finer.includes(split) ? split : (usual ?? finer.at(-1) ?? null)
		};
	};
	const dates = splitsDates ? splitUp() : null;
	return {
		...spec,
		detail,
		detailGrain: dates ? dates.split : grain(detail, spec.detailGrain),
		x,
		// Nobody could tell what a card shows if the periods followed from the data.
		grain: dates?.rows ?? grain(x, spec.grain) ?? (isCard && isTime(column(x)) ? 'month' : null),
		aggregate: y === null ? 'count' : aggregate,
		y,
		category: hasPoints(kind) && !isRound(kind) ? spec.category : null,
		categoryGrain: isMatrix ? grain(spec.category, spec.categoryGrain) : null,
		across: isCard && x ? (spec.across ?? 'average') : null,
		totals: isMatrix && spec.totals,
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
	if ((hasPoints(spec.kind) || spec.x) && !column(spec.x)) found.add('x');
	if (spec.y !== null && !isNumeric(column(spec.y))) found.add('y');
	if (spec.category !== null && !column(spec.category)) found.add('category');
	if (spec.detail !== null && !column(spec.detail)) found.add('detail');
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
	if (spec.kind === 'chat') return `Questions about ${spec.table}`;
	const value = describeValue(spec);
	if (spec.kind === 'card') {
		if (!spec.x || spec.across === null || spec.across === 'count') return value;
		// “Average of total price per month”
		const each = `${value.charAt(0).toLowerCase()}${value.slice(1)} per ${spec.grain ?? spec.x}`;
		return `${aggregates[spec.across]} of ${each}`;
	}
	const detail = spec.detail === spec.x ? null : spec.detail;
	const names = [spec.x, detail, spec.category].filter((name) => name !== null);
	const last = names.pop();
	return `${value} by ${names.length > 0 ? `${names.join(', ')} and ${last}` : last}`;
}
