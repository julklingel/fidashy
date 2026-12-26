import type { ColumnPlace, TableColumn } from '#lib/api/index.ts';

/** A column on screen, and where its value is in a row. */
export type ShownColumn = TableColumn & { cell: number };

export type Direction = 'start' | 'left' | 'right' | 'end';

/** A place for every column that exists. New ones come last. */
export function placesOf(columns: TableColumn[], layout: ColumnPlace[]): ColumnPlace[] {
	const existing = new Set(columns.map(({ name }) => name));
	const known = new Set(layout.map(({ column }) => column));
	return [
		...layout.filter(({ column }) => existing.has(column)),
		...columns
			.filter(({ name }) => !known.has(name))
			.map(({ name }) => ({ column: name, hidden: false }))
	];
}

export function shownColumns(columns: TableColumn[], places: ColumnPlace[]): ShownColumn[] {
	const byName = new Map(columns.map((column, cell) => [column.name, { ...column, cell }]));
	return places.flatMap(({ column, hidden }) => (hidden ? [] : (byName.get(column) ?? [])));
}

/** Moves a column past the next one on screen, or all the way. */
export function moveColumn(places: ColumnPlace[], column: string, to: Direction): ColumnPlace[] {
	const from = places.findIndex((place) => place.column === column);
	const isShown = (place: ColumnPlace) => !place.hidden;
	const target = {
		start: 0,
		left: places.slice(0, Math.max(from, 0)).findLastIndex(isShown),
		right: places.findIndex((place, index) => index > from && isShown(place)),
		end: places.length - 1
	}[to];
	if (from < 0 || target < 0) return places;
	const moved = places.toSpliced(from, 1);
	return moved.toSpliced(target, 0, places[from]!);
}

export const setHidden = (places: ColumnPlace[], columns: string[], hidden: boolean) =>
	places.map((place) => (columns.includes(place.column) ? { ...place, hidden } : place));

/** Shows only these columns, all of them where they were. */
export const showOnly = (places: ColumnPlace[], columns: string[]) =>
	places.map((place) => ({ ...place, hidden: !columns.includes(place.column) }));

/** Puts a new column to the right of another one, or at the end. */
export function insertColumn(
	places: ColumnPlace[],
	column: string,
	after: string | null
): ColumnPlace[] {
	const index = places.findIndex((place) => place.column === after);
	const position = index < 0 ? places.length : index + 1;
	return places.toSpliced(position, 0, { column, hidden: false });
}
