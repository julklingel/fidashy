<script lang="ts">
	import type { Snippet } from 'svelte';
	import { Badge } from '#lib/components/ui/badge/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';

	interface Props {
		value: string;
		title: string;
		description: string;
		suggested?: boolean;
		disabled?: boolean;
		icon: Snippet;
	}

	let { value, title, description, suggested = false, disabled = false, icon }: Props = $props();
</script>

<label
	class="flex flex-1 items-start gap-3 rounded-lg border bg-card p-3 transition-colors has-disabled:opacity-50 has-data-[state=checked]:border-primary has-data-[state=checked]:bg-accent/40"
>
	<RadioGroup.Item {value} {disabled} class="mt-0.5" />
	<span class="min-w-0 flex-1">
		<span class="flex items-center gap-1.5 font-medium">
			{@render icon()}
			{title}
			{#if suggested}<Badge variant="secondary" class="ml-auto">Suggested</Badge>{/if}
		</span>
		<span class="mt-0.5 block text-xs text-muted-foreground">{description}</span>
	</span>
</label>
