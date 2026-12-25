<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import XIcon from '@lucide/svelte/icons/x';
	import type { Attachment } from 'svelte/attachments';
	import {
		categories as api,
		messageOf,
		type Category,
		type CategoryList,
		type Column,
		type Table
	} from '#lib/api/index.ts';
	import CheckOption from '#lib/components/CheckOption.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import * as Select from '#lib/components/ui/select/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { quoted } from '#lib/format.ts';
	import { useCategories } from './categories.svelte.ts';
	import {
		contextColumns,
		describingColumns,
		removed,
		suggestContext,
		suggestDescribing,
		withoutBlanks
	} from './results.ts';

	interface Props {
		table: Table;
		onclose: () => void;
	}

	/** Edits the categories of a stored table. Mount it to open it. */
	let { table, onclose }: Props = $props();

	const id = $props.id();
	const catalog = useCatalog();
	const categories = useCategories();

	const blank = (): Category => ({ id: crypto.randomUUID(), name: '', subcategories: [] });
	const newList = (): CategoryList => ({
		id: crypto.randomUUID(),
		name: table.name,
		categories: [blank()]
	});

	// The dialog edits a copy, so cancelling changes nothing.
	// svelte-ignore state_referenced_locally
	const setup = categories.setup(table.name);
	// svelte-ignore state_referenced_locally
	const columns = describingColumns(table, setup);
	// svelte-ignore state_referenced_locally
	const fresh = newList();
	// svelte-ignore state_referenced_locally
	let list = $state(structuredClone(categories.listOf(table.name) ?? fresh));
	let identifying = $state(setup?.identifying ?? suggestDescribing(columns));
	// svelte-ignore state_referenced_locally
	let context = $state(setup?.context ?? suggestContext(contextColumns(table, setup, identifying)));
	const others = $derived(contextColumns(table, setup, identifying));
	let error = $state<string | null>(null);
	let saving = $state(false);

	const stored = $derived(categories.lists.find((other) => other.id === list.id));
	const missing = $derived(removed(stored?.categories ?? [], list.categories));

	/** New entries appear because the user wants to type in them. */
	let added = $state<string | null>(null);
	const focusIfAdded =
		(entry: string): Attachment<HTMLElement> =>
		(element) => {
			if (entry === added) element.focus();
		};

	function add(entries: Category[]) {
		const entry = blank();
		added = entry.id;
		entries.push(entry);
	}

	function remove(entries: Category[], entry: Category) {
		entries.splice(
			entries.findIndex((other) => other.id === entry.id),
			1
		);
	}

	/** Enter goes on to the next entry, because lists are typed one after the other. */
	function onkeydown(event: KeyboardEvent, entries: Category[]) {
		if (event.key !== 'Enter' || event.isComposing) return;
		event.preventDefault();
		add(entries);
	}

	function useList(chosen: string) {
		const existing = categories.lists.find((other) => other.id === chosen);
		list = structuredClone($state.snapshot(existing) ?? fresh);
	}

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (saving) return;
		saving = true;
		try {
			const edited = $state.snapshot(list);
			await api.save({
				table: table.name,
				list: { ...edited, categories: withoutBlanks(edited.categories) },
				identifying: $state.snapshot(identifying),
				context: others.map(({ name }) => name).filter((name) => context.includes(name))
			});
			await categories.refresh();
			await catalog.refresh();
			onclose();
		} catch (cause) {
			error = messageOf(cause);
		} finally {
			saving = false;
		}
	}
</script>

