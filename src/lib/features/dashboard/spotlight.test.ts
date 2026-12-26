import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Chart } from '#lib/api/index.ts';
import { Spotlight } from './spotlight.svelte.ts';

const chart = (id: string, table: string): Chart => ({
	id,
	title: '',
	place: { x: 0, y: 0, width: 6, height: 6 },
	spec: {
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
	}
});
const rows = (name: string) => ({
	name,
	filters: [{ column: 'shop', operator: 'equals' as const, values: [name] }]
});

beforeEach(() => {
	vi.useFakeTimers();
});
afterEach(() => {
	vi.useRealTimers();
});

it('is on the other charts of the same table once the pointer rests', () => {
	const spotlight = new Spotlight();
	const [source, sibling, stranger] = [
		chart('1', 'orders'),
		chart('2', 'orders'),
		chart('3', 'shops')
	];
	spotlight.aim(source, rows('Rome'));
	vi.advanceTimersByTime(50);
	spotlight.aim(source, rows('Oslo'));
	expect(spotlight.on(sibling)).toBeNull();
	vi.runAllTimers();
	expect([source, sibling, stranger].map((chart) => spotlight.on(chart)?.name)).toEqual([
		undefined,
		'Oslo',
		undefined
	]);

	// The gap between two points.
	spotlight.aim(source, null);
	vi.advanceTimersByTime(50);
	spotlight.aim(source, rows('Rome'));
	expect(spotlight.on(sibling)?.name).toBe('Oslo');
	vi.runAllTimers();
	expect(spotlight.on(sibling)?.name).toBe('Rome');

	spotlight.aim(source, rows('Oslo'));
	spotlight.leave();
	expect(spotlight.on(sibling)).toBeNull();
	vi.runAllTimers();
	expect(spotlight.on(sibling)).toBeNull();
});

it('keeps what was clicked, and narrows it with the next click', () => {
	const spotlight = new Spotlight();
	const [first, second, third] = [chart('1', 'orders'), chart('2', 'orders'), chart('3', 'orders')];
	const [other, otherSibling] = [chart('4', 'shops'), chart('5', 'shops')];
	const names = () => [first, second, third].map((chart) => spotlight.on(chart)?.name);

	spotlight.keep(first, rows('Rome'));
	spotlight.leave();
	expect(names()).toEqual([undefined, 'Rome', 'Rome']);
	// A selected chart has no preview.
	spotlight.aim(first, rows('Oslo'));
	vi.runAllTimers();
	expect(names()).toEqual([undefined, 'Rome', 'Rome']);

	spotlight.aim(second, rows('EUR'));
	vi.runAllTimers();
	expect(names()).toEqual([undefined, 'Rome', 'Rome, EUR']);
	spotlight.keep(second, rows('EUR'));
	spotlight.keep(other, rows('Bern'));
	expect(names()).toEqual([undefined, 'Rome', 'Rome, EUR']);
	expect(spotlight.on(third)?.filters).toEqual([...rows('Rome').filters, ...rows('EUR').filters]);

	spotlight.release(second);
	expect(names()).toEqual([undefined, 'Rome', 'Rome']);
	spotlight.keep(second, rows('EUR'));
	spotlight.release(first);
	expect(names()).toEqual([undefined, undefined, undefined]);
	expect(spotlight.selected(second)).toBeNull();
	expect(spotlight.on(otherSibling)?.name).toBe('Bern');
});

it('shows the same in several windows', () => {
	const windows: Spotlight[] = [];
	const open = () => {
		const spotlight: Spotlight = new Spotlight((state) => {
			for (const other of windows) if (other !== spotlight) other.follow(state);
		});
		windows.push(spotlight);
		return spotlight;
	};
	const [here, there] = [open(), open()];
	const [first, second, third] = [chart('1', 'orders'), chart('2', 'orders'), chart('3', 'orders')];

	here.aim(first, rows('Rome'));
	vi.runAllTimers();
	expect(there.on(second)?.name).toBe('Rome');
	// The same chart can be in both windows, and is the source in both.
	expect(there.on(first)).toBeNull();
	here.leave();
	expect(there.on(second)).toBeNull();

	here.keep(first, rows('Rome'));
	there.keep(second, rows('EUR'));
	expect(here.on(third)?.name).toBe('Rome, EUR');
	expect(there.selected(first)?.name).toBe('Rome');
	there.release(first);
	expect([here, there].map((spotlight) => spotlight.on(third))).toEqual([null, null]);
});

it('only reports what has changed', () => {
	const onchange = vi.fn();
	const spotlight = new Spotlight(onchange);
	spotlight.leave();
	spotlight.release(chart('1', 'orders'));
	spotlight.follow({ kept: [], preview: null });
	expect(onchange).not.toHaveBeenCalled();
});
