import type { ChartKind, ChartPlace, Place } from '#lib/api/index.ts';

/** Cards sit on a grid and move up as far as they can, so there are never gaps above them. */
export const COLUMNS = 12;

type Size = Pick<Place, 'width' | 'height'>;

/** The smallest size of a card, and the one it starts with. A single number needs little room. */
export function sizesOf(kind: ChartKind): { min: Size; start: Size } {
	if (kind === 'card') return { min: { width: 2, height: 3 }, start: { width: 3, height: 3 } };
	if (kind === 'chat') return { min: { width: 3, height: 5 }, start: { width: 5, height: 8 } };
	const start = { width: kind === 'table' || kind === 'matrix' ? 8 : 6, height: 6 };
	return { min: { width: 3, height: 4 }, start };
}

const clamp = (value: number, min: number, max: number) => Math.min(Math.max(value, min), max);

const shareColumns = (a: Place, b: Place) => a.x < b.x + b.width && b.x < a.x + a.width;

const isSame = (a: Place, b: Place) =>
	a.x === b.x && a.y === b.y && a.width === b.width && a.height === b.height;

/** The height of a layout in cells. */
export function bottom(cards: readonly ChartPlace[]): number {
	return Math.max(0, ...cards.map(({ place }) => place.y + place.height));
}

/** Drops cards onto each other from below in the given order. */
function stack(cards: ChartPlace[]): ChartPlace[] {
	const placed: ChartPlace[] = [];
	for (const { id, place } of cards) {
		const above = placed.filter((card) => shareColumns(card.place, place));
		placed.push({ id, place: { ...place, y: bottom(above) } });
	}
	return placed;
}

/**
 * Moves the other cards out of the way of one. `edge` is where that card is on the vertical axis.
 * Cards whose middle is above it stay above.
 */
function arrange(cards: readonly ChartPlace[], id: string, place: Place, edge: number) {
	const middle = ({ place }: ChartPlace) => place.y + place.height / 2;
	const order = cards
		.map((card) => (card.id === id ? { id, place, at: edge } : { ...card, at: middle(card) }))
		.sort((a, b) => a.at - b.at || a.place.y - b.place.y);
	return stack(order.map(({ id, place }) => ({ id, place })));
}

/** Moves a card to a cell. */
export function move(cards: readonly ChartPlace[], id: string, x: number, y: number) {
	const card = cards.find((card) => card.id === id);
	if (!card) return [...cards];
	const { place } = card;
	const target = {
		...place,
		x: clamp(x, 0, COLUMNS - place.width),
		y: Math.max(y, 0)
	};
	// Changing places as soon as the front edge passes the middle of another card feels right in
	// both directions.
	const edge = target.y > place.y ? target.y + place.height : target.y;
	return arrange(cards, id, target, edge);
}

export function resize(
	cards: readonly ChartPlace[],
	id: string,
	{ width, height }: Size,
	min: Size
) {
	const card = cards.find((card) => card.id === id);
	if (!card) return [...cards];
	const { place } = card;
	const target = {
		...place,
		width: clamp(width, min.width, COLUMNS - place.x),
		height: Math.max(height, min.height)
	};
	return arrange(cards, id, target, place.y);
}

export type Direction = 'left' | 'right' | 'up' | 'down';

/** Moves a card with the keyboard: one column sideways, or past the next card up or down. */
export function nudge(cards: readonly ChartPlace[], id: string, direction: Direction) {
	const place = cards.find((card) => card.id === id)?.place;
	if (!place) return [...cards];
	if (direction === 'left') return move(cards, id, place.x - 1, place.y);
	if (direction === 'right') return move(cards, id, place.x + 1, place.y);
	const step = direction === 'up' ? -1 : 1;
	for (let y = place.y + step; y >= 0 && y <= bottom(cards); y += step) {
		const moved = move(cards, id, place.x, y);
		if (changed(cards, moved).length > 0) return moved;
	}
	return [...cards];
}

export function remove(cards: readonly ChartPlace[], id: string): ChartPlace[] {
	const middle = ({ place }: ChartPlace) => place.y + place.height / 2;
	return stack(cards.filter((card) => card.id !== id).sort((a, b) => middle(a) - middle(b)));
}

/** The first place where a new card fits without moving others. */
export function freePlace(cards: readonly ChartPlace[], size: Size): Place {
	let best: Place = { x: 0, y: bottom(cards), ...size };
	for (let x = 0; x <= COLUMNS - size.width; x += 1) {
		const candidate = { x, y: 0, ...size };
		const y = bottom(cards.filter(({ place }) => shareColumns(place, candidate)));
		if (y < best.y) best = { ...candidate, y };
	}
	return best;
}

/** The cards that are somewhere else than before. */
export function changed(before: readonly ChartPlace[], after: readonly ChartPlace[]) {
	const places = new Map(before.map(({ id, place }) => [id, place]));
	return after.filter(({ id, place }) => {
		const old = places.get(id);
		return !old || !isSame(old, place);
	});
}
