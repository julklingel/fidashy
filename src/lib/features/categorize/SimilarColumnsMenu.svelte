<script lang="ts">
	import Columns3Icon from '@lucide/svelte/icons/columns-3';
	import type { Column } from '#lib/api/index.ts';
	import { buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import ColumnTypeIcon from '#lib/features/catalog/ColumnTypeIcon.svelte';

	interface Props {
		choices: Column[];
		chosen: string[];
		onchange: (columns: string[]) => void;
	}

	/** Chooses the columns that are shown of similar rows. At least one stays. */
	let { choices, chosen, onchange }: Props = $props();

	function toggle(name: string, checked: boolean) {
		onchange(checked ? [...chosen, name] : chosen.filter((other) => other !== name));
	}
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger class={[buttonVariants({ variant: 'outline', size: 'sm' }), 'self-end']}>
		<Columns3Icon data-icon="inline-start" /> Columns
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="max-h-80 w-64">
		<DropdownMenu.Group>
			<DropdownMenu.Label>Only shown here. The same rows stay similar.</DropdownMenu.Label>
			{#each choices as { name, type } (name)}
				<DropdownMenu.CheckboxItem
					bind:checked={() => chosen.includes(name), (checked) => toggle(name, checked)}
					disabled={chosen.length === 1 && chosen[0] === name}
				>
					<ColumnTypeIcon {type} />
					<span class="truncate">{name}</span>
				</DropdownMenu.CheckboxItem>
			{/each}
		</DropdownMenu.Group>
	</DropdownMenu.Content>
</DropdownMenu.Root>
