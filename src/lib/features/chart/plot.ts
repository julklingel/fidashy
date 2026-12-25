import type { ChartData } from '#lib/api/index.ts';
import { formatLabel, formatShare, parseTime, tickFormatter } from './labels.ts';

/** A category of the chart, with the key of its values in every row. */
export interface PlotSeries {
	key: string;
	label: string;
	color: string;
}

/** A point of the chart in the form that LayerChart reads. */
export interface PlotRow {
	/** Unique along the x axis. */
	key: string;
	/** Name for the tooltip. */
	label: string;
	/** Name for the axis. */
	tick: string;
	/** Position on an axis of numbers or dates. */
	position: number | Date | null;
	/** Of the slice, if this is a pie. */
	color: string;
	[series: `s${number}`]: number | null;
}

export interface Plot {
	rows: PlotRow[];
	series: PlotSeries[];
}

/** Leaves room for the numbers on the left, and for half of the last name on the right. */
export const PADDING = { top: 8, right: 24, bottom: 24, left: 40 };

/** About how many numbers the y axis has. Each of them gets a line. */
export const VALUE_TICKS = 5;

const OTHER = 'var(--chart-other)';

/** Slices are shades between two greens, spread as far as their number allows. */
function sliceColor(index: number, slices: number): string {
	const share = slices > 1 ? Math.round((index / (slices - 1)) * 100) : 0;
	return `color-mix(in oklch, var(--chart-slice-first), var(--chart-slice-last) ${share}%)`;
}

/** The slices with their share of the whole, since similar greens are hard to match by eye. */
export function pieLegend({
	rows
}: Plot): { key: string; label: string; color: string; detail: string }[] {
	const total = rows.reduce((sum, row) => sum + (row.s0 ?? 0), 0);
	return rows.map((row) => ({
		key: row.key,
		label: row.label,
		color: row.color,
		detail: formatShare((row.s0 ?? 0) / total)
	}));
}

/** `valueName` names the only series of a chart without categories. */
export function toPlot(data: ChartData, valueName: string): Plot {
	const hasCategories = data.series.some((label) => label.type === 'other' || label.value !== null);
	const tick = tickFormatter(data);
	const slices = data.points.filter(({ x }) => x.type !== 'other').length;
	return {
		series: data.series.map((label, index) => ({
			key: `s${index}`,
			label: hasCategories ? formatLabel(label) : valueName,
			// The fixed order in `app.css`.
			color: label.type === 'other' ? OTHER : `var(--chart-${index + 1})`
		})),
		rows: data.points.map(({ x, values }, index) => {
			const row: PlotRow = {
				key: String(index),
				label: formatLabel(x, data.axis),
				tick: tick(x),
				position: null,
				color: x.type === 'other' ? OTHER : sliceColor(index, slices)
			};
			if (x.type === 'value' && x.value !== null) {
				if (data.axis.type === 'time') row.position = parseTime(x.value);
				if (data.axis.type === 'numbers' || data.axis.type === 'ranges') {
					row.position = Number(x.value);
				}
			}
			values.forEach((value, series) => (row[`s${series}`] = value));
			return row;
		})
	};
}
