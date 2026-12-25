<script lang="ts">
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import type { CategoryEditing } from './editing.svelte.ts';

	/** Offers the categories for the row whose cell was clicked. */
	let { editing }: { editing: CategoryEditing } = $props();

	const target = $derived(editing.target);
	const choose = (id: string | null) => target && void editing.assign(target, id);
</script>

<DropdownMenu.Root bind:open={() => target !== null, (open) => !open && (editing.target = null)}>
	<DropdownMenu.Content class="w-56" customAnchor={target?.anchor ?? null}>
		{#if target}
			<DropdownMenu.Group>
				{#each target.list.categories as category (category.id)}
					{#if category.subcategories.length === 0}
						<DropdownMenu.Item onSelect={() => choose(category.id)}>
							<span class="truncate">{category.name}</span>
						</DropdownMenu.Item>
					{:else}
						<DropdownMenu.Sub>
							<DropdownMenu.SubTrigger>
								<span class="truncate">{category.name}</span>
							</DropdownMenu.SubTrigger>
							<DropdownMenu.SubContent class="max-h-80 max-w-64 overflow-y-auto">
								{#each category.subcategories as sub (sub.id)}
									<DropdownMenu.Item onSelect={() => choose(sub.id)}>
										<span class="truncate">{sub.name}</span>
									</DropdownMenu.Item>
								{/each}
								<DropdownMenu.Separator />
								<DropdownMenu.Item onSelect={() => choose(category.id)}>
									No subcategory
								</DropdownMenu.Item>
							</DropdownMenu.SubContent>
						</DropdownMenu.Sub>
					{/if}
				{/each}
			</DropdownMenu.Group>
			<DropdownMenu.Separator />
			<DropdownMenu.Item onSelect={() => choose(null)}>Remove category</DropdownMenu.Item>
		{/if}
	</DropdownMenu.Content>
</DropdownMenu.Root>
