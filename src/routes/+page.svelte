<script lang="ts">
	import LayoutGridIcon from '@lucide/svelte/icons/layout-grid';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import NewStructure from '#lib/features/structure/NewStructure.svelte';
	import { lastOpen, structureLink } from '#lib/features/structure/open.ts';
	import { useStructures } from '#lib/features/structure/structures.svelte.ts';

	/** Opens the last structure. There is only something to see here if there is none. */
	const catalog = useCatalog();
	const structures = useStructures();
	const error = $derived(catalog.error ?? structures.error);
	const loaded = $derived(catalog.loaded && structures.loaded);

	let creating = $state(false);

	$effect(() => {
		const structure = loaded && !error && lastOpen(structures.all);
		if (structure) void goto(structureLink(structure.id), { replace: true });
	});
</script>

<PageHeader title="Structures" />

{#if error}
	<Alert.Root variant="destructive" class="m-4 w-auto">
		<Alert.Title>The tables could not be loaded</Alert.Title>
		<Alert.Description>{error}</Alert.Description>
	</Alert.Root>
{:else if loaded && structures.all.length === 0}
	<Empty.Root class="h-full">
		<Empty.Header>
			<Empty.Media variant="icon"><LayoutGridIcon /></Empty.Media>
			{#if catalog.tables.length === 0}
				<Empty.Title>No tables yet</Empty.Title>
				<Empty.Description>
					Drop CSV files anywhere in this window, or choose them yourself.
				</Empty.Description>
			{:else}
				<Empty.Title>No structures yet</Empty.Title>
				<Empty.Description>
					A structure shows the tables that you choose, and the links between them.
				</Empty.Description>
			{/if}
		</Empty.Header>
		<Empty.Content>
			{#if catalog.tables.length === 0}
				<Button href={resolve('/import')}>Import CSV</Button>
			{:else}
				<Button onclick={() => (creating = true)}>New structure</Button>
			{/if}
		</Empty.Content>
	</Empty.Root>
{/if}

<NewStructure bind:open={creating} />
