<script lang="ts">
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { onMount } from 'svelte';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { onChanges } from '#lib/features/catalog/changes.ts';
	import { describeSpec } from '#lib/features/chart/spec.ts';
	import { cn } from '#lib/utils.ts';
	import { Board } from './board.svelte.ts';
	import { describeChart } from './describe.ts';
	import LinkedChart from './LinkedChart.svelte';
	import { Spotlight } from './spotlight.svelte.ts';
	import { announceSpotlight, followSpotlight, onBoardChanges } from './sync.ts';

	interface Props {
		dashboardId: string;
		chartId: string;
	}

	/** Fills a window with a chart, which still belongs to its dashboard. */
	let { dashboardId, chartId }: Props = $props();

	const catalog = useCatalog();
	// A window shows the same chart until it closes, so the first values are the right ones.
	// svelte-ignore state_referenced_locally
	const board = new Board(dashboardId);
	const spotlight = new Spotlight((state) => void announceSpotlight(dashboardId, state));

	const chart = $derived(board.charts.find(({ id }) => id === chartId));
	const table = $derived(chart && catalog.get(chart.spec.table));
	const title = $derived(chart && (chart.title || describeSpec(chart.spec)));

	let visibility = $state<DocumentVisibilityState>('visible');

	async function refresh() {
		// Charts follow a renamed table, so they have to be there before the tables are.
		await board.load();
		await catalog.refresh();
	}

	onMount(() => {
		void refresh();
		const stops = [
			followSpotlight(dashboardId, spotlight),
			onBoardChanges(dashboardId, () => void board.load()),
			onChanges(() => void refresh())
		];
		return () => stops.forEach((stop) => stop());
	});

	$effect(() => {
		if (title) void getCurrentWindow().setTitle(title);
	});
</script>

<svelte:document bind:visibilityState={visibility} />

{#if chart}
	{const filters = $derived(board.limitsOf(chart.spec, table))}
	{const focus = $derived(spotlight.on(chart))}
	{const selected = $derived(spotlight.selected(chart))}
	{const description = $derived(describeChart(chart, table, { focus, selected, filters }))}
	<header class="shrink-0 border-b px-4 py-2">
		<h1 class="truncate font-medium" {title}>{title}</h1>
		<p class="truncate text-xs text-muted-foreground" title={description}>{description}</p>
	</header>
	<div class={cn('min-h-0 flex-1 p-4', selected && 'ring-2 ring-primary ring-inset')}>
		<LinkedChart
			{chart}
			{filters}
			{focus}
			{selected}
			visible={visibility === 'visible'}
			onselect={(rows) => spotlight.keep(chart, rows)}
			onrelease={() => spotlight.release(chart)}
			onhover={(rows) => spotlight.aim(chart, rows)}
			onleave={() => spotlight.leave()}
		/>
	</div>
{:else if board.loaded}
	<Empty.Root class="h-full">
		<Empty.Header>
			<Empty.Title>This chart does not exist</Empty.Title>
			<Empty.Description>{board.error ?? 'It may have been deleted.'}</Empty.Description>
		</Empty.Header>
	</Empty.Root>
{/if}
