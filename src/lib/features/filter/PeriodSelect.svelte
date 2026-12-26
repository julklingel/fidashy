<script lang="ts">
	import CalendarDaysIcon from '@lucide/svelte/icons/calendar-days';
	import type { Snippet } from 'svelte';
	import type { Period } from '#lib/api/index.ts';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as Popover from '#lib/components/ui/popover/index.ts';
	import { cn } from '#lib/utils.ts';
	import PeriodPicker from './PeriodPicker.svelte';
	import { describePeriod } from './periods.ts';

	interface Props {
		value: Period | null;
		onchange: (period: Period | null) => void;
		class?: string;
		size?: 'sm' | 'default';
		/** More to choose below the period. */
		children?: Snippet;
	}

	/** A button with the chosen period, which opens the choice. */
	let { value, onchange, class: className, size = 'default', children }: Props = $props();

	let open = $state(false);

	function choose(period: Period | null) {
		open = false;
		if (period !== value) onchange(period);
	}
</script>

<Popover.Root bind:open>
	<Popover.Trigger
		class={cn(buttonVariants({ variant: value ? 'secondary' : 'outline', size }), className)}
	>
		<CalendarDaysIcon data-icon="inline-start" />
		<span class="truncate">{value ? describePeriod(value) : 'All dates'}</span>
	</Popover.Trigger>
	<Popover.Content align="start" class="gap-2">
		<PeriodPicker {value} onchange={choose} />
		{#if value}
			<Button variant="ghost" onclick={() => choose(null)}>Show all dates</Button>
		{/if}
		{@render children?.()}
	</Popover.Content>
</Popover.Root>
