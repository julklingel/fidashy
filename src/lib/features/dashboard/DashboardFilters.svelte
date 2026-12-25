<script lang="ts">
	import type { Filter } from '#lib/api/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import TableIcon from '#lib/features/catalog/TableIcon.svelte';
	import FilterBar from '#lib/features/filter/FilterBar.svelte';
	import type { Board } from './board.svelte.ts';

	let { board }: { board: Board } = $props();

	const catalog = useCatalog();
	/** Only tables that a chart shows, or that are still filtered from before. */
	const tables = $derived(
		catalog.tables.filter(
			({ name }) =>
				board.filtersOf(name).length > 0 || board.charts.some(({ spec }) => spec.table === name)
		)
	);

	const change = (table: string) => (filters: Filter[]) => board.setFilters(table, filters);
</script>

{#if tables.length > 0}
	<div
		class="flex shrink-0 flex-wrap items-center gap-x-6 gap-y-2 border-b px-4 py-2"
		role="group"
		aria-label="Filters for all charts"
	>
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
