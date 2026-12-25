<script lang="ts">
	import SparklesIcon from '@lucide/svelte/icons/sparkles';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { categories as api, messageOf, type Column, type Table } from '#lib/api/index.ts';
	import CheckOption from '#lib/components/CheckOption.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import * as Select from '#lib/components/ui/select/index.ts';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { useCategories } from './categories.svelte.ts';
	import {
		contextColumns,
		describingColumns,
		suggestContext,
		suggestDescribing
	} from './results.ts';

	interface Props {
		table: Table;
		onclose: () => void;
	}

	/** Chooses the category table and the columns of a stored table. Mount it to open it. */
	let { table, onclose }: Props = $props();

	const id = $props.id();
	const NEW = 'New category table';
	const ai = useAi();
	const catalog = useCatalog();
	const categories = useCategories();

	// The dialog edits a copy, so cancelling changes nothing.
	// svelte-ignore state_referenced_locally
	const setup = categories.setup(table.name);
	// svelte-ignore state_referenced_locally
	const columns = describingColumns(table, setup);
	const newId = crypto.randomUUID();
	let listId = $state(setup?.listId ?? newId);
	// svelte-ignore state_referenced_locally
	let newName = $state(`${table.name} categories`);
	let identifying = $state(setup?.identifying ?? suggestDescribing(columns));
	// svelte-ignore state_referenced_locally
	let context = $state(setup?.context ?? suggestContext(contextColumns(table, setup, identifying)));
	const others = $derived(contextColumns(table, setup, identifying));
	let error = $state<string | null>(null);
	let saving = $state(false);

	const stored = $derived(categories.get(listId));

	/** A new list is opened afterwards, because it has no categories yet. */
	async function save(withAi: boolean) {
		if (saving) return;
		saving = true;
		// Nothing of this component can be used once it is closed.
		const id = listId;
		const name = table.name;
		try {
			if (id === newId) await api.saveList({ id, name: newName, categories: [] });
			await api.useList({
				table: name,
				listId: id,
				identifying: $state.snapshot(identifying),
				context: others.map(({ name }) => name).filter((name) => context.includes(name))
			});
			await categories.refresh();
			await catalog.refresh();
		} catch (cause) {
			error = messageOf(cause);
			return;
		} finally {
			saving = false;
		}
		onclose();
		const created = id === newId && categories.get(id);
		if (!created) return;
		await goto(`${resolve('/categories')}?id=${id}`);
		if (withAi) void ai.suggest(id, name, categories.draft(created));
	}

	function onsubmit(event: SubmitEvent) {
		event.preventDefault();
		void save(true);
	}
</script>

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
		<form class="contents" {onsubmit}>
			<Dialog.Header>
				<Dialog.Title>Categories for “{table.name}”</Dialog.Title>
				<Dialog.Description>
					{#if setup}
						Choose what Fidashy and the AI read to categorize a row.
					{:else}
						The table gets three new columns: category, subcategory, and who chose them. The AI can
						suggest categories from the columns that you choose here.
					{/if}
				</Dialog.Description>
			</Dialog.Header>
			<Field.Group>
				{#if !setup && categories.lists.length > 0}
					<Field.Field>
						<Field.Label for={id}>Category table</Field.Label>
						<Select.Root type="single" bind:value={listId}>
							<Select.Trigger {id} class="w-full">{stored?.name ?? NEW}</Select.Trigger>
							<Select.Content>
								<Select.Group>
									<Select.Item value={newId} label={NEW}>{NEW}</Select.Item>
									{#each categories.lists as other (other.id)}
										<Select.Item value={other.id} label={other.name}>{other.name}</Select.Item>
									{/each}
								</Select.Group>
							</Select.Content>
						</Select.Root>
						{#if stored}
							<Field.Description>
								Tables with the same categories also share what you decided so far.
							</Field.Description>
						{/if}
					</Field.Field>
				{/if}
				{#if listId === newId}
					<Field.Field>
						<Field.Label for="{id}-name">Name of the category table</Field.Label>
						<Input id="{id}-name" bind:value={newName} autocomplete="off" required />
					</Field.Field>
				{/if}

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
						<Field.Legend variant="label">
							Which other columns give the AI more context?
						</Field.Legend>
						<Field.Description>
							Such as the amount and the date. They are only used by the AI model on this computer.
						</Field.Description>
						{@render columnChoice(others, context, (names) => (context = names))}
					</Field.Set>
				{/if}
			</Field.Group>
			<Dialog.Footer class="items-center">
				{#if error}<Field.Error class="mr-auto">{error}</Field.Error>{/if}
				<Button variant="outline" disabled={saving} onclick={onclose}>Cancel</Button>
				{#if listId === newId}
					<Button
						variant="outline"
						disabled={saving || identifying.length === 0}
						onclick={() => save(false)}
					>
						Start empty
					</Button>
					<Button type="submit" disabled={saving || identifying.length === 0}>
						<SparklesIcon data-icon="inline-start" /> Suggest with AI
					</Button>
				{:else}
					<Button type="submit" disabled={saving || identifying.length === 0}>Save</Button>
				{/if}
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
