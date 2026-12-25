import { expect, it } from 'vitest';
import type { Category } from '#lib/api/index.ts';
import { CategoryDraft } from './draft.svelte.ts';

const stored: Category[] = [
	{
		id: 'insurance',
		name: 'Insurance',
		description: 'Policies',
		subcategories: [
			{ id: 'house', name: 'House', description: '', subcategories: [] },
			{ id: 'car', name: 'Car', description: '', subcategories: [] }
		]
	}
];

it('edits a copy and knows what changed', () => {
	const draft = new CategoryDraft(stored);
	const insurance = draft.entries[0]!;
	draft.add();
	draft.nameSubcategory(insurance, 3, ' ');
	expect(draft.changed).toBe(false);
	expect(draft.columns).toBe(4);

	draft.nameSubcategory(insurance, 0, '');
	draft.nameSubcategory(insurance, 3, 'Travel');
	expect(draft.changed).toBe(true);
	expect(draft.content[0]?.subcategories.map(({ name }) => name)).toEqual(['Car', 'Travel']);
	expect(draft.missing).toEqual(['House']);
	expect(stored[0]?.subcategories).toHaveLength(2);

	draft.remove('insurance');
	expect(draft.missing).toEqual(['Insurance', 'House', 'Car']);
	draft.reset();
	expect(draft.changed).toBe(false);
});
