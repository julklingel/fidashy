import { call } from './client.ts';
import type { ColumnType, Row } from './types.ts';

/** Mirrors `src-tauri/src/calculate` and `core/formula`. Keep both sides in step. */

export interface CalculatedColumn {
	table: string;
	/** The column to change. `null` for a new one. */
	column: string | null;
	/** The name that the column gets. */
	name: string;
	formula: string;
}

/** What a formula gives for the first rows. */
export interface FormulaCheck {
	type: ColumnType;
	/** The columns that the formula reads. */
	columns: string[];
	/** The values of these columns, and the result as the last one. */
	rows: Row[];
}

export type FunctionGroup = 'conditions' | 'numbers' | 'text' | 'dates';

export interface FormulaFunction {
	name: string;
	group: FunctionGroup;
	/** How it is used, with the columns `Text`, `Number` and `Date`. */
	example: string;
	description: string;
}

export const calculate = {
	functions: () => call<FormulaFunction[]>('formula_functions'),
	/** Fails with an explanation if there is a mistake in the formula. */
	check: (column: CalculatedColumn) => call<FormulaCheck>('check_formula', { column }),
	/**
	 * Lets the AI model write the formula that `wish` describes. The formula in `column` can be what
	 * the user wants to change. Returns `null` if it was stopped.
	 */
	suggest: (column: CalculatedColumn, wish: string) =>
		call<string | null>('suggest_formula', { column, wish }),
	/** Returns the name of the column. */
	save: (column: CalculatedColumn) => call<string>('save_calculated_column', { column })
};
