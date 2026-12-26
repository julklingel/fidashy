/** A copy with one item at another position. */
export function moveItem<T>(items: readonly T[], from: number, to: number): T[] {
	const moved = [...items];
	moved.splice(to, 0, ...moved.splice(from, 1));
	return moved;
}

/** How many places an item makes way while another one is dragged past it. */
export function slide(index: number, drag: { from: number; to: number } | null): -1 | 0 | 1 {
	if (!drag) return 0;
	if (index > drag.from && index <= drag.to) return -1;
	if (index < drag.from && index >= drag.to) return 1;
	return 0;
}
