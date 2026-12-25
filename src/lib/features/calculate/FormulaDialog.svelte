<script lang="ts">
	import { onDestroy } from 'svelte';
	import { toast } from 'svelte-sonner';
	import {
		calculate,
		messageOf,
		type FormulaFunction,
		type Table,
		type TableColumn
	} from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import { Textarea } from '#lib/components/ui/textarea/index.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import { exampleFor, reference, wishFor } from './examples.ts';
	import { FormulaDraft } from './formula-draft.svelte.ts';
	import FormulaWish from './FormulaWish.svelte';
	import FunctionMenus from './FunctionMenus.svelte';
	import ColumnList from './ColumnList.svelte';
	import FormulaPreview from './FormulaPreview.svelte';

	interface Props {
		table: Table;
		/** The calculated column to change, or `null` for a new one. */
		column: TableColumn | null;
		/** Called with the name of the column once it is saved. Closes the dialog. */
		onsaved: (name: string) => void;
		onclose: () => void;
	}

	/** Writes the formula of a calculated column. Mount it to open it. */
	let { table, column, onsaved, onclose }: Props = $props();

	const id = $props.id();
	const EXAMPLE = 'IF([Text] = "OUT", [Number] * -1, [Number])';

	// The dialog edits a copy, so cancelling changes nothing.
	// svelte-ignore state_referenced_locally
	const draft = new FormulaDraft(table, column);
	onDestroy(() => draft.close());

	const others = $derived(table.columns.filter(({ name }) => name !== column?.name));
	let functions = $state.raw<FormulaFunction[]>([]);
	let input = $state<HTMLElement | null>(null);
	let saving = $state(false);
	let saveError = $state<string | null>(null);
	const error = $derived(draft.error ?? saveError);

	calculate.functions().then(
		(found) => (functions = found),
		(cause) => toast.error(messageOf(cause))
	);

	/** Writes at the cursor, or over what is selected. */
	function insert(text: string) {
		if (!(input instanceof HTMLTextAreaElement)) return;
		input.setRangeText(text, input.selectionStart, input.selectionEnd, 'end');
		draft.formula = input.value;
		input.focus();
	}

	/** Takes over what the AI has written, for the user to check and refine. */
	function replace(formula: string) {
		draft.formula = formula;
		saveError = null;
		input?.focus();
	}

	async function save(event?: SubmitEvent) {
		event?.preventDefault();
		if (saving || !draft.isReady) return;
		saving = true;
		try {
			const name = await draft.save();
			toast.success(column ? `Changed “${name}”` : `Added “${name}” to “${table.name}”`);
			onsaved(name);
		} catch (cause) {
			saveError = messageOf(cause);
		} finally {
			saving = false;
		}
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.key !== 'Enter' || !(event.metaKey || event.ctrlKey)) return;
		event.preventDefault();
		void save();
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && !saving && onclose()}>
	<Dialog.Content class="max-h-[calc(100svh-2rem)] overflow-y-auto sm:max-w-3xl">
		<form class="contents" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>
					{column ? `Edit “${column.name}”` : `Add a calculated column to “${table.name}”`}
				</Dialog.Title>
				<Dialog.Description>
					The formula is worked out for every row, also for rows that you import later.
				</Dialog.Description>
			</Dialog.Header>
			<Field.Group>
				<Field.Field>
					<Field.Label for="{id}-name">Name</Field.Label>
					<Input
						id="{id}-name"
						bind:value={draft.name}
						oninput={() => (saveError = null)}
						placeholder="Signed amount"
						autocomplete="off"
					/>
				</Field.Field>
				<FormulaWish {draft} example={wishFor(others)} onwritten={replace} />
				<Field.Field data-invalid={error !== null}>
					<div class="flex flex-wrap items-center justify-between gap-2">
						<Field.Label for="{id}-formula">Formula (DAX)</Field.Label>
						<FunctionMenus
							{functions}
							onpick={({ example }) => insert(exampleFor(example, others))}
							onclosed={() => input?.focus()}
						/>
					</div>
					<Textarea
						id="{id}-formula"
						class="min-h-20 font-mono md:text-sm"
						bind:ref={input}
						bind:value={draft.formula}
						oninput={() => (saveError = null)}
						{onkeydown}
						placeholder={exampleFor(EXAMPLE, others)}
						spellcheck="false"
						autocapitalize="off"
						aria-invalid={error !== null}
						aria-describedby="{id}-state"
					/>
					<div id="{id}-state" class="min-h-5" aria-live="polite">
						{#if error}
							<Field.Error>{error}</Field.Error>
						{:else}
							<Field.Description>
								{#if draft.check}
									Result: {columnTypes[draft.check.type].label.toLowerCase()}
								{:else}
									Columns are written in [brackets] and text in "quotation marks".
								{/if}
							</Field.Description>
						{/if}
					</div>
				</Field.Field>
			</Field.Group>

			<div class="grid gap-4 sm:grid-cols-2">
				<ColumnList columns={others} onpick={(name) => insert(reference(name))} />
				<FormulaPreview
					check={draft.check}
					name={draft.name.trim() || 'Result'}
					outdated={draft.pending || draft.error !== null}
				/>
			</div>

			<Dialog.Footer>
				<Button variant="outline" disabled={saving} onclick={onclose}>Cancel</Button>
				<Button type="submit" disabled={saving || !draft.isReady}>
					{column ? 'Save' : 'Add column'}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
