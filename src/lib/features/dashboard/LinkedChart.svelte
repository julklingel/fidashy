<script lang="ts">
	import { toast } from 'svelte-sonner';
	import { messageOf, type Chart, type Filter } from '#lib/api/index.ts';
	import { openRowsWindow } from '#lib/features/browse/rows-window.ts';
	import ChartView from '#lib/features/chart/ChartView.svelte';
	import type { PointRows } from '#lib/features/chart/drill.ts';
	import { withFilters } from '#lib/features/chart/spec.ts';
	import { cn } from '#lib/utils.ts';

	interface Props {
		chart: Chart;
		/** Filters of the dashboard, in addition to those of the chart. */
		filters: Filter[];
		/** Rows behind points of other charts, to show only those. */
		focus: PointRows | null;
		/** The point of this chart that limits the others. */
		selected: PointRows | null;
		visible: boolean;
		/** The pointer is on another point, or on none. */
		onhover: (rows: PointRows | null) => void;
		onleave: () => void;
		/** A point was clicked. */
		onselect: (rows: PointRows) => void;
		/** The chart was clicked again. */
		onrelease: () => void;
	}

	/** A chart whose points limit the other charts of its dashboard. */
	let { chart, filters, focus, selected, visible, onhover, onleave, onselect, onrelease }: Props =
		$props();

	const spec = $derived(withFilters(chart.spec, filters));

	function showRows(rows: PointRows) {
		openRowsWindow({ ...rows, table: chart.spec.table }).catch((error) =>
			toast.error(messageOf(error))
		);
	}

	/** Whether the main button went down on the chart, and did not open its menu. */
	let pressed = false;

	/** Decides about a click before the chart gets it. */
	function click(event: MouseEvent) {
		// Buttons inside, such as those that sort a table, do their own thing.
		if ((event.target as Element).closest('button')) return;
		// Some systems also report a click at the end of a right click.
		if (pressed && !selected) return;
		event.stopPropagation();
		// Anywhere in a selected chart, a click undoes the selection.
		if (pressed) onrelease();
	}
</script>

<div
	class={cn('size-full', selected && 'cursor-pointer')}
	role="presentation"
	onpointerleave={onleave}
	onmousedowncapture={({ button }) => (pressed = button === 0)}
	oncontextmenucapture={() => (pressed = false)}
	onclickcapture={click}
>
	<ChartView
		{spec}
		{visible}
		focus={focus?.filters}
		ondrill={showRows}
		onpick={onselect}
		{onhover}
	/>
</div>
