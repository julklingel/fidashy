import { describe, expect, it } from 'vitest';
import type { ChartData, ChartSpec, Filter } from '#lib/api/index.ts';
import { formatLabel, formatValue, omissions } from './labels.ts';
import { arrangeLike, pieLegend, ringLegend, toPlot } from './plot.ts';
import { matrixRows, sorted } from './matrix.ts';
import { moveItem, slide } from './reorder.ts';
import {
	changeKind,
	describeSpec,
	normalizeSpec,
	problems,
	suggestSpec,
	withFilters,
	type ChartTable
} from './spec.ts';

const orders: ChartTable = {
	name: 'orders',
	columns: [
		{ name: 'order_id', type: 'integer' },
		{ name: 'shop', type: 'text' },
		{ name: 'day', type: 'date' },
		{ name: 'items', type: 'integer' },
		{ name: 'price', type: 'decimal' }
	]
};

const data = (changes: Partial<ChartData>): ChartData => ({
	axis: { type: 'names' },
	series: [{ type: 'value', value: null }],
	points: [],
	hiddenValues: 0,
	seriesAxis: { type: 'names' },
	detailAxis: { type: 'names' },
	hiddenDetails: 0,
	seriesEnds: [],
	totals: null,
	skippedRows: 0,
	...changes
});

const point = (value: string | null, ...values: (number | null)[]) => ({
	x: { type: 'value' as const, value },
	end: null,
	values
});

