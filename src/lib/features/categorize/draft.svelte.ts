import type { Category } from '#lib/api/index.ts';
import { removed, withoutBlanks } from './results.ts';

export const blank = (): Category => ({
	id: crypto.randomUUID(),
	name: '',
	description: '',
	subcategories: []
});

/** The categories of a category table while the user edits them. Nothing is stored until saved. */
export class CategoryDraft {
	entries = $state<Category[]>([]);
	#stored = $state.raw<Category[]>([]);
	#columns = $state(2);

	constructor(stored: Category[]) {
		this.reset(stored);
	}

	// These are not `$derived`, because a draft outlives the page that asks for it first.

	/** What would be stored. */
	get content(): Category[] {
		return withoutBlanks(this.entries);
	}

	get changed(): boolean {
		return JSON.stringify(this.content) !== JSON.stringify(this.#stored);
	}

	/** The names of stored categories that are gone when this is saved. */
	get missing(): string[] {
		return removed(this.#stored, this.content);
	}

	/** The number of columns for subcategories. */
	get columns(): number {
		return Math.max(
			this.#columns,
			...this.entries.map(({ subcategories }) => subcategories.length)
		);
	}

	/** Starts over with what is stored. */
	reset(stored: Category[] = this.#stored) {
		this.#stored = stored;
		this.entries = structuredClone(stored);
	}

	add(category: Category = blank()): Category {
		this.entries.push(category);
		return category;
	}

	remove(id: string) {
		this.entries = this.entries.filter((entry) => entry.id !== id);
	}

	addColumn() {
		this.#columns = this.columns + 1;
	}

	/** Fills in a cell. Empty cells before it stay empty until saved. */
	nameSubcategory({ subcategories }: Category, column: number, name: string) {
		while (subcategories.length <= column) subcategories.push(blank());
		const cell = subcategories[column];
		if (cell) cell.name = name;
	}
}
