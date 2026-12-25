<script lang="ts">
	import { messageOf } from '#lib/api/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';

	interface Props {
		open: boolean;
		title: string;
		action: string;
		/** The name to start with. */
		name?: string;
		/** Errors are shown in the dialog, which then stays open. */
		onsave: (name: string) => Promise<void>;
	}

	let { open = $bindable(), title, action, name = '', onsave }: Props = $props();

	const id = $props.id();
	let error = $state<string | null>(null);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		const value = new FormData(event.currentTarget as HTMLFormElement).get('name');
		try {
			await onsave(String(value).trim());
			open = false;
		} catch (cause) {
			error = messageOf(cause);
		}
	}
</script>

<Dialog.Root bind:open onOpenChange={() => (error = null)}>
	<Dialog.Content>
		<form class="contents" onsubmit={save}>
			<Dialog.Header>
				<Dialog.Title>{title}</Dialog.Title>
			</Dialog.Header>
			<Field.Field data-invalid={error !== null}>
				<Field.Label for={id}>Name</Field.Label>
				<Input {id} name="name" value={name} autocomplete="off" aria-invalid={error !== null} />
				{#if error}<Field.Error>{error}</Field.Error>{/if}
			</Field.Field>
			<Dialog.Footer>
				<Button variant="outline" onclick={() => (open = false)}>Cancel</Button>
				<Button type="submit">{action}</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
