<script lang="ts">
	import type { ComponentProps } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { messageOf, type Dashboard } from '#lib/api/index.ts';
	import EntryMenu from '#lib/components/EntryMenu.svelte';
	import { useDashboards } from './dashboards.svelte.ts';

	interface Props {
		dashboard: Dashboard;
		/** The button that opens the menu. */
		trigger: ComponentProps<typeof EntryMenu>['trigger'];
	}

	let { dashboard, trigger }: Props = $props();

	const dashboards = useDashboards();

	async function remove() {
		const { id, name } = dashboard;
		const isOpen = page.route.id === '/dashboard' && page.url.searchParams.get('id') === id;
		try {
			if (isOpen) await goto(resolve('/'));
			await dashboards.delete(id);
			toast.success(`Deleted “${name}”`);
		} catch (cause) {
			toast.error(messageOf(cause));
		}
	}
</script>

<EntryMenu
	kind="dashboard"
	name={dashboard.name}
	warning="The dashboard and its charts are removed. This cannot be undone. Your tables stay as they are."
	{trigger}
	onrename={(name) => dashboards.rename(dashboard.id, name)}
	ondelete={remove}
/>
