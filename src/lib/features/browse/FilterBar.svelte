<script lang="ts">
	import ListFilterIcon from '@lucide/svelte/icons/list-filter';
	import XIcon from '@lucide/svelte/icons/x';
	import type { Column, Filter, FilterOperator } from '#lib/api/index.ts';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import * as Popover from '#lib/components/ui/popover/index.ts';
	import * as Select from '#lib/components/ui/select/index.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import { needsValue, operatorLabel, operatorsFor } from './operators.ts';

	interface Props {
		columns: Column[];
		filters: Filter[];
		/** Applies the filters. Returns an error to show, or null. */
		onchange: (filters: Filter[]) => Promise<string | null>;
	}

	let { columns, filters, onchange }: Props = $props();

	let open = $state(false);
	let columnName = $state('');
	let operator = $state<FilterOperator>('contains');
	let value = $state('');
	let error = $state<string | null>(null);

	const column = $derived(columns.find((other) => other.name === columnName));
	const complete = $derived(column && (!needsValue(operator) || value.trim() !== ''));

	function chooseColumn(name: string) {
		columnName = name;
		operator = (column && operatorsFor(column.type)[0]) ?? 'contains';
	}

	async function add(event: SubmitEvent) {
		event.preventDefault();
		error = await onchange([...filters, { column: columnName, operator, value }]);
		if (error) return;
		open = false;
		value = '';
	}

	function describe(filter: Filter): string {
		const type = columns.find((other) => other.name === filter.column)?.type ?? 'text';
		const label = `${filter.column} ${operatorLabel(filter.operator, type)}`;
		return needsValue(filter.operator) ? `${label} ${filter.value}` : label;
	}
</script>

<div class="flex min-w-0 flex-wrap items-center gap-1.5">
	{#each filters as filter (filter)}
		<span class="flex h-6 items-center rounded-md bg-accent pl-2 text-xs text-accent-foreground">
			<span class="max-w-64 truncate">{describe(filter)}</span>
			<button
				class="grid h-full w-6 place-items-center rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
				aria-label="Remove filter {describe(filter)}"
				onclick={() => void onchange(filters.filter((other) => other !== filter))}
			>
				<XIcon class="size-3" />
			</button>
		</span>
	{/each}

	<Popover.Root
		bind:open={
			() => open,
			(next) => {
				open = next;
				error = null;
				if (next && !column) chooseColumn(columns[0]?.name ?? '');
			}
		}
	>
		<Popover.Trigger class={buttonVariants({ variant: 'outline', size: 'sm' })}>
			<ListFilterIcon data-icon="inline-start" /> Add filter
		</Popover.Trigger>
		<Popover.Content align="start" class="w-72">
			<form class="grid gap-2" onsubmit={add}>
				<ColumnSelect {columns} value={columnName} label="Column" onchange={chooseColumn} />
				{#if column}
					<Select.Root type="single" bind:value={operator}>
						<Select.Trigger class="w-full" aria-label="Condition">
							{operatorLabel(operator, column.type)}
						</Select.Trigger>
						<Select.Content>
							<Select.Group>
								{#each operatorsFor(column.type) as option (option)}
									<Select.Item value={option} label={operatorLabel(option, column.type)} />
								{/each}
							</Select.Group>
						</Select.Content>
					</Select.Root>
					{#if needsValue(operator)}
						<Input
							bind:value
							aria-label="Value"
							aria-invalid={error !== null}
							placeholder={column.type === 'date' ? '2024-12-31' : 'Value'}
						/>
					{/if}
				{/if}
				{#if error}<p class="text-xs text-destructive" role="alert">{error}</p>{/if}
				<Button type="submit" disabled={!complete}>Apply filter</Button>
			</form>
		</Popover.Content>
	</Popover.Root>
</div>
