<script lang="ts">
	import type { Snippet } from 'svelte';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';

	interface Props {
		value: string;
		disabled?: boolean;
		children: Snippet;
	}

	/** One line of a `RadioGroup`. */
	let { value, disabled = false, children }: Props = $props();

	const id = $props.id();
</script>

<Field.Field orientation="horizontal" data-disabled={disabled}>
	<RadioGroup.Item {id} {value} {disabled} />
	<Field.Label for={id} class="font-normal">{@render children()}</Field.Label>
</Field.Field>
