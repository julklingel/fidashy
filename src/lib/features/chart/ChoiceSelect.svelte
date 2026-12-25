<script lang="ts">
	import type { Component } from 'svelte';
	import * as Select from '#lib/components/ui/select/index.ts';

	interface Props {
		options: { value: string; label: string; icon?: Component }[];
		value: string;
		label: string;
		/** Shown while nothing or something unknown is chosen. */
		placeholder?: string;
		invalid?: boolean;
		onchange: (value: string) => void;
	}

	let {
		options,
		value,
		label,
		placeholder = 'Choose',
		invalid = false,
		onchange
	}: Props = $props();

	const selected = $derived(options.find((option) => option.value === value));
</script>

<Select.Root type="single" bind:value={() => value, onchange}>
	<Select.Trigger class="w-full min-w-0" aria-label={label} aria-invalid={invalid}>
		<span class="truncate">{selected?.label ?? placeholder}</span>
	</Select.Trigger>
	<Select.Content class="max-h-72">
		<Select.Group>
			{#each options as option (option.value)}
				<Select.Item value={option.value} label={option.label}>
					{#if option.icon}<option.icon />{/if}
					{option.label}
				</Select.Item>
			{/each}
		</Select.Group>
	</Select.Content>
</Select.Root>
