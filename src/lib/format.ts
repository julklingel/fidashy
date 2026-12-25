const integer = new Intl.NumberFormat();
const compact = new Intl.NumberFormat(undefined, {
	notation: 'compact',
	maximumFractionDigits: 1
});

export const formatNumber = (value: number) => integer.format(value);
export const formatCompact = (value: number) => compact.format(value);

export function count(value: number, singular: string, plural = `${singular}s`): string {
	return `${formatNumber(value)} ${value === 1 ? singular : plural}`;
}

export function formatPercent(part: number, whole: number): string {
	if (whole === 0 || part === 0) return '0%';
	const percent = (part / whole) * 100;
	// Neither “0%” when there are some, nor “100%” when some are missing.
	if (percent < 1) return '<1%';
	if (percent > 99 && part < whole) return '>99%';
	return `${Math.round(percent)}%`;
}

export function formatBytes(bytes: number): string {
	const units = ['B', 'KB', 'MB', 'GB', 'TB'];
	let value = bytes;
	let unit = 0;
	while (value >= 1000 && unit < units.length - 1) {
		value /= 1000;
		unit += 1;
	}
	return `${value >= 10 || unit === 0 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`;
}

const list = new Intl.ListFormat('en', { type: 'conjunction' });

/** “a”, “b” and “c” */
export const quoted = (names: string[]) => list.format(names.map((name) => `“${name}”`));
