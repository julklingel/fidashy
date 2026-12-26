import type {
	ChatRows,
	ChatStep,
	ChatValues,
	Column,
	Filter,
	FilterOperator,
	Table
} from '#lib/api/index.ts';
import { formatLabel } from '#lib/features/chart/labels.ts';
import { aggregates, numericColumns, suggestSpec } from '#lib/features/chart/spec.ts';
import { describeFilter } from '#lib/features/filter/operators.ts';
import { timeColumns } from '#lib/features/filter/periods.ts';
import { quoted } from '#lib/format.ts';

export const stepLabels: Record<ChatStep, { running: string; done: string }> = {
	readTable: { running: 'Looking at the columns', done: 'Looked at the columns' },
	prepareModel: { running: 'Preparing the AI', done: 'Prepared the AI' },
	understand: { running: 'Understanding the question', done: 'Understood the question' },
	query: { running: 'Working out the result', done: 'Worked out the result' }
};

/** “9 ms” or “4.2 s” */
export function formatDuration(milliseconds: number): string {
	if (milliseconds < 1000) return `${Math.max(1, Math.round(milliseconds))} ms`;
	const seconds = milliseconds / 1000;
	return `${seconds < 10 ? seconds.toFixed(1) : Math.round(seconds)} s`;
}

/** “Total Amount paid by Payee” */
export function describeMeasure({ aggregate, column, money, per, grain }: ChatValues): string {
	const what =
		aggregate === 'count' || column === null
			? 'Number of rows'
			: `${aggregates[aggregate]} ${column}`;
	const direction = money === 'both' ? '' : ` ${money}`;
	const groups = per === null ? '' : grain ? ` per ${grain}` : ` by ${per}`;
	return what + direction + groups;
}

const orders: Record<ChatRows['sort'], string> = {
	highest: 'Highest',
	lowest: 'Lowest',
	newest: 'Newest',
	oldest: 'Oldest'
};

/** “Highest Amount” */
export const describeOrder = ({ sort, column }: ChatRows) => `${orders[sort]} ${column}`;

const MONEY: Partial<Record<FilterOperator, string>> = {
	lessThan: 'paid',
	greaterThan: 'received'
};

const moneyOf = ({ operator, values }: Filter) => values[0] === '0' && MONEY[operator];

/** What a number is and which rows it is about. */
export function describeValues(values: ChatValues, columns: Column[]): string {
	// The name of the number already says whether money was paid or received.
	const filters = values.source.filters.filter(
		(filter) => values.money === 'both' || !moneyOf(filter)
	);
	const rows = filters.length < values.source.filters.length && filters.length === 0;
	return rows
		? describeMeasure(values)
		: `${describeMeasure(values)} · ${describeRows(filters, columns)}`;
}

/** Which rows an answer is about, like “Payee contains Aldi, Booking date is in 2024”. */
export function describeRows(filters: Filter[], columns: Column[]): string {
	if (filters.length === 0) return 'All rows';
	return filters
		.map((filter) => {
			// Nobody wrote “less than 0”, so it is about the direction of the money.
			const money = moneyOf(filter);
			return money ? `${filter.column} ${money}` : describeFilter(filter, columns);
		})
		.join(', ');
}

export const groupLabel = ({ grain }: ChatValues, label: string | null) =>
	formatLabel({ type: 'value', value: label }, grain ? { type: 'time', grain } : undefined);

/** The question again, about a name that exists. */
export function withName(question: string, name: string, suggestion: string): string {
	const start = question.toLowerCase().indexOf(name.toLowerCase());
	if (start < 0) return `${question} (${suggestion})`;
	return question.slice(0, start) + suggestion + question.slice(start + name.length);
}

/** Filters after a change. Those on other columns stay. */
export function mergeFilters(before: Filter[], changes: Filter[]): Filter[] {
	if (changes.length === 0) return [];
	const changed = new Set(changes.map(({ column }) => column));
	return [...before.filter(({ column }) => !changed.has(column)), ...changes];
}

/** What the dashboard shows after its filters were changed. */
export const describeChange = (filters: Filter[], table: Table) =>
	filters.length > 0
		? `Elements that show ${quoted([table.name])} are now limited to rows where ${filters
				.map((filter) => describeFilter(filter, table.columns))
				.join(' and ')}.`
		: `Elements that show ${quoted([table.name])} now have all rows again.`;

/** Questions that fit a table, to show what is possible. */
export function exampleQuestions(table: Table): string[] {
	const { x, y } = suggestSpec(table, 'bar');
	const number = numericColumns(table).find(({ name }) => name === y)?.name;
	const isName = table.columns.some(({ name, type }) => name === x && type === 'text');
	const hasDates = timeColumns(table).length > 0;
	return [
		...(number ? [`What was the highest ${number}${hasDates ? ' last year' : ''}?`] : []),
		...(isName ? [`Which ${x} has the ${number ? `highest total ${number}` : 'most rows'}?`] : []),
		...(hasDates ? ['Show only this year in all charts'] : ['How many rows are there?'])
	];
}
