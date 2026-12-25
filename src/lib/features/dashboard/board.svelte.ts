import {
	charts,
	dashboards,
	messageOf,
	type Chart,
	type ChartContent,
	type ChartPlace,
	type Filter,
	type TableFilters
} from '#lib/api/index.ts';
import { checkNew } from '#lib/features/filter/filters.ts';
import { changed, freePlace, remove, resize, sizesOf } from './grid.ts';

const NONE: Filter[] = [];

/** The charts of the dashboard that is open. */
export class Board {
	charts = $state.raw<Chart[]>([]);
	/** Filters for all charts that show a table. */
	filters = $state.raw<TableFilters[]>([]);
	loaded = $state(false);
	error = $state<string | null>(null);

	constructor(readonly dashboardId: string) {}

	async load() {
		try {
			[this.charts, this.filters] = await Promise.all([
				charts.list(this.dashboardId),
				dashboards.filters(this.dashboardId)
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
