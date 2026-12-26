import {
	charts,
	dashboards,
	messageOf,
	type Chart,
	type ChartContent,
	type ChartPlace,
	type ChartSpec,
	type DateSlice,
	type Filter,
	type Table,
	type TableFilters
} from '#lib/api/index.ts';
import { periodFilter } from '#lib/features/chart/spec.ts';
import { checkNew } from '#lib/features/filter/filters.ts';
import { timeColumns } from '#lib/features/filter/periods.ts';
import { changed, freePlace, remove, resize, sizesOf } from './grid.ts';

const NONE: Filter[] = [];

/** The charts of the dashboard that is open. */
export class Board {
	charts = $state.raw<Chart[]>([]);
	/** Filters for all charts that show a table. */
	filters = $state.raw<TableFilters[]>([]);
	slice = $state.raw<DateSlice>({ period: null, columns: [] });
	loaded = $state(false);
	error = $state<string | null>(null);

	/** `onchange` hears about stored changes that affect what the charts show. */
	constructor(
		readonly dashboardId: string,
		private readonly onchange: () => void = () => {}
	) {}

	async load() {
		try {
			[this.charts, this.filters, this.slice] = await Promise.all([
				charts.list(this.dashboardId),
				dashboards.filters(this.dashboardId),
				dashboards.dateSlice(this.dashboardId)
			]);
			this.error = null;
		} catch (error) {
			this.error = messageOf(error);
		} finally {
			this.loaded = true;
		}
	}

	filtersOf(table: string): Filter[] {
		return this.filters.find((other) => other.table === table)?.filters ?? NONE;
	}

	/** The dates of a table that the date slice is about. Empty if it does not apply to the table. */
	dateColumn(table: Table): string {
		const columns = timeColumns(table);
		const chosen = this.slice.columns.find((other) => other.table === table.name)?.column;
		const isKnown = chosen === '' || columns.some(({ name }) => name === chosen);
		return isKnown ? (chosen ?? '') : (columns[0]?.name ?? '');
	}

	/**
	 * Everything that limits a chart from outside. A chart with a period of its own keeps it, so that
	 * a card can still show the year before.
	 */
	limitsOf(spec: ChartSpec, table: Table | undefined): Filter[] {
		const filters = this.filtersOf(spec.table);
		const { period } = this.slice;
		const column = table && this.dateColumn(table);
		if (!period || !column || periodFilter(spec)) return filters;
		return [...filters, { column, operator: 'during', values: [period] }];
	}

	/** Shows the change right away. */
	async setSlice(changes: Partial<DateSlice>) {
		this.slice = { ...this.slice, ...changes };
		await dashboards.setDateSlice(this.dashboardId, this.slice);
		this.onchange();
	}

	setDateColumn(table: string, column: string) {
		const others = this.slice.columns.filter((other) => other.table !== table);
		return this.setSlice({ columns: [...others, { table, column }] });
	}

	/** Returns an error to show, or null. */
	async setFilters(table: string, filters: Filter[]): Promise<string | null> {
		const error = await checkNew(table, this.filtersOf(table), filters);
		if (error !== null) return error;
		try {
			await dashboards.setFilters(this.dashboardId, table, filters);
		} catch (cause) {
			return messageOf(cause);
		}
		this.filters = [...this.filters.filter((other) => other.table !== table), { table, filters }];
		this.onchange();
		return null;
	}

	/** Returns the id of the new chart. */
	async add(content: ChartContent): Promise<string> {
		const place = freePlace(this.charts, sizesOf(content.spec.kind).start);
		const chart = await charts.create(this.dashboardId, content, place);
		this.charts = [...this.charts, chart];
		return chart.id;
	}

	async update(id: string, content: ChartContent) {
		await charts.update(id, content);
		this.onchange();
		const before = this.charts.find((chart) => chart.id === id)?.spec.kind;
		this.charts = this.charts.map((chart) => (chart.id === id ? { ...chart, ...content } : chart));
		// A chart does not fit where a single number was, and the other way round.
		const { kind } = content.spec;
		if ((before === 'card') !== (kind === 'card')) {
			const { start, min } = sizesOf(kind);
			await this.arrange(resize(this.charts, id, start, min));
		}
	}

	async delete(id: string) {
		await charts.delete(id);
		this.onchange();
		const places = remove(this.charts, id);
		this.charts = this.charts.filter((chart) => chart.id !== id);
		await this.arrange(places);
	}

	/** Shows the new places right away and saves the ones that changed. */
	async arrange(places: ChartPlace[]) {
		const moved = changed(this.charts, places);
		if (moved.length === 0) return;
		const byId = new Map(moved.map(({ id, place }) => [id, place]));
		this.charts = this.charts.map((chart) => ({
			...chart,
			place: byId.get(chart.id) ?? chart.place
		}));
		await charts.place(moved);
	}
}
