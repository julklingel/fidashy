<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Empty from '#lib/components/ui/empty/index.ts';
	import { useCategories } from '#lib/features/categorize/categories.svelte.ts';
	import CategoryTable from '#lib/features/categorize/CategoryTable.svelte';

	const categories = useCategories();
	const list = $derived(categories.get(page.url.searchParams.get('id')));
</script>

{#if list}
	{#key list.id}
		<CategoryTable {list} />
	{/key}
{:else if categories.loaded}
	<Empty.Root class="h-full">
		<Empty.Header>
			<Empty.Title>This category table does not exist</Empty.Title>
			<Empty.Description>{categories.error ?? 'It may have been deleted.'}</Empty.Description>
		</Empty.Header>
		<Empty.Content>
			<Button href={resolve('/')}>Go to structures</Button>
		</Empty.Content>
	</Empty.Root>
{/if}
