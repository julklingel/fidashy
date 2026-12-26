import { describe, expect, it } from 'vitest';
import type { ColumnPlace, TableColumn } from '#lib/api/index.ts';
import {
	insertColumn,
	moveColumn,
	placesOf,
	setHidden,
	shownColumns,
	showOnly
} from './column-layout.ts';

const columns = ['a', 'b', 'c', 'd'].map((name): TableColumn => ({
	name,
	type: 'text'
}));
/** Hidden columns are in parentheses. */
const written = (places: ColumnPlace[]) =>
	places.map(({ column, hidden }) => (hidden ? `(${column})` : column)).join(' ');

const places = setHidden(placesOf(columns, []), ['b'], true);

it('keeps the layout when columns come and go', () => {
	const layout = [
		{ column: 'd', hidden: true },
		{ column: 'gone', hidden: false },
		{ column: 'b', hidden: false }
	];
	const found = placesOf(columns, layout);
	expect(written(found)).toBe('(d) b a c');
	expect(shownColumns(columns, found).map(({ name, cell }) => [name, cell])).toEqual([
		['b', 1],
		['a', 0],
		['c', 2]
	]);
});

describe('moveColumn', () => {
	it('skips hidden columns', () => {
		expect(written(places)).toBe('a (b) c d');
		expect(written(moveColumn(places, 'c', 'left'))).toBe('c a (b) d');
		expect(written(moveColumn(places, 'a', 'right'))).toBe('(b) c a d');
	});

	it('moves to both ends and stops there', () => {
		expect(written(moveColumn(places, 'd', 'start'))).toBe('d a (b) c');
		expect(written(moveColumn(places, 'a', 'end'))).toBe('(b) c d a');
		expect(moveColumn(places, 'a', 'left')).toBe(places);
		expect(moveColumn(places, 'd', 'right')).toBe(places);
	});
});

it('shows only some columns, in the same order', () => {
	expect(written(showOnly(places, ['d', 'b']))).toBe('(a) b (c) d');
});

it('puts new columns next to another one', () => {
	expect(written(insertColumn(places, 'new', 'a'))).toBe('a new (b) c d');
	expect(written(insertColumn(places, 'new', null))).toBe('a (b) c d new');
});
