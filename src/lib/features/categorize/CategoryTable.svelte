<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import SparklesIcon from '@lucide/svelte/icons/sparkles';
	import SquareIcon from '@lucide/svelte/icons/square';
	import XIcon from '@lucide/svelte/icons/x';
	import type { Attachment } from 'svelte/attachments';
	import { toast } from 'svelte-sonner';
	import { resolve } from '$app/paths';
	import { messageOf, type CategoryList, type Table } from '#lib/api/index.ts';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { Textarea } from '#lib/components/ui/textarea/index.ts';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import PageHeader from '#lib/features/shell/PageHeader.svelte';
	import { count, quoted } from '#lib/format.ts';
	import { useCategories } from './categories.svelte.ts';
	import CategoryTableMenu from './CategoryTableMenu.svelte';
	import SetupDialog from './SetupDialog.svelte';

	/** Edits a category table: one row for each category. */
	let { list }: { list: CategoryList } = $props();

	const ai = useAi();
	const catalog = useCatalog();
	const categories = useCategories();

	const draft = $derived(categories.draft(list));
	const changed = $derived(draft.changed);
	const missing = $derived(draft.missing);
	const columns = $derived(draft.columns);
	const setups = $derived(categories.setups(list.id));
	const setup = $derived(setups[0]);
	const suggesting = $derived(ai.suggesting?.list === list.id ? ai.suggesting : null);
	let saving = $state(false);
	let configuring = $state.raw<Table | null>(null);

	const CELL = 'rounded-none border-transparent bg-transparent shadow-none dark:bg-transparent';

	/** New rows appear because the user wants to type in them. */
	let added = $state<string | null>(null);
	const focusIfAdded =
		(id: string): Attachment<HTMLElement> =>
		(element) => {
			if (id === added) element.focus();
		};

	function add() {
		added = draft.add().id;
	}

	/** Enter goes on to the next category, because lists are typed one after the other. */
	function onkeydown(event: KeyboardEvent) {
		if (event.key !== 'Enter' || event.isComposing) return;
		event.preventDefault();
		add();
	}

	async function save() {
		if (saving) return;
		saving = true;
		try {
			await categories.save({ ...list, categories: $state.snapshot(draft.content) });
			draft.reset(categories.get(list.id)?.categories);
			// Rows follow renamed and deleted categories.
			await catalog.refresh();
		} catch (error) {
			toast.error(messageOf(error));
		} finally {
			saving = false;
		}
	}
</script>

