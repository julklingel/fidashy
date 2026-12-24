<script lang="ts">
	import LayoutGridIcon from '@lucide/svelte/icons/layout-grid';
	import { resolve } from '$app/paths';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { sharedColumns } from '#lib/features/catalog/links.ts';
	import TableCard from '#lib/features/catalog/TableCard.svelte';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { count } from '#lib/format.ts';

	const catalog = useCatalog();

	let search = $state('');
	let highlighted = $state<string | null>(null);

	const shared = $derived(sharedColumns(catalog.tables));
	const found = $derived.by(() => {
		const term = search.trim().toLowerCase();
		if (!term) return catalog.tables;
		return catalog.tables.filter(
			(table) =>
				table.name.toLowerCase().includes(term) ||
				table.columns.some((column) => column.name.toLowerCase().includes(term))
		);
	});
</script>

<PageHeader
	title="Structure"
	detail={catalog.tables.length > 0 ? count(catalog.tables.length, 'table') : undefined}
>
	{#snippet actions()}
		{#if catalog.tables.length > 0}
			<Input
				type="search"
				class="w-56"
				placeholder="Find a table or column"
				aria-label="Find a table or column"
				bind:value={search}
			/>
		{/if}
	{/snippet}
</PageHeader>

<div class="min-h-0 flex-1 overflow-y-auto p-4">
	{#if catalog.error}
		<Alert.Root variant="destructive">
			<Alert.Title>The tables could not be loaded</Alert.Title>
			<Alert.Description>{catalog.error}</Alert.Description>
		</Alert.Root>
	{:else if catalog.loaded && catalog.tables.length === 0}
		<Empty.Root class="h-full">
			<Empty.Header>
				<Empty.Media variant="icon"><LayoutGridIcon /></Empty.Media>
				<Empty.Title>No tables yet</Empty.Title>
				<Empty.Description>
					Drop CSV files anywhere in this window, or choose them yourself.
				</Empty.Description>
			</Empty.Header>
			<Empty.Content>
				<Button href={resolve('/import')}>Import CSV</Button>
			</Empty.Content>
		</Empty.Root>
	{:else if found.length === 0 && catalog.loaded}
		<p class="py-16 text-center text-muted-foreground">
			No table or column contains “{search.trim()}”.
		</p>
	{:else}
		<div class="grid grid-cols-[repeat(auto-fill,minmax(18rem,1fr))] items-start gap-4">
			{#each found as table (table.name)}
				<TableCard {table} {shared} {highlighted} onhighlight={(name) => (highlighted = name)} />
			{/each}
		</div>
	{/if}
</div>
