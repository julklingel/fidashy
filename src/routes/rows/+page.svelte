<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { selectionOf } from '#lib/features/browse/rows-window.ts';
	import SelectedRows from '#lib/features/browse/SelectedRows.svelte';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { onChanges } from '#lib/features/catalog/changes.ts';
	import { Categories, provideCategories } from '#lib/features/categorize/categories.svelte.ts';
	import { skipSplash } from '#lib/features/shell/splash.ts';

	/** A window of its own, without the sidebar. `openRowsWindow` opens it. */
	const catalog = useCatalog();
	const categories = provideCategories(new Categories());
	const selection = selectionOf(page.url.searchParams);
	const table = $derived(catalog.get(selection.table));
	let filters = $state.raw(selection.filters);

	function refresh() {
		void catalog.refresh();
		void categories.refresh();
	}

	onMount(() => {
		skipSplash();
		refresh();
		return onChanges(refresh);
	});
</script>

<main class="flex h-svh min-w-0 flex-col">
	{#if table}
		{#key table}
			<SelectedRows {table} {selection} bind:filters />
		{/key}
	{:else if catalog.loaded}
		<Empty.Root class="h-full">
			<Empty.Header>
				<Empty.Title>This table does not exist</Empty.Title>
				<Empty.Description>It may have been renamed or deleted.</Empty.Description>
			</Empty.Header>
		</Empty.Root>
	{/if}
</main>
