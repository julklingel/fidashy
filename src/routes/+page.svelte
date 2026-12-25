<script lang="ts">
	import LayoutGridIcon from '@lucide/svelte/icons/layout-grid';
	import Link2Icon from '@lucide/svelte/icons/link-2';
	import { toast } from 'svelte-sonner';
	import { resolve } from '$app/paths';
	import { messageOf } from '#lib/api/index.ts';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import StructureCanvas from '#lib/features/structure/StructureCanvas.svelte';
	import { count } from '#lib/format.ts';

	const catalog = useCatalog();

	let search = $state('');

	const term = $derived(search.trim().toLowerCase());
	const found = $derived.by(() => {
		if (!term) return catalog.tables;
		return catalog.tables.filter(
			(table) =>
				table.name.toLowerCase().includes(term) ||
				table.columns.some((column) => column.name.toLowerCase().includes(term))
		);
	});

	async function tidyUp() {
		try {
			await catalog.resetPositions();
		} catch (error) {
			toast.error(messageOf(error));
		}
	}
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
			<Button
				variant="outline"
				disabled={!catalog.tables.some((table) => table.position)}
				onclick={tidyUp}
			>
				Tidy up
			</Button>
			<Button variant="outline" href={resolve('/link')}>
				<Link2Icon data-icon="inline-start" /> Link tables
			</Button>
		{/if}
	{/snippet}
</PageHeader>

{#if catalog.error}
	<Alert.Root variant="destructive" class="m-4 w-auto">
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
	<StructureCanvas tables={found} filtered={term !== ''} />
{/if}
