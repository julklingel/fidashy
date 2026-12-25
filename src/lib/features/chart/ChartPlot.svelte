<script lang="ts">
	import type { ChartData, ChartSpec } from '#lib/api/index.ts';
	import * as Chart from '#lib/components/ui/chart/index.ts';
	import BarPlot from './BarPlot.svelte';
	import LinePlot from './LinePlot.svelte';
	import PiePlot from './PiePlot.svelte';
	import { pieLegend, toPlot } from './plot.ts';
	import PlotLegend from './PlotLegend.svelte';
	import { describeSpec, describeValue, isAdditive } from './spec.ts';

	let { spec, data }: { spec: ChartSpec; data: ChartData } = $props();

	const plot = $derived(toPlot(data, describeValue(spec)));
	const isPie = $derived(spec.kind === 'pie');
	const config = $derived(
		Object.fromEntries(plot.series.map(({ key, label, color }) => [key, { label, color }]))
	);
</script>

<div class="flex size-full min-h-0 flex-col gap-2">
	<Chart.Container
		{config}
		class="aspect-auto min-h-0 w-full flex-1"
		role="img"
		aria-label={describeSpec(spec)}
	>
		{#if isPie}
			<PiePlot {plot} />
		{:else if spec.kind === 'line'}
			<LinePlot {plot} axis={data.axis} />
		{:else}
			<BarPlot {plot} stacked={isAdditive(spec)} />
		{/if}
	</Chart.Container>
	{#if isPie}
		<PlotLegend items={pieLegend(plot)} />
	{:else if spec.category !== null}
		<PlotLegend items={plot.series} />
	{/if}
</div>
