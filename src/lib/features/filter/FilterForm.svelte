<script lang="ts">
	import { filters, type Filter, type FilterOperator } from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import * as Select from '#lib/components/ui/select/index.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import {
		needsValue,
		operatorLabel,
		operatorsFor,
		orList,
		type FilterTable
	} from './operators.ts';
	import PeriodPicker from './PeriodPicker.svelte';

	interface Props {
		table: FilterTable;
		/** The filter to edit. A new one starts without. */
		filter?: Filter;
		/** Returns an error to show, or null. */
		onsubmit: (filter: Filter) => Promise<string | null>;
	}

	/** Edits one filter. Mount it to start. */
	let { table, filter, onsubmit }: Props = $props();

	// The form edits a copy, so closing it changes nothing.
	// svelte-ignore state_referenced_locally
	let columnName = $state(filter?.column ?? table.columns[0]?.name ?? '');
	// svelte-ignore state_referenced_locally
	let values = $state.raw(filter?.values ?? []);
	/** Follows the column until the user chooses. */
	// svelte-ignore state_referenced_locally
	let chosenOperator = $state(filter?.operator);
	/** The values of the column, if there are only a few. */
	let found = $state.raw<string[] | null>(null);
	let error = $state<string | null>(null);

	const column = $derived(table.columns.find(({ name }) => name === columnName));
	const operators = $derived(column ? operatorsFor(column.type) : []);
	const operator = $derived<FilterOperator>(
		chosenOperator ?? (found ? 'equals' : (operators[0] ?? 'equals'))
	);
	/** Values to choose from. Some that were chosen before may not be in the table any more. */
	const choices = $derived.by(() => {
		if (operator !== 'equals' && operator !== 'notEquals') return null;
		if (!found) return values.length > 1 ? values : null;
		return [...found, ...values.filter((value) => value !== '' && !found?.includes(value))];
	});
	const isComplete = $derived(
		column && (!needsValue(operator) || values.some((value) => value.trim() !== ''))
	);

	$effect(() => {
		let isCurrent = true;
		found = null;
		// Without choices, the value can still be typed.
		filters.choices(table.name, columnName).then(
			(choices) => {
				if (isCurrent) found = choices && choices.length > 0 ? choices : null;
			},
			() => {}
		);
		return () => (isCurrent = false);
	});

	function chooseColumn(name: string) {
		columnName = name;
		values = [];
		chosenOperator = undefined;
	}

	function chooseOperator(next: string) {
		// A period is no value for the others, and the other way round.
		if ((operator === 'during') !== (next === 'during')) values = [];
		chosenOperator = next as FilterOperator;
	}

	function valuesToApply(): string[] {
		if (!needsValue(operator)) return [];
		if (choices) return values;
		const [value = ''] = values;
		return [operator === 'contains' ? value : value.trim()];
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		error = await onsubmit({ column: columnName, operator, values: valuesToApply() });
	}
</script>

<form class="grid gap-2" onsubmit={submit}>
	<ColumnSelect columns={table.columns} value={columnName} label="Column" onchange={chooseColumn} />
	{#if column}
		<Select.Root type="single" bind:value={() => operator, chooseOperator}>
			<Select.Trigger class="w-full" aria-label="Condition">
				{operatorLabel(operator, column.type)}
			</Select.Trigger>
			<Select.Content>
				<Select.Group>
					{#each operators as option (option)}
						<Select.Item value={option} label={operatorLabel(option, column.type)} />
					{/each}
				</Select.Group>
			</Select.Content>
		</Select.Root>
		{#if operator === 'during'}
			<PeriodPicker value={values[0] ?? null} onchange={(period) => (values = [period])} />
		{:else if choices}
			<Select.Root type="multiple" bind:value={() => values, (next) => (values = next)}>
				<Select.Trigger class="w-full min-w-0" aria-label="Values">
					{#if values.length > 0}
						<span class="truncate">{orList(values)}</span>
					{:else}
						<span class="text-muted-foreground">Choose one or more</span>
					{/if}
				</Select.Trigger>
				<Select.Content class="max-h-72">
					<Select.Group>
						{#each choices as choice (choice)}
							<Select.Item value={choice} label={choice} />
						{/each}
					</Select.Group>
				</Select.Content>
			</Select.Root>
		{:else if needsValue(operator)}
			<Input
				bind:value={() => values[0] ?? '', (value) => (values = [value])}
				aria-label="Value"
				aria-invalid={error !== null}
				placeholder={column.type === 'date' ? '2024-12-31' : 'Value'}
			/>
		{/if}
	{/if}
	{#if error}<p class="text-xs text-destructive" role="alert">{error}</p>{/if}
	<Button type="submit" disabled={!isComplete}>Apply filter</Button>
</form>
