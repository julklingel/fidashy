<script lang="ts">
	import ArrowDownIcon from '@lucide/svelte/icons/arrow-down';
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';
	import { onDestroy, untrack } from 'svelte';
	import type { ChartData, ChartSpec, Table as DataTable } from '#lib/api/index.ts';
	import * as Table from '#lib/components/ui/table/index.ts';
	import { TableView } from '#lib/features/browse/table-view.svelte.ts';
	import { edges, RowScroller } from '#lib/features/browse/virtual.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import { formatNumber } from '#lib/format.ts';
	import { cn } from '#lib/utils.ts';
	import { formatValue } from './labels.ts';
	import { aggregates, type NumberAggregate } from './spec.ts';

	interface Props {
		table: DataTable;
		spec: ChartSpec;
		/** The rows at the end. */
		data: ChartData;
	}

	/** The rows of a table, which are read as they scroll into view, with summaries below. */
	let { table, spec, data }: Props = $props();

	const ROW_HEIGHT = 28;
	const OVERSCAN = 6;
	/** Browsers cannot draw elements of any height. The summaries are about all rows anyway. */
	const MAX_ROWS = 100_000;
	const widths = { text: 120, integer: 80, decimal: 90, boolean: 80, date: 90, timestamp: 150 };

	// The parent creates a new one for every table, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const view = new TableView(table.name);
	onDestroy(() => view.close());

	let height = $state(0);
	let top = $state(0);

	const summaries = $derived(
		data.points.flatMap(({ x, values }) =>
			x.type === 'value' && x.value !== null
				? [
						{
							key: x.value,
							label: aggregates[x.value as NumberAggregate] ?? x.value,
							// There is no value without rows.
							texts: values.map((value) => (value === null ? '–' : formatValue(value)))
						}
					]
				: []
		)
	);
	const columns = $derived(
		spec.columns.flatMap(({ name }) => {
			const cell = table.columns.findIndex((column) => column.name === name);
			const column = table.columns[cell];
			if (!column) return [];
			const summary = data.series.findIndex(
				(label) => label.type === 'value' && label.value === name
			);
			// The numbers at the end are often the longest ones, and nobody should have to guess them.
			const longest = Math.max(0, ...summaries.map(({ texts }) => texts[summary]?.length ?? 0));
			const width = Math.max(
				widths[column.type],
				Math.min(240, name.length * 7 + 36),
				longest * 7.5 + 20
			);
			return [{ name, cell, summary, width, numeric: columnTypes[column.type].numeric }];
		})
	);
	const totalWidth = $derived(edges(columns.map(({ width }) => width)).at(-1) ?? 0);
	const rowCount = $derived(Math.min(view.rowCount, MAX_ROWS));
	const scroller = $derived(new RowScroller(rowCount, ROW_HEIGHT, height));
	const shown = $derived(scroller.visible(scroller.clamp(top), OVERSCAN));
	const indexes = $derived(
		Array.from({ length: Math.max(0, shown.end - shown.start) }, (_, index) => shown.start + index)
	);
	// Rows are read outside of Svelte. New data means that something in the database has changed.
	$effect(() => {
		void data;
		const { filters, columns } = spec;
		untrack(() => {
			const isSorted = columns.some(({ name }) => name === view.sort?.column);
			void view.open(isSorted ? view.sort : null, filters);
		});
	});
	$effect(() => view.show(shown));

	/** Cycles through ascending, descending and the original order. */
	function toggleSort(column: string) {
		const { sort } = view;
		if (sort?.column !== column) void view.open({ column, descending: false });
		else void view.open(sort.descending ? null : { column, descending: true });
	}
</script>

<!-- The table brings its own scroll area, whose events only arrive here while they are captured. -->
<div
	class={cn(
		'min-h-0 flex-1 transition-opacity *:data-[slot=table-container]:h-full *:data-[slot=table-container]:overflow-y-auto',
		view.busy && 'opacity-60 delay-200'
	)}
	bind:clientHeight={height}
	onscrollcapture={({ target }) => (top = (target as HTMLElement).scrollTop)}
	aria-busy={view.busy}
	data-selectable
