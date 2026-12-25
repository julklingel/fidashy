<script lang="ts">
	import { untrack } from 'svelte';
	import type { Table } from '#lib/api/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import TableMenu from '#lib/features/catalog/TableMenu.svelte';
	import { useCategories } from '#lib/features/categorize/categories.svelte.ts';
	import CategoryActions from '#lib/features/categorize/CategoryActions.svelte';
	import CategoryEditor from '#lib/features/categorize/CategoryEditor.svelte';
	import { CategoryEditing } from '#lib/features/categorize/editing.svelte.ts';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { quoted } from '#lib/format.ts';
	import { toast } from 'svelte-sonner';
	import { describeRows, TableView } from './table-view.svelte.ts';
	import TableRows from './TableRows.svelte';

	let { table }: { table: Table } = $props();

	// The page creates a new browser for every table, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const view = new TableView(table.name);

	const catalog = useCatalog();
	const categories = useCategories();
	const ai = useAi();
	// svelte-ignore state_referenced_locally
	const editing = new CategoryEditing(table.name, view, categories, () => catalog.valuesChanged());
	const covered = $derived(categories.covers(table));
	const editable = $derived(categories.resultColumns(table));

	let list = $state<TableRows>();

	// The lists may arrive after the table.
	$effect(() => {
		if (covered) void editing.countOpen();
	});

	// Rows appear while the AI model is still at work.
	$effect(() => {
		if (ai.version > 0) void untrack(() => covered && editing.refresh());
	});

	// Another window has changed categories.
	$effect(() => {
		if (catalog.version > 0 && catalog.changedBy !== null) void untrack(() => editing.refresh());
	});

	function showUnsure() {
		const [column] = categories.originColumns(table);
		if (column) void list?.filter([{ column, operator: 'equals', values: ['Check'] }]);
		else toast.info('This linked table does not show who chose a category.');
	}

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
		<CategoryActions {table} {editing} onshowopen={showOpen} onshowunsure={showUnsure} />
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
<CategoryEditor {editing} />
