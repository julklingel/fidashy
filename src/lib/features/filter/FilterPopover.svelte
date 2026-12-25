<script lang="ts">
	import type { ComponentProps, Snippet } from 'svelte';
	import * as Popover from '#lib/components/ui/popover/index.ts';
	import FilterForm from './FilterForm.svelte';

	interface Props extends ComponentProps<typeof FilterForm> {
		/** Classes and name of the button that opens the form. */
		class: string;
		title?: string;
		children: Snippet;
	}

	/** A button that opens the form for a filter. */
	let { class: className, title, children, onsubmit, ...form }: Props = $props();

	let open = $state(false);
</script>

<Popover.Root bind:open>
	<Popover.Trigger class={className} {title}>{@render children()}</Popover.Trigger>
	<Popover.Content align="start" class="w-72">
		<FilterForm
			{...form}
			onsubmit={async (filter) => {
				const error = await onsubmit(filter);
				if (error === null) open = false;
				return error;
			}}
		/>
	</Popover.Content>
</Popover.Root>
