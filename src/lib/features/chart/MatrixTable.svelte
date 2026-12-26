<script lang="ts">
	import ArrowDownIcon from '@lucide/svelte/icons/arrow-down';
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import ChevronsDownUpIcon from '@lucide/svelte/icons/chevrons-down-up';
	import ChevronsUpDownIcon from '@lucide/svelte/icons/chevrons-up-down';
	import { SvelteSet } from 'svelte/reactivity';
	import type { ChartData, ChartSpec } from '#lib/api/index.ts';
	import * as Table from '#lib/components/ui/table/index.ts';
	import { RowScroller } from '#lib/features/browse/virtual.ts';
	import { cn } from '#lib/utils.ts';
	import type { PointRef } from './drill.ts';
	import { formatLabel, formatValue } from './labels.ts';
	import { matrixRows, rowKey, type MatrixRow, type MatrixSort } from './matrix.ts';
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
	// Without categories, the total of a row would repeat its only value.
	const hasTotalColumn = $derived(data.totals !== null && spec.category !== null);
	const hasGroups = $derived(spec.detail !== null);
	/** The rows that are open, by their names, so that they stay open when the data changes. */
	const open = new SvelteSet<string>();
	const allOpen = $derived(data.points.every(({ x }) => open.has(rowKey(x))));

	const fit = (longest: number, min: number, max: number) =>
		Math.min(max, Math.max(min, longest * 7.2 + 20));
	/** Room for the longest number, without writing out thousands of them. */
	function lengthOf(values: (number | null | undefined)[]) {
		let [low, high, decimals] = [0, 0, 0];
		for (const value of values) {
			if (value == null) continue;
			low = Math.min(low, value);
			high = Math.max(high, value);
			if (!Number.isInteger(value)) decimals = 3;
		}
		const whole = [low, high].map((value) => formatValue(Math.trunc(value)).length);
		return Math.max(...whole) + decimals;
	}
	const lines = $derived(data.points.flatMap((point) => [point, ...(point.details ?? [])]));
	const columns = $derived([
		...data.series.map((label, series) => {
			const name =
				spec.category === null ? describeValue(spec) : formatLabel(label, data.seriesAxis);
			const total = data.totals?.series[series];
			const longest = lengthOf([total, ...lines.map(({ values }) => values[series])]);
			return {
				series,
				name,
				total: text(total),
				width: Math.max(fit(name.length, 64, 180), fit(longest, 0, 240))
			};
		}),
		...(hasTotalColumn && data.totals
			? [
					{
						series: null,
						name: totalName,
						total: text(data.totals.all),
						width: Math.max(
							fit(totalName.length, 64, 180),
							fit(
								lengthOf([data.totals.all, ...data.totals.points, ...data.totals.details.flat()]),
								0,
								240
							)
						)
					}
				]
			: [])
	]);
	const INDENT = 20;
	const rowsName = $derived(
		hasGroups && spec.detail !== spec.x ? `${spec.x} / ${spec.detail}` : spec.x
	);
	const nameWidth = $derived.by(() => {
		let longest = rowsName.length;
		for (const { x, details = [] } of data.points) {
			longest = Math.max(longest, formatLabel(x, data.axis).length);
			for (const detail of details) {
				longest = Math.max(longest, formatLabel(detail.x, data.detailAxis).length);
			}
		}
		return fit(longest, 90, 200) + (hasGroups ? INDENT + 8 : 0);
	});
	const totalWidth = $derived(columns.reduce((sum, { width }) => sum + width, nameWidth));

	const order = $derived(matrixRows(data, sort, (label) => open.has(rowKey(label))));
	const scroller = $derived(new RowScroller(order.length, ROW_HEIGHT, height));
	const shown = $derived(scroller.visible(scroller.clamp(top), OVERSCAN));

	/** Cycles through descending, ascending and the original order. Names start with ascending. */
	function toggleSort(by: MatrixSort['by']) {
		const first = by !== 'name';
		if (sort?.by !== by) sort = { by, descending: first };
		else sort = sort.descending === first ? { by, descending: !first } : null;
	}

	/** The name and the values of a row. */
	function read({ point, detail }: MatrixRow) {
		const group = data.points[point];
		const line = detail === null ? group : group?.details?.[detail];
		return {
			name: line ? formatLabel(line.x, detail === null ? data.axis : data.detailAxis) : '',
			values: line?.values ?? [],
			total: detail === null ? data.totals?.points[point] : data.totals?.details[point]?.[detail],
			group: detail === null && group?.details ? rowKey(group.x) : null
		};
	}

	function toggle(key: string) {
		if (!open.delete(key)) open.add(key);
	}

	function toggleAll() {
		if (allOpen) open.clear();
		else for (const { x } of data.points) open.add(rowKey(x));
	}

	export function pointAt({ target }: MouseEvent): PointRef | null {
		// Headers and sums of columns have no point, as they stand for all rows.
		const cell = (target as Element | null)?.closest<HTMLElement>('[data-point], [data-series]');
		if (!cell) return null;
		const { point, series, detail } = cell.dataset;
		return {
			point: point ? Number(point) : null,
			series: series ? Number(series) : null,
			detail: detail ? Number(detail) : null
		};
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
				{@render head('name', rowsName, nameWidth)}
				{#each columns as { series, name, width } (series)}
					{@render head(series ?? 'total', name, width)}
				{/each}
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{@render space(shown.start)}
			{#each order.slice(shown.start, shown.end) as row (`${row.point}/${row.detail}`)}
				{const { point, detail } = $derived(row)}
				{const { name, values, total, group } = $derived(read(row))}
				{const isOpen = $derived(group !== null && open.has(group))}
				<Table.Row class="has-aria-expanded:bg-transparent" style="height: {ROW_HEIGHT}px">
					<Table.Head
						scope="row"
						class={cn(
							'sticky left-0 z-10 h-7 truncate bg-card font-normal',
							group !== null && 'p-0 font-medium',
							detail !== null && 'pl-8 text-muted-foreground'
						)}
						title={name}
						data-point={point}
						data-detail={detail}
					>
						{#if group !== null}
							<button
								type="button"
								class="flex size-full items-center gap-1.5 rounded-sm px-2 outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
								aria-expanded={isOpen}
								onclick={() => toggle(group)}
							>
								<ChevronRightIcon
									class={cn('size-3.5 shrink-0 transition-transform', isOpen && 'rotate-90')}
								/>
								<span class="truncate">{name}</span>
							</button>
						{:else}
							{name}
						{/if}
					</Table.Head>
					{#each columns as { series } (series)}
						{const value = $derived(text(series === null ? total : values[series]))}
						<Table.Cell
							class={cn(
								'truncate py-0 text-right tabular-nums',
								(series === null || group !== null) && 'font-medium',
								value && 'hover:bg-accent'
							)}
							title={value}
							data-point={value ? point : undefined}
							data-detail={detail}
							data-series={value ? series : undefined}
						>
							{value}
						</Table.Cell>
					{/each}
				</Table.Row>
			{/each}
			{@render space(order.length - shown.end)}
		</Table.Body>
		{#if data.totals}
			<Table.Footer class="sticky -bottom-px z-20 bg-muted shadow-[0_-1px_0_var(--border)]">
				<Table.Row>
					<Table.Head scope="row" class="sticky left-0 z-10 h-7 bg-muted">{totalName}</Table.Head>
					{#each columns as { series, total } (series)}
						<Table.Cell
							class={cn(
								'truncate py-1 text-right tabular-nums',
								series !== null && spec.category !== null && 'hover:bg-accent'
							)}
							title={total}
							data-series={series}
						>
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
		data-series={typeof by === 'number' ? by : undefined}
		aria-sort={sorted ? (sorted.descending ? 'descending' : 'ascending') : 'none'}
	>
		<div class="flex size-full">
			{#if by === 'name' && hasGroups}
				<button
					type="button"
					class="grid w-7 shrink-0 place-items-center rounded-sm outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
					aria-label={allOpen ? 'Close all rows' : 'Open all rows'}
					title={allOpen ? 'Close all rows' : 'Open all rows'}
					onclick={toggleAll}
				>
					{#if allOpen}
						<ChevronsDownUpIcon class="size-3.5" />
					{:else}
						<ChevronsUpDownIcon class="size-3.5" />
					{/if}
				</button>
			{/if}
			<button
				type="button"
				class={cn(
					'flex h-full min-w-0 flex-1 items-center gap-1 rounded-sm px-2 outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset',
					by !== 'name' && 'justify-end',
					by === 'name' && hasGroups && 'px-0.5'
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
		</div>
	</Table.Head>
{/snippet}

<!-- Stands in for the rows that are not on screen. -->
{#snippet space(rows: number)}
	{#if rows > 0}
		<tr aria-hidden="true" style:height="{rows * ROW_HEIGHT}px"></tr>
	{/if}
{/snippet}
