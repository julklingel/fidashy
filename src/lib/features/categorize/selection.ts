import type { SimilarGroup } from '#lib/api/index.ts';

/** What the user wants to change. */
export interface Selection {
	/** The groups with at least one ticked row. */
	patterns: string[];
	/** Rows of these groups that are not ticked. */
	except: number[];
	rowCount: number;
}

/** Rows that are not shown go along with their group. */
export function selectionOf(groups: SimilarGroup[], unticked: ReadonlySet<number>): Selection {
	const selection: Selection = { patterns: [], except: [], rowCount: 0 };
	for (const { pattern, rowCount, rows } of groups) {
		const except = rows.map(({ row }) => row).filter((row) => unticked.has(row));
		if (except.length === rows.length) continue;
		selection.patterns.push(pattern);
		selection.except.push(...except);
		selection.rowCount += rowCount - except.length;
	}
	return selection;
}
