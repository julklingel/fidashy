import type { ChartData } from '#lib/api/index.ts';
import { formatLabel, parseTime, tickFormatter } from './labels.ts';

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

/** Colors follow the fixed order in `app.css`. The gray of “Other” is not one of them. */
const color = (index: number, isOther: boolean) =>
	isOther ? 'var(--chart-other)' : `var(--chart-${index + 1})`;

/** `valueName` names the only series of a chart without categories. */
export function toPlot(data: ChartData, valueName: string): Plot {
	const hasCategories = data.series.some((label) => label.type === 'other' || label.value !== null);
	const tick = tickFormatter(data);
	return {
		series: data.series.map((label, index) => ({
			key: `s${index}`,
			label: hasCategories ? formatLabel(label) : valueName,
			color: color(index, label.type === 'other')
		})),
		rows: data.points.map(({ x, values }, index) => {
			const row: PlotRow = {
				key: String(index),
				label: formatLabel(x, data.axis),
				tick: tick(x),
				position: null,
				color: color(index, x.type === 'other')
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
