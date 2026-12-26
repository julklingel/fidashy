<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import TableBrowser from '#lib/features/browse/TableBrowser.svelte';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';

	import type { ViewStart } from '#lib/features/browse/table-view.svelte.ts';

	const catalog = useCatalog();
	const table = $derived(catalog.get(page.url.searchParams.get('name')));

	/** Used once, by the next browser. */
	let next: (ViewStart & { table: string }) | null = null;

	function takeStart(name: string): ViewStart | null {
		const start = next?.table === name ? next : null;
		next = null;
		return start;
	}
</script>

{#if table}
	<!-- Changed content gets a fresh view too, because row positions no longer match. -->
	{#key table}
		<TableBrowser
			{table}
			start={takeStart(table.name)}
			onrestart={(start) => (next = { ...start, table: table.name })}
		/>
	{/key}
{:else if catalog.loaded}
	<Empty.Root class="h-full">
		<Empty.Header>
			<Empty.Title>This table does not exist</Empty.Title>
			<Empty.Description>It may have been renamed or deleted.</Empty.Description>
		</Empty.Header>
		<Empty.Content>
			<Button href={resolve('/')}>Go to structures</Button>
		</Empty.Content>
	</Empty.Root>
{/if}