>
	{#if view.error}
		<p class="py-8 text-center text-muted-foreground" role="alert">{view.error}</p>
	{:else}
		<Table.Root class="table-fixed" style="min-width: {totalWidth}px" aria-rowcount={view.rowCount}>
			<Table.Header class="sticky -top-px z-10 bg-card shadow-[0_1px_0_var(--border)]">
				<Table.Row class="hover:bg-transparent">
					{#each columns as { name, width, numeric } (name)}
						{const sorted = $derived(view.sort?.column === name ? view.sort : null)}
						<Table.Head
							class="h-7 p-0"
							style="width: {width}px"
							aria-sort={sorted ? (sorted.descending ? 'descending' : 'ascending') : 'none'}
						>
							<button
								type="button"
								class={cn(
									'flex size-full items-center gap-1 rounded-sm px-2 outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset',
									numeric && 'justify-end'
								)}
								title={name}
								onclick={() => toggleSort(name)}
							>
								<span class="truncate">{name}</span>
								{#if sorted}
									{const Arrow = $derived(sorted.descending ? ArrowDownIcon : ArrowUpIcon)}
									<Arrow class="size-3 shrink-0 text-primary" />
								{/if}
							</button>
						</Table.Head>
					{/each}
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{@render space(shown.start)}
				{#each indexes as index (index)}
					{const row = $derived(view.row(index))}
					<Table.Row style="height: {ROW_HEIGHT}px" aria-rowindex={index + 1}>
						{#each columns as { name, cell, numeric } (name)}
							{const value = $derived(row?.[cell])}
							<Table.Cell
								class={cn('truncate py-0', numeric && 'text-right tabular-nums')}
								title={value}
							>
								{#if value === null}
									<span class="text-muted-foreground/50">empty</span>
								{:else}
									{value}
								{/if}
							</Table.Cell>
						{/each}
					</Table.Row>
				{:else}
					{#if !view.busy}
						<Table.Row class="hover:bg-transparent">
							<Table.Cell
								class="py-6 text-center text-muted-foreground"
								colspan={Math.max(columns.length, 1)}
							>
								{spec.filters.length > 0 ? 'No row fits the filters.' : 'This table has no rows.'}
							</Table.Cell>
						</Table.Row>
					{/if}
				{/each}
				{@render space(rowCount - shown.end)}
			</Table.Body>
			{#if summaries.length > 0}
				<Table.Footer class="sticky -bottom-px bg-muted shadow-[0_-1px_0_var(--border)]">
					{#each summaries as { key, label, texts } (key)}
						<Table.Row>
							{#each columns as { name, summary }, index (name)}
								{const text = $derived(texts[summary] ?? '')}
								<!-- The names stay in place while the table scrolls sideways. -->
								<Table.Cell
									class={cn('py-1 tabular-nums', index === 0 && 'sticky left-0 z-10 bg-muted')}
								>
									<div class="flex justify-end gap-2">
										{#if index === 0}<span class="mr-auto text-muted-foreground">{label}</span>{/if}
										<span class="truncate" title={text}>{text}</span>
									</div>
								</Table.Cell>
							{/each}
						</Table.Row>
					{/each}
				</Table.Footer>
			{/if}
		</Table.Root>
	{/if}
</div>
{#if view.rowCount > MAX_ROWS}
	<p class="shrink-0 truncate text-center text-xs text-muted-foreground">
		Lists the first {formatNumber(MAX_ROWS)} of {formatNumber(view.rowCount)} rows.
		{#if summaries.length > 0}The rows at the end are about all of them.{/if}
	</p>
{/if}

<!-- Stands in for the rows that are not on screen. -->
{#snippet space(rows: number)}
	{#if rows > 0}
		<tr aria-hidden="true" style:height="{rows * ROW_HEIGHT}px"></tr>
	{/if}
{/snippet}
