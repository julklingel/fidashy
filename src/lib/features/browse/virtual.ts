/**
 * Scroll maths for the data grid. Browsers cap the height of an element at a few million pixels,
 * so beyond that the scrollbar covers the rows proportionally instead of pixel by pixel.
 */

const MAX_SCROLL_HEIGHT = 8_000_000;

export interface Range {
	/** First index. */
	start: number;
	/** Index after the last one. */
	end: number;
}

export class RowScroller {
	readonly scrollHeight: number;
	/** The furthest the content can move, in real pixels. */
	readonly maxTop: number;
	readonly #ratio: number;

	constructor(
		readonly rowCount: number,
		readonly rowHeight: number,
		readonly viewportHeight: number
	) {
		const contentHeight = rowCount * rowHeight;
		this.scrollHeight = Math.min(contentHeight, MAX_SCROLL_HEIGHT);
		this.maxTop = Math.max(0, contentHeight - viewportHeight);
		const maxScroll = Math.max(0, this.scrollHeight - viewportHeight);
		this.#ratio = maxScroll > 0 ? this.maxTop / maxScroll : 1;
	}

	/** Whether one scrolled pixel stands for more than one pixel of content. */
	get isCompressed(): boolean {
		return this.#ratio > 1;
	}

	clamp(top: number): number {
		return Math.min(Math.max(top, 0), this.maxTop);
	}

	/** Content position for a scrollbar position. */
	toTop(scrollTop: number): number {
		return this.clamp(scrollTop * this.#ratio);
	}

	/** Scrollbar position for a content position. */
	toScrollTop(top: number): number {
		return top / this.#ratio;
	}

	visible(top: number, overscan: number): Range {
		const start = Math.floor(top / this.rowHeight) - overscan;
		const end = Math.ceil((top + this.viewportHeight) / this.rowHeight) + overscan;
		return { start: Math.max(0, start), end: Math.min(this.rowCount, end) };
	}
}

/** Left edges of columns, plus the total width as the last entry. */
export function edges(widths: number[]): number[] {
	const result = [0];
	for (const width of widths) result.push(result[result.length - 1]! + width);
	return result;
}

export function visibleColumns(
	columnEdges: number[],
	scrollLeft: number,
	viewportWidth: number
): Range {
	const count = columnEdges.length - 1;
	let start = 0;
	while (start < count - 1 && columnEdges[start + 1]! <= scrollLeft) start += 1;
	let end = start;
	while (end < count && columnEdges[end]! < scrollLeft + viewportWidth) end += 1;
	return { start, end };
}
