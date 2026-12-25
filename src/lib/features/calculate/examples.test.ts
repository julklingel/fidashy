import { expect, it } from 'vitest';
import type { Column } from '#lib/api/index.ts';
import { exampleFor, wishFor } from './examples.ts';

it('fills examples with columns of the table', () => {
	const columns: Column[] = [
		{ name: 'id', type: 'integer' },
		{ name: 'In]out', type: 'text' },
		{ name: 'Price $&', type: 'decimal' }
	];
	expect(exampleFor('IF([Text] = "OUT", [Number] * -1, [Number])', columns)).toBe(
		'IF([In]]out] = "OUT", [Price $&] * -1, [Price $&])'
	);
	expect(exampleFor('YEAR([Date])', columns)).toBe('YEAR([Date])');
});

it('describes a formula with columns of the table', () => {
	const columns: Column[] = [
		{ name: 'id', type: 'integer' },
		{ name: 'kind', type: 'text' }
	];
	expect(wishFor(columns)).toBe('If kind is OUT, make id negative. If it is FEE, show 0.');
	expect(wishFor([])).toContain('make amount negative');
});
