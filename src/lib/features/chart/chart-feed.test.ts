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
	filters: []
});

const result = (rows: number): ChartData => ({
	axis: { type: 'names' },
	series: [{ type: 'value', value: null }],
	points: [{ x: { type: 'value', value: 'Rome' }, end: null, values: [rows] }],
	hiddenValues: 0,
	negativeValues: 0,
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

it('ignores answers that arrive too late', async () => {
	const answers: ((data: ChartData) => void)[] = [];
	load.mockImplementation(() => new Promise((resolve) => answers.push(resolve)));
	const feed = new ChartFeed(new ChartCache());
	const first = feed.show(spec('a'), []);
	const second = feed.show(spec('b'), []);
	answers[1]?.(result(2));
	answers[0]?.(result(1));
	await Promise.all([first, second]);
	expect([feed.spec?.table, feed.data]).toEqual(['b', result(2)]);
});

it('replaces the chart by an error, and recovers', async () => {
	load.mockRejectedValueOnce(new Error('The table is gone.')).mockResolvedValueOnce(result(1));
	const feed = new ChartFeed(new ChartCache());
	await feed.show(spec('a'), []);
	expect([feed.data, feed.error]).toEqual([null, 'The table is gone.']);
	await feed.show(spec('a'), []);
	expect([feed.data, feed.error]).toEqual([result(1), null]);
});
