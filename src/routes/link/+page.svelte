<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import LinkEditor from '#lib/features/link/LinkEditor.svelte';

	const catalog = useCatalog();
	/** The linked table to change. Without one, the page creates a new one. */
	const name = $derived(page.url.searchParams.get('table'));
	const table = $derived(catalog.get(name));
</script>

{#if catalog.loaded}
	{#if name === null || table?.linked}
		{#key name}
			<LinkEditor {table} />
		{/key}
	{:else}
		<Empty.Root class="h-full">
			<Empty.Header>
				<Empty.Title>This linked table does not exist</Empty.Title>
				<Empty.Description>It may have been renamed or deleted.</Empty.Description>
			</Empty.Header>
			<Empty.Content>
				<Button href={resolve('/')}>Show all tables</Button>
			</Empty.Content>
		</Empty.Root>
	{/if}
{/if}
