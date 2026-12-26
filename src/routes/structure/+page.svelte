<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { rememberOpen } from '#lib/features/structure/open.ts';
	import { useStructures } from '#lib/features/structure/structures.svelte.ts';
	import StructureView from '#lib/features/structure/StructureView.svelte';

	const catalog = useCatalog();
	const structures = useStructures();
	const structure = $derived(structures.get(page.url.searchParams.get('id')));

	$effect(() => {
		if (structure) rememberOpen(structure.id);
	});
</script>

{#if structure && catalog.loaded}
	{#key structure.id}
		<StructureView {structure} />
	{/key}
{:else if structures.loaded && catalog.loaded}
	<Empty.Root class="h-full">
		<Empty.Header>
			<Empty.Title>This structure does not exist</Empty.Title>
			<Empty.Description>{structures.error ?? 'It may have been deleted.'}</Empty.Description>
		</Empty.Header>
		<Empty.Content>
			<Button href={resolve('/')}>Go to structures</Button>
		</Empty.Content>
	</Empty.Root>
{/if}
