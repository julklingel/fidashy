import { beforeEach, expect, it, vi } from 'vitest';
import { charts, type ChartData, type ChartSpec, type Table } from '#lib/api/index.ts';
import { ChartCache, ChartFeed } from './chart-feed.svelte.ts';

const spec = (table: string): ChartSpec => ({
	kind: 'bar',
	table,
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
});

const result = (rows: number): ChartData => ({
	axis: { type: 'names' },
	series: [{ type: 'value', value: null }],
	points: [{ x: { type: 'value', value: 'Rome' }, end: null, values: [rows] }],
	hiddenValues: 0,
	seriesAxis: { type: 'names' },
	detailAxis: { type: 'names' },
	hiddenDetails: 0,
	seriesEnds: [],
	totals: null,
	skippedRows: 0
});

const load = vi.spyOn(charts, 'data');
beforeEach(() => {
	load.mockReset();
});

it('reads the data again only after the database has changed', async () => {
	const cache = new ChartCache();
	const before: Table[] = [];
	load.mockResolvedValueOnce(result(1)).mockResolvedValueOnce(result(2));

	const feed = new ChartFeed(cache);
	await feed.show(spec('orders'), before);
	expect(feed.data).toEqual(result(1));

	// Coming back to a dashboard creates a new feed.
	const later = new ChartFeed(cache);
	await later.show(spec('orders'), before);
	expect(later.data).toEqual(result(1));
	expect(load).toHaveBeenCalledTimes(1);

	const update = later.show(spec('orders'), []);
	// The old numbers stay on screen until the new ones are there.
	expect([later.data, later.loading]).toEqual([result(1), true]);
	await update;
	expect([later.data, later.loading]).toEqual([result(2), false]);
});

it('ignores answers that are no longer wanted, and skips requests in between', async () => {
	const answers: ((data: ChartData) => void)[] = [];
	load.mockImplementation(() => new Promise((resolve) => answers.push(resolve)));
	const feed = new ChartFeed(new ChartCache());
	const all = ['a', 'b', 'c'].map((table) => feed.show(spec(table), []));
	answers[0]?.(result(1));
	await vi.waitFor(() => expect(answers).toHaveLength(2));
	expect(feed.data).toBeNull();
	answers[1]?.(result(3));
	await Promise.all(all);
	expect([feed.spec?.table, feed.data]).toEqual(['c', result(3)]);
	expect(load.mock.calls.map(([{ table }]) => table)).toEqual(['a', 'c']);
});

it('stays empty when it is cleared while it reads', async () => {
	let answer = (_: ChartData) => {};
	load.mockImplementation(() => new Promise((resolve) => (answer = resolve)));
	const feed = new ChartFeed(new ChartCache());
	const shown = feed.show(spec('a'), []);
	feed.clear();
	answer(result(1));
	await shown;
	expect([feed.data, feed.loading]).toEqual([null, false]);
});

it('replaces the chart by an error, and recovers', async () => {
	load.mockRejectedValueOnce(new Error('The table is gone.')).mockResolvedValueOnce(result(1));
	const feed = new ChartFeed(new ChartCache());
	await feed.show(spec('a'), []);
	expect([feed.data, feed.error]).toEqual([null, 'The table is gone.']);
	await feed.show(spec('a'), []);
	expect([feed.data, feed.error]).toEqual([result(1), null]);
});
