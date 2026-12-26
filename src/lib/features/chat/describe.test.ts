import { expect, it } from 'vitest';
import type { ChatValues, Filter, Table } from '#lib/api/index.ts';
import {
	describeChange,
	describeMeasure,
	describeRows,
	describeValues,
	exampleQuestions,
	formatDuration,
	groupLabel,
	mergeFilters,
	withName
} from './describe.ts';

const table = {
	name: 'payments',
	columns: [
		{ name: 'Date', type: 'date' },
		{ name: 'Payee', type: 'text' },
		{ name: 'Amount', type: 'decimal' }
	]
} as Table;

const filter = (column: string, operator: Filter['operator'], ...values: string[]): Filter => ({
	column,
	operator,
	values
});

const values = (changes: Partial<ChatValues>): ChatValues => ({
	aggregate: 'sum',
	column: 'Amount',
	money: 'both',
	per: null,
	grain: null,
	lowestFirst: false,
	groups: [],
	hidden: 0,
	source: { filters: [], sql: '', milliseconds: 0 },
	...changes
});

it('says what a number is', () => {
	expect(describeMeasure(values({ money: 'paid' }))).toBe('Total Amount paid');
	expect(describeMeasure(values({ aggregate: 'count', column: null, per: 'Payee' }))).toBe(
		'Number of rows by Payee'
	);
	expect(describeMeasure(values({ per: 'Date', grain: 'month' }))).toBe('Total Amount per month');
	const months = values({ per: 'Date', grain: 'month' });
	expect(groupLabel(months, '2024-05-01T00:00:00')).toBe('May 2024');
	expect(groupLabel(months, null)).toBe('Empty');
});

it('says which rows count', () => {
	const filters = [filter('Date', 'during', '2024'), filter('Amount', 'lessThan', '0')];
	expect(describeRows(filters, table.columns)).toBe('Date is in 2024, Amount paid');
	expect(describeRows([], table.columns)).toBe('All rows');
	const paid = (...filters: Filter[]) =>
		values({ money: 'paid', source: { filters, sql: '', milliseconds: 0 } });
	expect(describeValues(paid(...filters), table.columns)).toBe(
		'Total Amount paid · Date is in 2024'
	);
	expect(describeValues(paid(...filters.slice(1)), table.columns)).toBe('Total Amount paid');
});

it('changes only the filters on the same columns', () => {
	const [berlin, rome] = [filter('City', 'equals', 'Berlin'), filter('City', 'equals', 'Rome')];
	const aldi = filter('Payee', 'contains', 'Aldi');
	expect(mergeFilters([berlin, aldi], [rome])).toEqual([aldi, rome]);
	expect(mergeFilters([berlin, aldi], [])).toEqual([]);
	expect(describeChange([aldi], table)).toContain('rows where Payee contains Aldi.');
	expect(describeChange([], table)).toContain('all rows again');
});

it('repeats a question with another name', () => {
	expect(withName('How much for BOFRSOT in 2024?', 'bofrsot', 'Bofrost GmbH')).toBe(
		'How much for Bofrost GmbH in 2024?'
	);
	expect(withName('And there?', 'x', 'Rome')).toBe('And there? (Rome)');
});

it('has examples that fit the table', () => {
	expect(exampleQuestions(table)).toEqual([
		'What was the highest Amount last year?',
		'Which Payee has the highest total Amount?',
		'Show only this year in all charts'
	]);
	expect(exampleQuestions({ ...table, columns: [] })).toEqual(['How many rows are there?']);
});

it('keeps short times readable', () => {
	expect([0.2, 9, 4210, 12_600].map(formatDuration)).toEqual(['1 ms', '9 ms', '4.2 s', '13 s']);
});
