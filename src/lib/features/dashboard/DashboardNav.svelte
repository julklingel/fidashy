<script lang="ts">
	import ChartColumnIcon from '@lucide/svelte/icons/chart-column';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import * as Sidebar from '#lib/components/ui/sidebar/index.ts';
	import DashboardMenu from './DashboardMenu.svelte';
	import { useDashboards } from './dashboards.svelte.ts';
	import NameDialog from './NameDialog.svelte';

	/** The dashboards in the sidebar. */
	const dashboards = useDashboards();

	const link = (id: string) => `${resolve('/dashboard')}?id=${encodeURIComponent(id)}`;
	const openId = $derived(page.route.id === '/dashboard' ? page.url.searchParams.get('id') : null);

	let creating = $state(false);

	async function create(name: string) {
		const { id } = await dashboards.create(name);
		await goto(link(id));
	}
</script>

<Sidebar.Group>
	<Sidebar.GroupLabel>Dashboards</Sidebar.GroupLabel>
	<Sidebar.GroupAction title="New dashboard" onclick={() => (creating = true)}>
		<PlusIcon />
		<span class="sr-only">New dashboard</span>
	</Sidebar.GroupAction>
	<Sidebar.GroupContent>
		<Sidebar.Menu>
			{#each dashboards.all as dashboard (dashboard.id)}
				<Sidebar.MenuItem>
					<Sidebar.MenuButton isActive={openId === dashboard.id}>
						{#snippet child({ props })}
							<a href={link(dashboard.id)} title={dashboard.name} {...props}>
								<ChartColumnIcon />
								<span class="truncate">{dashboard.name}</span>
							</a>
						{/snippet}
					</Sidebar.MenuButton>
					<DashboardMenu {dashboard}>
						{#snippet trigger({ props, icon })}
							<Sidebar.MenuAction showOnHover {...props}>{@render icon()}</Sidebar.MenuAction>
						{/snippet}
					</DashboardMenu>
				</Sidebar.MenuItem>
			{:else}
				{#if dashboards.loaded}
					<Sidebar.MenuItem>
						<Sidebar.MenuButton class="text-muted-foreground" onclick={() => (creating = true)}>
							<PlusIcon /> New dashboard
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				{/if}
			{/each}
		</Sidebar.Menu>
	</Sidebar.GroupContent>
</Sidebar.Group>

<NameDialog bind:open={creating} title="New dashboard" action="Create" onsave={create} />
