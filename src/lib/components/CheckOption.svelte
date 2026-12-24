<script lang="ts">
	import type { Snippet } from 'svelte';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';

	/** A checkbox with its label. */
	let { checked = $bindable(false), children }: { checked?: boolean; children: Snippet } = $props();

	const id = $props.id();
</script>

<Field.Field orientation="horizontal" class="w-auto">
	<Checkbox {id} bind:checked />
	<Field.Label for={id} class="font-normal">{@render children()}</Field.Label>
</Field.Field>
