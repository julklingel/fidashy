<script lang="ts">
	import { scaleLinear, scalePoint, scaleUtc } from 'd3-scale';
	import { LineChart, type ChartState } from 'layerchart';
	import type { ChartAxis } from '#lib/api/index.ts';
	import { nearestLine, type PointRef } from './drill.ts';
	import { formatTick } from './labels.ts';
	import { PADDING, VALUE_TICKS, type Plot, type PlotRow } from './plot.ts';
	import PlotTooltip from './PlotTooltip.svelte';
	import { underPointer } from './pointer.ts';

	interface Props {
		plot: Plot;
		axis: ChartAxis;
		chart?: ChartState;
	}

	let { plot, axis, chart = $bindable() }: Props = $props();

	// Numbers and dates keep their distances. Names are spread evenly.
	const scale = $derived(
		axis.type === 'names' ? scalePoint() : axis.type === 'time' ? scaleUtc() : scaleLinear()
	);
	const x = $derived((row: PlotRow) => (axis.type === 'names' ? row.key : row.position));

	/** `Date` objects of the same time are different keys, so times are looked up as numbers. */
	const keyOf = (x: unknown) => (x instanceof Date ? x.getTime() : x);
	const rows = $derived(new Map(plot.rows.map((row) => [keyOf(x(row)), row])));

	export function pointAt(event: MouseEvent): PointRef | null {
		const hit = underPointer(chart, event);
		if (!hit) return null;
		const series = nearestLine(hit.row, plot.series.length, hit.value);
		return { point: Number(hit.row.key), series };
	}
</script>

<LineChart
	bind:context={chart}
	data={plot.rows}
	padding={PADDING}
	{x}
	xScale={scale}
	series={plot.series}
	yNice
	points={plot.rows.length === 1}
	props={{
		spline: { strokeWidth: 2, defined: (row: { y: unknown }) => row.y !== null },
		highlight: { points: { r: 4 } },
		tooltip: { context: { mode: 'bisect-x' } },
		xAxis: {
			// Only the marks at the start of a period have a name.
			ticks: () => plot.rows.map((row) => x(row)),
			format: (value: unknown) => rows.get(keyOf(value))?.tick ?? '',
			tickOcclusion: true
		},
		grid: { yTicks: VALUE_TICKS },
		yAxis: { format: formatTick, ticks: VALUE_TICKS }
	}}
>
	{#snippet tooltip()}
		<PlotTooltip label={(value) => rows.get(keyOf(value))?.label ?? ''} />
	{/snippet}
</LineChart>
