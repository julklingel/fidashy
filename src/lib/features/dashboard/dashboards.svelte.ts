import { createContext } from 'svelte';
import { dashboards, messageOf, type Dashboard } from '#lib/api/index.ts';
import { announceBoard } from './sync.ts';

/** The list of dashboards, shared by the whole app. */
export class Dashboards {
	all = $state.raw<Dashboard[]>([]);
	loaded = $state(false);
	error = $state<string | null>(null);

	get(id: string | null): Dashboard | undefined {
		return this.all.find((dashboard) => dashboard.id === id);
	}

	async refresh() {
		try {
			this.all = await dashboards.list();
			this.error = null;
		} catch (error) {
			this.error = messageOf(error);
		} finally {
			this.loaded = true;
		}
	}

	async create(name: string): Promise<Dashboard> {
		const dashboard = await dashboards.create(name);
		await this.refresh();
		return dashboard;
	}

	async rename(id: string, name: string) {
		await dashboards.rename(id, name);
		await this.refresh();
	}

	async delete(id: string) {
		await dashboards.delete(id);
		void announceBoard(id);
		await this.refresh();
	}
}

export const [useDashboards, provideDashboards] = createContext<Dashboards>();
