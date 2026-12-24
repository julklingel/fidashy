import { describe, expect, it } from 'vitest';
import { edges, RowScroller, visibleColumns } from './virtual.ts';

describe('RowScroller', () => {
	it('scrolls small tables pixel by pixel', () => {
		const scroller = new RowScroller(1000, 30, 600);
		expect(scroller.isCompressed).toBe(false);
		expect(scroller.toTop(45)).toBe(45);
		expect(scroller.visible(45, 0)).toEqual({ start: 1, end: 22 });
	});

	it('reaches the first and last row of a huge table', () => {
		const scroller = new RowScroller(50_000_000, 30, 600);
		expect(scroller.isCompressed).toBe(true);
		expect(scroller.visible(scroller.toTop(0), 0).start).toBe(0);
		const end = scroller.toTop(scroller.scrollHeight - 600);
		expect(scroller.visible(end, 0)).toEqual({ start: 49_999_980, end: 50_000_000 });
	});

	it('converts between both positions', () => {
		const scroller = new RowScroller(50_000_000, 30, 600);
		const top = 123_456_789;
		expect(scroller.toTop(scroller.toScrollTop(top))).toBeCloseTo(top, 3);
	});

	it('handles tables that are empty or fit on screen', () => {
		expect(new RowScroller(0, 30, 600).visible(0, 5)).toEqual({ start: 0, end: 0 });
		const short = new RowScroller(3, 30, 600);
		expect(short.toTop(50)).toBe(0);
		expect(short.visible(0, 5)).toEqual({ start: 0, end: 3 });
	});
});

describe('visibleColumns', () => {
	const columnEdges = edges([100, 200, 50, 300]);

	it('includes partly visible columns', () => {
		expect(visibleColumns(columnEdges, 0, 100)).toEqual({ start: 0, end: 1 });
		expect(visibleColumns(columnEdges, 150, 160)).toEqual({ start: 1, end: 3 });
		expect(visibleColumns(columnEdges, 600, 400)).toEqual({ start: 3, end: 4 });
	});

	it('copes with no columns', () => {
		expect(visibleColumns(edges([]), 0, 100)).toEqual({ start: 0, end: 0 });
	});
});
