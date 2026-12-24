import { expect, it } from 'vitest';
import type { Table } from '#lib/api/index.ts';
import { sharedColumns } from './links.ts';

const table = (name: string, columns: string[]): Table => ({
	name,
	rowCount: 0,
	columns: columns.map((column) => ({ name: column, type: 'text' }))
});

it('finds columns that several tables have', () => {
	const shared = sharedColumns([
		table('orders', ['Order ID', 'customer_id', 'CustomerID']),
		table('customers', ['Customer ID', 'name', 'Größe']),
		table('other', ['größe'])
	]);
	expect([...shared].sort()).toEqual(['customerid', 'größe']);
});
