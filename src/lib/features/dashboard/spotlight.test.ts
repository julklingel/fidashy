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
		filters: []
	}
});
const rows = (name: string) => ({ name, filters: [] });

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
	spotlight.clear();
	expect(spotlight.on(sibling)).toBeNull();
	vi.runAllTimers();
	expect(spotlight.on(sibling)).toBeNull();
});