describe('spec', () => {
	it('suggests columns that suit the kind of chart', () => {
		expect(suggestSpec(orders, 'bar')).toMatchObject({ x: 'shop', y: 'price', aggregate: 'sum' });
		expect(suggestSpec(orders, 'line')).toMatchObject({ x: 'day', y: 'price' });
		const ids = { ...orders, columns: orders.columns.slice(0, 1) };
		expect(suggestSpec(ids, 'pie')).toMatchObject({ x: 'order_id', y: null, aggregate: 'count' });
	});

	it('adds filters only once', () => {
		const is = (value: string): Filter => ({ column: 'shop', operator: 'equals', values: [value] });
		const spec = { ...suggestSpec(orders, 'bar'), filters: [is('Rome')] };
		expect(withFilters(spec, [is('Rome')])).toBe(spec);
		expect(withFilters(spec, [is('Oslo'), is('Rome'), is('Oslo')]).filters).toEqual([
			is('Rome'),
			is('Oslo')
		]);
	});

	it('drops choices that do not apply', () => {
		const spec: ChartSpec = {
			...suggestSpec(orders, 'line'),
			grain: 'month',
			aggregate: 'average',
			category: 'shop'
		};
		expect(normalizeSpec(spec, orders)).toEqual(spec);
		expect(normalizeSpec({ ...spec, kind: 'pie', x: 'shop' }, orders)).toMatchObject({
			grain: null,
			aggregate: 'sum',
			category: null
		});
		expect(normalizeSpec({ ...spec, y: null }, orders).aggregate).toBe('count');
	});

	it('keeps what it can when the kind changes', () => {
		const bars: ChartSpec = {
			...suggestSpec(orders, 'bar'),
			aggregate: 'average',
			category: 'day'
		};
		const card = changeKind(bars, 'card', orders);
		expect(card).toMatchObject({ x: '', y: 'price', aggregate: 'average', category: null });
		// Medians only exist for all rows together.
		const median = normalizeSpec({ ...card, aggregate: 'median' }, orders);
		expect(median.aggregate).toBe('median');
		expect(changeKind(median, 'radial', orders)).toMatchObject({ x: 'shop', aggregate: 'sum' });

		const filters = [{ column: 'shop', operator: 'isEmpty' as const, values: [] }];
		const table = changeKind({ ...bars, filters }, 'table', orders);
		expect(table).toMatchObject({ x: '', y: null, category: null, summaries: ['sum'], filters });
		expect(table.columns.filter(({ summarized }) => summarized).map(({ name }) => name)).toEqual([
			'items',
			'price'
		]);
		expect(changeKind(table, 'area', orders)).toEqual({ ...suggestSpec(orders, 'area'), filters });
	});

	it('gives cards periods and groups', () => {
		const card = changeKind(suggestSpec(orders, 'bar'), 'card', orders);
		expect(card).toMatchObject({ x: '', grain: null, across: null });
		const monthly = normalizeSpec({ ...card, x: 'day' }, orders);
		expect(monthly).toMatchObject({ x: 'day', grain: 'month', across: 'average' });
		expect(describeSpec(monthly)).toBe('Average of total price per month');
		const perShop = normalizeSpec({ ...monthly, x: 'shop', across: 'max' }, orders);
		expect(describeSpec(perShop)).toBe('Highest of total price per shop');
		expect(changeKind(monthly, 'bar', orders)).toMatchObject({ x: 'day', across: null });
		expect([...problems({ ...card, x: 'gone' }, orders)]).toEqual(['x']);
	});

	it('suggests the rows and columns of a matrix', () => {
		const matrix = suggestSpec(orders, 'matrix');
		expect(matrix).toMatchObject({ x: 'shop', category: 'day', y: 'price', totals: true });
		const byMonth: ChartSpec = { ...matrix, categoryGrain: 'month', aggregate: 'median' };
		expect(normalizeSpec(byMonth, orders)).toEqual(byMonth);
		// Bars would show every single day.
		expect(changeKind(byMonth, 'bar', orders)).toMatchObject({
			category: null,
			categoryGrain: null,
			aggregate: 'sum',
			totals: false
		});
		const line = suggestSpec(orders, 'line');
		expect(changeKind(line, 'matrix', orders)).toMatchObject({ x: 'day', category: 'shop' });
	});

	it('splits the rows of a matrix', () => {
		const matrix = suggestSpec(orders, 'matrix');
		const byYear = normalizeSpec({ ...matrix, x: 'day', detail: 'day', category: null }, orders);
		expect(byYear).toMatchObject({ grain: 'year', detail: 'day', detailGrain: 'month' });
		const change = (changes: Partial<ChartSpec>) =>
			normalizeSpec({ ...byYear, ...changes }, orders);
		expect(change({ detailGrain: 'quarter' }).detailGrain).toBe('quarter');
		expect(change({ grain: 'month' })).toMatchObject({ grain: 'month', detailGrain: 'day' });
		// A year does not fit into a quarter, and no day can be split.
		expect(change({ grain: 'quarter', detailGrain: 'year' }).detailGrain).toBe('month');
		expect(change({ grain: 'day' })).toMatchObject({ grain: 'year', detailGrain: 'month' });
		expect(describeSpec(byYear)).toBe('Total price by day');
		// The same names again would split nothing.
		expect(normalizeSpec({ ...matrix, detail: 'shop' }, orders).detail).toBeNull();
		const parts = normalizeSpec({ ...matrix, detail: 'items' }, orders);
		expect(describeSpec(parts)).toBe('Total price by shop, items and day');
		expect(changeKind(parts, 'bar', orders).detail).toBeNull();
	});

	it('finds columns of a table that are gone', () => {
		const table = suggestSpec(orders, 'table');
		const less = { ...orders, columns: orders.columns.slice(0, 4) };
		expect(problems(table, orders).size).toBe(0);
		expect([...problems(table, less)]).toEqual(['columns']);
		expect(problems(normalizeSpec(table, less), less).size).toBe(0);
		expect([...problems({ ...table, columns: [] }, orders)]).toEqual(['columns']);
	});

	it('finds columns that are gone', () => {
		const spec = { ...suggestSpec(orders, 'bar'), category: 'day' };
		expect(problems(spec, orders).size).toBe(0);
		expect([...problems(spec, undefined)]).toEqual(['table']);
		const filters = [{ column: 'gone', operator: 'isEmpty' as const, values: [] }];
		expect([...problems({ ...spec, filters }, orders)]).toEqual(['filters']);
		const less = { ...orders, columns: orders.columns.slice(0, 1) };
		expect([...problems(spec, less)]).toEqual(['x', 'y', 'category']);
	});

	it('describes itself', () => {
		const spec = suggestSpec(orders, 'bar');
		expect(describeSpec({ ...spec, category: 'day' })).toBe('Total price by shop and day');
		expect(describeSpec({ ...spec, y: null, aggregate: 'count' })).toBe('Number of rows by shop');
		expect(describeSpec(suggestSpec(orders, 'card'))).toBe('Total price');
		expect(describeSpec(suggestSpec(orders, 'table'))).toBe('Rows of orders');
	});
});

