<script lang="ts">
	import type { Table } from '#lib/api/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import TableMenu from '#lib/features/catalog/TableMenu.svelte';
	import { useCategories } from '#lib/features/categorize/categories.svelte.ts';
	import CategoryActions from '#lib/features/categorize/CategoryActions.svelte';
	import CategoryMenu from '#lib/features/categorize/CategoryMenu.svelte';
	import { CategoryEditing } from '#lib/features/categorize/editing.svelte.ts';
	import SimilarDialog from '#lib/features/categorize/SimilarDialog.svelte';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { quoted } from '#lib/format.ts';
	import { describeRows, TableView } from './table-view.svelte.ts';
	import TableRows from './TableRows.svelte';

	let { table }: { table: Table } = $props();

	// The page creates a new browser for every table, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const view = new TableView(table.name);

	const categories = useCategories();
	// svelte-ignore state_referenced_locally
	const editing = new CategoryEditing(table.name, view, useCatalog(), categories);
	const covered = $derived(categories.covers(table));
	const editable = $derived(categories.resultColumns(table));

	let list = $state<TableRows>();

	// The lists may arrive after the table.
	$effect(() => {
		if (covered) void editing.countOpen();
	});

	function showOpen() {
		const [column] = editable;
		if (column) void list?.filter([{ column, operator: 'isEmpty', values: [] }]);
	}

	const rows = $derived(describeRows(view, table));
	const detail = $derived(
		table.linked ? `${rows}, linked to ${quoted(table.linked.sources)}` : rows
	);
</script>

<PageHeader title={table.name} {detail}>
	{#snippet actions()}
		{#if view.busy}<Spinner class="text-muted-foreground" />{/if}
		<CategoryActions {table} {editing} onshowopen={showOpen} />
		<TableMenu {table} />
	{/snippet}
</PageHeader>

<TableRows
	bind:this={list}
	{table}
	{view}
	{editable}
	onedit={(index, cell) => editing.choose(index, cell)}
/>
<CategoryMenu {editing} />
{#if editing.proposal}
	<SimilarDialog {editing} proposal={editing.proposal} />
{/if}
