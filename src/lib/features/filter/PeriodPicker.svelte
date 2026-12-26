<script lang="ts">
	import { getLocalTimeZone, parseDate, today } from '@internationalized/date';
	import ChevronLeftIcon from '@lucide/svelte/icons/chevron-left';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import type { Period } from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { RangeCalendar } from '#lib/components/ui/range-calendar/index.ts';
	import * as Tabs from '#lib/components/ui/tabs/index.ts';
	import * as ToggleGroup from '#lib/components/ui/toggle-group/index.ts';
	import { cn } from '#lib/utils.ts';
	import { firstDay, partsOf, relativePeriods, styleOf } from './periods.ts';

	interface Props {
		value: Period | null;
		onchange: (period: Period) => void;
	}

	/** Chooses a period: a recent one, a year or a part of it, or any days. */
	let { value, onchange }: Props = $props();

	const now = today(getLocalTimeZone());
	const YEARS_BACK = 100;
	const YEARS_AHEAD = 10;

	// They only decide what the picker shows first.
	// svelte-ignore state_referenced_locally
	let style = $state(styleOf(value));
	// svelte-ignore state_referenced_locally
	let year = $state(styleOf(value) === 'relative' ? now.year : Number(value?.slice(0, 4)));

	const digits = $derived(String(year).padStart(4, '0'));
	const days = $derived.by(() => {
		if (styleOf(value) !== 'days' || !value) return undefined;
		const [start = '', end = start] = value.split('/');
		return { start: parseDate(start), end: parseDate(end) };
	});
	/** The month that the days start with. */
	const placeholder = $derived.by(() => {
		if (days) return days.end;
		return value && styleOf(value) === 'calendar' ? parseDate(firstDay(value)) : now;
	});
	const years = Array.from(
		{ length: YEARS_BACK + YEARS_AHEAD + 1 },
		(_, index) => now.year + YEARS_AHEAD - index
	);

	/** Clicking the chosen period again keeps it. */
	const choose = (next: string) => next && onchange(next);
</script>

<Tabs.Root bind:value={style}>
	<Tabs.List class="w-full">
		<Tabs.Trigger value="relative">Recent</Tabs.Trigger>
		<Tabs.Trigger value="calendar">Year</Tabs.Trigger>
		<Tabs.Trigger value="days">From – to</Tabs.Trigger>
	</Tabs.List>
	<Tabs.Content value="relative">
		<ToggleGroup.Root
			type="single"
			variant="outline"
			spacing={1}
			class="grid w-full grid-cols-2"
			aria-label="Period"
			bind:value={() => value ?? '', choose}
		>
			{#each Object.entries(relativePeriods) as [period, label] (period)}
				<ToggleGroup.Item value={period}>{label}</ToggleGroup.Item>
			{/each}
		</ToggleGroup.Root>
	</Tabs.Content>
	<Tabs.Content value="calendar" class="flex flex-col gap-1">
		<div class="flex items-center gap-1">
			<Button
				variant="ghost"
				size="icon"
				aria-label="Previous year"
				disabled={year <= 1}
				onclick={() => (year -= 1)}
			>
				<ChevronLeftIcon />
			</Button>
			<Button
				variant={value === digits ? 'secondary' : 'outline'}
				class="flex-1"
				aria-pressed={value === digits}
				onclick={() => onchange(digits)}
			>
				All of {year}
			</Button>
			<Button
				variant="ghost"
				size="icon"
				aria-label="Next year"
				disabled={year >= 9998}
				onclick={() => (year += 1)}
			>
				<ChevronRightIcon />
			</Button>
		</div>
		<ToggleGroup.Root
			type="single"
			variant="outline"
			spacing={1}
			class="grid w-full grid-cols-4"
			aria-label="Part of {year}"
			bind:value={() => value ?? '', choose}
		>
			{#each partsOf(digits) as { period, label, isQuarter } (period)}
				<ToggleGroup.Item value={period} class={cn(!isQuarter && 'font-normal')}>
					{label}
				</ToggleGroup.Item>
			{/each}
		</ToggleGroup.Root>
	</Tabs.Content>
	<Tabs.Content value="days">
		<RangeCalendar
			class="mx-auto w-fit p-0"
			captionLayout="dropdown"
			{years}
			{placeholder}
			value={days}
			onValueChange={({ start, end }) => {
				if (start && end) onchange(`${start.toString()}/${end.toString()}`);
			}}
		/>
	</Tabs.Content>
</Tabs.Root>
