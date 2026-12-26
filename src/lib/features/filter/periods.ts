import type { Column, Period, Table } from '#lib/api/index.ts';

/** Periods that move on with time. The names are those of `core/periods.rs`. */
export const relativePeriods = {
	thisMonth: 'This month',
	lastMonth: 'Last month',
	thisQuarter: 'This quarter',
	lastQuarter: 'Last quarter',
	thisYear: 'This year',
	lastYear: 'Last year',
	last7Days: 'Last 7 days',
	last30Days: 'Last 30 days',
	last90Days: 'Last 90 days',
	last12Months: 'Last 12 months'
} as const satisfies Record<string, string>;

const isRelative = (period: Period): period is keyof typeof relativePeriods =>
	Object.hasOwn(relativePeriods, period);

/** Where a period is chosen: by its name, in a year, or by its first and last day. */
export type PeriodStyle = 'relative' | 'calendar' | 'days';

export function styleOf(period: Period | null): PeriodStyle {
	if (period === null || isRelative(period)) return 'relative';
	return period.includes('/') ? 'days' : 'calendar';
}

export const isTime = (column: Pick<Column, 'type'> | undefined) =>
	column?.type === 'date' || column?.type === 'timestamp';

export const timeColumns = ({ columns }: Pick<Table, 'columns'>) => columns.filter(isTime);

const format = (options: Intl.DateTimeFormatOptions) => {
	const formatter = new Intl.DateTimeFormat(undefined, { timeZone: 'UTC', ...options });
	return (date: string) => formatter.format(new Date(`${date}T00:00:00Z`));
};
const day = format({ dateStyle: 'medium' });
const month = format({ month: 'short', year: 'numeric' });
const monthOnly = format({ month: 'short' });

/** “Last month”, “2025”, “Q1 2025”, “Mar 2025” or “Jan 15, 2025 – Jun 30, 2025” */
export function describePeriod(period: Period): string {
	if (isRelative(period)) return relativePeriods[period];
	const [first = '', last] = period.split('/');
	if (last !== undefined) return first === last ? day(first) : `${day(first)} – ${day(last)}`;
	const [year = '', part] = period.split('-');
	if (part === undefined) return year;
	return part.startsWith('Q') ? `${part} ${year}` : month(`${period}-01`);
}

/** The first day of a year, a quarter or a month. */
export function firstDay(period: Period): string {
	const [year = '', part = '01'] = period.split('-');
	const month = part.startsWith('Q') ? Number(part.slice(1)) * 3 - 2 : Number(part);
	return `${year}-${String(month).padStart(2, '0')}-01`;
}

/** The quarters of a year, each followed by its months. */
export const partsOf = (year: string) =>
	[0, 1, 2, 3].flatMap((quarter) => [
		{ period: `${year}-Q${quarter + 1}`, label: `Q${quarter + 1}`, isQuarter: true },
		...[1, 2, 3].map((index) => {
			const period = `${year}-${String(quarter * 3 + index).padStart(2, '0')}`;
			return { period, label: monthOnly(`${period}-01`), isQuarter: false };
		})
	]);