describe('labels', () => {
	const label = (value: string) => ({ type: 'value' as const, value });

	it('names periods', () => {
		const name = (grain: 'month' | 'quarter' | 'decade') =>
			formatLabel(label('2020-04-01T00:00:00'), { type: 'time', grain });
		expect(name('month')).toBe('Apr 2020');
		expect(name('quarter')).toBe('Q2 2020');
		expect(name('decade')).toBe('2020 – 2029');
	});

	it('names ranges, empty cells and the rest', () => {
		expect(formatLabel(label('0.3'), { type: 'ranges', step: 0.1 })).toBe('0.3 – 0.4');
		expect(formatLabel({ type: 'value', value: null })).toBe('Empty');
		expect(formatLabel({ type: 'other' })).toBe('Other');
		expect(formatValue(0.00012345)).toBe('0.000123');
	});

	it('says what is missing', () => {
		const spec = suggestSpec(orders, 'bar');
		expect(omissions(spec, data({}))).toBeNull();
		expect(
			omissions(spec, data({ points: [point('a', 1)], hiddenValues: 1200, skippedRows: 1 }))
		).toBe('Shows the 1 highest of 1,201 values. Leaves out 1 row without “shop”.');
	});
});

it('turns data into rows', () => {
	const plot = toPlot(
		data({
			axis: { type: 'time', grain: 'day' },
			series: [{ type: 'value', value: 'Rome' }, { type: 'other' }],
			points: [point('2024-01-31T00:00:00', 1, null)]
		}),
		'Total price'
	);
	expect(plot.series).toEqual([
		{ key: 's0', label: 'Rome', color: 'var(--chart-1)' },
		{ key: 's1', label: 'Other', color: 'var(--chart-other)' }
	]);
	expect(plot.rows[0]).toMatchObject({
		s0: 1,
		s1: null,
		tick: 'Jan 31',
		position: new Date('2024-01-31T00:00:00Z')
	});
	const single = toPlot(data({ points: [point(null, 1)] }), 'Total price');
	expect(single.series[0]?.label).toBe('Total price');
	expect(single.rows[0]?.label).toBe('Empty');
});

it('keeps places and colors while a chart shows only some of its rows', () => {
	const label = (value: string | null) => ({ type: 'value' as const, value });
	const other = { type: 'other' as const };
	const base = data({
		series: [label('EUR'), label('USD'), other],
		points: [point('Rome', 3, 2, 1), point('Oslo', 2, 2, 0), point(null, 1, 0, 0)]
	});
	const some = data({
		series: [label('CHF'), label('USD'), label('EUR')],
		points: [point('null', 0, 0, 9), point(null, 0, 0, 8), point('Rome', 5, 6, 7)]
	});
	const arranged = arrangeLike(some, base);
	expect(arranged.points).toEqual([
		point('Rome', 7, 6, 5),
		point(null, 8, 0, 0),
		point('null', 9, 0, 0)
	]);
	expect(toPlot(arranged, '', base).series.map(({ label, color }) => [label, color])).toEqual([
		['EUR', 'var(--chart-1)'],
		['USD', 'var(--chart-2)'],
		['CHF', 'var(--chart-other)']
	]);
	expect(toPlot(arranged, '', base).rows[1]?.color).toBe(toPlot(base, '').rows[2]?.color);
});

