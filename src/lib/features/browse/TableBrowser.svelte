<script lang="ts">
	import type { Table } from '#lib/api/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import TableMenu from '#lib/features/catalog/TableMenu.svelte';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { quoted } from '#lib/format.ts';
	import { describeRows, TableView } from './table-view.svelte.ts';
	import TableRows from './TableRows.svelte';

	let { table }: { table: Table } = $props();

	// The page creates a new browser for every table, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const view = new TableView(table.name);

	const rows = $derived(describeRows(view, table));
	const detail = $derived(
		table.linked ? `${rows}, linked to ${quoted(table.linked.sources)}` : rows
	);
</script>

<PageHeader title={table.name} {detail}>
	{#snippet actions()}
		{#if view.busy}<Spinner class="text-muted-foreground" />{/if}
		<TableMenu {table} />
	{/snippet}
</PageHeader>

<TableRows {table} {view} />
