<script lang="ts">
	import type { Column } from '#lib/api/index.ts';
	import * as Select from '#lib/components/ui/select/index.ts';
	import ColumnTypeIcon from './ColumnTypeIcon.svelte';

	interface Props {
		columns: Column[];
		value: string;
		label: string;
		/** Offers to choose nothing, under this name. */
		emptyLabel?: string;
		onchange: (name: string) => void;
	}

	let { columns, value, label, emptyLabel, onchange }: Props = $props();

	const selected = $derived(columns.find((column) => column.name === value));
</script>

<Select.Root type="single" bind:value={() => value, onchange}>
	<Select.Trigger class="w-full min-w-0" aria-label={label}>
		{#if selected}
			<span class="flex min-w-0 items-center gap-1.5">
				<ColumnTypeIcon type={selected.type} />
				<span class="truncate">{selected.name}</span>
			</span>
		{:else}
			<span class="text-muted-foreground">{emptyLabel ?? 'Choose a column'}</span>
		{/if}
	</Select.Trigger>
	<Select.Content class="max-h-72">
		<Select.Group>
			{#if emptyLabel}
				<Select.Item value="" label={emptyLabel} class="text-muted-foreground">
					{emptyLabel}
				</Select.Item>
			{/if}
			{#each columns as column (column.name)}
				<Select.Item value={column.name} label={column.name}>
					<ColumnTypeIcon type={column.type} />
					{column.name}
				</Select.Item>
			{/each}
		</Select.Group>
	</Select.Content>
</Select.Root>
