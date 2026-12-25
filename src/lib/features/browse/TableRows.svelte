<script lang="ts">
	import { onDestroy } from 'svelte';
	import type { Filter, Sort, Table } from '#lib/api/index.ts';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import FilterBar from '#lib/features/filter/FilterBar.svelte';
	import DataGrid from './DataGrid.svelte';
	import type { TableView } from './table-view.svelte.ts';

	interface Props {
		table: Table;
		/** Opened and closed here. */
		view: TableView;
		/** Passed on to the grid. */
		editable?: ReadonlySet<string>;
		onedit?: (index: number, cell: HTMLElement) => void;
	}

	/** The rows of a table, with its filters above. */
	let { table, view, editable, onedit }: Props = $props();

	let grid = $state<DataGrid>();

	// Whoever shows this creates a new one for every view, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	void view.open();
	onDestroy(() => view.close());

	async function sort(next: Sort | null) {
		if (await view.open(next)) grid?.scrollToTop();
	}

	export async function filter(next: Filter[]): Promise<string | null> {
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

<div class="flex shrink-0 items-center border-b px-3 py-2">
	<FilterBar {table} filters={view.filters} onchange={filter} />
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
	<DataGrid bind:this={grid} {view} columns={table.columns} onsort={sort} {editable} {onedit} />
{/if}
