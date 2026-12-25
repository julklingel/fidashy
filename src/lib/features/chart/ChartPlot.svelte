<script lang="ts">
	import type { ChartData, ChartSpec, Filter } from '#lib/api/index.ts';
	import * as Chart from '#lib/components/ui/chart/index.ts';
	import BarPlot from './BarPlot.svelte';
	import { describePoint, pointFilters, type PointRef } from './drill.ts';
	import LinePlot from './LinePlot.svelte';
	import PiePlot from './PiePlot.svelte';
	import { pieLegend, toPlot } from './plot.ts';
	import PlotLegend from './PlotLegend.svelte';
	import PointMenu from './PointMenu.svelte';
	import { describeSpec, describeValue, isAdditive } from './spec.ts';

	interface Props {
		spec: ChartSpec;
		data: ChartData;
		/** Offers to show the rows behind a point, which these filters find. */
		ondrill?: (name: string, filters: Filter[]) => void;
	}

	let { spec, data, ondrill }: Props = $props();

	let drawing = $state<{ pointAt: (event: MouseEvent) => PointRef | null }>();

	const plot = $derived(toPlot(data, describeValue(spec)));
	const isPie = $derived(spec.kind === 'pie');
	const config = $derived(
		Object.fromEntries(plot.series.map(({ key, label, color }) => [key, { label, color }]))
	);

	function locate(event: MouseEvent): PointRef | null {
		const point = drawing?.pointAt(event) ?? null;
		return point && spec.category === null ? { ...point, series: null } : point;
	}
</script>

<div class="flex size-full min-h-0 flex-col gap-2">
	{#if ondrill}
		<PointMenu
			{locate}
			describe={(point) => describePoint(data, point)}
			onpick={(point) => ondrill(describePoint(data, point), pointFilters(spec, data, point))}
		>
			{@render chart()}
		</PointMenu>
	{:else}
		<div class="min-h-0 w-full flex-1">{@render chart()}</div>
	{/if}
	{#if isPie}
		<PlotLegend items={pieLegend(plot)} />
	{:else if spec.category !== null}
		<PlotLegend items={plot.series} />
	{/if}
</div>

{#snippet chart()}
	<Chart.Container
		{config}
		class="aspect-auto size-full"
		role="img"
		aria-label={describeSpec(spec)}
	>
		{#if isPie}
			<PiePlot bind:this={drawing} {plot} />
		{:else if spec.kind === 'line'}
			<LinePlot bind:this={drawing} {plot} axis={data.axis} />
		{:else}
			<BarPlot bind:this={drawing} {plot} stacked={isAdditive(spec)} />
		{/if}
	</Chart.Container>
{/snippet}
