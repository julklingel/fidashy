<script lang="ts">
	import { PieChart, type ChartState } from 'layerchart';
	import type { PointRef } from './drill.ts';
	import type { Plot } from './plot.ts';
	import PlotTooltip from './PlotTooltip.svelte';
	import { underPointer } from './pointer.ts';

	let { plot, chart = $bindable() }: { plot: Plot; chart?: ChartState } = $props();

	const names = $derived(new Map(plot.rows.map((row) => [row.key, row.label])));

	export function pointAt(event: MouseEvent): PointRef | null {
		const hit = underPointer(chart, event);
		return hit && { point: Number(hit.row.key), series: null };
	}
</script>

<PieChart
	bind:context={chart}
	data={plot.rows}
	key="key"
	label="label"
	value="s0"
	c="color"
	cRange={plot.rows.map((row) => row.color)}
	props={{ pie: { sort: null }, arc: { stroke: 'var(--card)', strokeWidth: 2 } }}
>
	{#snippet tooltip()}
		<PlotTooltip {names} />
	{/snippet}
</PieChart>