{#snippet entryRow(entry: Category, entries: Category[], label: string)}
	<div class="flex items-center gap-1">
		<Input
			bind:value={entry.name}
			maxlength={80}
			autocomplete="off"
			placeholder={label}
			aria-label={label}
			onkeydown={(event) => onkeydown(event, entries)}
			{@attach focusIfAdded(entry.id)}
		/>
		{#if entries === list.categories}
			<Button
				variant="ghost"
				size="sm"
				class="text-muted-foreground"
				aria-label="Add a subcategory to {entry.name || 'this category'}"
				onclick={() => add(entry.subcategories)}
			>
				<PlusIcon data-icon="inline-start" /> Sub
			</Button>
		{/if}
		<Button
			variant="ghost"
			size="icon-sm"
			class="text-muted-foreground"
			aria-label="Remove {entry.name || 'this entry'}"
			onclick={() => remove(entries, entry)}
		>
			<XIcon />
		</Button>
	</div>
{/snippet}

{#snippet columnChoice(choices: Column[], chosen: string[], onchange: (names: string[]) => void)}
	<div class="flex flex-wrap gap-x-5 gap-y-2">
		{#each choices as { name } (name)}
			<CheckOption
				bind:checked={
					() => chosen.includes(name),
					(checked) =>
						onchange(checked ? [...chosen, name] : chosen.filter((other) => other !== name))
				}
			>
				{name}
			</CheckOption>
		{:else}
			<p class="text-warning">This table has no column with text.</p>
		{/each}
	</div>
{/snippet}

<Dialog.Root open onOpenChange={(open) => !open && !saving && onclose()}>
	<Dialog.Content class="max-h-[calc(100svh-2rem)] overflow-y-auto sm:max-w-lg">
		<form class="contents" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>Categories for “{table.name}”</Dialog.Title>
				<Dialog.Description>
					{#if setup}
						Rows follow when you rename a category.
					{:else}
						The table gets three new columns: category, subcategory, and who chose them.
					{/if}
				</Dialog.Description>
			</Dialog.Header>
			<Field.Group>
				{#if !setup && categories.lists.length > 0}
					<Field.Field>
						<Field.Label for={id}>List</Field.Label>
						<Select.Root type="single" bind:value={() => list.id, useList}>
							<Select.Trigger {id} class="w-full">
								{stored ? stored.name : 'New list'}
							</Select.Trigger>
							<Select.Content>
								<Select.Group>
									<Select.Item value={fresh.id} label="New list">New list</Select.Item>
									{#each categories.lists as other (other.id)}
										<Select.Item value={other.id} label={other.name}>{other.name}</Select.Item>
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
						{#if stored}
							<Field.Description>
								Tables with the same list share its categories and what you decided so far.
							</Field.Description>
						{/if}
					</Field.Field>
				{/if}

				<Field.Set>
					<Field.Legend variant="label">Categories</Field.Legend>
					<div class="grid gap-1.5">
						{#each list.categories as category (category.id)}
							{@render entryRow(category, list.categories, 'Category')}
							{#if category.subcategories.length > 0}
								<div class="ml-3 grid gap-1.5 border-l pl-3">
									{#each category.subcategories as sub (sub.id)}
										{@render entryRow(sub, category.subcategories, 'Subcategory')}
									{/each}
								</div>
							{/if}
						{/each}
						<Button
							variant="outline"
							size="sm"
							class="justify-self-start"
							onclick={() => add(list.categories)}
						>
							<PlusIcon data-icon="inline-start" /> Add category
						</Button>
					</div>
				</Field.Set>

				<Field.Set>
					<Field.Legend variant="label">Which columns say what a row is about?</Field.Legend>
					<Field.Description>
						Such as the payee and the purpose. Rows with the same words there belong together. Dates
						and long numbers are ignored.
					</Field.Description>
					{@render columnChoice(columns, identifying, (names) => (identifying = names))}
				</Field.Set>
				{#if others.length > 0}
					<Field.Set>
						<Field.Legend variant="label">Which other columns may help the AI?</Field.Legend>
						<Field.Description>
							Such as the amount and the date. They are only used by the AI model on this computer.
						</Field.Description>
						{@render columnChoice(others, context, (names) => (context = names))}
					</Field.Set>
				{/if}
			</Field.Group>
			{#if missing.length > 0}
				<p class="text-xs text-warning">
					Rows in {quoted(missing)} lose this category when you save.
				</p>
			{/if}
			<Dialog.Footer class="items-center">
				{#if error}<Field.Error class="mr-auto">{error}</Field.Error>{/if}
				<Button variant="outline" disabled={saving} onclick={onclose}>Cancel</Button>
				<Button type="submit" disabled={saving || identifying.length === 0}>Save</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
