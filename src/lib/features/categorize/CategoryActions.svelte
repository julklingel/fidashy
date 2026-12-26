<script lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import SquareIcon from '@lucide/svelte/icons/square';
	import TagsIcon from '@lucide/svelte/icons/tags';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { Table } from '#lib/api/index.ts';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { count, formatNumber } from '#lib/format.ts';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import SetupDialog from './SetupDialog.svelte';
	import { useCategories } from './categories.svelte.ts';
	import type { CategoryEditing } from './editing.svelte.ts';

	interface Props {
		table: Table;
		editing: CategoryEditing;
		/** Shows only the rows without a category. */
		onshowopen: () => void;
		/** Shows only the rows that the AI is not certain about. */
		onshowunsure: () => void;
	}

	/** Sets up the categories of a table and fills them in. */
	let { table, editing, onshowopen, onshowunsure }: Props = $props();

	const categories = useCategories();
	const list = $derived(categories.listOf(table.name));
	const ai = useAi();
	const run = $derived(ai.run?.table === table.name ? ai.run : null);
	let configuring = $state(false);
</script>

{#if categories.covers(table)}
	{#if run}
		<span class="text-xs text-muted-foreground tabular-nums" role="status">
			{#if run.progress && run.progress.done > 0}
				AI sorted {formatNumber(run.progress.done)} of {count(run.progress.total, 'row')}
			{:else}
				Starting the AI…
			{/if}
		</span>
		<Button variant="outline" size="sm" disabled={ai.stopping} onclick={() => ai.stop()}>
			<SquareIcon data-icon="inline-start" /> Stop
		</Button>
	{:else if editing.searching}
		<span class="text-xs text-muted-foreground" role="status">Looking for similar rows…</span>
	{:else if editing.open}
		<span class="text-xs text-muted-foreground tabular-nums">
			{count(editing.open, 'row')} without a category
		</span>
		<Button size="sm" disabled={editing.busy} onclick={() => editing.run(ai)}>
			<TagsIcon data-icon="inline-start" /> Categorize
		</Button>
	{/if}
	<DropdownMenu.Root>
		<DropdownMenu.Trigger class={buttonVariants({ variant: 'outline', size: 'sm' })}>
			Categories <EllipsisIcon data-icon="inline-end" />
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="end" class="w-56">
			<DropdownMenu.Group>
				{#if list}
					<DropdownMenu.Item onSelect={() => goto(`${resolve('/categories')}?id=${list.id}`)}>
						Edit “{list.name}”
					</DropdownMenu.Item>
					<DropdownMenu.Item onSelect={() => (configuring = true)}>
						Change columns…
					</DropdownMenu.Item>
				{/if}
				<DropdownMenu.Item disabled={!editing.open} onSelect={onshowopen}>
					Show rows without a category
				</DropdownMenu.Item>
				<DropdownMenu.Item onSelect={onshowunsure}>Show rows to check</DropdownMenu.Item>
				<DropdownMenu.Item
					disabled={editing.busy || run !== null}
					onSelect={() => editing.clearAutomatic()}
				>
					Remove automatic categories
				</DropdownMenu.Item>
				<DropdownMenu.Item onSelect={() => (ai.configuring = true)}>AI models…</DropdownMenu.Item>
			</DropdownMenu.Group>
		</DropdownMenu.Content>
	</DropdownMenu.Root>
{:else if !table.linked}
	<Button variant="outline" size="sm" onclick={() => (configuring = true)}>
		<TagsIcon data-icon="inline-start" /> Add categories
	</Button>
{/if}

{#if configuring}
	<SetupDialog {table} onclose={() => (configuring = false)} />
{/if}
