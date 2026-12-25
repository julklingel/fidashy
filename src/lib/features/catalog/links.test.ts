import { expect, it } from 'vitest';
import type { LinkedTable, Table } from '#lib/api/index.ts';
import { columnKey, relatedColumns, sharedColumns } from './links.ts';

const table = (name: string, columns: string[], linked: LinkedTable | null = null): Table => ({
	name,
	rowCount: 0,
	columns: columns.map((column) => ({ name: column, type: 'text' })),
	layout: [],
	linked,
	position: null
});

const north = table('north', ['item', 'cost', 'day']);
const south = table('south', ['Item', 'price', 'Day']);
const all = table('all', ['item', 'value'], {
	sources: ['north', 'south'],
	columns: [
		{ name: 'item', type: null, links: [{ table: 'north', column: 'item' }] },
		{
			name: 'value',
			type: null,
			links: [
				{ table: 'north', column: 'cost' },
				{ table: 'south', column: 'price' }
			]
		}
	]
});

it('finds columns that several tables have', () => {
	const shared = sharedColumns([
		table('orders', ['Order ID', 'customer_id', 'CustomerID']),
		table('customers', ['Customer ID', 'name', 'Größe']),
		table('other', ['größe'])
	]);
	expect([...shared].sort()).toEqual(['customerid', 'größe']);
	expect([...sharedColumns([north, all])]).toEqual([]);
});

it('relates linked columns and their sources in both directions', () => {
	const related = (table: string, column: string) =>
		[...relatedColumns([all, north, south], { table, column })].sort();
	const keys = (...columns: [string, string][]) =>
		columns.map(([table, column]) => columnKey({ table, column })).sort();

	expect(related('all', 'value')).toEqual(
		keys(['all', 'value'], ['north', 'cost'], ['south', 'price'])
	);
	expect(related('south', 'price')).toEqual(keys(['all', 'value'], ['south', 'price']));
	// Without links, the name decides.
	expect(related('north', 'day')).toEqual(keys(['north', 'day'], ['south', 'Day']));
	expect(relatedColumns([north], { table: 'north', column: 'day' }).size).toBe(0);
});
