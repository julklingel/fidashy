<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import type { FormulaFunction } from '#lib/api/index.ts';
	import { buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { groups } from './examples.ts';

	interface Props {
		functions: FormulaFunction[];
		onpick: (picked: FormulaFunction) => void;
		/** Called after a menu has closed, to move the focus on. */
		onclosed: () => void;
	}

	/** One menu for each group of functions. Choosing a function inserts it. */
	let { functions, onpick, onclosed }: Props = $props();
</script>

<div class="flex flex-wrap gap-1" role="group" aria-label="Insert a function">
	{#each groups as { id, label } (id)}
		<DropdownMenu.Root>
			<DropdownMenu.Trigger class={buttonVariants({ variant: 'outline', size: 'xs' })}>
				{label}
				<ChevronDownIcon data-icon="inline-end" />
			</DropdownMenu.Trigger>
			<DropdownMenu.Content
				class="w-80"
				align="end"
				onCloseAutoFocus={(event) => {
					event.preventDefault();
					onclosed();
				}}
			>
				{#each functions.filter(({ group }) => group === id) as item (item.name)}
					<DropdownMenu.Item
						class="flex-col items-start gap-0.5"
						title={item.example}
						textValue={item.name}
						onSelect={() => onpick(item)}
					>
						<span class="font-mono font-medium">{item.name}</span>
						<span class="text-muted-foreground">{item.description}</span>
					</DropdownMenu.Item>
				{/each}
			</DropdownMenu.Content>
		</DropdownMenu.Root>
	{/each}
</div>
