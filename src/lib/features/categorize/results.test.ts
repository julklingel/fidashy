import { expect, it } from 'vitest';
import type { Category, CategorySetup, Table } from '#lib/api/index.ts';
import {
	describingColumns,
	labelOf,
	removed,
	resultColumns,
	suggestDescribing,
	withoutBlanks
} from './results.ts';

const setup: CategorySetup = {
	table: 'bank',
	listId: 'costs',
	identifying: ['Payee'],
	category: 'Fidashy category',
	subcategory: 'Fidashy subcategory',
	context: [],
	origin: 'Categorized by'
};
const bank: Table = {
	name: 'bank',
	rowCount: 1,
	columns: [
		{ name: 'IBAN', type: 'text' },
		{ name: 'Payee', type: 'text' },
		{ name: 'Amount', type: 'decimal' },
		{ name: 'Fidashy category', type: 'text' },
		{ name: 'Fidashy subcategory', type: 'text' },
		{ name: 'Categorized by', type: 'text' }
	],
	layout: [],
	linked: null,
	position: null
};
const category = (id: string, name: string, subcategories: Category[] = []): Category => ({
	id,
	name,
	description: '',
	subcategories
});
const before = [
	category('rent', 'Rent'),
	category('insurance', 'Insurance', [category('house', 'House')])
];

it('finds the columns with categories, also through links', () => {
	expect([...resultColumns(bank, [setup])]).toEqual(['Fidashy category', 'Fidashy subcategory']);
	expect(resultColumns(bank, []).size).toBe(0);
	const link = (column: string) => [{ table: 'bank', column }];
	const all: Table = {
		...bank,
		name: 'all',
		linked: {
			sources: ['bank'],
			columns: [
				{ name: 'Fidashy category', type: null, links: link('Payee') },
				{ name: 'Kind', type: null, links: link('Fidashy category') }
			]
		}
	};
	expect([...resultColumns(all, [setup])]).toEqual(['Kind']);
});

it('suggests the columns that describe a row', () => {
	const columns = describingColumns(bank, setup);
	expect(columns.map(({ name }) => name)).toEqual(['IBAN', 'Payee']);
	expect(suggestDescribing(columns)).toEqual(['Payee']);
	expect(suggestDescribing(columns.slice(0, 1))).toEqual(['IBAN']);
});

it('compares lists of categories', () => {
	const list = { id: 'costs', name: 'Costs', categories: before };
	expect(labelOf(list, 'house')).toBe('Insurance › House');
	expect(labelOf(list, 'rent')).toBe('Rent');
	expect(removed(before, [category('insurance', 'Policies')])).toEqual(['Rent', 'House']);
	// The parent has to stay, so that saving complains about its missing name.
	const blanks = [category('a', ' '), category('b', '', [category('c', 'C'), category('d', '')])];
	expect(withoutBlanks(blanks)).toEqual([category('b', '', [category('c', 'C')])]);
});
