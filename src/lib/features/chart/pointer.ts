import type { ChartState } from 'layerchart';
import type { PlotRow } from './plot.ts';

/**
 * What is under the pointer: the point that has the tooltip, and the position inside the axes.
 * Hides the tooltip, because it would cover the menu that follows.
 */
export function underPointer(chart: ChartState | undefined, { clientX, clientY }: MouseEvent) {
	const row = chart?.tooltip.data as PlotRow | null | undefined;
	const box = chart?.containerRef?.getBoundingClientRect();
	if (!chart || !row || !box) return null;
	chart.tooltip.hide();
	const x = clientX - box.left - chart.padding.left;
	const y = clientY - box.top - chart.padding.top;
	return { row, x, value: Number(chart.yScale.invert?.(y)) };
}
