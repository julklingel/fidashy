<script lang="ts">
	import SquareFunctionIcon from '@lucide/svelte/icons/square-function';
	import { untrack } from 'svelte';
	import type { Table, TableColumn } from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as ContextMenu from '#lib/components/ui/context-menu/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import FormulaDialog from '#lib/features/calculate/FormulaDialog.svelte';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import TableMenu from '#lib/features/catalog/TableMenu.svelte';
	import { useCategories } from '#lib/features/categorize/categories.svelte.ts';
	import CategoryActions from '#lib/features/categorize/CategoryActions.svelte';
	import CategoryEditor from '#lib/features/categorize/CategoryEditor.svelte';
	import { CategoryEditing } from '#lib/features/categorize/editing.svelte.ts';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { ColumnActions } from '#lib/features/structure/column-actions.svelte.ts';
	import DeleteColumnDialog from '#lib/features/structure/DeleteColumnDialog.svelte';
	import { quoted } from '#lib/format.ts';
	import { toast } from 'svelte-sonner';
	import { insertColumn, placesOf } from './column-layout.ts';
	import { describeRows, TableView, type ViewStart } from './table-view.svelte.ts';
	import TableRows from './TableRows.svelte';

	interface Props {
		table: Table;
		start?: ViewStart | null;
		/** Called before the table changes, with how it should look when it is opened again. */
		onrestart: (start: ViewStart) => void;
	}

	let { table, start = null, onrestart }: Props = $props();

	// The page creates a new browser for every table, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const view = new TableView(table.name, start?.filters, start?.sort);

	const catalog = useCatalog();
	const categories = useCategories();
	const ai = useAi();
	// svelte-ignore state_referenced_locally
	const editing = new CategoryEditing(table.name, view, categories, () => catalog.valuesChanged());
	const covered = $derived(categories.covers(table));
	const editable = $derived(categories.resultColumns(table));

	let list = $state<TableRows>();

	const actions = new ColumnActions(catalog);
	/** The calculated column that is being written, and the column that a new one goes next to. */
	let formula = $state.raw<{ column: TableColumn | null; after: string | null } | null>(null);

	/** Closes the dialog and shows the table with the new or changed column. */
	async function showCalculated(name: string) {
		if (!formula) return;
		const { column, after } = formula;
		formula = null;
		if (!column) {
			const places = placesOf(table.columns, catalog.layoutOf(table));
			await list?.arrange(insertColumn(places, name, after));
		}
		const follow = (other: string) => (other === column?.name ? name : other);
		onrestart({
			sort: view.sort && { ...view.sort, column: follow(view.sort.column) },
			filters: view.filters.map((filter) => ({ ...filter, column: follow(filter.column) })),
			revealed: name
		});
		await catalog.refresh();
	}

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

{#snippet columnActions(column: TableColumn | null)}
	{#if column?.formula}
		<ContextMenu.Item onSelect={() => (formula = { column, after: null })}>
			Edit formula…
		</ContextMenu.Item>
		<ContextMenu.Item
			variant="destructive"
			disabled={table.columns.length === 1}
			onSelect={() => (actions.deleting = { table, column: column.name })}
		>
			Delete column…
		</ContextMenu.Item>
	{/if}
	<ContextMenu.Item onSelect={() => (formula = { column: null, after: column?.name ?? null })}>
		Add calculated column…
	</ContextMenu.Item>
{/snippet}

{#snippet tools()}
	<Button variant="outline" size="sm" onclick={() => (formula = { column: null, after: null })}>
		<SquareFunctionIcon data-icon="inline-start" /> Add calculated column
	</Button>
{/snippet}

<TableRows
	bind:this={list}
	arrangeable
	columnActions={table.linked ? undefined : columnActions}
	tools={table.linked ? undefined : tools}
	revealed={start?.revealed}
	{table}
	{view}
	{editable}
	onedit={(index, cell) => editing.choose(index, cell)}
/>
<CategoryEditor {editing} />
<DeleteColumnDialog {actions} />
{#if formula}
	<FormulaDialog
		{table}
		column={formula.column}
		onsaved={showCalculated}
		onclose={() => (formula = null)}
	/>
{/if}
