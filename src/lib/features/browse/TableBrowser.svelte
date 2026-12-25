<script lang="ts">
	import { onDestroy } from 'svelte';
	import type { Filter, Sort, Table } from '#lib/api/index.ts';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import TableMenu from '#lib/features/catalog/TableMenu.svelte';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { count, formatNumber, quoted } from '#lib/format.ts';
	import DataGrid from './DataGrid.svelte';
	import FilterBar from '#lib/features/filter/FilterBar.svelte';
	import { TableView } from './table-view.svelte.ts';

	let { table }: { table: Table } = $props();

	// The page creates a new browser for every table, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const view = new TableView(table.name);
	let grid = $state<DataGrid>();

	const rows = $derived(
		view.filters.length > 0
			? `${formatNumber(view.rowCount)} of ${count(table.rowCount, 'row')}`
			: count(table.rowCount, 'row')
	);
	const detail = $derived(
		table.linked ? `${rows}, linked to ${quoted(table.linked.sources)}` : rows
	);

	void view.open();
	onDestroy(() => view.close());

	async function sort(next: Sort | null) {
		if (await view.open(next)) grid?.scrollToTop();
	}

	async function filter(next: Filter[]): Promise<string | null> {
		if (!(await view.open(view.sort, next))) {
			// The filter form shows this error next to the value that caused it.
			const { error } = view;
			view.error = null;
			return error;
		}
		grid?.scrollToTop();
		return null;
	}
</script>

<PageHeader title={table.name} {detail}>
	{#snippet actions()}
		{#if view.busy}<Spinner class="text-muted-foreground" />{/if}
		<TableMenu {table} />
	{/snippet}
</PageHeader>

<div class="flex shrink-0 items-center border-b px-3 py-2">
	<FilterBar columns={table.columns} filters={view.filters} onchange={filter} />
</div>

{#if view.error}
	<Alert.Root variant="destructive" class="m-3 w-auto">
		<Alert.Title>The rows could not be loaded</Alert.Title>
		<Alert.Description>{view.error}</Alert.Description>
	</Alert.Root>
{/if}

{#if view.rowCount === 0 && !view.busy}
	<p class="py-16 text-center text-muted-foreground">
		{view.filters.length > 0 ? 'No row fits these filters.' : 'This table has no rows.'}
	</p>
{:else}
	<DataGrid bind:this={grid} {view} columns={table.columns} onsort={sort} />
{/if}
