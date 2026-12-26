import type { ChartData, ChartLabel, ChartPoint, ChartSpec, Filter } from '#lib/api/index.ts';
import { formatLabel } from './labels.ts';
import type { PlotRow } from './plot.ts';

/** A point of the chart, or only the part of it that belongs to one category. */
export interface PointRef {
	/** Position in `ChartData.points`. All points if missing, like in the sum of a column. */
	point: number | null;
	/** Position in `ChartData.series`. All categories if missing. */
	series: number | null;
	/** Position in the `details` of the point. The whole point if missing. */
	detail?: number | null;
}

/** The rows behind a point: those of the chart that also fit these filters. */
export interface PointRows {
	/** What the user calls the point, like “Rome, Jan 2024”. */
	name: string;
	filters: Filter[];
}

export const pointRows = (spec: ChartSpec, data: ChartData, ref: PointRef): PointRows => ({
	name: describePoint(spec, data, ref),
	filters: pointFilters(spec, data, ref)
});

/** The filters that find exactly the rows behind a point among the rows of the chart. */
export function pointFilters(
	spec: ChartSpec,
	{ points, series, seriesEnds }: ChartData,
	ref: PointRef
): Filter[] {
	const point = ref.point === null ? undefined : points[ref.point];
	const category = ref.series === null ? undefined : series[ref.series];
	if (!point && ref.point !== null) return [];

	const end = ref.series === null ? null : (seriesEnds[ref.series] ?? null);
	const added: Filter[] = [];
	if (point) {
		added.push(
			...(point.end !== null && point.x.type === 'value'
				? between(spec.x, point.x.value ?? '', point.end)
				: matching(
						spec.x,
						point.x,
						points.map(({ x }) => x)
					))
		);
	}
	const detail = detailOf(point, ref);
	if (detail && spec.detail !== null) {
		added.push(
			...(detail.end !== null && detail.x.type === 'value'
				? between(spec.detail, detail.x.value ?? '', detail.end)
				: matching(spec.detail, detail.x, []))
		);
	}
	// Names of the same column are the same names. Periods can be years here and months there.
	const isRepeated = point !== undefined && end === null && spec.category === spec.x;
	if (category && spec.category !== null && !isRepeated) {
		added.push(
			...(end !== null && category.type === 'value'
				? between(spec.category, category.value ?? '', end)
				: matching(spec.category, category, series))
		);
	}
	return added;
}

const detailOf = (point: ChartPoint | undefined, { detail }: PointRef) =>
	detail == null ? undefined : point?.details?.[detail];

function matching(column: string, label: ChartLabel, all: ChartLabel[]): Filter[] {
	if (label.type === 'value') {
		return [
			label.value === null
				? { column, operator: 'isEmpty', values: [] }
				: { column, operator: 'equals', values: [label.value] }
		];
	}
	// “Other” is everything that has no place of its own.
	const shown = all.flatMap((other) => (other.type === 'value' ? [other.value] : []));
	const names = shown.filter((name) => name !== null);
	const filters: Filter[] = [];
	if (names.length > 0) filters.push({ column, operator: 'notEquals', values: names });
	if (shown.includes(null)) filters.push({ column, operator: 'isNotEmpty', values: [] });
	return filters;
}

const between = (column: string, start: string, end: string): Filter[] => [
	{ column, operator: 'atLeast', values: [readable(start)] },
	{ column, operator: 'lessThan', values: [readable(end)] }
];

/** Times come as `2024-01-31T00:00:00`. Numbers stay as they are. */
const readable = (value: string) => value.replace('T00:00:00', '').replace('T', ' ');

/** “Rome, Jan 2024” */
export function describePoint(
	spec: ChartSpec,
	{ axis, points, series, seriesAxis, detailAxis }: ChartData,
	ref: PointRef
): string {
	const point = ref.point === null ? undefined : points[ref.point];
	const detail = detailOf(point, ref);
	const category = ref.series === null ? undefined : series[ref.series];
	const labels: string[] = [];
	if (category) labels.push(formatLabel(category, seriesAxis));
	if (detail) labels.push(formatLabel(detail.x, detailAxis));
	// The name of a month already has its year.
	if (ref.point !== null && (!detail || spec.detail !== spec.x))
		labels.push(formatLabel(point?.x ?? { type: 'other' }, axis));
	return labels.join(', ');
}

const valuesOf = (row: PlotRow, series: number) =>
	Array.from({ length: series }, (_, index) => row[`s${index}`] ?? null);

/** Which part of a stacked bar is at a value. Parts below zero are stacked downwards. */
export function stackedPart(row: PlotRow, series: number, value: number): number | null {
	let [above, below] = [0, 0];
	for (const [index, part] of valuesOf(row, series).entries()) {
		if (part === null) continue;
		if (part >= 0) {
			if (value >= above && value < above + part) return index;
			above += part;
		} else {
			if (value < below && value >= below + part) return index;
			below += part;
		}
	}
	return null;
}

/** Which line is closest to a value. */
export function nearestLine(row: PlotRow, series: number, value: number): number | null {
	let nearest: number | null = null;
	let distance = Infinity;
	for (const [index, other] of valuesOf(row, series).entries()) {
		if (other === null || Math.abs(other - value) >= distance) continue;
		nearest = index;
		distance = Math.abs(other - value);
	}
	return nearest;
}
