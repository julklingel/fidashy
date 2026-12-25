import { call } from './client.ts';
import type { Filter } from './filters.ts';

/** Mirrors `core/charts.rs`, and the models of `dashboard` and `chart` in `src-tauri/src`. */

export type ChartKind =
	'bar' | 'horizontalBar' | 'line' | 'area' | 'pie' | 'radial' | 'card' | 'table';
/** Only cards and tables can have a median. */
export type Aggregate = 'count' | 'sum' | 'average' | 'median' | 'min' | 'max';
export type Grain =
	'minute' | 'hour' | 'day' | 'week' | 'month' | 'quarter' | 'year' | 'decade' | 'century';

/** A column of a table on a dashboard. */
export interface ShownColumn {
	name: string;
	/** Whether the rows at the end have a value for it. */
	summarized: boolean;
}

/** Connects a chart with the columns of a table. */
export interface ChartSpec {
	kind: ChartKind;
	table: string;
	/** Column of the x axis, or of the slices of a pie. Empty for cards and tables. */
	x: string;
	/** How finely dates on the x axis are grouped. Fits the data if missing. */
	grain: Grain | null;
	aggregate: Aggregate;
	/** Column that is aggregated. Only counting rows works without one. */
	y: string | null;
	/** Column that splits each x value, into the parts of a stacked bar or into several lines. */
	category: string | null;
	/** The chart only uses rows that fit all of them. */
	filters: Filter[];
	/** What a table shows, in this order. */
	columns: ShownColumn[];
	/** The rows at the end of a table. */
	summaries: Aggregate[];
}

// dashboard

export interface Dashboard {
	id: string;
	name: string;
}

/** Filters for all charts of a dashboard that show the table. They add to those of the charts. */
export interface TableFilters {
	table: string;
	filters: Filter[];
}

/** Where a card is on the grid of its dashboard, in cells. */
export interface Place {
	x: number;
	y: number;
	width: number;
	height: number;
}

export interface ChartContent {
	/** Empty if the title follows from what the chart shows. */
	title: string;
	spec: ChartSpec;
}

export interface Chart extends ChartContent {
	id: string;
	place: Place;
}

export type ChartPlace = Pick<Chart, 'id' | 'place'>;

// chart

export type ChartAxis =
	| { type: 'names' }
	| { type: 'numbers' }
	/** A point covers the numbers from its x value up to the next point. */
	| { type: 'ranges'; step: number }
	/** A point covers the time from its x value up to the next point. */
	| { type: 'time'; grain: Grain };

/** `null` stands for empty cells, and `other` for everything beyond the largest values. */
export type ChartLabel = { type: 'value'; value: string | null } | { type: 'other' };

export interface ChartPoint {
	x: ChartLabel;
	/** Where the next point starts, if this one covers a range or a period. */
	end: string | null;
	/** One per series. */
	values: (number | null)[];
}

/**
 * A card has a single point. A table has a point for each row at its end, named after the aggregate,
 * and a series for each column that is summarized.
 */
export interface ChartData {
	axis: ChartAxis;
	/** The categories, or a single one if the chart has none. */
	series: ChartLabel[];
	points: ChartPoint[];
	/** Values of the x axis that did not fit. */
	hiddenValues: number;
	/** Slices and rings that cannot be shown, because they are below zero. */
	negativeValues: number;
	/** Rows without a usable date or number for the x axis. */
	skippedRows: number;
}

export const dashboards = {
	list: () => call<Dashboard[]>('list_dashboards'),
	create: (name: string) => call<Dashboard>('create_dashboard', { name }),
	rename: (id: string, name: string) => call<void>('rename_dashboard', { id, name }),
	delete: (id: string) => call<void>('delete_dashboard', { id }),
	filters: (dashboardId: string) => call<TableFilters[]>('list_dashboard_filters', { dashboardId }),
	setFilters: (dashboardId: string, table: string, filters: Filter[]) =>
		call<void>('set_dashboard_filters', { dashboardId, table, filters })
};

export const charts = {
	list: (dashboardId: string) => call<Chart[]>('list_charts', { dashboardId }),
	create: (dashboardId: string, content: ChartContent, place: Place) =>
		call<Chart>('create_chart', { dashboardId, content, place }),
	update: (id: string, content: ChartContent) => call<void>('update_chart', { id, content }),
	delete: (id: string) => call<void>('delete_chart', { id }),
	place: (places: ChartPlace[]) => call<void>('place_charts', { places }),
	data: (spec: ChartSpec) => call<ChartData>('chart_data', { spec })
};
