<script lang="ts">
	import EyeOffIcon from '@lucide/svelte/icons/eye-off';
	import { buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { count } from '#lib/format.ts';

	interface Props {
		hidden: string[];
		onshow: (columns: string[]) => void;
	}

	/** Says that columns are hidden and brings them back. */
	let { hidden, onshow }: Props = $props();
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger class={buttonVariants({ variant: 'ghost', size: 'sm' })}>
		<EyeOffIcon data-icon="inline-start" />
		{count(hidden.length, 'hidden column')}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="max-h-72 w-56">
		<DropdownMenu.Group>
			{#each hidden as name (name)}
				<DropdownMenu.Item onSelect={() => onshow([name])}>
					<span class="truncate">Show “{name}”</span>
				</DropdownMenu.Item>
			{/each}
		</DropdownMenu.Group>
		<DropdownMenu.Separator />
		<DropdownMenu.Group>
			<DropdownMenu.Item onSelect={() => onshow(hidden)}>Show all</DropdownMenu.Item>
		</DropdownMenu.Group>
	</DropdownMenu.Content>
</DropdownMenu.Root>
