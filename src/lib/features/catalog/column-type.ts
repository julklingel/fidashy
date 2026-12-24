import CalendarIcon from '@lucide/svelte/icons/calendar';
import ClockIcon from '@lucide/svelte/icons/clock';
import DecimalsArrowRightIcon from '@lucide/svelte/icons/decimals-arrow-right';
import HashIcon from '@lucide/svelte/icons/hash';
import ToggleLeftIcon from '@lucide/svelte/icons/toggle-left';
import TypeIcon from '@lucide/svelte/icons/type';
import type { ColumnType } from '#lib/api/index.ts';

export const columnTypes = {
	text: { label: 'Text', icon: TypeIcon, numeric: false },
	integer: { label: 'Whole number', icon: HashIcon, numeric: true },
	decimal: { label: 'Decimal', icon: DecimalsArrowRightIcon, numeric: true },
	boolean: { label: 'True or false', icon: ToggleLeftIcon, numeric: false },
	date: { label: 'Date', icon: CalendarIcon, numeric: false },
	timestamp: { label: 'Date and time', icon: ClockIcon, numeric: false }
} satisfies Record<ColumnType, { label: string; icon: unknown; numeric: boolean }>;

export const columnTypeNames = Object.keys(columnTypes) as ColumnType[];

/** The narrowest type that holds the values of both, like `ColumnType::common` in Rust. */
export function commonType(a: ColumnType, b: ColumnType): ColumnType {
	if (a === b) return a;
	const both = new Set([a, b]);
	if (both.has('integer') && both.has('decimal')) return 'decimal';
	if (both.has('date') && both.has('timestamp')) return 'timestamp';
	return 'text';
}
