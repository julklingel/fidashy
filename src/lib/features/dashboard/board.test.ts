import { expect, it } from 'vitest';
import type { Table } from '#lib/api/index.ts';
import { suggestSpec } from '#lib/features/chart/spec.ts';
import { Board } from './board.svelte.ts';

const orders = {
	name: 'orders',
	columns: [
		{ name: 'shop', type: 'text' },
		{ name: 'ordered', type: 'date' },
		{ name: 'paid', type: 'date' }
	]
} as Table;

it('limits charts to the dates of the dashboard', () => {
	const board = new Board('d');
	const spec = suggestSpec(orders, 'bar');
	const during = (column: string, period: string) => ({
		column,
		operator: 'during' as const,
		values: [period]
	});
	expect(board.limitsOf(spec, orders)).toEqual([]);
	board.slice = { period: 'lastYear', columns: [] };
	expect(board.limitsOf(spec, orders)).toEqual([during('ordered', 'lastYear')]);
	board.slice = { period: '2025', columns: [{ table: 'orders', column: 'paid' }] };
	expect(board.limitsOf(spec, orders)).toEqual([during('paid', '2025')]);
	// A chart with dates of its own keeps them.
	expect(board.limitsOf({ ...spec, filters: [during('paid', '2024')] }, orders)).toEqual([]);
	board.slice = { period: '2025', columns: [{ table: 'orders', column: 'gone' }] };
	expect(board.dateColumn(orders)).toBe('ordered');
	board.slice = { period: '2025', columns: [{ table: 'orders', column: '' }] };
	expect(board.limitsOf(spec, orders)).toEqual([]);
});
