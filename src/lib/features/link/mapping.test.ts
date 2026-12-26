import { describe, expect, it } from 'vitest';
import type { Table } from '#lib/api/index.ts';
import {
	addSource,
	assign,
	combine,
	emptyMapping,
	fromDefinition,
	problemOf,
	removeSource,
	toDefinition,
	unused,
	withoutBlank,
	type Mapping
} from './mapping.ts';

const table = (name: string, columns: string[]): Table => ({
	name,
	rowCount: 0,
	columns: columns.map((column) => ({ name: column, type: 'text' })),
	layout: [],
	rowsLayout: [],
	linked: null
});

const north = table('north', ['Item ID', 'cost']);
const south = table('south', ['item_id', 'price', 'bonus']);
const both = addSource(addSource([], north), south);
const show = (mappings: Mapping[]) => mappings.map(({ name, sources }) => [name, sources]);

describe('mapping columns', () => {
	it('pairs columns with the same name and keeps the others', () => {
		expect(show(both)).toEqual([
			['Item ID', { north: 'Item ID', south: 'item_id' }],
			['cost', { north: 'cost' }],
			['price', { south: 'price' }],
			['bonus', { south: 'bonus' }]
		]);
	});

	it('moves a column that was used elsewhere', () => {
		const cost = both[1]!.id;
		const merged = assign(both, cost, 'south', 'price');
		expect(show(merged)).toEqual([
			['Item ID', { north: 'Item ID', south: 'item_id' }],
			['cost', { north: 'cost', south: 'price' }],
			['bonus', { south: 'bonus' }]
		]);
		const cleared = assign(merged, cost, 'south', '');
		expect(unused(cleared, south)).toEqual(['price']);
		expect(show(removeSource(merged, 'south'))).toEqual([
			['Item ID', { north: 'Item ID' }],
			['cost', { north: 'cost' }]
		]);
	});

	it('can be built from scratch and completed later', () => {
		const first = emptyMapping();
		const named = assign([first], first.id, 'south', 'price');
		expect(show(named)).toEqual([['price', { south: 'price' }]]);
		const filled = assign(named, first.id, 'north', 'cost');
		expect(show(filled)).toEqual([['price', { south: 'price', north: 'cost' }]]);
		// Columns that are in use already are not suggested again.
		const all = [north, south].reduce(addSource, withoutBlank([...filled, emptyMapping()]));
		expect(show(all)).toEqual([
			['price', { south: 'price', north: 'cost' }],
			['Item ID', { north: 'Item ID', south: 'item_id' }],
			['bonus', { south: 'bonus' }]
		]);
	});

	it('combines two mappings unless they share a table', () => {
		const [item, cost, price, bonus] = both.map(({ id }) => id) as [string, string, string, string];
		const combined = combine(both, price, cost);
		expect(show(combined)).toEqual([
			['Item ID', { north: 'Item ID', south: 'item_id' }],
			['cost', { north: 'cost', south: 'price' }],
			['bonus', { south: 'bonus' }]
		]);
		expect(combine(combined, bonus, cost)).toBe(combined);
		expect(combine(combined, price, item)).toBe(combined);
		expect(combine(combined, cost, cost)).toBe(combined);
	});

	it('survives being saved and opened again', () => {
		const definition = toDefinition(['north', 'south'], both);
		expect(definition.columns[0]!.links).toHaveLength(2);
		expect(toDefinition(['north', 'south'], fromDefinition(definition))).toEqual(definition);
	});

	it('gives new columns a free name', () => {
		const renamed = both.map((mapping, i) => (i === 1 ? { ...mapping, name: 'size' } : mapping));
		const third = table('third', ['x', 'Cost', 'SIZE', 'size!']);
		const names = addSource(renamed, third).map(({ name }) => name);
		expect(new Set(names.map((name) => name.toLowerCase())).size).toBe(names.length);
	});

	it('explains what is missing', () => {
		const sources = ['north', 'south'];
		expect(problemOf(sources, both)).toBeNull();
		expect(problemOf([], [])).toMatch(/source tables/);
		expect(problemOf(sources, [{ ...both[0]!, name: ' ' }])).toMatch(/needs a name/);
		expect(problemOf(sources, [both[0]!, { ...both[1]!, name: 'item id' }])).toMatch(/two columns/);
		expect(problemOf(sources, [{ ...both[0]!, sources: {} }])).toMatch(/source column/);
		expect(problemOf(sources, [both[1]!])).toBe('No column of “south” is used.');
	});
});