<PageHeader title={list.name} detail={count(list.categories.length, 'category', 'categories')}>
	{#snippet actions()}
		{#if suggesting}
			<span class="text-xs text-muted-foreground tabular-nums" role="status">
				{#if suggesting.found > 0}
					{count(suggesting.found, 'suggestion')} so far
				{:else}
					The AI reads rows of “{suggesting.table}”…
				{/if}
			</span>
			<Button variant="outline" size="sm" disabled={ai.stopping} onclick={() => ai.stop()}>
				<SquareIcon data-icon="inline-start" /> Stop
			</Button>
		{:else if setups.length === 1 && setup}
			<Button
				variant="outline"
				size="sm"
				disabled={ai.busy || saving}
				onclick={() => ai.suggest(list.id, setup.table, draft)}
			>
				<SparklesIcon data-icon="inline-start" /> Suggest with AI
			</Button>
		{:else if setups.length > 1}
			<DropdownMenu.Root>
				<DropdownMenu.Trigger
					disabled={ai.busy || saving}
					class={buttonVariants({ variant: 'outline', size: 'sm' })}
				>
					<SparklesIcon data-icon="inline-start" /> Suggest with AI
				</DropdownMenu.Trigger>
				<DropdownMenu.Content align="end">
					<DropdownMenu.Group>
						<DropdownMenu.Label>For the rows of</DropdownMenu.Label>
						{#each setups as { table } (table)}
							<DropdownMenu.Item onSelect={() => ai.suggest(list.id, table, draft)}>
								{table}
							</DropdownMenu.Item>
						{/each}
					</DropdownMenu.Group>
				</DropdownMenu.Content>
			</DropdownMenu.Root>
		{/if}
		{#if changed}
			<Button
				variant="outline"
				size="sm"
				disabled={saving || suggesting !== null}
				onclick={() => draft.reset()}
			>
				Discard
			</Button>
		{/if}
		<Button size="sm" disabled={!changed || saving || suggesting !== null} onclick={save}>
			Save
		</Button>
		<CategoryTableMenu {list} disabled={saving || suggesting !== null} />
	{/snippet}
</PageHeader>

<div class="flex flex-wrap items-center gap-x-4 gap-y-1 border-b px-4 py-2 text-xs">
	{#each setups as { table: name, identifying, context } (name)}
		{const table = $derived(catalog.tables.find((table) => table.name === name))}
		<div class="flex items-center gap-1.5">
			<span class="text-muted-foreground">Used by</span>
			<a
				class="font-medium underline-offset-4 hover:underline"
				href="{resolve('/table')}?name={encodeURIComponent(name)}"
			>
				{name}
			</a>
			<span class="text-muted-foreground">
				The AI reads {[...identifying, ...context].join(', ') || 'no columns'}
			</span>
			{#if table}
				<Button variant="ghost" size="xs" onclick={() => (configuring = table)}>
					Change columns…
				</Button>
			{/if}
		</div>
	{:else}
		<span class="text-muted-foreground">
			No table uses these categories. Open a table and choose “Add categories”.
		</span>
	{/each}
</div>

{#if missing.length > 0}
	<p class="border-b px-4 py-2 text-xs text-warning" role="status">
		Rows in {quoted(missing)} lose this category when you save.
	</p>
{/if}

<div class="min-h-0 flex-1 overflow-auto">
	<table class="border-separate border-spacing-0 text-xs">
		<thead class="sticky top-0 z-10 bg-background text-left">
			<tr class="*:border-r *:border-b *:px-2 *:py-1.5 *:font-medium">
				<th class="sticky left-0 min-w-48 bg-background">Category</th>
				<th class="min-w-96">Description</th>
				{#each { length: columns }, column (column)}
					<th class="min-w-40">Subcategory {column + 1}</th>
				{/each}
				<th class="py-0!">
					<Button
						variant="ghost"
						size="icon-sm"
						aria-label="Add a column for subcategories"
						title="Add a column for subcategories"
						onclick={() => draft.addColumn()}
					>
						<PlusIcon />
					</Button>
				</th>
			</tr>
		</thead>
		<tbody>
			{#each draft.entries as category (category.id)}
				{const name = $derived(category.name || 'this category')}
				<tr class="align-top *:border-r *:border-b">
					<td class="sticky left-0 bg-background">
						<Input
							bind:value={category.name}
							class={[CELL, 'font-medium']}
							maxlength={80}
							autocomplete="off"
							placeholder="Category"
							aria-label="Category"
							{onkeydown}
							{@attach focusIfAdded(category.id)}
						/>
					</td>
					<td>
						<Textarea
							bind:value={category.description}
							class={[CELL, 'min-h-14 resize-none']}
							rows={3}
							maxlength={300}
							placeholder="What belongs in here? The AI reads this when it sorts rows."
							aria-label="Description of {name}"
						/>
					</td>
					{#each { length: columns }, column (column)}
						<td>
							<Input
								bind:value={
									() => category.subcategories[column]?.name ?? '',
									(value) => draft.nameSubcategory(category, column, value)
								}
								class={CELL}
								maxlength={80}
								autocomplete="off"
								aria-label="Subcategory {column + 1} of {name}"
							/>
						</td>
					{/each}
					<td>
						<Button
							variant="ghost"
							size="icon-sm"
							class="text-muted-foreground"
							aria-label="Remove {name}"
							onclick={() => draft.remove(category.id)}
						>
							<XIcon />
						</Button>
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
	<Button variant="ghost" size="sm" class="m-2" onclick={add}>
		<PlusIcon data-icon="inline-start" /> Add category
	</Button>
	{#if draft.entries.length === 0 && !suggesting}
		<p class="px-4 py-2 text-xs text-muted-foreground">
			Add the categories yourself, or let the AI suggest some. You can change all of them before you
			save.
		</p>
	{/if}
</div>

{#if configuring}
	<SetupDialog table={configuring} onclose={() => (configuring = null)} />
{/if}
