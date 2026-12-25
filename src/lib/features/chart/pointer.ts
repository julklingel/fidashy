import type { ChartState } from 'layerchart';
import type { PlotRow } from './plot.ts';

/**
 * What is under the pointer: the point that has the tooltip, how far along the axis of the points it
 * is, and the value there.
 */
export function underPointer(
	chart: ChartState | undefined,
	{ clientX, clientY }: MouseEvent,
	valueAxis: 'x' | 'y' = 'y'
) {
	const row = chart?.tooltip.data as PlotRow | null | undefined;
	const box = chart?.containerRef?.getBoundingClientRect();
	if (!chart || !row || !box) return null;
	const x = clientX - box.left - chart.padding.left;
	const y = clientY - box.top - chart.padding.top;
	return valueAxis === 'y'
		? { row, along: x, value: Number(chart.yScale.invert?.(y)) }
		: { row, along: y, value: Number(chart.xScale.invert?.(x)) };
}
