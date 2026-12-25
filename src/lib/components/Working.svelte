<script lang="ts">
	import type { Snippet } from 'svelte';
	import { Progress } from '#lib/components/ui/progress/index.ts';

	/** Says what is running in the background. How long it takes is not known. */
	let { children }: { children: Snippet } = $props();
</script>

<div class="grid max-w-md gap-2 text-xs text-muted-foreground" role="status">
	<p>{@render children()}</p>
	<Progress
		value={null}
		aria-label="Working"
		class="*:data-[slot=progress-indicator]:animate-working *:data-[slot=progress-indicator]:bg-primary-strong"
	/>
</div>
