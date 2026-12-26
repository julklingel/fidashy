<script lang="ts">
	import type { ChartState } from 'layerchart';
	import { onDestroy } from 'svelte';
	import type { ChartData, ChartSpec } from '#lib/api/index.ts';
	import * as Chart from '#lib/components/ui/chart/index.ts';
	import { cn } from '#lib/utils.ts';
	import AreaPlot from './AreaPlot.svelte';
	import BarPlot from './BarPlot.svelte';
	import { describePoint, pointRows, type PointRef, type PointRows } from './drill.ts';
	import LinePlot from './LinePlot.svelte';
	import MatrixTable from './MatrixTable.svelte';
	import PiePlot from './PiePlot.svelte';
	import { arrangeLike, pieLegend, ringLegend, toPlot } from './plot.ts';
	import PlotLegend from './PlotLegend.svelte';
	import PointMenu from './PointMenu.svelte';
	import RadialPlot from './RadialPlot.svelte';
	import { describeSpec, describeValue, isAdditive, withFilters } from './spec.ts';

	interface Props {
		spec: ChartSpec;
		data: ChartData;
		/** The chart with all of its rows, if `data` has only some of them. */
		base?: ChartData;
		/** Offers to show the rows with these filters, which include those of the chart. */
		ondrill?: (rows: PointRows) => void;
		/** A click on a point. */
		onpick?: (rows: PointRows) => void;
		/** The pointer is on another point, or on none. */
		onhover?: (rows: PointRows | null) => void;
	}

	let { spec, data: unordered, base = unordered, ondrill, onpick, onhover }: Props = $props();

	let drawing = $state<{ pointAt: (event: MouseEvent) => PointRef | null }>();
	let chart = $state<ChartState>();
	let hovered = $state.raw<PointRef | null>(null);

	const data = $derived(arrangeLike(unordered, base));
	const plot = $derived(toPlot(data, describeValue(spec), base));
	const config = $derived(
		Object.fromEntries(plot.series.map(({ key, label, color }) => [key, { label, color }]))
	);

	function locate(event: MouseEvent): PointRef | null {
		const point = drawing?.pointAt(event) ?? null;
		if (!point) return null;
		const series = spec.category === null ? null : point.series;
		// The sum of everything limits nothing.
		return point.point === null && series === null ? null : { ...point, series };
	}

	function locateForMenu(event: MouseEvent): PointRef | null {
		const point = locate(event);
		// It would cover the menu.
		chart?.tooltip.hide();
		return point;
	}

	function hover(point: PointRef | null) {
		if (
			point?.point === hovered?.point &&
			point?.series === hovered?.series &&
			point?.detail === hovered?.detail
		)
			return;
		hovered = point;
		onhover?.(point && pointRows(spec, data, point));
	}

	function pick(event: MouseEvent) {
		// Buttons in a matrix sort and open it.
		if ((event.target as Element).closest('button')) return;
		const point = locate(event);
		if (point) onpick?.(pointRows(spec, data, point));
	}

	function drill(point: PointRef) {
		const { name, filters } = pointRows(spec, data, point);
		ondrill?.({ name, filters: withFilters(spec, filters).filters });
	}

	onDestroy(() => hover(null));
</script>

<div
	class={cn('flex size-full min-h-0 flex-col gap-2', onpick && hovered && 'cursor-pointer')}
	role="presentation"
	onpointermove={onhover && ((event) => hover(locate(event)))}
	onpointerleave={() => hover(null)}
	onclick={onpick && pick}
>
	{#if ondrill}
		<PointMenu
			locate={locateForMenu}
			describe={(point) => describePoint(spec, data, point)}
			onpick={drill}
		>
			{@render drawn()}
		</PointMenu>
	{:else}
		<div class="min-h-0 w-full flex-1">{@render drawn()}</div>
	{/if}
	{#if spec.kind === 'pie'}
		<PlotLegend items={pieLegend(plot)} />
	{:else if spec.kind === 'radial'}
		<PlotLegend items={ringLegend(plot)} />
	{:else if spec.category !== null && spec.kind !== 'matrix'}
		<PlotLegend items={plot.series} />
	{/if}
</div>

{#snippet drawn()}
	{#if spec.kind === 'matrix'}
		<MatrixTable bind:this={drawing} {spec} {data} />
	{:else}
		<Chart.Container
			{config}
			class="aspect-auto size-full"
			role="img"
			aria-label={describeSpec(spec)}
		>
			{#if spec.kind === 'pie'}
				<PiePlot bind:this={drawing} bind:chart {plot} />
			{:else if spec.kind === 'radial'}
				<RadialPlot bind:this={drawing} bind:chart {plot} />
			{:else if spec.kind === 'line'}
				<LinePlot bind:this={drawing} bind:chart {plot} axis={data.axis} />
			{:else if spec.kind === 'area'}
				<AreaPlot
					bind:this={drawing}
					bind:chart
					{plot}
					axis={data.axis}
					stacked={isAdditive(spec)}
				/>
			{:else}
				<BarPlot
					bind:this={drawing}
					bind:chart
					{plot}
					stacked={isAdditive(spec)}
					horizontal={spec.kind === 'horizontalBar'}
				/>
			{/if}
		</Chart.Container>
	{/if}
{/snippet}
