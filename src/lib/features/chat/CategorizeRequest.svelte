<script lang="ts">
	import TagsIcon from '@lucide/svelte/icons/tags';
	import { toast } from 'svelte-sonner';
	import { resolve } from '$app/paths';
	import { categories as api, messageOf, type Table } from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Item from '#lib/components/ui/item/index.ts';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { useCategories } from '#lib/features/categorize/categories.svelte.ts';
	import { count, formatNumber } from '#lib/format.ts';

	/** Asks before a run, because it changes many rows and can take long. */
	let { table }: { table: Table } = $props();

	const ai = useAi();
	const catalog = useCatalog();
	const categories = useCategories();
	const isSetUp = $derived(categories.setup(table.name) !== undefined);
	const run = $derived(ai.run?.table === table.name ? ai.run : null);

	/** Rows without a category. */
	let open = $state<number | null>(null);
	let busy = $state(false);

	$effect(() => {
		// The number changes with every run.
		if (!isSetUp || catalog.version < 0) return;
		api.countOpen(table.name).then(
			(rows) => (open = rows),
			(error) => toast.error(messageOf(error))
		);
	});

	/** What the user decided before is certain and quick, so it comes first. */
	async function start() {
		busy = true;
		try {
			const result = await api.run(table.name);
			if (result.categorized > 0) catalog.valuesChanged();
			if (result.open > 0) void ai.categorize(table.name);
		} catch (error) {
			toast.error(messageOf(error));
		} finally {
			busy = false;
		}
	}
</script>

<Item.Root variant="outline" size="sm">
	<Item.Media variant="icon"><TagsIcon /></Item.Media>
	<Item.Content>
		{#if !isSetUp}
			<Item.Title>“{table.name}” has no categories of its own yet</Item.Title>
			<Item.Description>
				{table.linked
					? 'Its rows come from other tables. Categorize them there.'
					: 'Choose the categories in the table first.'}
			</Item.Description>
		{:else if run}
			<Item.Title>Sorting rows into categories</Item.Title>
			<Item.Description class="tabular-nums" role="status">
				{#if run.progress && run.progress.done > 0}
					{formatNumber(run.progress.done)} of {count(run.progress.total, 'row')}
				{:else}
					Starting the AI…
				{/if}
			</Item.Description>
		{:else if open === 0}
			<Item.Title>All rows have a category</Item.Title>
		{:else}
			<Item.Title>
				Categorize {open === null ? 'the rows' : count(open, 'row')} without a category?
			</Item.Title>
			<Item.Description>
				Uses your earlier decisions first, and then the AI. This can take a while.
			</Item.Description>
		{/if}
	</Item.Content>
	<Item.Actions>
		{#if !isSetUp}
			<Button
				variant="outline"
				size="sm"
				href="{resolve('/table')}?name={encodeURIComponent(table.name)}"
			>
				Open table
			</Button>
		{:else if run}
			<Button variant="outline" size="sm" disabled={ai.stopping} onclick={() => ai.stop()}>
				Stop
			</Button>
		{:else if open !== 0}
			<Button size="sm" disabled={busy || ai.busy || open === null} onclick={start}>
				Categorize
			</Button>
		{/if}
	</Item.Actions>
</Item.Root>
