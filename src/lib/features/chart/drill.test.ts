import { describe, expect, it } from 'vitest';
import type { ChartData, ChartLabel, ChartSpec, Filter } from '#lib/api/index.ts';
import { describePoint, nearestLine, pointFilters, stackedPart } from './drill.ts';
import type { PlotRow } from './plot.ts';

const value = (value: string | null): ChartLabel => ({ type: 'value', value });
const other: ChartLabel = { type: 'other' };
const filter = (column: string, operator: Filter['operator'], ...values: string[]): Filter => ({
	column,
	operator,
	values
});

const spec: ChartSpec = {
	kind: 'bar',
	table: 'orders',
	x: 'shop',
	grain: null,
	aggregate: 'count',
	y: null,
	category: null,
	detail: null,
	detailGrain: null,
	categoryGrain: null,
	across: null,
	totals: false,
	filters: [],
	columns: [],
	summaries: []
};

const data = (points: Partial<ChartData['points'][0]>[], series = [value(null)]): ChartData => ({
	axis: { type: 'names' },
	series,
	points: points.map((point) => ({ x: other, end: null, values: [1], ...point })),
	hiddenValues: 0,
	seriesAxis: { type: 'names' },
	detailAxis: { type: 'names' },
	hiddenDetails: 0,
	seriesEnds: [],
	totals: null,
	skippedRows: 0
});

describe('pointFilters', () => {
	it('finds names, empty cells and the rest', () => {
		const shops = data([{ x: value('Rome') }, { x: value(null) }, { x: other }]);
		const of = (point: number) => pointFilters(spec, shops, { point, series: null });
		expect(of(0)).toEqual([filter('shop', 'equals', 'Rome')]);
		expect(of(1)).toEqual([filter('shop', 'isEmpty')]);
		expect(of(2)).toEqual([filter('shop', 'notEquals', 'Rome'), filter('shop', 'isNotEmpty')]);
	});

	it('finds periods and one category', () => {
		const days = data(
			[{ x: value('2024-01-01T00:00:00'), end: '2024-01-01T01:00:00' }],
			[value('Rome'), other]
		);
		const byShop = { ...spec, x: 'day', category: 'shop' };
		const period = [
			filter('day', 'atLeast', '2024-01-01'),
			filter('day', 'lessThan', '2024-01-01 01:00:00')
		];
		expect(pointFilters(byShop, days, { point: 0, series: null })).toEqual(period);
		expect(pointFilters(byShop, days, { point: 0, series: 1 })).toEqual([
			...period,
			filter('shop', 'notEquals', 'Rome')
		]);
	});
});

it('finds a period in the columns of a matrix', () => {
	const months: ChartData = {
		...data([{ x: value('Rome') }], [value('2024-01-01T00:00:00')]),
		seriesAxis: { type: 'time', grain: 'month' },
		seriesEnds: ['2024-02-01T00:00:00']
	};
	const byDay = { ...spec, kind: 'matrix' as const, category: 'day' };
	expect(pointFilters(byDay, months, { point: 0, series: 0 })).toEqual([
		filter('shop', 'equals', 'Rome'),
		filter('day', 'atLeast', '2024-01-01'),
		filter('day', 'lessThan', '2024-02-01')
	]);
	expect(describePoint(byDay, months, { point: 0, series: 0 })).toBe('Jan 2024, Rome');
});

it('finds a whole column of a matrix', () => {
	const months: ChartData = {
		...data(
			[{ x: value('2024-01-01T00:00:00'), end: '2025-01-01T00:00:00' }],
			[value('2024-02-01T00:00:00')]
		),
		seriesAxis: { type: 'time', grain: 'month' },
		seriesEnds: ['2024-03-01T00:00:00']
	};
	const february = [
		filter('day', 'atLeast', '2024-02-01'),
		filter('day', 'lessThan', '2024-03-01')
	];
	const byDay = { ...spec, kind: 'matrix' as const, category: 'day' };
	const column = { point: null, series: 0 };
	expect(pointFilters(byDay, months, column)).toEqual(february);
	expect(describePoint(byDay, months, column)).toBe('Feb 2024');
	// Also where the rows are periods of the same dates.
	const years = { ...byDay, x: 'day' };
	expect(pointFilters(years, months, column)).toEqual(february);
	expect(pointFilters(years, months, { point: 0, series: 0 })).toEqual([
		filter('day', 'atLeast', '2024-01-01'),
		filter('day', 'lessThan', '2025-01-01'),
		...february
	]);
});

it('finds the rows inside a group', () => {
	const kinds = data([{ x: value('Food'), details: [{ x: value(null), end: null, values: [1] }] }]);
	const grouped = { ...spec, kind: 'matrix' as const, detail: 'part' };
	const ref = { point: 0, series: null, detail: 0 };
	expect(pointFilters(grouped, kinds, ref)).toEqual([
		filter('shop', 'equals', 'Food'),
		filter('part', 'isEmpty')
	]);
	expect(describePoint(grouped, kinds, ref)).toBe('Empty, Food');
});

it('names a point', () => {
	const shops = data([{ x: value('Rome') }], [value('Bread'), other]);
	expect(describePoint(spec, shops, { point: 0, series: null })).toBe('Rome');
	expect(describePoint(spec, shops, { point: 0, series: 1 })).toBe('Other, Rome');
});

describe('parts under the pointer', () => {
	const row = { s0: 10, s1: -5, s2: null, s3: 20 } as unknown as PlotRow;

	it('finds the part of a stacked bar', () => {
		const parts = [5, 10, 29, 30, -1, -5, -6].map((value) => stackedPart(row, 4, value));
		expect(parts).toEqual([0, 3, 3, null, 1, 1, null]);
	});

	it('finds the nearest line', () => {
		expect([100, 14, 0].map((value) => nearestLine(row, 4, value))).toEqual([3, 0, 1]);
		expect(nearestLine({ s0: null } as unknown as PlotRow, 1, 0)).toBeNull();
	});
});
