<script lang="ts">
	import { onDestroy, tick, type Snippet } from 'svelte';
	import { toast } from 'svelte-sonner';
	import {
		messageOf,
		type ColumnPlace,
		type Filter,
		type LayoutPlace,
		type Sort,
		type Table,
		type TableColumn
	} from '#lib/api/index.ts';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import ColumnsMenu from '#lib/features/catalog/ColumnsMenu.svelte';
	import FilterBar from '#lib/features/filter/FilterBar.svelte';
	import {
		moveColumn,
		placesOf,
		setHidden,
		shownColumns,
		showOnly,
		type Direction
	} from './column-layout.ts';
	import DataGrid from './DataGrid.svelte';
	import HeaderMenu from './HeaderMenu.svelte';
	import HiddenColumns from './HiddenColumns.svelte';
	import type { TableView } from './table-view.svelte.ts';

	interface Props {
		table: Table;
		/** Opened and closed here. */
		view: TableView;
		/** Passed on to the grid. */
		editable?: ReadonlySet<string>;
		onedit?: (index: number, cell: HTMLElement) => void;
		/** Which arrangement of the columns the user sees and changes. */
		place?: LayoutPlace;
		/** More items for the menu of a column, or `null` for a click next to the columns. */
		columnActions?: Snippet<[TableColumn | null]>;
		/** More buttons next to the filters. */
		tools?: Snippet;
		/** A column that should be on screen at the start. */
		revealed?: string | null;
	}

	/** The rows of a table, with its filters above. */
	let {
		table,
		view,
		editable,
		onedit,
		place = 'table',
		columnActions,
		tools,
		revealed = null
	}: Props = $props();

	const catalog = useCatalog();
	const places = $derived(placesOf(table.columns, catalog.layoutOf(table, place)));
	const shown = $derived(shownColumns(table.columns, places));
	const names = $derived(places.map(({ column }) => column));
	const hidden = $derived(places.filter(({ hidden }) => hidden).map(({ column }) => column));

	let grid = $state<DataGrid>();

	// Whoever shows this creates a new one for every view, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	void view.open().then(() => {
		if (revealed) void reveal(revealed);
	});
	onDestroy(() => view.close());

	async function sort(next: Sort | null) {
		if (await view.open(next)) grid?.scrollToTop();
	}

	async function reveal(column: string) {
		await tick();
		grid?.reveal(column);
	}

	export async function arrange(next: ColumnPlace[], column?: string) {
		const saving = catalog.saveLayout(table, next, place);
		if (column) void reveal(column);
		try {
			await saving;
		} catch (error) {
			toast.error(messageOf(error));
		}
	}

	const move = (column: string, to: Direction) => arrange(moveColumn(places, column, to), column);
	const hide = (column: string) => arrange(setHidden(places, [column], true));
	const show = (columns: string[]) => arrange(setHidden(places, columns, false), columns[0]);

	function choose(columns: string[]) {
		const added = columns.find((name) => hidden.includes(name));
		return arrange(showOnly(places, columns), added);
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

{#snippet headerMenu(target: string | null)}
	<HeaderMenu
		column={table.columns.find(({ name }) => name === target) ?? null}
		shown={shown.map(({ name }) => name)}
		{hidden}
		actions={columnActions}
		onmove={move}
		onhide={hide}
		onshow={show}
	/>
{/snippet}

<div class="flex shrink-0 items-start gap-3 border-b px-3 py-2">
	<FilterBar {table} filters={view.filters} onchange={filter} />
	<div class="ml-auto flex shrink-0 items-center gap-1.5">
		{#if place === 'rows'}
			<ColumnsMenu
				choices={shownColumns(table.columns, showOnly(places, names))}
				chosen={shown.map(({ name }) => name)}
				note="Only for rows behind a chart. The table stays as it is."
				onchange={choose}
			/>
		{:else if hidden.length > 0}
			<HiddenColumns {hidden} onshow={show} />
		{/if}
		{@render tools?.()}
	</div>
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
	<DataGrid
		bind:this={grid}
		{view}
		columns={shown}
		onsort={sort}
		{editable}
		{onedit}
		{headerMenu}
	/>
{/if}
