import type { Position, Table } from '#lib/api/index.ts';

/** Sizes of a table card in pixels. `TableCard` uses the same ones, so nothing has to be measured. */
export const card = { width: 288, header: 56, row: 28, padding: 4, border: 1 };

const MARGIN = 16;
const GAP = { x: 48, y: 16 };

/** A table with the place that the user gave it, if any. */
export type PlacedTable = Table & { position: Position | null };

type Rect = Position & { height: number };

export const cardHeight = (table: Table) =>
	2 * (card.border + card.padding) + card.header + table.columns.length * card.row;

/** Distance from the top of a card to the middle of a column. */
export const columnOffset = (index: number) =>
	card.border + card.header + card.padding + (index + 0.5) * card.row;

/**
 * Decides where each table goes. Tables that the user has moved stay there. Of the others, source
 * tables are stacked on the left with their linked tables next to them, so that no table covers
 * the lines in between. The rest fills the columns after that.
 */
export function arrange(tables: PlacedTable[], width: number): Map<string, Position> {
	const placed = new Map<string, Rect>();
	const waiting: PlacedTable[] = [];
	for (const table of tables) {
		if (table.position) placed.set(table.name, { ...table.position, height: cardHeight(table) });
		else waiting.push(table);
	}
	const columnLeft = (column: number) => MARGIN + column * (card.width + GAP.x);
	/** Puts a table into the column where it ends up highest. */
	function place(table: Table, columns: number[], top = MARGIN) {
		const height = cardHeight(table);
		const spots = columns.map((x) => ({ x, y: freeTop(placed, x, top, height), height }));
		placed.set(
			table.name,
			spots.reduce((best, spot) => (spot.y < best.y ? spot : best))
		);
	}

	const linked = waiting.filter((table) => table.linked);
	const sources = new Set(linked.flatMap((table) => table.linked?.sources ?? []));
	const [stacked, others] = [true, false].map((isSource) =>
		waiting.filter((table) => !table.linked && sources.has(table.name) === isSource)
	) as [PlacedTable[], PlacedTable[]];

	for (const table of stacked) place(table, [columnLeft(0)]);
	for (const table of linked) {
		const rects = (table.linked?.sources ?? []).flatMap((name) => placed.get(name) ?? []);
		const right = Math.max(MARGIN, ...rects.map(({ x }) => x + card.width + GAP.x));
		place(table, [right], rects.length > 0 ? Math.min(...rects.map(({ y }) => y)) : MARGIN);
	}
	const first = stacked.length > 0 ? 2 : 0;
	const fitting = Math.floor((width - 2 * MARGIN + GAP.x) / (card.width + GAP.x));
	const columns = Array.from({ length: Math.max(1, fitting - first) }, (_, i) =>
		columnLeft(first + i)
	);
	for (const table of others) place(table, columns);
	return new Map(Array.from(placed, ([name, { x, y }]) => [name, { x, y }]));
}

/** The first position at or below `top` where a card does not touch another one. */
function freeTop(placed: Map<string, Rect>, x: number, top: number, height: number): number {
	const obstacles = [...placed.values()]
		.filter((rect) => rect.x < x + card.width + MARGIN && x < rect.x + card.width + MARGIN)
		.sort((a, b) => a.y - b.y);
	let y = top;
	for (const rect of obstacles) {
		if (rect.y < y + height + GAP.y && y < rect.y + rect.height + GAP.y) {
			y = rect.y + rect.height + GAP.y;
		}
	}
	return y;
}

/** The space that all cards need, with some room to move them further out. */
export function extent(tables: Table[], positions: ReadonlyMap<string, Position>) {
	let width = 0;
	let height = 0;
	for (const table of tables) {
		const position = positions.get(table.name);
		if (!position) continue;
		width = Math.max(width, position.x + card.width + MARGIN);
		height = Math.max(height, position.y + cardHeight(table) + MARGIN);
	}
	return { width, height };
}

/** A curve between two columns, leaving each card on the side that faces the other. */
export function connection(from: Position, to: Position): string {
	const curve = (start: number, bend: number, endBend: number, end: number) =>
		`M ${start} ${from.y} C ${bend} ${from.y}, ${endBend} ${to.y}, ${end} ${to.y}`;
	const [fromRight, toRight] = [from.x + card.width, to.x + card.width];
	if (fromRight <= to.x) {
		const middle = (fromRight + to.x) / 2;
		return curve(fromRight, middle, middle, to.x);
	}
	if (toRight <= from.x) {
		const middle = (from.x + toRight) / 2;
		return curve(from.x, middle, middle, toRight);
	}
	// One is above the other, so the line goes around them.
	const outside = Math.max(fromRight, toRight) + GAP.x;
	return curve(fromRight, outside, outside, toRight);
}
