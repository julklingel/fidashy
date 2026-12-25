<script lang="ts">
	import { PieChart } from 'layerchart';
	import type { Plot } from './plot.ts';
	import PlotTooltip from './PlotTooltip.svelte';

	let { plot }: { plot: Plot } = $props();

	const names = $derived(new Map(plot.rows.map((row) => [row.key, row.label])));
</script>

<PieChart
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
