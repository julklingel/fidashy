<script lang="ts">
	import ArrowDownIcon from '@lucide/svelte/icons/arrow-down';
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';
	import type { ChartData, ChartSpec } from '#lib/api/index.ts';
	import * as Table from '#lib/components/ui/table/index.ts';
	import { RowScroller } from '#lib/features/browse/virtual.ts';
	import { cn } from '#lib/utils.ts';
	import type { PointRef } from './drill.ts';
	import { formatLabel, formatValue } from './labels.ts';
	import { sortedRows, type MatrixSort } from './matrix.ts';
	import { aggregates, describeSpec, describeValue, isAdditive } from './spec.ts';

	let { spec, data }: { spec: ChartSpec; data: ChartData } = $props();

	const ROW_HEIGHT = 28;
	const OVERSCAN = 6;

	let height = $state(0);
	let top = $state(0);
	let sort = $state.raw<MatrixSort | null>(null);

	const text = (value: number | null | undefined) => (value == null ? '' : formatValue(value));
	/** The combined value of averages is an average as well, and no total. */
	const totalName = $derived(
		isAdditive(spec) || spec.aggregate === 'count' ? 'Total' : aggregates[spec.aggregate]
	);
	const rows = $derived(
		data.points.map(({ x, values }, point) => ({
			point,
			name: formatLabel(x, data.axis),
			texts: values.map(text),
			total: text(data.totals?.points[point])
		}))
	);
	// Without categories, the total of a row would repeat its only value.
	const hasTotalColumn = $derived(data.totals !== null && spec.category !== null);
	const fit = (texts: string[], min: number, max: number) =>
		Math.min(max, Math.max(min, ...texts.map(({ length }) => length * 7.2 + 20)));
	const columns = $derived([
		...data.series.map((label, series) => {
			const name =
				spec.category === null ? describeValue(spec) : formatLabel(label, data.seriesAxis);
			const total = text(data.totals?.series[series]);
			const texts = rows.map(({ texts }) => texts[series] ?? '');
			return {
				series,
				name,
				total,
				width: Math.max(fit([name], 64, 180), fit([total, ...texts], 0, 240))
			};
		}),
		...(hasTotalColumn
			? [
					{
						series: null,
						name: totalName,
						total: text(data.totals?.all),
						width: fit(
							[totalName, text(data.totals?.all), ...rows.map(({ total }) => total)],
							64,
							240
						)
					}
				]
			: [])
	]);
	const nameWidth = $derived(fit([spec.x, ...rows.map(({ name }) => name)], 90, 200));
	const totalWidth = $derived(columns.reduce((sum, { width }) => sum + width, nameWidth));

	const order = $derived(sortedRows(data, sort));
	const scroller = $derived(new RowScroller(order.length, ROW_HEIGHT, height));
	const shown = $derived(scroller.visible(scroller.clamp(top), OVERSCAN));

	/** Cycles through descending, ascending and the original order. Names start with ascending. */
	function toggleSort(by: MatrixSort['by']) {
		const first = by !== 'name';
		if (sort?.by !== by) sort = { by, descending: first };
		else sort = sort.descending === first ? { by, descending: !first } : null;
	}

	export function pointAt({ target }: MouseEvent): PointRef | null {
		const cell = (target as Element | null)?.closest<HTMLElement>('[data-point]');
		if (!cell) return null;
		const { point, series } = cell.dataset;
		return { point: Number(point), series: series ? Number(series) : null };
	}
</script>

<!-- The table brings its own scroll area, whose events only arrive here while they are captured. -->
<div
	class="size-full min-h-0 *:data-[slot=table-container]:h-full *:data-[slot=table-container]:overflow-y-auto"
	bind:clientHeight={height}
	onscrollcapture={({ target }) => (top = (target as HTMLElement).scrollTop)}
	data-selectable
>
	<Table.Root
		class="table-fixed"
		style="min-width: {totalWidth}px"
		aria-label={describeSpec(spec)}
		aria-rowcount={order.length}
	>
		<Table.Header class="sticky -top-px z-20 bg-card shadow-[0_1px_0_var(--border)]">
			<Table.Row class="hover:bg-transparent">
				{@render head('name', spec.x, nameWidth)}
				{#each columns as { series, name, width } (series)}
					{@render head(series ?? 'total', name, width)}
				{/each}
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{@render space(shown.start)}
			{#each order.slice(shown.start, shown.end) as point (point)}
				{const row = $derived(rows[point])}
				{#if row}
					<Table.Row style="height: {ROW_HEIGHT}px">
						<Table.Head
							scope="row"
							class="sticky left-0 z-10 h-7 truncate bg-card font-normal"
							title={row.name}
							data-point={point}
						>
							{row.name}
						</Table.Head>
						{#each columns as { series } (series)}
							{const value = $derived(series === null ? row.total : row.texts[series])}
							<Table.Cell
								class={cn(
									'truncate py-0 text-right tabular-nums',
									series === null ? 'font-medium' : value && 'hover:bg-accent'
								)}
								title={value}
								data-point={value ? point : undefined}
								data-series={series}
							>
								{value}
							</Table.Cell>
						{/each}
					</Table.Row>
				{/if}
			{/each}
			{@render space(order.length - shown.end)}
		</Table.Body>
		{#if data.totals}
			<Table.Footer class="sticky -bottom-px z-20 bg-muted shadow-[0_-1px_0_var(--border)]">
				<Table.Row>
					<Table.Head scope="row" class="sticky left-0 z-10 h-7 bg-muted">{totalName}</Table.Head>
					{#each columns as { series, total } (series)}
						<Table.Cell class="truncate py-1 text-right tabular-nums" title={total}>
							{total}
						</Table.Cell>
					{/each}
				</Table.Row>
			</Table.Footer>
		{/if}
	</Table.Root>
</div>

{#snippet head(by: MatrixSort['by'], name: string, width: number)}
	{const sorted = $derived(sort?.by === by ? sort : null)}
	<Table.Head
		class={cn('h-7 p-0', by === 'name' && 'sticky left-0 z-10 bg-card')}
		style="width: {width}px"
		aria-sort={sorted ? (sorted.descending ? 'descending' : 'ascending') : 'none'}
	>
		<button
			type="button"
			class={cn(
				'flex size-full items-center gap-1 rounded-sm px-2 outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset',
				by !== 'name' && 'justify-end'
			)}
			title={name}
			onclick={() => toggleSort(by)}
		>
			<span class="truncate">{name}</span>
			{#if sorted}
				{const Arrow = $derived(sorted.descending ? ArrowDownIcon : ArrowUpIcon)}
				<Arrow class="size-3 shrink-0 text-primary" />
			{/if}
		</button>
	</Table.Head>
{/snippet}

<!-- Stands in for the rows that are not on screen. -->
{#snippet space(rows: number)}
	{#if rows > 0}
		<tr aria-hidden="true" style:height="{rows * ROW_HEIGHT}px"></tr>
	{/if}
{/snippet}
