import { scaleLinear, scalePoint, scaleUtc } from 'd3-scale';
import type { ChartAxis, ChartData, ChartLabel } from '#lib/api/index.ts';
import { formatLabel, formatShare, formatValue, parseTime, tickFormatter } from './labels.ts';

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
	/** Of the slice or ring. */
	color: string;
	/** Of the slice. Losses need as much room as gains. */
	size: number;
	[series: `s${number}`]: number | null;
}

export interface Plot {
	rows: PlotRow[];
	series: PlotSeries[];
}

/** Leaves room for the numbers on the left, and for half of the last name on the right. */
export const PADDING = { top: 8, right: 24, bottom: 24, left: 40 };

/** With horizontal bars, the names are on the left and need more room. */
export const HORIZONTAL_PADDING = { top: 4, right: 24, bottom: 24, left: 92 };

/** About how many numbers the y axis has. Each of them gets a line. */
export const VALUE_TICKS = 5;

const OTHER = 'var(--chart-other)';

/**
 * Slices are shades between two greens, spread as far as their number allows. Those below zero are
 * red.
 */
const shades = (name: 'slice' | 'loss') => (index: number, slices: number) => {
	const share = slices > 1 ? Math.round((index / (slices - 1)) * 100) : 0;
	return `color-mix(in oklch, var(--chart-${name}-first), var(--chart-${name}-last) ${share}%)`;
};

export interface LegendItem {
	key: string;
	label: string;
	color: string;
	detail?: string;
}

/** The slices with their share of the whole, since similar greens are hard to match by eye. */
export function pieLegend({ rows }: Plot): LegendItem[] {
	const total = rows.reduce((sum, row) => sum + row.size, 0);
	const hasLosses = rows.some(({ s0 }) => (s0 ?? 0) < 0);
	return rows.map(({ key, label, color, size, s0 }) => {
		const share = formatShare(size / total);
		// A share alone would not say which way it goes.
		return { key, label, color, detail: hasLosses ? `${formatValue(s0 ?? 0)} · ${share}` : share };
	});
}

/** The rings with their values, since they have no axis to read them from. */
export const ringLegend = ({ rows }: Plot): LegendItem[] =>
	rows.map(({ key, label, color, s0 }) => ({ key, label, color, detail: formatValue(s0 ?? 0) }));

/** How the points of lines and areas are spread. Numbers and dates keep their distances. */
export function spread({ rows }: Plot, axis: ChartAxis) {
	const x = (row: PlotRow) => (axis.type === 'names' ? row.key : row.position);
	/** `Date` objects of the same time are different keys, so times are looked up as numbers. */
	const idOf = (x: unknown) => (x instanceof Date ? x.getTime() : x);
	const ticks = new Map(rows.map((row) => [idOf(x(row)), row.tick]));
	return {
		x,
		scale: axis.type === 'names' ? scalePoint() : axis.type === 'time' ? scaleUtc() : scaleLinear(),
		/** Only the marks at the start of a period have a name. */
		ticks: () => rows.map(x),
		format: (value: unknown) => ticks.get(idOf(value)) ?? ''
	};
}

/** Tells an empty cell from the text “null”, and “Other” from a value with that name. */
const keyOf = (label: ChartLabel) => JSON.stringify(label.type === 'other' ? {} : label.value);

/**
 * Puts names in the order that they have in `base`, so that they stay in place while a chart shows
 * only some of its rows. New names come last, just before “Other”.
 */
export function arrangeLike(data: ChartData, base: ChartData): ChartData {
	if (data === base) return data;
	const series =
		data.seriesAxis.type === 'names'
			? orderLike(data.series, base.series)
			: data.series.map((_, index) => index);
	const points =
		data.axis.type === 'names'
			? orderLike(
					data.points.map(({ x }) => x),
					base.points.map(({ x }) => x)
				)
			: data.points.map((_, index) => index);
	return {
		...data,
		series: pick(data.series, series),
		seriesEnds: pick(data.seriesEnds, series),
		totals: data.totals && {
			...data.totals,
			points: pick(data.totals.points, points),
			details: pick(data.totals.details, points),
			series: pick(data.totals.series, series)
		},
		points: pick(data.points, points).map((point) => ({
			...point,
			values: pick(point.values, series),
			...(point.details && {
				details: point.details.map((detail) => ({
					...detail,
					values: pick(detail.values, series)
				}))
			})
		}))
	};
}

/** The positions of the labels in their new order. */
function orderLike(labels: ChartLabel[], base: ChartLabel[]): number[] {
	const places = new Map(base.map((label, index) => [keyOf(label), index]));
	const placeOf = (label: ChartLabel) =>
		label.type === 'other' ? Infinity : (places.get(keyOf(label)) ?? base.length);
	return labels
		.map((label, index) => ({ index, place: placeOf(label) }))
		.sort((a, b) => (a.place === b.place ? a.index - b.index : a.place - b.place))
		.map(({ index }) => index);
}

const pick = <T>(items: T[], positions: number[]): T[] =>
	positions.flatMap((position) => items.slice(position, position + 1));

/** Finds the color of a name. Names that are not in `labels` belong to its “Other”. */
function painter(labels: ChartLabel[], color: (index: number, names: number) => string) {
	const names = labels.filter(({ type }) => type !== 'other');
	const colors = new Map(names.map((label, index) => [keyOf(label), color(index, names.length)]));
	return (label: ChartLabel) => colors.get(keyOf(label)) ?? OTHER;
}

/**
 * `valueName` names the only series of a chart without categories. Names have the colors that they
 * have in `base`, the chart with all of its rows.
 */
export function toPlot(data: ChartData, valueName: string, base = data): Plot {
	const hasCategories = data.series.some((label) => label.type === 'other' || label.value !== null);
	const tick = tickFormatter(data);
	// The fixed order in `app.css`.
	const seriesColor = painter(base.series, (index) => `var(--chart-${index + 1})`);
	const names = base.points.map(({ x }) => x);
	const gain = painter(names, shades('slice'));
	const loss = painter(names, shades('loss'));
	return {
		series: data.series.map((label, index) => ({
			key: `s${index}`,
			label: hasCategories ? formatLabel(label) : valueName,
			color: seriesColor(label)
		})),
		rows: data.points.map(({ x, values }, index) => {
			const first = values[0] ?? 0;
			const row: PlotRow = {
				key: String(index),
				label: formatLabel(x, data.axis),
				tick: tick(x),
				position: null,
				color: (first < 0 ? loss : gain)(x),
				size: Math.abs(first)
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
