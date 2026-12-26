<script lang="ts">
	import XIcon from '@lucide/svelte/icons/x';
	import type { Filter } from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Separator } from '#lib/components/ui/separator/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import TableIcon from '#lib/features/catalog/TableIcon.svelte';
	import FilterBar from '#lib/features/filter/FilterBar.svelte';
	import { timeColumns } from '#lib/features/filter/periods.ts';
	import PeriodSelect from '#lib/features/filter/PeriodSelect.svelte';
	import type { Board } from './board.svelte.ts';

	interface Props {
		board: Board;
		/** Reports a change that fails. */
		attempt: (change: Promise<void>) => void;
	}

	/** Limits all charts at once: to a period, and to the rows of a table that fit its filters. */
	let { board, attempt }: Props = $props();

	const catalog = useCatalog();
	/** Only tables that a chart shows, or that are still filtered from before. */
	const tables = $derived(
		catalog.tables.filter(
			({ name }) =>
				board.filtersOf(name).length > 0 || board.charts.some(({ spec }) => spec.table === name)
		)
	);
	const dated = $derived(tables.filter((table) => timeColumns(table).length > 0));

	const change = (table: string) => (filters: Filter[]) => board.setFilters(table, filters);
</script>

{#if tables.length > 0}
	<div
		class="flex shrink-0 flex-wrap items-center gap-x-6 gap-y-2 border-b px-4 py-2"
		role="group"
		aria-label="Filters for all charts"
	>
		{#if dated.length > 0}
			<div class="flex min-w-0 items-center gap-1">
				<PeriodSelect
					size="sm"
					value={board.slice.period}
					onchange={(period) => attempt(board.setSlice({ period }))}
				>
					<Separator />
					<Field.Group class="max-h-40 gap-2 overflow-y-auto">
						<Field.Description>
							Applies to these dates. Elements with dates of their own keep them.
						</Field.Description>
						{#each dated as table (table.name)}
							<Field.Field orientation="horizontal">
								<Field.Title class="min-w-0 flex-1">
									<span class="truncate" title={table.name}>{table.name}</span>
								</Field.Title>
								<div class="w-36 shrink-0">
									<ColumnSelect
										columns={timeColumns(table)}
										label="Dates of {table.name}"
										emptyLabel="Not limited"
										value={board.dateColumn(table)}
										onchange={(column) => attempt(board.setDateColumn(table.name, column))}
									/>
								</div>
							</Field.Field>
						{/each}
					</Field.Group>
				</PeriodSelect>
				{#if board.slice.period}
					<Button
						variant="ghost"
						size="sm"
						aria-label="Clear the dates"
						onclick={() => attempt(board.setSlice({ period: null }))}
					>
						<XIcon data-icon="inline-start" /> Clear
					</Button>
				{/if}
			</div>
		{/if}
		{#each tables as table (table.name)}
			<div class="flex min-w-0 items-center gap-2">
				<span class="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
					<TableIcon {table} class="size-3.5 shrink-0" />
					<span class="max-w-40 truncate" title={table.name}>{table.name}</span>
				</span>
				<FilterBar {table} filters={board.filtersOf(table.name)} onchange={change(table.name)} />
			</div>
		{/each}
	</div>
{/if}