it('shades the slices of a pie and gives their shares', () => {
	const other = { x: { type: 'other' as const }, end: null, values: [1] };
	const plot = toPlot(
		data({ points: [point('a', 600), point('b', 300), point('c', 99), other] }),
		'Total price'
	);
	const shade = (share: number) =>
		`color-mix(in oklch, var(--chart-slice-first), var(--chart-slice-last) ${share}%)`;
	expect(pieLegend(plot).map(({ color }) => color)).toEqual([
		shade(0),
		shade(50),
		shade(100),
		'var(--chart-other)'
	]);
	expect(pieLegend(plot).map(({ detail }) => detail)).toEqual(['60%', '30%', '10%', '< 1%']);
});

it('sizes slices below zero by their amount', () => {
	const pie = data({ points: [point('a', -600), point('b', 400)] });
	const plot = toPlot(pie, 'Total price');
	expect(plot.rows.map(({ size }) => size)).toEqual([600, 400]);
	expect(plot.rows[0]?.color).toContain('--chart-loss-first');
	expect(plot.rows[1]?.color).toContain('--chart-slice-first');
	expect(pieLegend(plot).map(({ detail }) => detail)).toEqual(['-600 · 60%', '400 · 40%']);
	expect(omissions(suggestSpec(orders, 'pie'), pie)).toBe('Red slices are below zero.');
});

it('sorts a matrix by any column', () => {
	const matrix = data({
		points: [point('a', 1, null), point('b', 3, 5), point('c', 2, 4)],
		totals: { points: [1, 8, 6], details: [], series: [6, 9], all: 15 }
	});
	const rows = (sort: Parameters<typeof sorted>[2]) =>
		sorted(matrix.points, matrix.totals?.points, sort);
	expect(rows(null)).toEqual([0, 1, 2]);
	expect(rows({ by: 'name', descending: true })).toEqual([2, 1, 0]);
	expect(rows({ by: 0, descending: true })).toEqual([1, 2, 0]);
	expect(rows({ by: 1, descending: false })).toEqual([2, 1, 0]);
	expect(rows({ by: 'total', descending: false })).toEqual([0, 2, 1]);
});

it('puts open rows below their group', () => {
	const matrix = data({
		points: [
			{ ...point('Food', 5), details: [point('Bread', 1), point('Fish', 4)] },
			{ ...point('Rent', 9), details: [point(null, 9)] }
		]
	});
	const rows = (sort: Parameters<typeof sorted>[2], ...open: (string | null)[]) =>
		matrixRows(matrix, sort, (x) => x.type === 'value' && open.includes(x.value)).map(
			({ point, detail }) => `${point}/${detail ?? '-'}`
		);
	expect(rows(null)).toEqual(['0/-', '1/-']);
	expect(rows(null, 'Food')).toEqual(['0/-', '0/0', '0/1', '1/-']);
	expect(rows({ by: 0, descending: true }, 'Food')).toEqual(['1/-', '0/-', '0/1', '0/0']);
});

it('moves an item and makes way for it', () => {
	expect(moveItem(['a', 'b', 'c', 'd'], 0, 2)).toEqual(['b', 'c', 'a', 'd']);
	expect(moveItem(['a', 'b', 'c', 'd'], 3, 1)).toEqual(['a', 'd', 'b', 'c']);
	expect([0, 1, 2, 3].map((index) => slide(index, { from: 0, to: 2 }))).toEqual([0, -1, -1, 0]);
	expect([0, 1, 2, 3].map((index) => slide(index, { from: 3, to: 1 }))).toEqual([0, 1, 1, 0]);
});

it('gives the values of rings', () => {
	const plot = toPlot(data({ points: [point('a', 1200.5), point('b', 0)] }), 'Total price');
	expect(ringLegend(plot).map(({ detail }) => detail)).toEqual(['1,200.5', '0']);
});
