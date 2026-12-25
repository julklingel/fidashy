<script lang="ts">
	import type { Table } from '#lib/api/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import type { RowSelection } from './rows-window.ts';
	import { describeRows, TableView } from './table-view.svelte.ts';
	import TableRows from './TableRows.svelte';

	interface Props {
		table: Table;
		selection: RowSelection;
		/** Keeps the filters that the user changed when the table changes. */
		filters: RowSelection['filters'];
	}

	/** Fills a window with some rows of a table. */
	let { table, selection, filters = $bindable() }: Props = $props();

	// The page creates a new one whenever the table changes, so the first values are the right ones.
	// svelte-ignore state_referenced_locally
	const view = new TableView(table.name, filters);

	$effect(() => {
		filters = view.filters;
	});
</script>

<header class="flex h-12 shrink-0 items-center gap-2 border-b px-3">
	<h1 class="max-w-2/3 shrink-0 truncate font-medium" title={selection.name}>{selection.name}</h1>
	<span class="min-w-0 truncate text-xs text-muted-foreground tabular-nums">
		{describeRows(view, table)} in {table.name}
	</span>
	{#if view.busy}<Spinner class="ml-auto text-muted-foreground" />{/if}
</header>
<TableRows {table} {view} />
