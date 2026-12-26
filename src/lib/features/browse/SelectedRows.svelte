<script lang="ts">
	import type { Table } from '#lib/api/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { reportChangedValues } from '#lib/features/catalog/changes.ts';
	import { useCategories } from '#lib/features/categorize/categories.svelte.ts';
	import CategoryEditor from '#lib/features/categorize/CategoryEditor.svelte';
	import { CategoryEditing } from '#lib/features/categorize/editing.svelte.ts';
	import type { RowSelection } from './rows-window.ts';
	import { describeRows, TableView } from './table-view.svelte.ts';
	import TableRows from './TableRows.svelte';

	interface Props {
		table: Table;
		selection: RowSelection;
		/** Keeps the filters that the user changed when the table changes. */
		filters: RowSelection['filters'];
	}

	/** Fills a window with some rows of a table. Their categories can be changed. */
	let { table, selection, filters = $bindable() }: Props = $props();

	// The page creates a new one whenever the table changes, so the first values are the right ones.
	// svelte-ignore state_referenced_locally
	const view = new TableView(table.name, filters);

	const categories = useCategories();
	// Changed rows stay where they are, even if they no longer fit the filters.
	// svelte-ignore state_referenced_locally
	const editing = new CategoryEditing(table.name, view, categories, () => {
		void reportChangedValues();
	});

	$effect(() => {
		filters = view.filters;
	});
</script>

<header class="flex h-12 shrink-0 items-center gap-2 border-b px-3">
	<h1 class="max-w-2/3 shrink-0 truncate font-medium" title={selection.name}>{selection.name}</h1>
	<span class="min-w-0 truncate text-xs text-muted-foreground tabular-nums">
		{describeRows(view, table)} in {table.name}
	</span>
	{#if editing.searching}
		<span class="ml-auto shrink-0 text-xs text-muted-foreground" role="status">
			Looking for similar rows…
		</span>
	{:else if view.busy}
		<Spinner class="ml-auto text-muted-foreground" />
	{/if}
</header>
<TableRows
	place="rows"
	{table}
	{view}
	editable={categories.resultColumns(table)}
	onedit={(index, cell) => editing.choose(index, cell)}
/>
<CategoryEditor {editing} />
