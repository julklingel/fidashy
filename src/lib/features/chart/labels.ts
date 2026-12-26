import type { ChartAxis, ChartData, ChartLabel, ChartSpec, Grain } from '#lib/api/index.ts';
import { count, formatCompact } from '#lib/format.ts';
import { isRound } from './spec.ts';

const decimals = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });
const precise = new Intl.NumberFormat(undefined, { maximumSignificantDigits: 3 });

/** Numbers like those in the tooltip. Small ones keep enough digits to be told apart. */
export const formatValue = (value: number) =>
	value !== 0 && Math.abs(value) < 0.1 ? precise.format(value) : decimals.format(value);

/** Numbers at the axis, where there is little room. */
export const formatTick = (value: number) =>
	Math.abs(value) >= 1000 ? formatCompact(value) : formatValue(value);

const percent = new Intl.NumberFormat(undefined, { style: 'percent' });

/** Part of a whole. Small parts do not look like nothing. */
export const formatShare = (share: number) =>
	share > 0 && share < 0.01 ? `< ${percent.format(0.01)}` : percent.format(share);

/** The backend sends local times without a zone. Reading them as UTC keeps every hour in place. */
export const parseTime = (value: string) => new Date(`${value}Z`);

const time = (options: Intl.DateTimeFormatOptions) => {
	const format = new Intl.DateTimeFormat(undefined, { timeZone: 'UTC', ...options });
	return (date: Date) => format.format(date);
};
const day = time({ dateStyle: 'medium' });
const dayTick = time({ day: 'numeric', month: 'short' });
const month = time({ month: 'short', year: 'numeric' });
const year = time({ year: 'numeric' });
const minute = time({ dateStyle: 'medium', timeStyle: 'short' });
const minuteTick = time({ timeStyle: 'short' });
const quarter = (date: Date) => `Q${Math.floor(date.getUTCMonth() / 3) + 1} ${year(date)}`;

const periods: Record<Grain, (date: Date) => string> = {
	minute,
	hour: minute,
	day,
	week: (date) => `Week of ${day(date)}`,
	month,
	quarter,
	year,
	decade: (date) => `${year(date)} – ${date.getUTCFullYear() + 9}`,
	century: (date) => `${year(date)} – ${date.getUTCFullYear() + 99}`
};

/** The full name of a point, as in the tooltip. */
export function formatLabel(label: ChartLabel, axis: ChartAxis = { type: 'names' }): string {
	if (label.type === 'other') return 'Other';
	if (label.value === null) return 'Empty';
	if (axis.type === 'time') return periods[axis.grain](parseTime(label.value));
	if (axis.type === 'ranges') {
		const start = Number(label.value);
		return `${formatValue(start)} – ${formatValue(start + axis.step)}`;
	}
	return label.value;
}

const YEAR = 365 * 24 * 60 * 60 * 1000;
const MAX_TICK_LENGTH = 14;

const shorten = (text: string) =>
	text.length > MAX_TICK_LENGTH ? `${text.slice(0, MAX_TICK_LENGTH - 1).trimEnd()}…` : text;

/** Short names for the x axis. The tooltip has the full ones. */
export function tickFormatter({ axis, points }: ChartData): (label: ChartLabel) => string {
	if (axis.type === 'time') {
		const times = points.flatMap(({ x }) =>
			x.type === 'value' && x.value ? [parseTime(x.value).getTime()] : []
		);
		const span = (times.at(-1) ?? 0) - (times[0] ?? 0);
		const format = timeTick(axis.grain, span);
		return (label) =>
			label.type === 'value' && label.value ? format(parseTime(label.value)) : formatLabel(label);
	}
	if (axis.type === 'ranges') {
		return (label) => (label.type === 'value' ? formatTick(Number(label.value)) : 'Other');
	}
	return (label) => shorten(formatLabel(label));
}

function timeTick(grain: Grain, span: number): (date: Date) => string {
	if (grain === 'decade' || grain === 'century' || grain === 'year') return year;
	if (grain === 'quarter') return quarter;
	if (grain === 'month' || span > 2 * YEAR) return month;
	if ((grain === 'hour' || grain === 'minute') && span <= YEAR / 365) return minuteTick;
	return dayTick;
}

/** What the chart leaves out, so that nobody takes it for everything. */
export function omissions(spec: ChartSpec, data: ChartData): string | null {
	const notes: string[] = [];
	const names = data.points.length + data.hiddenValues;
	// The slices of a pie that did not fit are in “Other”.
	if (data.hiddenValues > 0 && spec.kind !== 'pie') {
		const which = isRound(spec.kind) ? 'largest' : 'highest';
		notes.push(`Shows the ${data.points.length} ${which} of ${count(names, 'value')}`);
	}
	if (spec.kind === 'pie' && data.points.some(({ values }) => (values[0] ?? 0) < 0)) {
		notes.push('Red slices are below zero');
	}
	if (data.hiddenDetails > 0) {
		notes.push(`Leaves out ${count(data.hiddenDetails, 'row')} inside the groups`);
	}
	if (data.skippedRows > 0) {
		const columns = [spec.x, ...(spec.kind === 'matrix' && spec.category ? [spec.category] : [])];
		const names = columns.map((name) => `“${name}”`).join(' or ');
		notes.push(`Leaves out ${count(data.skippedRows, 'row')} without ${names}`);
	}
	return notes.length > 0 ? `${notes.join('. ')}.` : null;
}
