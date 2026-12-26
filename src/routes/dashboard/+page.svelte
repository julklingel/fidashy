<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { useDashboards } from '#lib/features/dashboard/dashboards.svelte.ts';
	import DashboardView from '#lib/features/dashboard/DashboardView.svelte';

	const dashboards = useDashboards();
	const dashboard = $derived(dashboards.get(page.url.searchParams.get('id')));
</script>

{#if dashboard}
	{#key dashboard.id}
		<DashboardView {dashboard} />
	{/key}
{:else if dashboards.loaded}
	<Empty.Root class="h-full">
		<Empty.Header>
			<Empty.Title>This dashboard does not exist</Empty.Title>
			<Empty.Description>{dashboards.error ?? 'It may have been deleted.'}</Empty.Description>
		</Empty.Header>
		<Empty.Content>
			<Button href={resolve('/')}>Go to structures</Button>
		</Empty.Content>
	</Empty.Root>
{/if}
