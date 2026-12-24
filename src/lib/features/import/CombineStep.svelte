<script lang="ts">
	import FilesIcon from '@lucide/svelte/icons/files';
	import MergeIcon from '@lucide/svelte/icons/merge';
	import Rows3Icon from '@lucide/svelte/icons/rows-3';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import type { Combination } from './combination.svelte.ts';
	import JoinOptions from './JoinOptions.svelte';
	import OptionCard from './OptionCard.svelte';
	import StackOptions from './StackOptions.svelte';

	let { combination }: { combination: Combination } = $props();
</script>

<div class="grid gap-6">
	<RadioGroup.Root
		class="grid grid-cols-1 gap-3 lg:grid-cols-3"
		aria-label="How to combine the files"
		bind:value={combination.strategy}
	>
		<OptionCard
			value="stack"
			title="Stack rows"
			description="For files with the same kind of content, such as one per month."
			suggested={combination.suggested === 'stack'}
		>
			{#snippet icon()}<Rows3Icon class="size-3.5" />{/snippet}
		</OptionCard>
		<OptionCard
			value="join"
			title="Join columns"
			description="For files that describe the same things and share a column, such as a customer number."
			suggested={combination.suggested === 'join'}
		>
			{#snippet icon()}<MergeIcon class="size-3.5" />{/snippet}
		</OptionCard>
		<OptionCard
			value="separate"
			title="Keep separate"
			description="Every file is saved on its own."
			suggested={combination.suggested === 'separate'}
		>
			{#snippet icon()}<FilesIcon class="size-3.5" />{/snippet}
		</OptionCard>
	</RadioGroup.Root>

	{#if combination.error}
		<Alert.Root variant="destructive">
			<Alert.Title>The files could not be combined</Alert.Title>
			<Alert.Description>{combination.error}</Alert.Description>
		</Alert.Root>
	{/if}

	{#if combination.loading}
		<p class="flex items-center gap-2 text-muted-foreground">
			<Spinner /> Comparing the files…
		</p>
	{:else if combination.strategy === 'stack'}
		<StackOptions {combination} />
	{:else if combination.strategy === 'join'}
		<JoinOptions {combination} />
	{/if}
</div>
