import { describe, expect, it } from 'vitest';
import type { ChartPlace } from '#lib/api/index.ts';
import { changed, freePlace, move, nudge, remove, resize, sizesOf } from './grid.ts';

const card = (id: string, x: number, y: number, width = 6, height = 6): ChartPlace => ({
	id,
	place: { x, y, width, height }
});

/** `a` and `b` side by side, `wide` below both of them. */
const cards = [card('a', 0, 0), card('b', 6, 0), card('wide', 0, 6, 12, 4)];

const { min, start } = sizesOf('bar');

const at = (cards: ChartPlace[], id: string) => {
	const place = cards.find((card) => card.id === id)!.place;
	return [place.x, place.y];
};

function expectNoOverlap(cards: ChartPlace[]) {
	for (const { id, place: a } of cards) {
		for (const { id: other, place: b } of cards) {
			if (id === other) continue;
			const apart =
				a.x + a.width <= b.x ||
				b.x + b.width <= a.x ||
				a.y + a.height <= b.y ||
				b.y + b.height <= a.y;
			expect(apart, `${id} and ${other}`).toBe(true);
		}
	}
}

describe('move', () => {
	it('leaves everything alone when the card stays', () => {
		expect(changed(cards, move(cards, 'a', 0, 0))).toEqual([]);
		// Cards cannot float below others.
		expect(changed(cards, move(cards, 'a', 0, 1))).toEqual([]);
	});

	it('passes a card once its middle is reached', () => {
		expect(at(move(cards, 'a', 0, 2), 'a')).toEqual([0, 0]);
		const moved = move(cards, 'a', 0, 3);
		expect(at(moved, 'a')).toEqual([0, 10]);
		expect(at(moved, 'wide')).toEqual([0, 6]);
		expect(at(move(cards, 'wide', 0, 2), 'wide')).toEqual([0, 0]);
	});

	it('pushes cards down and stays on the grid', () => {
		const moved = move(cards, 'b', -4, 0);
		expect(at(moved, 'b')).toEqual([0, 0]);
		expect(at(moved, 'a')).toEqual([0, 6]);
		expect(at(moved, 'wide')).toEqual([0, 12]);
		expect(at(move(cards, 'b', 50, 0), 'b')).toEqual([6, 0]);
	});

	it('never lets cards overlap', () => {
		const many = [...cards, card('c', 2, 10, 3, 5), card('d', 5, 10, 7, 4), card('e', 0, 15, 5, 5)];
		for (const { id } of many) {
			for (let x = 0; x < 12; x += 1) {
				for (let y = 0; y < 22; y += 1) expectNoOverlap(move(many, id, x, y));
				expectNoOverlap(resize(many, id, { width: x + 1, height: 9 }, min));
			}
		}
	});
});

it('resizes within the grid', () => {
	const resized = resize(cards, 'b', { width: 99, height: 8 }, min);
	expect(resized.find(({ id }) => id === 'b')!.place).toEqual({ x: 6, y: 0, width: 6, height: 8 });
	expect(at(resized, 'wide')).toEqual([0, 8]);
	const small = resize(cards, 'a', { width: 0, height: 0 }, min).find(
		({ id }) => id === 'a'
	)!.place;
	expect([small.width, small.height]).toEqual([3, 4]);
});

it('moves with the keyboard', () => {
	expect(at(nudge(cards, 'a', 'down'), 'a')).toEqual([0, 10]);
	expect(at(nudge(cards, 'wide', 'up'), 'wide')).toEqual([0, 0]);
	expect(changed(cards, nudge(cards, 'wide', 'down'))).toEqual([]);
	expect(changed(cards, nudge(cards, 'a', 'left'))).toEqual([]);
});

it('closes the gap of a removed card', () => {
	const left = remove(remove(cards, 'a'), 'b');
	expect(left).toEqual([card('wide', 0, 0, 12, 4)]);
});

it('finds room for a new card', () => {
	expect(freePlace([], start)).toMatchObject({ x: 0, y: 0 });
	expect(freePlace([card('a', 0, 0)], start)).toMatchObject({ x: 6, y: 0 });
	expect(freePlace(cards, start)).toMatchObject({ x: 0, y: 10 });
	// A card fits next to two others.
	const small = [card('a', 0, 0, 3, 3), card('b', 3, 0, 3, 3)];
	expect(freePlace(small, sizesOf('card').start)).toEqual({ x: 6, y: 0, width: 3, height: 3 });
});
