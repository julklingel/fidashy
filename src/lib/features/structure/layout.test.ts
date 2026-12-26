import { expect, it } from 'vitest';
import type { Position } from '#lib/api/index.ts';
import { arrange, card, cardHeight, connection, type PlacedTable } from './layout.ts';

const table = (
	name: string,
	columns: number,
	sources?: string[],
	position: Position | null = null
): PlacedTable => ({
	name,
	rowCount: 0,
	columns: Array.from({ length: columns }, (_, i) => ({ name: `c${i}`, type: 'text' as const })),
	layout: [],
	rowsLayout: [],
	linked: sources ? { sources, columns: [] } : null,
	position
});

function overlaps(tables: PlacedTable[], positions: Map<string, Position>): boolean {
	const rects = tables.map((t) => ({ ...positions.get(t.name)!, height: cardHeight(t) }));
	return rects.some((a, i) =>
		rects
			.slice(i + 1)
			.some(
				(b) =>
					a.x < b.x + card.width &&
					b.x < a.x + card.width &&
					a.y < b.y + b.height &&
					b.y < a.y + a.height
			)
	);
}

it('stacks sources, puts linked tables beside them and the rest after that', () => {
	const tables = [
		table('all', 4, ['a', 'c']),
		table('a', 5),
		table('b', 20),
		table('c', 3),
		table('d', 1),
		table('too', 2, ['a'])
	];
	const positions = arrange(tables, 1024);
	expect(overlaps(tables, positions)).toBe(false);
	const left = (name: string) => positions.get(name)!.x;
	expect(left('a')).toBe(left('c'));
	expect(left('all')).toBeGreaterThan(left('a') + card.width);
	expect(left('too')).toBe(left('all'));
	expect(left('b')).toBeGreaterThan(left('all') + card.width);
});

it('spreads tables without links over the width', () => {
	const tables = ['a', 'b', 'c', 'd'].map((name, i) => table(name, 2 + i));
	const positions = arrange(tables, 1024);
	expect(overlaps(tables, positions)).toBe(false);
	expect(new Set(Array.from(positions.values(), ({ x }) => x)).size).toBe(3);
	expect(positions.get('d')!.x).toBe(positions.get('a')!.x);
});

it('keeps tables where the user put them and works around them', () => {
	const tables = [table('a', 5), table('moved', 5, undefined, { x: 30, y: 100 }), table('b', 5)];
	const positions = arrange(tables, 400);
	expect(positions.get('moved')).toEqual({ x: 30, y: 100 });
	expect(overlaps(tables, positions)).toBe(false);
});

it('connects the sides that face each other', () => {
	expect(connection({ x: 0, y: 10 }, { x: 400, y: 20 })).toMatch(/^M 288 10 .* 400 20$/);
	expect(connection({ x: 400, y: 10 }, { x: 0, y: 20 })).toMatch(/^M 400 10 .* 288 20$/);
	expect(connection({ x: 50, y: 10 }, { x: 0, y: 20 })).toMatch(/^M 338 10 .* 288 20$/);
});
