<script lang="ts">
	import ChartColumnIcon from '@lucide/svelte/icons/chart-column';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { onDestroy } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { resolve } from '$app/paths';
	import { messageOf, type Chart, type ChartContent, type Dashboard } from '#lib/api/index.ts';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { count } from '#lib/format.ts';
	import { Board } from './board.svelte.ts';
	import CardGrid from './CardGrid.svelte';
	import ChartCard from './ChartCard.svelte';
	import ChartDialog from './ChartDialog.svelte';
	import DashboardChat from './DashboardChat.svelte';
	import DashboardFilters from './DashboardFilters.svelte';
	import DashboardMenu from './DashboardMenu.svelte';
	import { Spotlight } from './spotlight.svelte.ts';
	import { announceBoard, announceSpotlight, followSpotlight } from './sync.ts';

	let { dashboard }: { dashboard: Dashboard } = $props();

	const catalog = useCatalog();
	// The page creates a new view for every dashboard, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const { id } = dashboard;
	const board = new Board(id, () => void announceBoard(id));
	void board.load();
	const spotlight = new Spotlight((state) => void announceSpotlight(id, state));
	const unfollow = followSpotlight(id, spotlight);
	onDestroy(() => {
		// The pointer is no longer on any of these charts.
		spotlight.leave();
		unfollow();
	});

	let scroller = $state<HTMLElement>();
	/** What the form is open for. */
	let editing = $state.raw<Chart | 'new' | null>(null);

	const hasTables = $derived(catalog.tables.length > 0);

	async function save(content: ChartContent) {
		if (editing === 'new' || editing === null) return board.add(content);
		const chart = editing;
		await board.update(chart.id, content);
		// The selected point may no longer exist.
		spotlight.release(chart);
	}

	function remove(chart: Chart) {
		spotlight.release(chart);
		return board.delete(chart.id);
	}

	/** Changes that show their result right away only have to report when they fail. */
	async function attempt(change: Promise<void>) {
		try {
			await change;
		} catch (error) {
			toast.error(messageOf(error));
			await board.load();
		}
	}
</script>

<PageHeader
	title={dashboard.name}
	detail={board.charts.length > 0 ? count(board.charts.length, 'element') : undefined}
>
	{#snippet actions()}
		{#if board.charts.length > 0}
			<Button size="sm" disabled={!hasTables} onclick={() => (editing = 'new')}>
				<PlusIcon data-icon="inline-start" /> Add element
			</Button>
		{/if}
		<DashboardMenu {dashboard}>
			{#snippet trigger({ props, icon })}
				<button class={buttonVariants({ variant: 'ghost', size: 'icon-sm' })} {...props}>
					{@render icon()}
				</button>
			{/snippet}
		</DashboardMenu>
	{/snippet}
</PageHeader>

<DashboardFilters {board} {attempt} />

<div class="min-h-0 flex-1 overflow-y-auto p-4" bind:this={scroller}>
	{#if board.error}
		<Alert.Root variant="destructive">
			<Alert.Title>The charts could not be loaded</Alert.Title>
			<Alert.Description>{board.error}</Alert.Description>
		</Alert.Root>
	{:else if board.loaded && board.charts.length === 0}
		<Empty.Root class="h-full">
			<Empty.Header>
				<Empty.Media variant="icon"><ChartColumnIcon /></Empty.Media>
				<Empty.Title>Nothing here yet</Empty.Title>
				<Empty.Description>
					{#if hasTables}
						Add a chart, a card or a table and connect it to your data.
					{:else}
						Dashboards show the data of your tables. Import a CSV file first.
					{/if}
				</Empty.Description>
			</Empty.Header>
			<Empty.Content>
				{#if hasTables}
					<Button onclick={() => (editing = 'new')}>Add element</Button>
				{:else}
					<Button href={resolve('/import')}>Import CSV</Button>
				{/if}
			</Empty.Content>
		</Empty.Root>
	{:else}
		<CardGrid
			charts={board.charts}
			{scroller}
			onarrange={(places) => attempt(board.arrange(places))}
		>
			{#snippet card(chart, drag, onmovekey)}
				<ChartCard
					dashboardId={id}
					{chart}
					filters={board.limitsOf(chart.spec, catalog.get(chart.spec.table))}
					focus={spotlight.on(chart)}
					selected={spotlight.selected(chart)}
					{drag}
					{onmovekey}
					onedit={() => (editing = chart)}
					ondelete={() => attempt(remove(chart))}
					onselect={(rows) => spotlight.keep(chart, rows)}
					onrelease={() => spotlight.release(chart)}
					onhover={(rows) => spotlight.aim(chart, rows)}
					onleave={() => spotlight.leave()}
				>
					{#snippet chat()}<DashboardChat {chart} {board} />{/snippet}
				</ChartCard>
			{/snippet}
		</CardGrid>
	{/if}
</div>

{#if editing}
	<ChartDialog
		content={editing === 'new' ? undefined : editing}
		limitsOf={(spec) => board.limitsOf(spec, catalog.get(spec.table))}
		onsave={save}
		onclose={() => (editing = null)}
	/>
{/if}
